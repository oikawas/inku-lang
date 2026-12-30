import Foundation
import GRDB
import InkuCore
import CryptoKit

public enum PersistenceError: Error, Sendable, Equatable {
    case invalidFileURL
    case invalidHostIdentifier
    case unknownSchema
    case backupTooOld
    case corruptDatabase
    case invalidRecord(String)
    case revisionConflict
    case effectConflict
    case backupAlreadyExists
    case workTitle(WorkTitleFailure)
}

/// Why the core's work-title rule refused a title.
public enum WorkTitleFailure: Sendable, Equatable {
    case tooLong
    case controlCharacter
}

public enum LibraryAnnotationMark: Sendable {
    case revision
}

/// One actor owns one SQLite writer. No database handle escapes this boundary.
public actor InkuDatabase {
    var libraryWriteGeneration = 0

    public func libraryVersion() throws -> (generation: Int, dataVersion: Int) {
        let version = try queue.read { try Int.fetchOne($0, sql: "PRAGMA data_version") ?? 0 }
        return (libraryWriteGeneration, version)
    }
    public static let currentSchemaVersion = 20
    private static let vacuumMarker = "swift-v9-vacuum-complete"
    public nonisolated let url: URL
    private let migrationLimit: Int
    public nonisolated let vacuumDeferred: Bool
    let queue: DatabaseQueue
    private(set) var activeExecutionUsers: [String: Int] = [:]

    public func beginExecutionUse(_ id: String) { activeExecutionUsers[id, default: 0] += 1 }
    public func endExecutionUse(_ id: String) {
        guard let count = activeExecutionUsers[id] else { return }
        if count > 1 { activeExecutionUsers[id] = count - 1 } else { activeExecutionUsers.removeValue(forKey: id) }
    }

    public init(url: URL) throws {
        try self.init(url: url, migrationLimit: Self.currentSchemaVersion)
    }

    init(url: URL, migrationLimit: Int) throws {
        guard url.isFileURL else { throw PersistenceError.invalidFileURL }
        self.migrationLimit = migrationLimit
        self.url = url.standardizedFileURL
        let exists = FileManager.default.fileExists(atPath: self.url.path)
        var migrationBackup: URL?
        let artifacts = MigrationArtifacts(directory: self.url.deletingLastPathComponent())
        if exists {
            // Inspect existing bytes read-only before enabling any writer configuration.
            let inspection = try Self.readOnlyQueue(at: self.url)
            defer { try? inspection.close() }
            let version = try inspection.read { try Int.fetchOne($0, sql: "PRAGMA user_version") ?? 0 }
            if version >= migrationLimit {
                // A plain start checks the schema only. Every row is checked later by `verifyInBackground`.
                try inspection.read { try Self.validateSchema($0) }
            } else {
                try inspection.read { try Self.validateRestore($0) }
                let backupURL = artifacts.backup(version: version)
                let backup = try DatabaseQueue(path: backupURL.path)
                do {
                    try inspection.backup(to: backup)
                    try backup.writeWithoutTransaction { try $0.execute(sql: "PRAGMA journal_mode = DELETE") }
                    try backup.read { try Self.validateRestore($0) }
                    try backup.close()
                    try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: backupURL.path)
                    migrationBackup = backupURL
                } catch {
                    try? backup.close()
                    try? FileManager.default.removeItem(at: backupURL)
                    throw error
                }
            }
        } else {
            try FileManager.default.createDirectory(
                at: self.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        }
        var configuration = Configuration()
        configuration.foreignKeysEnabled = true
        configuration.busyMode = .timeout(5)
        configuration.prepareDatabase { db in
            db.add(function: DatabaseFunction("inku_unicode_lower", argumentCount: 1, pure: true) { values in
                String.fromDatabaseValue(values[0])?.lowercased(with: Locale(identifier: "en_US_POSIX"))
            })
        }
        do {
            self.queue = try DatabaseQueue(path: self.url.path, configuration: configuration)
        } catch {
            if let migrationBackup { try? FileManager.default.removeItem(at: migrationBackup) }
            throw error
        }
        if !exists {
            try queue.write { db in
                try db.execute(sql: Self.schemaSQL(version: migrationLimit))
                try db.execute(sql: "INSERT INTO schema_migrations(identifier) VALUES (?)", arguments: [Self.vacuumMarker])
            }
        } else if let migrationBackup {
            do {
                try queue.write { db in
                    try Self.migrate(db, artifacts: artifacts, migrationLimit: migrationLimit)
                    try Self.validateRestore(db)
                }
            } catch {
                try? FileManager.default.removeItem(at: migrationBackup)
                artifacts.removeReports()
                throw error
            }
            try artifacts.removeOlder(keepingBackup: migrationBackup)
        }
        try queue.read { try Self.validateSchema($0) }
        self.vacuumDeferred = try !Self.compactV9(queue, at: self.url)
    }

    private struct MigrationArtifacts {
        let directory: URL
        let id = UUID().uuidString
        func backup(version: Int) -> URL { directory.appendingPathComponent(".inku-before-migration-v\(version)-\(id).sqlite") }
        func report(_ version: Int) -> URL { directory.appendingPathComponent(".inku-migration-report-\(id)-v\(version).json") }
        func removeReports() { for version in [10, 13, 14, 15, 19, 20] { try? FileManager.default.removeItem(at: report(version)) } }
        func removeOlder(keepingBackup: URL? = nil) throws {
            let backupPattern = try NSRegularExpression(pattern: #"^\.inku-before-migration-v[0-9]+-([0-9A-Fa-f-]{36})\.sqlite$"#)
            let reportPattern = try NSRegularExpression(pattern: #"^\.inku-migration-report-([0-9A-Fa-f-]{36})-v(10|13|14|15|19|20)\.json$"#)
            for file in try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: [.isRegularFileKey, .isSymbolicLinkKey]) {
                let name = file.lastPathComponent
                let range = NSRange(name.startIndex..., in: name)
                let backupMatch = backupPattern.firstMatch(in: name, range: range)
                let reportMatch = reportPattern.firstMatch(in: name, range: range)
                guard let match = backupMatch ?? reportMatch, let idRange = Range(match.range(at: 1), in: name),
                      UUID(uuidString: String(name[idRange])) != nil, String(name[idRange]) != id else { continue }
                // A restore does not replace a migration backup.
                if backupMatch != nil && keepingBackup == nil { continue }
                let values = try file.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
                guard values.isRegularFile == true, values.isSymbolicLink != true else { continue }
                try FileManager.default.removeItem(at: file)
            }
        }
    }

    private static func migrate(_ db: Database, artifacts: MigrationArtifacts, migrationLimit: Int = currentSchemaVersion) throws {
        let v10ReportURL = artifacts.report(10), v13ReportURL = artifacts.report(13)
        if try Int.fetchOne(db, sql: "PRAGMA user_version") == 9 {
            try Self.validateSchema(db)
            // The v3 entry now produces v5 directly. Keep the original until the v20
            // step can persist its targets and legacy-redraw flag in the same transaction.
            if migrationLimit < 20 {
                let report = try SaijikiV4Migration.run(db)
                try report.write(to: v10ReportURL, options: .atomic)
                try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: v10ReportURL.path)
            }
            try db.execute(sql: Self.resourceSQL("migration-v10"))
        }
        if try Int.fetchOne(db, sql: "PRAGMA user_version") == 10 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v11"))
        }
        if try Int.fetchOne(db, sql: "PRAGMA user_version") == 11 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v12"))
        }
        if migrationLimit >= 13, try Int.fetchOne(db, sql: "PRAGMA user_version") == 12 {
            try Self.validateSchema(db)
            let report = try SavedContextUpgrade.inspect(db, apply: true)
            let encoder = JSONEncoder()
            encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(report).write(to: v13ReportURL, options: .atomic)
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: v13ReportURL.path)
            guard report.refusals.isEmpty else { throw PersistenceError.invalidRecord("saved_context_upgrade_refused") }
            try db.execute(sql: Self.resourceSQL("migration-v13"))
        }
        if migrationLimit >= 14, try Int.fetchOne(db, sql: "PRAGMA user_version") == 13 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v14"))
            let report = try SavedContextBodies.migrate(db)
            let url = artifacts.report(14)
            let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(report).write(to: url, options: .atomic)
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
        }
        if migrationLimit >= 15, try Int.fetchOne(db, sql: "PRAGMA user_version") == 14 {
            try Self.validateSchema(db)
            let report = try DrawRouteBackfill.migrate(db)
            try db.execute(sql: Self.resourceSQL("migration-v15"))
            let url = artifacts.report(15)
            let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(report).write(to: url, options: .atomic)
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
        }
        if migrationLimit >= 16, try Int.fetchOne(db, sql: "PRAGMA user_version") == 15 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v16"))
        }
        if migrationLimit >= 17, try Int.fetchOne(db, sql: "PRAGMA user_version") == 16 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v17"))
        }
        if migrationLimit >= 18, try Int.fetchOne(db, sql: "PRAGMA user_version") == 17 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v18"))
        }
        if migrationLimit >= 19, try Int.fetchOne(db, sql: "PRAGMA user_version") == 18 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v19"))
            // Once, inside the step (as v15): a later import that brings no device is never filled in.
            let report = try RenderPlatformBackfill.migrate(db, platform: RenderPlatform.current)
            let url = artifacts.report(19)
            let encoder = JSONEncoder(); encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
            try encoder.encode(report).write(to: url, options: .atomic)
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
        }
        if migrationLimit >= 20, try Int.fetchOne(db, sql: "PRAGMA user_version") == 19 {
            try Self.validateSchema(db)
            try db.execute(sql: Self.resourceSQL("migration-v20"))
            let report = try SaijikiV5Migration.run(db)
            let url = artifacts.report(20)
            try JSONEncoder().encode(report).write(to: url, options: .atomic)
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
        }
    }

    /// Runs outside a transaction. A missing marker means a prior migration still needs compaction.
    private static func compactV9(_ queue: DatabaseQueue, at url: URL) throws -> Bool {
        let complete = try queue.read { db in
            try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE identifier = ?)", arguments: [vacuumMarker]) == true
        }
        if complete { return true }
        let attributes = try FileManager.default.attributesOfItem(atPath: url.path)
        let size = (attributes[.size] as? NSNumber)?.int64Value ?? 0
        let volume = try FileManager.default.attributesOfFileSystem(forPath: url.deletingLastPathComponent().path)
        let free = (volume[.systemFreeSize] as? NSNumber)?.int64Value ?? 0
        guard free >= size else { return false }
        do {
            try queue.writeWithoutTransaction { try $0.execute(sql: "VACUUM") }
        } catch let error as DatabaseError where error.resultCode.rawValue == 13 {
            return false
        }
        try queue.read { try validateRestore($0) }
        try queue.write { try $0.execute(sql: "INSERT INTO schema_migrations(identifier) VALUES (?)", arguments: [vacuumMarker]) }
        return true
    }

    public nonisolated static func applicationSupportURL(hostIdentifier: String) throws -> URL {
        guard !hostIdentifier.isEmpty,
              hostIdentifier != ".", hostIdentifier != "..",
              hostIdentifier.unicodeScalars.allSatisfy({
                  CharacterSet.alphanumerics.contains($0) || $0 == "." || $0 == "-" || $0 == "_"
              }) else { throw PersistenceError.invalidHostIdentifier }
        let base = try FileManager.default.url(
            for: .applicationSupportDirectory, in: .userDomainMask,
            appropriateFor: nil, create: true)
        return base.appendingPathComponent(hostIdentifier, isDirectory: true)
            .appendingPathComponent("inku.sqlite", isDirectory: false)
    }

    /// Inserts history and its lineage together; a collision always throws.
    public func save(_ work: SavedWork, node: LineageNode, edge: LineageEdge? = nil) throws {
        try queue.write { db in try Self.insert(work, node: node, edge: edge, in: db) }
        libraryWriteGeneration &+= 1
    }

    public func work(id: String) throws -> SavedWork? {
        try queue.read { db in
            guard var work = try SavedWork.fetchOne(db, key: id) else { return nil }
            work.positionNotation = try Self.positionNotations([work], in: db)[id]
            return work
        }
    }

    /// Recent entries including trash, without SVG or score payloads.
    public func recentMetadata(limit: Int = 100) throws -> [SavedWork] {
        guard (1...1000).contains(limit) else { throw PersistenceError.invalidRecord("invalid page") }
        return try queue.read { db in
            var works = try SavedWork.fetchAll(db, sql: "SELECT \(Self.metadataColumns) FROM history h ORDER BY h.at DESC, h.id ASC LIMIT ?", arguments: [limit])
            let notation = try Self.positionNotations(works, in: db)
            for i in works.indices { works[i].positionNotation = notation[works[i].id] }
            return works
        }
    }

    /// Every history column but the SVG and the Score, which read as `''` and `'{}'`.
    private static let metadataColumns: String = SavedWork.CodingKeys.allCases.map { column -> String in
        if column == .svg { return "'' AS svg" }
        if column == .score { return "'{}' AS score" }
        return "h.\(column.rawValue)"
    }.joined(separator: ", ")

    /// Every stored work, trashed ones included, with the render hash of the SVG it holds (Server
    /// `history_render_hashes`). The thumbnail store compares these without reading any SVG.
    public func thumbnailSources() throws -> [(id: String, renderHash: String?)] {
        try queue.read { db in
            try Row.fetchAll(db, sql: "SELECT id, render_hash FROM history").map { (id: $0["id"], renderHash: $0["render_hash"]) }
        }
    }

    /// The stored SVG of each id, for baking thumbnails in batches (one SVG can be megabytes).
    public func svgs(ids: [String]) throws -> [String: String] {
        guard !ids.isEmpty else { return [:] }
        return try queue.read { db in
            var result: [String: String] = [:]
            for start in stride(from: 0, to: ids.count, by: 500) {
                let chunk = Array(ids[start..<min(ids.count, start + 500)])
                for row in try Row.fetchAll(db, sql: "SELECT id, svg FROM history WHERE id IN (\(chunk.map { _ in "?" }.joined(separator: ",")))",
                                            arguments: StatementArguments(chunk)) {
                    result[row["id"]] = row["svg"]
                }
            }
            return result
        }
    }

    public func node(id: String) throws -> LineageNode? {
        try queue.read { try LineageNode.fetchOne($0, key: id) }
    }

    public func edge(childNodeID: String) throws -> LineageEdge? {
        try queue.read {
            try LineageEdge.fetchOne($0, sql: "SELECT * FROM lineage_edges WHERE child_node_id = ?",
                                     arguments: [childNodeID])
        }
    }

    /// Whether each work is held by its DDL rather than by its description; missing ancestry or records are treated as held.
    public func descriptionLocks(workIDs: [String]) throws -> [String: Bool] {
        try queue.read { try DescriptionLocks.locked(workIDs: workIDs, in: $0) }
    }

    /// A page's ancestry and authoring records from one read snapshot, sharing common ancestors.
    public func compositionNodes(starts: [String], unlinkedWorkIDs: [String]) throws -> (nodes: [String: CompositionStoredNode], unlinked: [String: Data]) {
        try queue.read { db in
            var walked: [String: (node: LineageNode, edge: LineageEdge?, ddl: String?, readable: Bool)] = [:]
            var missing = Set<String>()
            for start in Set(starts) {
                var current: String? = start
                var seen = Set<String>()
                while let id = current, seen.insert(id).inserted, walked[id] == nil, !missing.contains(id) {
                    guard let node = try LineageNode.fetchOne(db, key: id) else { missing.insert(id); break }
                    let edge = try LineageEdge.fetchOne(db, sql: "SELECT * FROM lineage_edges WHERE child_node_id = ?", arguments: [id])
                    var ddl: String?, readable = false
                    if let workID = node.historyID,
                       let row = try Row.fetchOne(db, sql: "SELECT ddl, trashed FROM history WHERE id = ?", arguments: [workID]) {
                        ddl = row["ddl"]; readable = (row["trashed"] as Bool? == false) && node.state == "active"
                    }
                    walked[id] = (node, edge, ddl, readable)
                    current = edge?.parentNodeID
                }
            }
            let unlinkedIDs = Set(unlinkedWorkIDs)
            let descriptions = try Self.descriptionDDLs(workIDs: walked.values.compactMap(\.node.historyID) + unlinkedIDs, in: db)
            let nodes = walked.mapValues { row in
                CompositionStoredNode(node: row.node, edge: row.edge, ddl: row.ddl, readable: row.readable,
                                      descriptionDDL: row.node.historyID.flatMap { descriptions[$0] })
            }
            return (nodes, descriptions.filter { unlinkedIDs.contains($0.key) })
        }
    }

    /// Root is generation 1; every primary-parent edge adds one, including tombstones.
    /// Missing nodes are omitted, matching the Server history-list projection.
    public func lineageGenerations(nodeIDs: [String]) throws -> [String: Int] {
        try queue.read { db in
            let projection = try Self.projectLineageGenerations(nodeIDs: nodeIDs, in: db)
            let requested = Set(nodeIDs)
            return projection.generations.filter { requested.contains($0.key) }
        }
    }

    /// The complete local tree includes the same retained nodes (including tombstones) as the lineage graph.
    public func lineageDepth(nodeID: String) throws -> LineageDepth? {
        try queue.read { db in
            guard let node = try LineageNode.fetchOne(db, key: nodeID) else { return nil }
            let root = node.rootNodeID ?? node.id
            let members = try String.fetchAll(db, sql: """
                SELECT id FROM lineage_nodes
                WHERE root_node_id = ? OR (root_node_id IS NULL AND id = ?)
                ORDER BY at, id
                """, arguments: [root, root])
            let tree = LineageGenerationRequest.Tree(root: root, nodes: members)
            let result = try Self.projectLineageGenerations(nodeIDs: [nodeID] + members, trees: [tree], in: db)
            guard let current = result.generations[nodeID], let maximum = result.maxGenerations?[root] else {
                throw PersistenceError.corruptDatabase
            }
            return LineageDepth(current: current, maximum: maximum)
        }
    }

    static func projectLineageGenerations(nodeIDs: [String], trees: [LineageGenerationRequest.Tree]? = nil,
                                           in db: Database) throws -> LineageGenerationResult {
        var seen: Set<String> = []
        let ordered = nodeIDs.filter { seen.insert($0).inserted }
        let ids = String(decoding: try JSONEncoder().encode(ordered), as: UTF8.self)
        // UNION visits each ancestor once and terminates even when a primary-parent path cycles.
        let rows = try Row.fetchAll(db, sql: """
            WITH RECURSIVE ancestors(id) AS (
                SELECT n.id FROM json_each(?) AS requested
                JOIN lineage_nodes n ON n.id = requested.value
                UNION
                SELECT e.parent_node_id FROM ancestors a JOIN lineage_edges e ON e.child_node_id = a.id
            )
            SELECT a.id, e.parent_node_id
            FROM ancestors a LEFT JOIN lineage_edges e ON e.child_node_id = a.id
            """, arguments: [ids])
        let existing = Set(rows.map { $0["id"] as String })
        let edges = rows.compactMap { row -> LineageGenerationRequest.Edge? in
            guard let parent: String = row["parent_node_id"] else { return nil }
            return .init(child: row["id"], parent: parent)
        }
        return try LineageGenerationRequest(nodes: ordered.filter { existing.contains($0) }, edges: edges, trees: trees).count()
    }

    /// Count and select the same database predicate in one consistent read.
    public func libraryPage(query: LibraryQuery = LibraryQuery(), limit: Int = 24,
                            offset: Int = 0, rootNodeID: String? = nil, includeSVG: Bool = true) throws -> LibraryPage {
        try Self.validatePage(limit: limit, offset: offset)
        return try queue.read { db in
            var filter = try Self.libraryFilter(query)
            if let rootNodeID {
                guard let root = try LineageNode.fetchOne(db, key: rootNodeID),
                      (root.rootNodeID ?? root.id) == rootNodeID else {
                    return LibraryPage(items: [], total: 0)
                }
                filter.sql += " AND coalesce(n.root_node_id, n.id) = ?"
                filter.arguments += [rootNodeID]
            }
            let total = try Int.fetchOne(db, sql: "SELECT count(*) \(Self.libraryJoin) WHERE \(filter.sql)",
                                         arguments: filter.arguments) ?? 0
            let rows = try Row.fetchAll(db, sql: """
                SELECT \(Self.libraryProjection(includeSVG: includeSVG)), a.note AS library_note,
                       coalesce(a.for_revision, 0) AS library_revision
                \(Self.libraryJoin) WHERE \(filter.sql)
                ORDER BY h.at \(query.order == .newest ? "DESC" : "ASC"), h.id ASC LIMIT ? OFFSET ?
                """, arguments: filter.arguments + [limit, offset])
            return LibraryPage(items: try Self.libraryItems(rows, in: db), total: total)
        }
    }

    /// The description grouping's whole input in one read transaction: every work under the filter (ordered as
    /// `libraryPage`), their saved authoring summaries and the library version. Paged reads let a write from this or
    /// another connection fall between pages and repeat or skip a work. `location` maps a work ID to its saved
    /// execution and effect (the host's `WorkIdentity`).
    public func libraryDescriptionSnapshot(query: LibraryQuery, includeSVG: Bool,
                                           location: @Sendable (String) -> (executionID: String, effectID: String)) throws -> LibraryDescriptionSnapshot {
        let generation = libraryWriteGeneration
        return try queue.read { db in
            let filter = try Self.libraryFilter(query)
            let rows = try Row.fetchAll(db, sql: """
                SELECT \(Self.libraryProjection(includeSVG: includeSVG)), a.note AS library_note,
                       coalesce(a.for_revision, 0) AS library_revision
                \(Self.libraryJoin) WHERE \(filter.sql)
                ORDER BY h.at \(query.order == .newest ? "DESC" : "ASC"), h.id ASC
                """, arguments: filter.arguments)
            let items = try Self.libraryItems(rows, in: db)
            let locations = Set(items.map(\.id)).map { id in
                let found = location(id)
                return (workID: id, executionID: found.executionID, effectID: found.effectID)
            }
            let summaries = try Self.savedAuthoringSummaries(locations: locations, in: db)
            let dataVersion = try Int.fetchOne(db, sql: "PRAGMA data_version") ?? 0
            return LibraryDescriptionSnapshot(items: items, summaries: summaries, generation: generation, dataVersion: dataVersion)
        }
    }

    /// The model filter's counts (Server `HistoryModelCounter.model_counts`): the works outside the trash, whatever the
    /// other filters. Each value a work recorded in either step counts that work once, most works first, equal counts by
    /// value; "no record" counts the works whose two steps are both null or blank. The value is the filter's own SQL.
    public func libraryModelCounts() throws -> LibraryModelCounts {
        try queue.read { db in
            let visible = "h.history_visibility = 'normal' AND h.trashed = 0"
            let first = LibraryModelFilter.valueSQL("h.stage1_model"), second = LibraryModelFilter.valueSQL("h.stage2_model")
            let rows = try Row.fetchAll(db, sql: """
                SELECT model, count(*) AS works FROM (
                    SELECT h.id, \(first) AS model FROM history h WHERE \(visible) AND \(first) > ''
                    UNION
                    SELECT h.id, \(second) AS model FROM history h WHERE \(visible) AND \(second) > ''
                ) GROUP BY model ORDER BY works DESC, model ASC
                """)
            let unrecorded = try Int.fetchOne(db, sql: """
                SELECT count(*) FROM history h WHERE \(visible) AND \(first) = '' AND \(second) = ''
                """) ?? 0
            return LibraryModelCounts(models: rows.map { LibraryModelCount(model: $0["model"], count: $0["works"]) },
                                      unrecorded: unrecorded)
        }
    }

    /// Zero-based position under the exact library predicate and ordering.
    public func libraryIndex(id: String, query: LibraryQuery = LibraryQuery()) throws -> Int? {
        try queue.read { db in
            let filter = try Self.libraryFilter(query)
            let comparison = query.order == .newest ? ">" : "<"
            return try Int.fetchOne(db, sql: """
                WITH target AS (
                    SELECT h.id, h.at \(Self.libraryJoin) WHERE \(filter.sql) AND h.id = ?
                )
                SELECT (SELECT count(*) \(Self.libraryJoin) WHERE \(filter.sql)
                    AND (h.at \(comparison) target.at OR (h.at = target.at AND h.id < target.id)))
                FROM target
                """, arguments: filter.arguments + [id] + filter.arguments)
        }
    }

    public func recordUnreadWords(_ words: [String], context: String, at: Int64) throws {
        let words = Set(words.map { String(String.UnicodeScalarView($0.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.prefix(120))) }
            .filter { !$0.isEmpty }).sorted()
        guard !words.isEmpty else { return }
        let context = String(String.UnicodeScalarView(context.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.prefix(1000)))
        try queue.write { db in
            for word in words {
                try db.execute(sql: """
                    INSERT INTO unread_words (id, word, context, frequency, first_at, last_at) VALUES (?, ?, ?, 1, ?, ?)
                    ON CONFLICT (word, context) DO UPDATE SET frequency = frequency + 1, last_at = excluded.last_at
                    """, arguments: [UUID().uuidString, word, context, at, at])
            }
        }
    }

    public func unreadWords(limit: Int = 500) throws -> [UnreadWord] {
        guard (1...2000).contains(limit) else { throw PersistenceError.invalidRecord("invalid unread word limit") }
        return try queue.read { db in
            let rows = try Row.fetchAll(db, sql: """
                SELECT word, sum(frequency) AS frequency, min(first_at) AS first_at, max(last_at) AS last_at
                FROM unread_words GROUP BY word ORDER BY frequency DESC, last_at DESC, word COLLATE BINARY ASC LIMIT ?
                """, arguments: [limit])
            return try rows.map { row in
                let word: String = row["word"]
                // Match the Server's first three distinct nonempty contexts in insertion order.
                let contexts = try String.fetchAll(db, sql: """
                    SELECT context FROM unread_words WHERE word = ? AND context <> '' ORDER BY rowid ASC LIMIT 3
                    """, arguments: [word])
                return UnreadWord(word: word, frequency: row["frequency"], firstAt: row["first_at"], lastAt: row["last_at"], contexts: contexts)
            }
        }
    }

    /// Group filtering and pagination happen before fetching representative SVGs. As Server
    /// `GET /api/history/lineage-groups`: `includeWorkID` keeps that work's lineage when the minimum would drop it, and
    /// `anchorWorkID` begins the page at that work's lineage (and keeps it). Either applies only to a work that passes
    /// the filter; the anchor wins over the include.
    public func libraryGroups(query: LibraryQuery = LibraryQuery(), limit: Int = 12,
                              offset: Int = 0, minimumItemCount: Int = 1, includeSVG: Bool = true,
                              includeWorkID: String? = nil, anchorWorkID: String? = nil) throws -> LibraryGroupPage {
        try Self.validatePage(limit: limit, offset: offset)
        guard minimumItemCount >= 1 else { throw PersistenceError.invalidRecord("invalid group size") }
        return try queue.read { db in
            let filter = try Self.libraryFilter(query)
            // One read, so the anchor's place and the page it begins cannot disagree.
            let anchor = try anchorWorkID.flatMap {
                try Self.groupPosition(of: $0, filter: filter, order: query.order, minimumItemCount: minimumItemCount, in: db)
            }
            let start = anchor?.index ?? offset
            let included = minimumItemCount > 1
                ? try (anchorWorkID ?? includeWorkID).flatMap { try Self.groupRoot(of: $0, filter: filter, in: db) } : nil
            let (grouped, arguments) = Self.groupedLibrary(filter: filter, minimumItemCount: minimumItemCount, includedRoot: included)
            let total = try Int.fetchOne(db, sql: "SELECT count(*) FROM (\(grouped))", arguments: arguments) ?? 0
            let rows = try Row.fetchAll(db, sql: """
                \(grouped) ORDER BY latest_at \(query.order == .newest ? "DESC" : "ASC"), root_id ASC
                LIMIT ? OFFSET ?
                """, arguments: arguments + [limit, start])
            var groups = try rows.map { row -> LibraryGroup in
                let root: String = row["root_id"]
                guard let representative = try Row.fetchOne(db, sql: """
                    SELECT \(Self.libraryProjection(includeSVG: includeSVG)), a.note AS library_note, coalesce(a.for_revision, 0) AS library_revision
                    \(Self.libraryJoin) WHERE \(filter.sql) AND coalesce(n.root_node_id, n.id) = ?
                    ORDER BY h.at DESC, h.id ASC LIMIT 1
                    """, arguments: filter.arguments + [root]) else {
                    throw PersistenceError.corruptDatabase
                }
                return LibraryGroup(rootNodeID: root, representative: try Self.libraryItem(representative),
                                    itemCount: row["item_count"], starredCount: row["starred_count"],
                                    revisionCount: row["revision_count"], latestAt: row["latest_at"])
            }
            let notation = try Self.positionNotations(groups.map(\.representative.work), in: db)
            for i in groups.indices {
                groups[i].representative.work.positionNotation = notation[groups[i].representative.id]
            }
            return LibraryGroupPage(groups: groups, total: total, offset: start, anchorRootNodeID: anchor?.rootNodeID)
        }
    }

    /// The iPhone's library: each lineage once, by its newest work, newest lineage first, without SVG. `starred` keeps
    /// the lineages with a starred work and shows the newest starred one; the count and the place stay the whole
    /// lineage's. The trash is left out. The places are decided on narrow rows; only the page's works are read.
    public func librarySeries(starred: Bool = false, limit: Int, offset: Int = 0) throws -> LibrarySeriesPage {
        // The listing reads again everything it has shown, which can pass `validatePage`'s 1000.
        guard limit >= 1, offset >= 0 else { throw PersistenceError.invalidRecord("invalid page") }
        return try queue.read { db in
            let visible = "h.history_visibility = 'normal' AND h.trashed = 0"
            let rows = try Row.fetchAll(db, sql: """
                WITH members AS (
                    SELECT h.id, h.at, h.starred, \(Self.seriesKeySQL) AS series
                    FROM history h LEFT JOIN lineage_nodes n ON n.id = h.lineage_node_id WHERE \(visible)
                ), ranked AS (
                    SELECT id, series, starred, count(*) OVER (PARTITION BY series) AS works,
                           max(at) OVER (PARTITION BY series) AS latest,
                           row_number() OVER (PARTITION BY series ORDER BY \(starred ? "starred DESC, " : "")at DESC, id ASC) AS place
                    FROM members
                ), page AS (
                    SELECT id, series, works, latest, count(*) OVER () AS total FROM ranked
                    WHERE place = 1\(starred ? " AND starred = 1" : "")
                    ORDER BY latest DESC, series ASC LIMIT ? OFFSET ?
                )
                SELECT \(Self.libraryProjection(includeSVG: false)), a.note AS library_note,
                       coalesce(a.for_revision, 0) AS library_revision,
                       page.series AS series_key, page.works AS series_works, page.total AS series_total
                FROM page CROSS JOIN history h ON h.id = page.id LEFT JOIN library_annotations a ON a.history_id = h.id
                ORDER BY page.latest DESC, page.series ASC
                """, arguments: [limit, offset])
            let items = try Self.libraryItems(rows, in: db)
            let total: Int
            if let first = rows.first { total = first["series_total"] }
            else if offset == 0 { total = 0 }
            else {
                total = try Int.fetchOne(db, sql: """
                    SELECT count(DISTINCT \(Self.seriesKeySQL)) \(Self.libraryJoin)
                    WHERE \(visible)\(starred ? " AND h.starred = 1" : "")
                    """) ?? 0
            }
            return LibrarySeriesPage(series: zip(rows, items).map { row, item in
                LibrarySeries(key: row["series_key"], item: item, workCount: row["series_works"])
            }, total: total)
        }
    }

    /// Every work of a series outside the trash, without SVG: the first work, then oldest first.
    public func seriesWorks(key: String) throws -> [LibrarySeriesWork] {
        try queue.read { db in
            let rows = try Row.fetchAll(db, sql: """
                SELECT \(Self.libraryProjection(includeSVG: false)), a.note AS library_note,
                       coalesce(a.for_revision, 0) AS library_revision
                \(Self.libraryJoin) WHERE \(Self.seriesMemberSQL) ORDER BY \(Self.seriesOrderSQL)
                """, arguments: ["key": key])
            let items = try Self.libraryItems(rows, in: db)
            let nodeIDs = String(decoding: try JSONEncoder().encode(items.compactMap(\.work.lineageNodeID)), as: UTF8.self)
            let edges = try LineageEdge.fetchAll(db, sql: """
                SELECT * FROM lineage_edges WHERE child_node_id IN (SELECT value FROM json_each(?))
                """, arguments: [nodeIDs])
            let edgeOf = Dictionary(uniqueKeysWithValues: edges.map { ($0.childNodeID, $0) })
            return items.map { LibrarySeriesWork(item: $0, edge: $0.work.lineageNodeID.flatMap { edgeOf[$0] }) }
        }
    }

    /// The ids of `seriesWorks`, in its order.
    public func seriesWorkIDs(key: String) throws -> [String] {
        try queue.read { db in
            try String.fetchAll(db, sql: """
                SELECT h.id \(Self.libraryJoin) WHERE \(Self.seriesMemberSQL) ORDER BY \(Self.seriesOrderSQL)
                """, arguments: ["key": key])
        }
    }

    /// Every work outside the trash, oldest first.
    public func exportableWorkIDs() throws -> [String] {
        try queue.read { db in
            try String.fetchAll(db, sql: "SELECT id FROM history WHERE trashed = 0 AND history_visibility = 'normal' ORDER BY at ASC, id ASC")
        }
    }

    /// Every edge of a series, oldest first, those of works in the trash included: what has been tried in it. A
    /// permanent deletion empties its edge's metadata, so what that work tried is forgotten.
    public func seriesEdges(key: String) throws -> [LineageEdge] {
        try queue.read { db in
            try LineageEdge.fetchAll(db, sql: """
                SELECT e.* FROM lineage_nodes n JOIN lineage_edges e ON e.child_node_id = n.id
                WHERE n.root_node_id = ? ORDER BY e.at ASC, e.id ASC
                """, arguments: [key])
        }
    }

    /// The series a work belongs to, in the trash too; nil when no such work exists.
    public func seriesKey(workID: String) throws -> String? {
        try queue.read { db in
            try String.fetchOne(db, sql: "SELECT \(Self.seriesKeySQL) \(Self.libraryJoin) WHERE h.id = ?", arguments: [workID])
        }
    }

    private static let seriesKeySQL = "coalesce(n.root_node_id, n.id, h.id)"
    /// `seriesKeySQL = :key` for the works outside the trash, by the indexed node ids instead of every work.
    private static let seriesMemberSQL = """
        h.history_visibility = 'normal' AND h.trashed = 0 AND (
            h.lineage_node_id IN (SELECT id FROM lineage_nodes
                                  WHERE root_node_id = :key OR (root_node_id IS NULL AND id = :key))
            OR (h.id = :key AND n.id IS NULL))
        """
    private static let seriesOrderSQL = "h.lineage_node_id IS :key DESC, h.at ASC, h.id ASC"

    private static func groupRoot(of id: String, filter: (sql: String, arguments: StatementArguments),
                                  in db: Database) throws -> String? {
        try String.fetchOne(db, sql: """
            SELECT coalesce(n.root_node_id, n.id) \(libraryJoin) WHERE \(filter.sql) AND n.id IS NOT NULL AND h.id = ?
            """, arguments: filter.arguments + [id])
    }

    private static func groupPosition(of id: String, filter: (sql: String, arguments: StatementArguments),
                                      order: LibraryOrder, minimumItemCount: Int, in db: Database) throws -> LibraryGroupPosition? {
        guard let root = try groupRoot(of: id, filter: filter, in: db) else { return nil }
        let (grouped, arguments) = groupedLibrary(filter: filter, minimumItemCount: minimumItemCount, includedRoot: root)
        let index = try Int.fetchOne(db, sql: """
            SELECT position FROM (
                SELECT root_id, row_number() OVER (ORDER BY latest_at \(order == .newest ? "DESC" : "ASC"), root_id ASC) - 1 AS position
                FROM (\(grouped))
            ) WHERE root_id = ?
            """, arguments: arguments + [root])
        return index.map { LibraryGroupPosition(index: $0, rootNodeID: root) }
    }

    /// The lineages under the library predicate with at least `minimumItemCount` matching works, and `includedRoot`
    /// whatever its count.
    private static func groupedLibrary(filter: (sql: String, arguments: StatementArguments), minimumItemCount: Int,
                                       includedRoot: String?) -> (sql: String, arguments: StatementArguments) {
        var arguments = filter.arguments + [minimumItemCount]
        if let includedRoot { arguments += [includedRoot] }
        return ("""
            SELECT coalesce(n.root_node_id, n.id) AS root_id, count(*) AS item_count,
                   sum(h.starred) AS starred_count, sum(coalesce(a.for_revision, 0)) AS revision_count,
                   max(h.at) AS latest_at
            \(libraryJoin) WHERE \(filter.sql) AND n.id IS NOT NULL
            GROUP BY coalesce(n.root_node_id, n.id)
            HAVING count(*) >= ?\(includedRoot == nil ? "" : " OR coalesce(n.root_node_id, n.id) = ?")
            """, arguments)
    }

    public func trashCount() throws -> Int {
        try queue.read {
            try Int.fetchOne($0, sql: "SELECT count(*) FROM history WHERE trashed = 1 AND history_visibility = 'normal'") ?? 0
        }
    }

    /// The export screen's works without their SVG and Score (`metadataColumns`); exporting reads each in full.
    /// Preserves caller order and rejects deleted or trashed works, and hidden ones unless `includeHidden` (a lineage
    /// keeps its hidden works).
    public func exportCandidates(ids: [String], includeHidden: Bool = false) throws -> [SavedWork] {
        try queue.read { db in
            try ids.map { id in
                guard let work = try SavedWork.fetchOne(db, sql: "SELECT \(Self.metadataColumns) FROM history h WHERE h.id = ?", arguments: [id]),
                      !work.trashed, includeHidden || work.historyVisibility == "normal" else {
                    throw PersistenceError.invalidRecord("selection is no longer exportable")
                }
                return work
            }
        }
    }

    /// Preserve caller order and reject stale, deleted, hidden or trashed export selections.
    public func exportWorks(ids: [String]) throws -> [SavedWork] {
        try queue.read { db in
            try ids.map { id in
                guard let work = try SavedWork.fetchOne(db, key: id), !work.trashed,
                      work.historyVisibility == "normal" else {
                    throw PersistenceError.invalidRecord("selection is no longer exportable")
                }
                return work
            }
        }
    }

    /// Sets or clears a work's title. The core's `work_title` rule decides: a trimmed empty text clears it,
    /// a title over 100 characters or with a control character throws and nothing is written.
    /// Returns the stored title (nil when cleared), or nil in `found` when no such work exists.
    public func setTitle(id: String, title: String?) throws -> (found: Bool, title: String?) {
        let kept: String?
        switch try InkuCore.workTitle(title ?? "") {
        case .title(let value): kept = value
        case .tooLong: throw PersistenceError.workTitle(.tooLong)
        case .controlCharacter: throw PersistenceError.workTitle(.controlCharacter)
        }
        let found = try queue.write { db -> Bool in
            try db.execute(sql: "UPDATE history SET title = ? WHERE id = ?", arguments: [kept, id])
            return db.changesCount > 0
        }
        if found { libraryWriteGeneration &+= 1 }
        return (found, found ? kept : nil)
    }

    @discardableResult
    public func setStarred(ids: [String], starred: Bool) throws -> Int {
        let count = try queue.write { db in
            var count = 0
            for id in Set(ids) {
                try db.execute(sql: "UPDATE history SET starred = ? WHERE id = ?", arguments: [starred, id])
                count += db.changesCount
            }
            return count
        }
        libraryWriteGeneration &+= 1
        return count
    }

    public func libraryAnnotation(id: String) throws -> LibraryAnnotation {
        try queue.read { db in
            guard try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM history WHERE id = ?)", arguments: [id]) == true else {
                throw PersistenceError.invalidRecord("work no longer exists")
            }
            return try Self.annotation(id: id, in: db)
        }
    }

    /// Read and invert the durable mark together, independent of any visible page cache.
    public func toggleAnnotation(id: String, mark: LibraryAnnotationMark) throws -> LibraryAnnotation {
        let column: String
        switch mark {
        case .revision: column = "for_revision"
        }
        let result = try queue.write { db in
            guard try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM history WHERE id = ?)", arguments: [id]) == true else {
                throw PersistenceError.invalidRecord("work no longer exists")
            }
            try db.execute(sql: "INSERT OR IGNORE INTO library_annotations (history_id) VALUES (?)", arguments: [id])
            try db.execute(sql: "UPDATE library_annotations SET \(column) = NOT \(column) WHERE history_id = ?",
                           arguments: [id])
            return try Self.annotation(id: id, in: db)
        }
        libraryWriteGeneration &+= 1
        return result
    }

    public func setAnnotation(id: String, note: String? = nil, forRevision: Bool? = nil) throws {
        try queue.write { db in
            guard try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM history WHERE id = ?)", arguments: [id]) == true else {
                throw PersistenceError.invalidRecord("work no longer exists")
            }
            try db.execute(sql: "INSERT OR IGNORE INTO library_annotations (history_id) VALUES (?)", arguments: [id])
            if let note {
                // Python's [:240] counts Unicode scalar values, rather than grapheme clusters.
                let trimmed = note.trimmingCharacters(in: .whitespacesAndNewlines)
                let clean = String(String.UnicodeScalarView(trimmed.unicodeScalars.prefix(240)))
                try db.execute(sql: "UPDATE library_annotations SET note = ? WHERE history_id = ?",
                               arguments: [clean.isEmpty ? nil : clean, id])
            }
            if let forRevision {
                try db.execute(sql: "UPDATE library_annotations SET for_revision = ? WHERE history_id = ?",
                               arguments: [forRevision, id])
            }
        }
        libraryWriteGeneration &+= 1
    }

    @discardableResult
    public func setTrashed(ids: [String], trashed: Bool) throws -> Int {
        let count = try queue.write { db in
            var count = 0
            for id in Set(ids) {
                try db.execute(sql: "UPDATE history SET trashed = ? WHERE id = ? AND trashed <> ?",
                               arguments: [trashed, id, trashed])
                count += db.changesCount
            }
            return count
        }
        libraryWriteGeneration &+= 1
        return count
    }

    /// Brings back every work `trashCount` counts.
    @discardableResult
    public func restoreAllTrashed() throws -> Int {
        let count = try queue.write { db in
            try db.execute(sql: "UPDATE history SET trashed = 0 WHERE trashed = 1 AND history_visibility = 'normal'")
            return db.changesCount
        }
        libraryWriteGeneration &+= 1
        return count
    }

    /// A tombstone retains the original node and every connection, never a substitute identity.
    @discardableResult
    public func permanentlyDelete(ids: [String], requireTrashed: Bool = true,
                                  deletedAt: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) throws -> Int {
        try permanentlyDeleteReturningIDs(ids: ids, requireTrashed: requireTrashed, deletedAt: deletedAt).count
    }

    public func permanentlyDeleteReturningIDs(ids: [String], requireTrashed: Bool = true,
                                             deletedAt: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) throws -> [String] {
        let result = try queue.write { db in
            var deleted: [String] = []
            var executions: Set<String> = []
            // Read before anything goes: a held child may be held only by its parent's records.
            let below = try DescriptionLocks.Below(nodeIDs: String.fetchAll(db, sql: """
                SELECT lineage_node_id FROM history
                WHERE id IN (SELECT value FROM json_each(?)) AND lineage_node_id IS NOT NULL AND (trashed OR NOT ?)
                """, arguments: [String(decoding: JSONEncoder().encode(ids), as: UTF8.self), requireTrashed]), in: db)
            for id in Set(ids) {
                guard let row = try Row.fetchOne(db, sql: "SELECT trashed, lineage_node_id, input, source_text, ddl FROM history WHERE id = ?", arguments: [id]),
                      !requireTrashed || row["trashed"] as Bool else { continue }
                if let nodeID: String = row["lineage_node_id"] {
                    try db.execute(sql: """
                        UPDATE lineage_nodes SET state = 'tombstone', history_id = NULL,
                            description_hash = NULL, render_hash = NULL, deleted_at = ? WHERE id = ?
                        """, arguments: [deletedAt, nodeID])
                    try DeletedNodeEdges.emptyMetadata(touching: nodeID, in: db)
                }
                try db.execute(sql: "DELETE FROM history WHERE id = ?", arguments: [id])
                if db.changesCount == 1 { deleted.append(id) }
                if let location = Self.saveLocation(workID: id) {
                    executions.insert(location.executionID)
                    // While the run stays for another work, the row stays: its revision is how far the run was
                    // saved, and its digests answer the same save again. The work's record goes, but for a digest of
                    // its text, which tells later whether the run holds text no work had.
                    var saves: [(effectID: String, ddl: String?)] = [(location.effectID, row["ddl"])]
                    saves += try Self.misnumberedSaves(of: id, executionID: location.executionID, except: location.effectID, in: db)
                    for save in saves {
                        try db.execute(sql: "UPDATE effect_acknowledgements SET acknowledgement = ? WHERE execution_id = ? AND effect_id = ?",
                                       arguments: [Self.emptiedAcknowledgement(executionID: location.executionID, description: row["source_text"] ?? row["input"], ddl: save.ddl),
                                                   location.executionID, save.effectID])
                        try db.execute(sql: "DELETE FROM saved_context_body_refs WHERE execution_id = ? AND effect_id = ?",
                                       arguments: [location.executionID, save.effectID])
                    }
                }
            }
            try below.keep(in: db)
            for executionID in executions {
                guard activeExecutionUsers[executionID] == nil else { continue }
                try Self.deleteRunOfDeletedWorks(executionID, in: db)
            }
            try SavedContextBodies.clean(db)
            return deleted
        }
        libraryWriteGeneration &+= 1
        return result
    }

    @discardableResult
    public func emptyTrash() throws -> Int {
        try emptyTrashReturningIDs().count
    }

    public func emptyTrashReturningIDs() throws -> [String] {
        let ids = try queue.read { try String.fetchAll($0, sql: "SELECT id FROM history WHERE trashed = 1") }
        return try permanentlyDeleteReturningIDs(ids: ids)
    }

    public func hasSavedWorks(executionID: String) throws -> Bool {
        let prefix = executionID + "_"
        return try queue.read { db in
            let ids = try String.fetchAll(db, sql: "SELECT id FROM history WHERE id >= ? AND id < ?", arguments: [prefix, Self.executionIDUpperBound(prefix)])
            return ids.contains { id in
                let suffix = id.dropFirst(prefix.count)
                return !suffix.isEmpty && suffix.utf8.allSatisfy { (48...57).contains($0) }
            }
        }
    }

    /// Both the original reader response and the user's adopted wording travel in backups.
    public func colophons(targetNodeID: String? = nil) throws -> [ColophonRecord] {
        try queue.read { db in
            let rows = try Row.fetchAll(db, sql: """
                SELECT * FROM auxiliary_colophons \(targetNodeID == nil ? "" : "WHERE target_node_id = ?")
                ORDER BY at DESC, id ASC
                """, arguments: targetNodeID.map { StatementArguments([$0]) } ?? StatementArguments())
            return try rows.map(Self.colophon)
        }
    }

    public func saveColophon(_ record: ColophonRecord) throws {
        try Self.validate(record)
        try queue.write { db in
            if let priorRow = try Row.fetchOne(db, sql: "SELECT * FROM auxiliary_colophons WHERE id = ?", arguments: [record.id]) {
                var prior = try Self.colophon(priorRow)
                prior.adoptedBody = record.adoptedBody
                guard prior == record else { throw PersistenceError.invalidRecord("colophon source is immutable") }
                try db.execute(sql: "UPDATE auxiliary_colophons SET adopted_body = ? WHERE id = ?", arguments: [record.adoptedBody, record.id])
            } else {
                try Self.insertColophon(record, into: db)
            }
        }
    }

    /// New colophons are immutable. A repeated adoption of the same result is idempotent.
    public func insertColophon(_ record: ColophonRecord) throws {
        try Self.validate(record)
        try queue.write { db in
            if let row = try Row.fetchOne(db, sql: "SELECT * FROM auxiliary_colophons WHERE id = ?", arguments: [record.id]) {
                guard try Self.colophon(row) == record else {
                    throw PersistenceError.invalidRecord("colophon is immutable")
                }
                return
            }
            try Self.insertColophon(record, into: db)
        }
    }

    private static func insertColophon(_ record: ColophonRecord, into db: Database) throws {
        let encoder = JSONEncoder()
        let branch = String(decoding: try encoder.encode(record.branchSnapshot), as: UTF8.self)
        let warnings = String(decoding: try encoder.encode(record.warnings), as: UTF8.self)
        try db.execute(sql: """
            INSERT INTO auxiliary_colophons
            (id, target_node_id, branch_snapshot, model, at, language, generated_body, adopted_body,
             signature, warnings_json, fact_sheet_json) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            """, arguments: [record.id, record.targetNodeID, branch, record.model, record.at,
                               record.language, record.generatedBody, record.adoptedBody, record.signature,
                               warnings, record.factSheetJSON])
    }

    public func deleteColophon(id: String) throws {
        try queue.write { try $0.execute(sql: "DELETE FROM auxiliary_colophons WHERE id = ?", arguments: [id]) }
    }

    private static func colophon(_ row: Row) throws -> ColophonRecord {
        let branch: String = row["branch_snapshot"]
        let warnings: String = row["warnings_json"]
        return ColophonRecord(id: row["id"], targetNodeID: row["target_node_id"],
            branchSnapshot: try JSONDecoder().decode([String].self, from: Data(branch.utf8)),
            model: row["model"], at: row["at"], language: row["language"], generatedBody: row["generated_body"],
            adoptedBody: row["adopted_body"], signature: row["signature"],
            warnings: try JSONDecoder().decode([String].self, from: Data(warnings.utf8)), factSheetJSON: row["fact_sheet_json"])
    }

    private static func validate(_ record: ColophonRecord) throws {
        guard !record.id.isEmpty, !record.model.isEmpty, ["ja", "en"].contains(record.language),
              !record.generatedBody.isEmpty, !record.branchSnapshot.isEmpty,
              record.branchSnapshot.last == record.targetNodeID else {
            throw PersistenceError.invalidRecord("invalid colophon")
        }
        try validateJSONObject(record.factSheetJSON)
    }

    /// Web's explicit overview reads from the root, keeping the selected focus.
    public func lineageOverview(focusNodeID: String, nodeLimit: Int = 200) throws -> LineageGraph? {
        guard let rootID = try queue.read({ db in
            try LineageNode.fetchOne(db, key: focusNodeID)?.rootNodeID
        }), let overview = try lineage(focusNodeID: rootID, descendantDepth: 200, nodeLimit: nodeLimit) else { return nil }
        return LineageGraph(focusNodeID: focusNodeID, nodes: overview.nodes, edges: overview.edges,
                            truncated: overview.truncated, pathOnly: false)
    }

    public func lineage(focusNodeID: String, descendantDepth: Int = 2,
                        nodeLimit: Int = 200, pathOnly: Bool = false) throws -> LineageGraph? {
        return try queue.read { db in
            guard try LineageNode.fetchOne(db, key: focusNodeID) != nil else { return nil }
            let edges = try LineageEdge.fetchAll(db, sql: """
                WITH RECURSIVE component(id) AS (
                    SELECT ?
                    UNION SELECT e.parent_node_id FROM lineage_edges e JOIN component c ON e.child_node_id = c.id
                    UNION SELECT e.child_node_id FROM lineage_edges e JOIN component c ON e.parent_node_id = c.id
                )
                SELECT e.* FROM lineage_edges e JOIN component c ON e.parent_node_id = c.id
                """, arguments: [focusNodeID])
            let request: [String: Any] = ["action": "lineage_window", "focus": focusNodeID,
                "edges": edges.map { ["id": $0.id, "parent": $0.parentNodeID, "child": $0.childNodeID] },
                "descendant_depth": descendantDepth, "node_limit": nodeLimit, "path_only": pathOnly]
            let bytes = try JSONSerialization.data(withJSONObject: request)
            guard let answer = try JSONSerialization.jsonObject(with: InkuCore.savedWork(bytes)) as? [String: Any],
                  answer["outcome"] as? String == "ok", let orderedIDs = answer["nodes"] as? [String],
                  let selected = answer["edges"] as? [[String: Any]], let truncated = answer["truncated"] as? Bool else {
                throw PersistenceError.invalidRecord("lineage_window")
            }
            let edgesByID = Dictionary(uniqueKeysWithValues: edges.map { ($0.id, $0) })
            let selectedEdges = try selected.map { row -> LineageEdge in
                guard let id = row["id"] as? String, let edge = edgesByID[id],
                      row["parent"] as? String == edge.parentNodeID, row["child"] as? String == edge.childNodeID else {
                    throw PersistenceError.invalidRecord("lineage_window_edge")
                }
                return edge
            }
            let generations = try Self.projectLineageGenerations(nodeIDs: [focusNodeID] + orderedIDs, in: db).generations
            var items = try orderedIDs.map { id -> LineageItem in
                guard let node = try LineageNode.fetchOne(db, key: id), let generation = generations[id] else {
                    throw PersistenceError.corruptDatabase
                }
                let work = try node.historyID.flatMap { try SavedWork.fetchOne(db, key: $0) }
                let annotation = try node.historyID.map { try Self.annotation(id: $0, in: db) } ?? LibraryAnnotation()
                let childCount = try Int.fetchOne(db, sql: "SELECT count(*) FROM lineage_edges WHERE parent_node_id = ?",
                                                 arguments: [id]) ?? 0
                return LineageItem(node: node, work: work, annotation: annotation,
                                   generation: generation, childCount: childCount)
            }
            let notation = try Self.positionNotations(items.compactMap(\.work), in: db)
            for i in items.indices {
                if let id = items[i].work?.id { items[i].work?.positionNotation = notation[id] }
            }
            return LineageGraph(focusNodeID: focusNodeID,
                                nodes: pathOnly ? items : items.sorted { ($0.node.at, $0.id) < ($1.node.at, $1.id) },
                                edges: selectedEdges.sorted { ($0.at, $0.id) < ($1.at, $1.id) },
                                truncated: truncated, pathOnly: pathOnly)
        }
    }

    private static let libraryJoin = """
        FROM history h LEFT JOIN library_annotations a ON a.history_id = h.id
        LEFT JOIN lineage_nodes n ON n.id = h.lineage_node_id
        """

    private static func validatePage(limit: Int, offset: Int) throws {
        guard (1...1000).contains(limit), offset >= 0 else { throw PersistenceError.invalidRecord("invalid page") }
    }

    private static func libraryFilter(_ query: LibraryQuery) throws -> (sql: String, arguments: StatementArguments) {
        var clauses = ["h.history_visibility = 'normal'", "h.trashed = ?"]
        var arguments: StatementArguments = [query.trashed]
        if query.starred { clauses.append("h.starred = 1") }
        if query.forRevision { clauses.append("coalesce(a.for_revision, 0) = 1") }
        if let model = query.modelFilter?.clause() {
            // Before the canvas branch returns, so the history strip's search is narrowed too.
            clauses.append(model.sql); arguments += StatementArguments(model.arguments)
        }
        if query.canvasSearch {
            // Canvas navigation retains its original ID/hash lookup contract.
            let search = query.text.trimmingCharacters(in: .whitespacesAndNewlines)
            let request = try? JSONSerialization.data(withJSONObject: ["action": "history_id_search", "query": search])
            let response = request.flatMap { try? JSONSerialization.jsonObject(with: InkuCore.savedWork($0)) as? [String: Any] }
            if !search.isEmpty {
                if response?["exact"] as? Bool == true {
                    clauses.append("lower(h.id) = lower(?)"); arguments += [search]
                } else {
                    let literal = search.replacingOccurrences(of: "/", with: "//")
                        .replacingOccurrences(of: "%", with: "/%").replacingOccurrences(of: "_", with: "/_")
                    var fields = ["coalesce(h.source_text, h.input) LIKE ? ESCAPE '/'", "h.title LIKE ? ESCAPE '/'"]
                    arguments += ["%\(literal)%", "%\(literal)%"]
                    if response?["prefix"] as? Bool == true {
                        fields.append("h.id LIKE ? ESCAPE '/'"); arguments += ["\(literal)%"]
                    }
                    if response?["suffix"] as? Bool == true {
                        fields.append("h.id LIKE ? ESCAPE '/'"); arguments += ["%\(literal)"]
                    }
                    for column in ["h.render_hash", "h.description_hash"] {
                        fields += ["\(column) LIKE ? ESCAPE '/'", "\(column) LIKE ? ESCAPE '/'"]
                        arguments += ["\(literal)%", "%\(literal)"]
                        if !search.contains(":") {
                            fields.append("\(column) LIKE ? ESCAPE '/'"); arguments += ["%:\(literal)%"]
                        }
                    }
                    clauses.append("(" + fields.joined(separator: " OR ") + ")")
                }
            }
            return (clauses.joined(separator: " AND "), arguments)
        }
        let request = try JSONSerialization.data(withJSONObject: ["action": "library_search_plan", "query": query.text])
        guard let plan = try JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any],
              plan["outcome"] as? String == "ok", let search = plan["query"] as? String,
              let fields = plan["fields"] as? [[String: Any]], plan["missing_field"] as? String == "empty_string",
              plan["case"] as? String == "unicode_lowercase",
              plan["match"] as? String == "contains_literal" else { throw PersistenceError.invalidRecord("library_search_plan") }
        if !search.isEmpty {
            let columns = ["history.id": "h.id", "history.title": "h.title", "history.input": "h.input", "history.ddl": "h.ddl",
                "history.render_hash": "h.render_hash", "history.stage1_model": "h.stage1_model",
                "history.stage2_model": "h.stage2_model", "history.catalog_id": "h.catalog_id",
                "history.render_canvas_aspect": "h.render_canvas_aspect", "annotation.note": "a.note"]
            let parts = try fields.map { field -> String in
                guard let name = field["name"] as? String, !name.isEmpty,
                      let record = field["record"] as? String, let keys = field["keys"] as? [String], !keys.isEmpty else {
                    throw PersistenceError.invalidRecord("library_search_field")
                }
                let values = try keys.map { key -> String in
                    guard let column = columns[record + "." + key] else { throw PersistenceError.invalidRecord("library_search_field") }
                    return column
                }
                let value = "coalesce(" + (values + ["''"]).joined(separator: ", ") + ")"
                guard let transform = field["transform"] else { return value }
                guard transform as? String == "last_4_uppercase" else { throw PersistenceError.invalidRecord("library_search_transform") }
                return "upper(substr(\(value), -4))"
            }
            guard !parts.isEmpty else { throw PersistenceError.invalidRecord("library_search_field") }
            clauses.append("instr(inku_unicode_lower(" + parts.joined(separator: " || char(10) || ") + "), ?) > 0")
            arguments += [search]
        }
        return (clauses.joined(separator: " AND "), arguments)
    }

    /// Server `include_svg=false`: keep list metadata and byte size without copying SVG text.
    private static func libraryProjection(includeSVG: Bool) -> String {
        let columns = includeSVG ? "h.*" : SavedWork.CodingKeys.allCases.map {
            $0 == .svg ? "'' AS svg" : "h.\($0.rawValue)"
        }.joined(separator: ", ")
        return columns + ", length(CAST(h.svg AS BLOB)) AS library_svg_bytes"
    }

    private static func positionNotations(_ works: [SavedWork], in db: Database) throws -> [String: String] {
        let ids = works.filter { $0.drawRoute == "read_and_draw" }.map(\.id)
        let rows = try savedContextFields(workIDs: ids, fields: """
            json_extract(context, '$.config.description_ddl.placement') AS notation
            """, condition: """
            json_extract(context, '$.schema') IN ('inku.saved-work-context.v1', 'inku.saved-work-context.v2')
            AND json_extract(context, '$.config.description_ddl.placement') IN ('words', 'numbers')
            """, in: db)
        return Dictionary(uniqueKeysWithValues: rows.map { ($0["work_id"], $0["notation"]) })
    }

    private static func libraryItems(_ rows: [Row], in db: Database) throws -> [LibraryItem] {
        var items = try rows.map(libraryItem)
        let notation = try positionNotations(items.map(\.work), in: db)
        for i in items.indices { items[i].work.positionNotation = notation[items[i].id] }
        return items
    }

    private static func libraryItem(_ row: Row) throws -> LibraryItem {
        LibraryItem(work: try SavedWork(row: row), annotation: LibraryAnnotation(
            note: row["library_note"], forRevision: row["library_revision"]), svgBytes: row["library_svg_bytes"])
    }

    private static func annotation(id: String, in db: Database) throws -> LibraryAnnotation {
        guard let row = try Row.fetchOne(db, sql: "SELECT * FROM library_annotations WHERE history_id = ?", arguments: [id]) else {
            return LibraryAnnotation()
        }
        return LibraryAnnotation(note: row["note"], forRevision: row["for_revision"])
    }

    public func loadExecution(id: String) throws -> ExecutionSnapshot? {
        try queue.read { try Self.execution(id: id, in: $0) }
    }

    /// Read stored executions without restoring drivers or repeating provider effects.
    public func listExecutionIDs(limit: Int = 100) throws -> [String] {
        try queue.read { db in
            try String.fetchAll(db, sql: "SELECT id FROM execution_snapshots ORDER BY rowid DESC LIMIT ?",
                                arguments: [min(100, max(1, limit))])
        }
    }

    /// Executions whose `revision` has not been inspected at startup yet, newest first. Only id and revision are read.
    public func uncheckedExecutions() throws -> [(id: String, revision: Int64)] {
        try queue.read { db in
            try Row.fetchAll(db, sql: "SELECT s.id, s.revision FROM execution_snapshots s LEFT JOIN execution_checks c ON c.execution_id = s.id WHERE c.revision IS NOT s.revision ORDER BY s.rowid DESC")
                .map { (id: $0["id"], revision: $0["revision"]) }
        }
    }

    /// Records that `revision` was inspected. It writes nothing if the revision has moved on since it was read.
    public func markExecutionChecked(id: String, revision: Int64) throws {
        try queue.write { db in
            try db.execute(sql: """
                INSERT INTO execution_checks (execution_id, revision) SELECT id, revision FROM execution_snapshots WHERE id = ? AND revision = ?
                ON CONFLICT(execution_id) DO UPDATE SET revision = excluded.revision
                """, arguments: [id, revision])
        }
    }

    public enum KeepExecutionReason: Sendable, Equatable { case linked, busy, revisionMoved, tooRecent }
    public enum DiscardExecutionResult: Sendable, Equatable { case discarded, absent, kept(KeepExecutionReason) }

    /// The caller must separately prevent a live driver from acquiring this execution.
    @discardableResult
    public func discardUnsavedExecution(id: String, expectedRevision: Int64? = nil,
                                        olderThan: Int64? = nil, backupURL: URL? = nil) throws -> DiscardExecutionResult {
        guard activeExecutionUsers[id] == nil else { return .kept(.busy) }
        if let backupURL {
            guard backupURL.isFileURL, (try backupURL.resourceValues(forKeys: [.isRegularFileKey])).isRegularFile == true else {
                throw PersistenceError.invalidFileURL
            }
        }
        return try queue.writeWithoutTransaction { db in
            if let backupURL { try db.execute(sql: "ATTACH DATABASE ? AS cleanup_backup", arguments: [backupURL.path]) }
            defer { if backupURL != nil { try? db.execute(sql: "DETACH DATABASE cleanup_backup") } }
            try db.execute(sql: "BEGIN IMMEDIATE")
            do {
                let result = try Self.discardUnsavedExecution(id: id, expectedRevision: expectedRevision, olderThan: olderThan, hasBackup: backupURL != nil, in: db)
                try db.execute(sql: "COMMIT")
                return result
            } catch {
                try? db.execute(sql: "ROLLBACK")
                throw error
            }
        }
    }

    private static func discardUnsavedExecution(id: String, expectedRevision: Int64?, olderThan: Int64?, hasBackup: Bool, in db: Database) throws -> DiscardExecutionResult {
            guard let row = try Row.fetchOne(db, sql: "SELECT revision, snapshot, updated_at FROM execution_snapshots WHERE id = ?", arguments: [id]) else { return .absent }
            let revision: Int64 = row["revision"]
            if try Self.executionHasSavedWork(id: id, snapshot: row["snapshot"], in: db) { return .kept(.linked) }
            if let expectedRevision, revision != expectedRevision { return .kept(.revisionMoved) }
            if let olderThan {
                guard let updated: Int64 = row["updated_at"], updated < olderThan else { return .kept(.tooRecent) }
            }
            if hasBackup {
                let differentSnapshot = try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT * FROM main.execution_snapshots WHERE id = ? EXCEPT SELECT * FROM cleanup_backup.execution_snapshots WHERE id = ?)", arguments: [id, id]) == true
                let differentEffects = try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT * FROM main.effect_acknowledgements WHERE execution_id = ? EXCEPT SELECT * FROM cleanup_backup.effect_acknowledgements WHERE execution_id = ?)", arguments: [id, id]) == true
                if differentSnapshot || differentEffects { return .kept(.tooRecent) }
            }
            try db.execute(sql: "DELETE FROM effect_acknowledgements WHERE execution_id = ?", arguments: [id])
            try db.execute(sql: "DELETE FROM execution_snapshots WHERE id = ?", arguments: [id])
            try SavedContextBodies.clean(db)
            return .discarded
    }

    public func executionIDs(olderThan: Int64) throws -> [String] {
        try queue.read { try String.fetchAll($0, sql: "SELECT id FROM execution_snapshots WHERE updated_at < ?", arguments: [olderThan]) }
    }

    /// `prefix` ends with "_" (0x5F). Every id that starts with it sorts below the prefix with "`" (0x60) in place of "_" under BINARY collation.
    private static func executionIDUpperBound(_ prefix: String) -> String { String(prefix.dropLast()) + "\u{60}" }

    private static func executionHasSavedWork(id: String, snapshot: Data, in db: Database) throws -> Bool {
        let prefix = id + "_"
        let ids = try String.fetchAll(db, sql: "SELECT id FROM history WHERE id >= ? AND id < ?", arguments: [prefix, executionIDUpperBound(prefix)])
        if ids.contains(where: { let suffix = $0.dropFirst(prefix.count); return !suffix.isEmpty && suffix.allSatisfy { $0.isASCII && $0.isNumber } }) { return true }
        if let object = try? JSONSerialization.jsonObject(with: snapshot) as? [String: Any],
           let workID = object["savedWorkID"] as? String,
           try Bool.fetchOne(db, sql: "SELECT EXISTS(SELECT 1 FROM history WHERE id = ?)", arguments: [workID]) == true { return true }
        return false
    }

    /// Deletes a run whose saved works are all deleted, unless it holds text or a picture no work had.
    @discardableResult
    static func deleteRunOfDeletedWorks(_ executionID: String, in db: Database) throws -> Bool {
        guard let row = try Row.fetchOne(db, sql: "SELECT revision, snapshot FROM execution_snapshots WHERE id = ?", arguments: [executionID]),
              try !executionHasSavedWork(id: executionID, snapshot: row["snapshot"], in: db) else { return false }
        // The run may go on after its last save, as when a completion fails or waits for the author, and still
        // hold nothing but the saved picture. Else every save of the run counts, also one whose work was
        // deleted before; a run written on past its last save stays.
        let lastSaved = try Int64.fetchOne(db, sql: "SELECT MAX(revision) FROM effect_acknowledgements WHERE execution_id = ? AND effect_id GLOB 'save-render:*'", arguments: [executionID])
        guard try lastSaved == (row["revision"] as Int64) || holdsOnlyASavedPicture(row["snapshot"])
                || cancelledHoldingOnlySavedText(executionID, row["snapshot"], in: db) else { return false }
        try db.execute(sql: "DELETE FROM effect_acknowledgements WHERE execution_id = ?", arguments: [executionID])
        try db.execute(sql: "DELETE FROM execution_snapshots WHERE id = ?", arguments: [executionID])
        return true
    }

    /// Whether the run's present text is that of its saved picture. The host clears `savedWorkID` once the text changes,
    /// a new picture is drawn or the run is cancelled; only text whose commit has not been answered yet is written before that.
    private static func holdsOnlyASavedPicture(_ snapshot: Data) -> Bool {
        struct Run: Decodable { let savedWorkID: String?, snapshot: Data? }
        struct Pipeline: Decodable { struct Phase: Decodable { let tag: String }; let phase: Phase }
        guard let run = try? JSONDecoder().decode(Run.self, from: snapshot), run.savedWorkID != nil, let bytes = run.snapshot,
              let pipeline = try? JSONDecoder().decode(Pipeline.self, from: bytes) else { return false }
        return pipeline.phase.tag != "awaiting_visible_ddl_commit"
    }

    /// Whether a cancelled run, which can never go on, holds the description and DDL of a work it saved. All its works are
    /// deleted by now and left a digest each, so the order of the deletions does not matter. Text the author sent for a
    /// commit that was never answered is no part of the document any more; the events still hold it.
    private static func cancelledHoldingOnlySavedText(_ executionID: String, _ snapshot: Data, in db: Database) throws -> Bool {
        struct Run: Decodable { let snapshot: Data?, description: String?, events: Data? }
        struct Document: Decodable { let source: String }
        struct Pipeline: Decodable { struct Phase: Decodable { let tag: String }; let phase: Phase, document: Document? }
        struct Event: Decodable { struct Payload: Decodable { let document: Document? }; let tag: String, payload: Payload? }
        let decoder = JSONDecoder()
        guard let run = try? decoder.decode(Run.self, from: snapshot), let description = run.description,
              let bytes = run.snapshot, let pipeline = try? decoder.decode(Pipeline.self, from: bytes),
              pipeline.phase.tag == "cancelled", let ddl = pipeline.document?.source,
              let events = run.events.flatMap({ try? decoder.decode([Event].self, from: $0) }) else { return false }
        if let sent = events.last(where: { $0.tag == "visible_ddl_ready" }), sent.payload?.document?.source != ddl { return false }
        return try Bool.fetchOne(db, sql: """
            SELECT EXISTS(SELECT 1 FROM effect_acknowledgements
            WHERE execution_id = ? AND effect_id GLOB 'save-render:*' AND acknowledgement = ?)
            """, arguments: [executionID, emptiedAcknowledgement(executionID: executionID, description: description, ddl: ddl)]) == true
    }

    /// nil expects absence and creates revision 0. Existing revisions advance by one.
    public func compareAndSwapExecution(
        id: String, expectedRevision: Int64?, snapshot: Data, consumingMigrationOf parent: String? = nil
    ) throws -> ExecutionSnapshot {
        try queue.write { db in
            // The request-saved observation and the one-shot right to send must commit together.
            if let parent {
                try db.execute(sql: """
                    UPDATE saijiki_migration SET placement=json_set(placement,'$.consumed',json('true'))
                    WHERE work_id=? AND json_type(placement,'$.consumed')='false'
                    """, arguments: [parent])
                guard db.changesCount == 1 else { throw PersistenceError.invalidRecord("migration_placement_unavailable") }
            }
            return try Self.compareAndSwap(id: id, expectedRevision: expectedRevision, snapshot: snapshot, in: db)
        }
    }

    /// ACK, snapshot revision and optional save effect become durable in one commit.
    /// An identical retry returns the original ACK and snapshot, even after later revisions.
    public func commitEffect(
        id: String, expectedRevision: Int64, effectID: String, snapshot: Data,
        acknowledgement: Data, work: SavedWork? = nil,
        node: LineageNode? = nil, edge: LineageEdge? = nil, savedContext: Data? = nil
    ) throws -> EffectCommitResult {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let savePayload = try encoder.encode(EffectSave(work: work, node: node, edge: edge))
        let result = try queue.write { db in
            let compact = try savedContext.map { try SavedContextBodies.compact($0) }
            let storedACK: Data
            if let compact {
                guard let text = try String.fetchOne(db, sql: "SELECT json_set(CAST(? AS TEXT), '$.performance', json(?))", arguments: [acknowledgement, compact.bytes]) else {
                    throw PersistenceError.invalidRecord("saved_context_ack_invalid")
                }
                storedACK = Data(text.utf8)
            } else { storedACK = acknowledgement }
            if let prior = try Row.fetchOne(db, sql: """
                SELECT revision, snapshot_sha256, acknowledgement, save_payload_sha256 FROM effect_acknowledgements
                WHERE execution_id = ? AND effect_id = ?
                """, arguments: [id, effectID]) {
                let priorSnapshotDigest: Data = prior["snapshot_sha256"]
                let priorACK: Data = prior["acknowledgement"]
                let priorSavePayloadDigest: Data = prior["save_payload_sha256"]
                let priorRevision: Int64 = prior["revision"]
                guard priorSnapshotDigest == Data(SHA256.hash(data: snapshot)), priorACK == storedACK || priorACK == work.map({ Self.emptiedAcknowledgement(executionID: id, description: $0.sourceText ?? $0.input, ddl: $0.ddl) }),
                      priorSavePayloadDigest == Data(SHA256.hash(data: savePayload)),
                      expectedRevision >= 0, expectedRevision < Int64.max,
                      priorRevision == expectedRevision + 1 else {
                    throw PersistenceError.effectConflict
                }
                return EffectCommitResult(
                    execution: ExecutionSnapshot(id: id, revision: priorRevision, snapshot: snapshot),
                    acknowledgement: storedACK, wasAlreadyCommitted: true)
            }
            guard !effectID.isEmpty else { throw PersistenceError.invalidRecord("empty effect ID") }
            let updated = try Self.compareAndSwap(
                id: id, expectedRevision: expectedRevision, snapshot: snapshot, in: db)
            if let work, let node {
                try Self.insert(work, node: node, edge: edge, in: db)
            } else if work != nil || node != nil || edge != nil {
                throw PersistenceError.invalidRecord("save effect requires history and lineage node")
            }
            try db.execute(sql: """
                INSERT INTO effect_acknowledgements
                (execution_id, effect_id, revision, snapshot_sha256, acknowledgement, save_payload_sha256)
                VALUES (?, ?, ?, ?, ?, ?)
                """, arguments: [id, effectID, updated.revision, Data(SHA256.hash(data: snapshot)), storedACK, Data(SHA256.hash(data: savePayload))])
            if let compact { try SavedContextBodies.insert(compact.bodies, executionID: id, effectID: effectID, in: db) }
            return EffectCommitResult(
                execution: updated, acknowledgement: storedACK, wasAlreadyCommitted: false)
        }
        if work != nil && !result.wasAlreadyCommitted { libraryWriteGeneration &+= 1 }
        return result
    }

    /// What stays of a deleted work's save acknowledgement: a digest of its text, from which the text cannot be read.
    /// It names no work, so nothing reads a record from it.
    static func emptiedAcknowledgement(executionID: String, description: String, ddl: String?) -> Data {
        guard let ddl else { return Data("{}".utf8) }
        var hash = SHA256()
        for part in [executionID, description, ddl] {
            hash.update(data: Data("\(part.utf8.count):".utf8)); hash.update(data: Data(part.utf8))
        }
        return Data((#"{"text_sha256":""# + hash.finalize().map { String(format: "%02x", $0) }.joined() + #""}"#).utf8)
    }

    private struct EffectSave: Codable {
        let work: SavedWork?
        let node: LineageNode?
        let edge: LineageEdge?
    }

    public func acknowledgement(executionID: String, effectID: String) throws -> Data? {
        try queue.read {
            try Data.fetchOne($0, sql: """
                SELECT acknowledgement FROM effect_acknowledgements
                WHERE execution_id = ? AND effect_id = ?
                """, arguments: [executionID, effectID])
        }
    }

    public func performanceContext(workID: String) throws -> Data? {
        try queue.read { try Self.performanceContext(workID: workID, in: $0) }
    }

    static func performanceContext(workID: String, in db: Database) throws -> Data? {
        if let location = saveLocation(workID: workID),
           let text = try String.fetchOne(db, sql: """
                SELECT json_extract(document, '$.performance')
                FROM (SELECT CASE WHEN json_valid(CAST(acknowledgement AS TEXT))
                    THEN CAST(acknowledgement AS TEXT) END AS document FROM effect_acknowledgements
                    WHERE execution_id = ? AND effect_id = ?)
                WHERE json_extract(document, '$.work_id') = ? AND json_type(document, '$.performance') = 'object'
                """, arguments: [location.executionID, location.effectID, workID]) {
            return try SavedContextBodies.read(Data(text.utf8), workID: workID,
                executionID: location.executionID, effectID: location.effectID, in: db)
        }
        guard let bytes = try Data.fetchOne(db, sql: "SELECT context FROM imported_performance_contexts WHERE work_id = ?", arguments: [workID]) else { return nil }
        return try SavedContextBodies.read(bytes, workID: workID, executionID: nil, effectID: nil, in: db)
    }

    /// The save acknowledgement a work id names: the execution before its last `_`, and `save-render:` with the
    /// sequence after it (digits only).
    static func saveLocation(workID: String) -> (executionID: String, effectID: String)? {
        guard let separator = workID.lastIndex(of: "_"), separator != workID.startIndex else { return nil }
        let sequence = workID[workID.index(after: separator)...]
        guard !sequence.isEmpty, sequence.utf8.allSatisfy({ (48...57).contains($0) }) else { return nil }
        return (String(workID[..<separator]), "save-render:" + sequence)
    }

    /// Fields of each work's saved context, found as `performanceContext` finds it (an acknowledgement naming the
    /// work, otherwise its imported context) and read in place. Definition bodies are not joined: they hold only
    /// `config.definitions`, so a stored (v2) context is neither expanded nor checked here, and a context that is not
    /// JSON, or fails `condition`, gives that work no row instead of failing the read.
    private static func savedContextFields(workIDs: [String], fields: String, condition: String,
                                           in db: Database) throws -> [Row] {
        let ids = Array(Set(workIDs))
        var rows: [Row] = []
        for start in stride(from: 0, to: ids.count, by: 250) {
            let chunk = ids[start..<min(ids.count, start + 250)]
            let values = chunk.map { _ in "(?, ?, ?)" }.joined(separator: ",")
            let arguments = chunk.flatMap { id -> [(any DatabaseValueConvertible)?] in
                let location = saveLocation(workID: id)
                return [id, location?.executionID, location?.effectID]
            }
            rows += try Row.fetchAll(db, sql: """
                WITH wanted(work_id, execution_id, effect_id) AS (VALUES \(values)),
                contexts AS (
                    SELECT wanted.work_id, COALESCE(
                        CASE WHEN json_valid(CAST(a.acknowledgement AS TEXT)) THEN CASE
                            WHEN json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id') = wanted.work_id
                             AND json_type(CAST(a.acknowledgement AS TEXT), '$.performance') = 'object'
                            THEN json_extract(CAST(a.acknowledgement AS TEXT), '$.performance') END END,
                        CASE WHEN json_valid(CAST(imported.context AS TEXT)) THEN CAST(imported.context AS TEXT) END) AS context
                    FROM wanted LEFT JOIN effect_acknowledgements a
                    ON a.execution_id = wanted.execution_id AND a.effect_id = wanted.effect_id
                    LEFT JOIN imported_performance_contexts imported ON imported.work_id = wanted.work_id
                )
                SELECT work_id, \(fields) FROM contexts WHERE context IS NOT NULL AND \(condition)
                """, arguments: StatementArguments(arguments))
        }
        return rows
    }

    /// Each work's `description_ddl`, under the checks the complete context's reading applied.
    private static func descriptionDDLs(workIDs: [String], in db: Database) throws -> [String: Data] {
        let rows = try savedContextFields(workIDs: workIDs, fields: "json_extract(context, '$.description_ddl') AS description_ddl", condition: """
            json_type(context, '$.description_ddl') = 'object'
            AND json_extract(context, '$.schema') IN ('inku.saved-work-context.v1', 'inku.saved-work-context.v2')
            AND json_type(context, '$.config') = 'object'
            AND json_type(context, '$.render') = 'object'
            AND json_type(context, '$.authority.authority') = 'text'
            AND json_type(context, '$.authority.origin') = 'text'
            AND json_type(context, '$.authority.revision') = 'text'
            """, in: db)
        return Dictionary(rows.map { ($0["work_id"], Data(($0["description_ddl"] as String).utf8)) }, uniquingKeysWith: { first, _ in first })
    }

    /// Each work's variation authority and whether its context holds an image DDL, from a v1 or v2 context whose
    /// authority is text; nothing else of the context is checked.
    static func descriptionLockFacts(workIDs: [String], in db: Database) throws -> [String: DescriptionLocks.ContextFacts] {
        let rows = try savedContextFields(workIDs: workIDs, fields: """
            json_extract(context, '$.authority.authority') AS authority, json_type(context, '$.image_ddl') = 'object' AS is_image
            """, condition: """
            json_extract(context, '$.schema') IN ('inku.saved-work-context.v1', 'inku.saved-work-context.v2')
            AND json_type(context, '$.authority.authority') = 'text'
            """, in: db)
        return Dictionary(rows.map { ($0["work_id"], DescriptionLocks.ContextFacts(authority: $0["authority"], isImage: $0["is_image"] as Bool? ?? false)) },
                          uniquingKeysWith: { first, _ in first })
    }

    /// Project menu eligibility without transferring each complete saved document.
    public func savedAuthoringSummaries(locations: [(workID: String, executionID: String, effectID: String)]) throws -> [String: SavedAuthoringSummary] {
        guard !locations.isEmpty else { return [:] }
        return try queue.read { db in try Self.savedAuthoringSummaries(locations: locations, in: db) }
    }

    private static func savedAuthoringSummaries(locations: [(workID: String, executionID: String, effectID: String)],
                                                in db: Database) throws -> [String: SavedAuthoringSummary] {
        var result: [String: SavedAuthoringSummary] = [:]
        for start in stride(from: 0, to: locations.count, by: 250) {
            let chunk = locations[start..<min(locations.count, start + 250)]
            let values = chunk.map { _ in "(?, ?, ?)" }.joined(separator: ",")
            let arguments = chunk.flatMap { [$0.workID, $0.executionID, $0.effectID] }
            let rows = try Row.fetchAll(db, sql: """
                WITH wanted(work_id, execution_id, effect_id) AS (VALUES \(values)),
                records AS (
                    SELECT wanted.work_id, CASE
                        WHEN CASE WHEN json_valid(CAST(a.acknowledgement AS TEXT))
                            THEN json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id') = wanted.work_id END
                        THEN CAST(a.acknowledgement AS TEXT)
                        WHEN imported.context IS NOT NULL
                        THEN json_object('work_id', wanted.work_id, 'performance', json(CAST(imported.context AS TEXT)))
                        ELSE '{}' END AS document, a.acknowledgement IS NULL AS imported
                    FROM wanted LEFT JOIN effect_acknowledgements a
                    ON a.execution_id = wanted.execution_id AND a.effect_id = wanted.effect_id
                    LEFT JOIN imported_performance_contexts imported ON imported.work_id = wanted.work_id
                )
                SELECT work_id, json_extract(document, '$.performance.authority.authority') AS authority,
                       json_extract(document, '$.performance.authority.origin') AS origin,
                       json_type(document, '$.performance.image_ddl') = 'object' AS is_image,
                       json_extract(document, '$.performance.image_provenance') AS image_provenance
                FROM records
                WHERE json_extract(document, '$.work_id') = work_id
                AND json_extract(document, '$.performance.schema') IN ('inku.saved-work-context.v1', 'inku.saved-work-context.v2')
                AND json_type(document, '$.performance.config') = 'object'
                AND json_type(document, '$.performance.render') = 'object'
                AND json_type(document, '$.performance.authority') = 'object'
                AND json_type(document, '$.performance.authority.authority') = 'text'
                AND json_type(document, '$.performance.authority.origin') = 'text'
                AND json_type(document, '$.performance.authority.revision') = 'text'
                """, arguments: StatementArguments(arguments))
            for row in rows {
                result[row["work_id"]] = SavedAuthoringSummary(authority: row["authority"], origin: row["origin"],
                    isImage: (row["is_image"] as Bool?) ?? false, imageProvenance: row["image_provenance"])
            }
        }
        return result
    }

    /// Project only saved labels/line numbers; malformed or mismatched journals supply no label.
    public func savedDisplayLabels(locations: [(workID: String, executionID: String, effectID: String)]) throws -> [String: String] {
        guard !locations.isEmpty else { return [:] }
        return try queue.read { db in
            var labels: [String: String] = [:]
            for start in stride(from: 0, to: locations.count, by: 250) {
                let chunk = locations[start..<min(locations.count, start + 250)]
                let values = chunk.map { _ in "(?, ?, ?)" }.joined(separator: ",")
                let arguments = chunk.flatMap { [$0.workID, $0.executionID, $0.effectID] }
                let rows = try Row.fetchAll(db, sql: """
                    WITH wanted(work_id, execution_id, effect_id) AS (VALUES \(values)),
                    records AS (
                        SELECT wanted.work_id, CASE
                            WHEN CASE WHEN json_valid(CAST(a.acknowledgement AS TEXT))
                                THEN json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id') = wanted.work_id END
                            THEN CAST(a.acknowledgement AS TEXT)
                            WHEN imported.context IS NOT NULL
                            THEN json_object('work_id', wanted.work_id, 'performance', json(CAST(imported.context AS TEXT)))
                            ELSE '{}' END AS document, a.acknowledgement IS NULL AS imported
                        FROM wanted LEFT JOIN effect_acknowledgements a
                        ON a.execution_id = wanted.execution_id AND a.effect_id = wanted.effect_id
                        LEFT JOIN imported_performance_contexts imported ON imported.work_id = wanted.work_id
                    )
                    SELECT work_id,
                        json_extract(document, '$.performance.host.presentation.provenance.displayLabel') AS label,
                        json_type(document, '$.performance.host.presentation.provenance.displayLabel') AS label_type,
                        json_extract(document, '$.performance.host.presentation.provenance.batchLineNumber') AS line,
                        json_type(document, '$.performance.host.presentation.provenance.batchLineNumber') AS line_type,
                        json_extract(document, '$.performance.authority.origin') AS origin
                    FROM records WHERE json_extract(document, '$.performance.schema') IN ('inku.saved-work-context.v1', 'inku.saved-work-context.v2')
                    AND json_extract(document, '$.work_id') = work_id
                    """, arguments: StatementArguments(arguments))
                for row in rows {
                    let id: String = row["work_id"]
                    if row["label_type"] as String? == "text", let label: String = row["label"], !label.isEmpty {
                        labels[id] = label
                    } else if row["line_type"] as String? == "integer", let line: Int = row["line"], line > 0 {
                        labels[id] = "#\(line)"
                    } else if let origin: String = row["origin"], ["direct_ddl", "user_authored_ddl"].contains(origin) {
                        labels[id] = "DDL"
                    }
                }
            }
            return labels
        }
    }

    /// Web `batch_line_number` with `batch_run_id`: a work's number in its batch, only when the saved provenance holds
    /// both the run's ID and the number (HistoryManager.svelte `.manager-batch-line`). Imported works read their
    /// imported context the way `savedDisplayLabels` does; malformed or mismatched journals supply nothing.
    public func savedBatchLineNumbers(locations: [(workID: String, executionID: String, effectID: String)]) throws -> [String: Int] {
        guard !locations.isEmpty else { return [:] }
        return try queue.read { db in
            var lines: [String: Int] = [:]
            for start in stride(from: 0, to: locations.count, by: 250) {
                let chunk = locations[start..<min(locations.count, start + 250)]
                let values = chunk.map { _ in "(?, ?, ?)" }.joined(separator: ",")
                let arguments = chunk.flatMap { [$0.workID, $0.executionID, $0.effectID] }
                let rows = try Row.fetchAll(db, sql: """
                    WITH wanted(work_id, execution_id, effect_id) AS (VALUES \(values)),
                    records AS (
                        SELECT wanted.work_id, CASE
                            WHEN CASE WHEN json_valid(CAST(a.acknowledgement AS TEXT))
                                THEN json_extract(CAST(a.acknowledgement AS TEXT), '$.work_id') = wanted.work_id END
                            THEN CAST(a.acknowledgement AS TEXT)
                            WHEN imported.context IS NOT NULL
                            THEN json_object('work_id', wanted.work_id, 'performance', json(CAST(imported.context AS TEXT)))
                            ELSE '{}' END AS document
                        FROM wanted LEFT JOIN effect_acknowledgements a
                        ON a.execution_id = wanted.execution_id AND a.effect_id = wanted.effect_id
                        LEFT JOIN imported_performance_contexts imported ON imported.work_id = wanted.work_id
                    )
                    SELECT work_id,
                        json_extract(document, '$.performance.host.presentation.provenance.batchLineNumber') AS line
                    FROM records WHERE json_extract(document, '$.performance.schema') IN ('inku.saved-work-context.v1', 'inku.saved-work-context.v2')
                    AND json_extract(document, '$.work_id') = work_id
                    AND json_type(document, '$.performance.host.presentation.provenance.batchRunID') = 'text'
                    AND json_type(document, '$.performance.host.presentation.provenance.batchLineNumber') = 'integer'
                    """, arguments: StatementArguments(arguments))
                for row in rows {
                    if let line: Int = row["line"] { lines[row["work_id"]] = line }
                }
            }
            return lines
        }
    }

    /// SQLite Backup API includes committed journal/WAL contents. No raw file copy is used.
    /// Actor ordering includes every save that finished before this call starts.
    public func backup(to destination: URL) throws {
        guard destination.isFileURL, destination.standardizedFileURL != url else {
            throw PersistenceError.invalidFileURL
        }
        guard !FileManager.default.fileExists(atPath: destination.path) else {
            throw PersistenceError.backupAlreadyExists
        }
        try FileManager.default.createDirectory(
            at: destination.deletingLastPathComponent(), withIntermediateDirectories: true)
        let stagingURL = destination.deletingLastPathComponent()
            .appendingPathComponent(".inku-backup-\(UUID().uuidString).sqlite")
        let backup = try DatabaseQueue(path: stagingURL.path)
        defer { try? FileManager.default.removeItem(at: stagingURL) }
        do {
            try queue.backup(to: backup)
            // Publish one standalone backup file, without temporary WAL sidecars.
            try backup.writeWithoutTransaction { try $0.execute(sql: "PRAGMA journal_mode = DELETE") }
            try backup.read { try Self.validateRestore($0) }
            try backup.close()
            // Publish a completed standalone snapshot without overwriting an existing file.
            try FileManager.default.moveItem(at: stagingURL, to: destination)
        } catch {
            try? backup.close()
            throw error
        }
    }

    /// Call after stopping the host pipeline. The actor serializes all writes during restore.
    /// Validate an isolated SQLite Backup API snapshot before touching the active database.
    /// The original backup remains read-only, and SQLite commits the replacement atomically.
    public func restore(from source: URL) throws {
        guard source.isFileURL, source.standardizedFileURL != url else {
            throw PersistenceError.invalidFileURL
        }
        let original = try Self.readOnlyQueue(at: source)
        defer { try? original.close() }
        try original.read { db in
            let version = try Int.fetchOne(db, sql: "PRAGMA user_version") ?? 0
            if (1...8).contains(version) { throw PersistenceError.backupTooOld }
            try Self.validateSchema(db)
        }
        let temporary = FileManager.default.temporaryDirectory
            .appendingPathComponent("inku-restore-\(UUID().uuidString).sqlite")
        let isolated = try DatabaseQueue(path: temporary.path)
        defer {
            try? isolated.close()
            try? FileManager.default.removeItem(at: temporary)
        }
        try original.backup(to: isolated)
        try isolated.read { try Self.validateRestore($0) }
        let artifacts = MigrationArtifacts(directory: url.deletingLastPathComponent())
        var restored = false
        defer { if !restored { artifacts.removeReports() } }
        try isolated.write { db in
            try Self.migrate(db, artifacts: artifacts, migrationLimit: migrationLimit)
        }
        try isolated.read { try Self.validateRestore($0) }
        _ = try Self.compactV9(isolated, at: temporary)
        // Artwork rollback must not reopen reservations already charged by this DB.
        try retainLiveProviderRates(in: isolated)
        try isolated.read { try Self.validateRestore($0) }
        try isolated.backup(to: queue)
        libraryWriteGeneration &+= 1
        restored = true
        if [10, 13, 14, 15].contains(where: { FileManager.default.fileExists(atPath: artifacts.report($0).path) }) {
            try artifacts.removeOlder()
        }
    }

    private static func insert(
        _ work: SavedWork, node: LineageNode, edge: LineageEdge?, in db: Database
    ) throws {
        try validate(work)
        guard work.lineageNodeID == node.id, node.historyID == work.id,
              edge == nil || edge?.childNodeID == node.id else {
            throw PersistenceError.invalidRecord("history and lineage identities disagree")
        }
        // INSERT, never UPSERT/REPLACE, preserves the history collision contract.
        try work.insert(db)
        try node.insert(db)
        if let edge {
            try validateJSONObject(edge.metadataJSON)
            try edge.insert(db)
            if try db.tableExists("saijiki_migration"), try SaijikiV5Migration.inheritsPlacement(edge.derivationKind) {
                try db.execute(sql: """
                    INSERT INTO saijiki_migration(work_id, detail, placement)
                    SELECT ?, m.detail, m.placement FROM saijiki_migration m
                    JOIN lineage_nodes n ON n.history_id = m.work_id
                    WHERE n.id = ? AND m.placement IS NOT NULL
                    """, arguments: [work.id, edge.parentNodeID])
            }
        }
    }

    private static func validate(_ work: SavedWork) throws {
        guard !work.id.isEmpty else { throw PersistenceError.invalidRecord("empty history ID") }
        for seed in [work.renderSeed, work.compositionSeed, work.variationSeed].compactMap({ $0 }) {
            guard !seed.isEmpty, seed.utf8.allSatisfy({ (48...57).contains($0) }) else {
                throw PersistenceError.invalidRecord("seed must be unsigned decimal text")
            }
        }
        if let ratio = work.renderCanvasAspectRatio, !ratio.isFinite {
            throw PersistenceError.invalidRecord("canvas aspect ratio must be finite")
        }
        for document in [work.score, work.renderColorProfile, work.renderColorMap, work.renderLimits].compactMap({ $0 }) {
            try validateJSONObject(document)
        }
    }

    private static func validateJSONObject(_ document: String) throws {
        guard let bytes = document.data(using: .utf8),
              (try? JSONSerialization.jsonObject(with: bytes)) is [String: Any] else {
            throw PersistenceError.invalidRecord("stored JSON must be an object")
        }
    }

    private static func execution(id: String, in db: Database) throws -> ExecutionSnapshot? {
        guard let row = try Row.fetchOne(db, sql: "SELECT * FROM execution_snapshots WHERE id = ?",
                                        arguments: [id]) else { return nil }
        return ExecutionSnapshot(id: row["id"], revision: row["revision"], snapshot: row["snapshot"])
    }

    private static func compareAndSwap(
        id: String, expectedRevision: Int64?, snapshot: Data, in db: Database
    ) throws -> ExecutionSnapshot {
        guard !id.isEmpty else { throw PersistenceError.invalidRecord("empty execution ID") }
        let next: Int64
        if let expectedRevision {
            guard expectedRevision >= 0, expectedRevision < Int64.max else {
                throw PersistenceError.revisionConflict
            }
            next = expectedRevision + 1
            try db.execute(sql: """
                UPDATE execution_snapshots SET revision = ?, snapshot = ?, updated_at = MAX(COALESCE(updated_at, 0) + 1, ?) WHERE id = ? AND revision = ?
                """, arguments: [next, snapshot, Int64(Date().timeIntervalSince1970 * 1000), id, expectedRevision])
            guard db.changesCount == 1 else { throw PersistenceError.revisionConflict }
        } else {
            guard try execution(id: id, in: db) == nil else { throw PersistenceError.revisionConflict }
            next = 0
            try db.execute(sql: "INSERT INTO execution_snapshots (id, revision, snapshot, updated_at) VALUES (?, ?, ?, ?)",
                           arguments: [id, next, snapshot, Int64(Date().timeIntervalSince1970 * 1000)])
        }
        return ExecutionSnapshot(id: id, revision: next, snapshot: snapshot)
    }

    private static func readOnlyQueue(at url: URL, busyTimeout: TimeInterval? = nil) throws -> DatabaseQueue {
        var configuration = Configuration()
        configuration.readonly = true
        if let busyTimeout { configuration.busyMode = .timeout(busyTimeout) }
        configuration.foreignKeysEnabled = true
        return try DatabaseQueue(path: url.path, configuration: configuration)
    }

    /// The connection for the long background check. It must not be opened SQLITE_OPEN_READONLY: with the rollback
    /// journal, a writer's BEGIN IMMEDIATE on another connection fails at once with SQLITE_IOERR_LOCK (extended 3850)
    /// while such a connection holds a long read, instead of waiting in the busy handler. A normally opened connection
    /// made query-only cannot write, and makes a writer wait up to its 5 second busy timeout.
    private static func backgroundReader(at url: URL, busyTimeout: TimeInterval) throws -> DatabaseQueue {
        var configuration = Configuration()
        configuration.busyMode = .timeout(busyTimeout)
        configuration.foreignKeysEnabled = true
        configuration.prepareDatabase { db in try db.execute(sql: "PRAGMA query_only = ON") }
        return try DatabaseQueue(path: url.path, configuration: configuration)
    }

    private static func resourceSQL(_ name: String) throws -> String {
        guard let resource = Bundle.module.url(forResource: name, withExtension: "sql") else {
            throw PersistenceError.unknownSchema
        }
        return try String(contentsOf: resource, encoding: .utf8)
    }

    private static func schemaSQL(version: Int = InkuDatabase.currentSchemaVersion) throws -> String {
        let baseline = try resourceSQL("schema-v1")
        if version == 1 { return baseline }
        let second = baseline + "\n" + (try resourceSQL("migration-v2"))
        if version == 2 { return second }
        let third = second + "\n" + (try resourceSQL("migration-v3"))
        if version == 3 { return third }
        let fourth = third + "\n" + (try resourceSQL("migration-v4"))
        if version == 4 { return fourth }
        let fifth = fourth + "\n" + (try resourceSQL("migration-v5"))
        if version == 5 { return fifth }
        let sixth = fifth + "\n" + (try resourceSQL("migration-v6"))
        if version == 6 { return sixth }
        let seventh = sixth + "\n" + (try resourceSQL("migration-v7"))
        if version == 7 { return seventh }
        let eighth = seventh + "\n" + (try resourceSQL("migration-v8"))
        if version == 8 { return eighth }
        let ninth = eighth + "\n" + (try resourceSQL("migration-v9-prepare")) + "\n" + (try resourceSQL("migration-v9"))
        if version == 9 { return ninth }
        let tenth = ninth + "\n" + (try resourceSQL("migration-v10"))
        if version == 10 { return tenth }
        let eleventh = tenth + "\n" + (try resourceSQL("migration-v11"))
        if version == 11 { return eleventh }
        let twelfth = eleventh + "\n" + (try resourceSQL("migration-v12"))
        if version == 12 { return twelfth }
        let thirteenth = twelfth + "\n" + (try resourceSQL("migration-v13"))
        if version == 13 { return thirteenth }
        let fourteenth = thirteenth + "\n" + (try resourceSQL("migration-v14"))
        if version == 14 { return fourteenth }
        let fifteenth = fourteenth + "\n" + (try resourceSQL("migration-v15"))
        if version == 15 { return fifteenth }
        let sixteenth = fifteenth + "\n" + (try resourceSQL("migration-v16"))
        if version == 16 { return sixteenth }
        let seventeenth = sixteenth + "\n" + (try resourceSQL("migration-v17"))
        if version == 17 { return seventeenth }
        let eighteenth = seventeenth + "\n" + (try resourceSQL("migration-v18"))
        if version == 18 { return eighteenth }
        let nineteenth = eighteenth + "\n" + (try resourceSQL("migration-v19"))
        if version == 19 { return nineteenth }
        return nineteenth + "\n" + (try resourceSQL("migration-v20"))
    }

    private struct SchemaObject: Equatable {
        let type: String
        let name: String
        let table: String
        let sql: String
    }

    private static func schemaObjects(in db: Database) throws -> [SchemaObject] {
        try Row.fetchAll(db, sql: """
            SELECT type, name, tbl_name, sql FROM sqlite_master
            WHERE substr(name, 1, 7) <> 'sqlite_' ORDER BY type, name, tbl_name
            """).map {
                let sql: String = $0["sql"]
                return SchemaObject(type: $0["type"], name: $0["name"], table: $0["tbl_name"],
                                    sql: sql.split(whereSeparator: { $0.isWhitespace }).joined(separator: " "))
            }
    }

    private static func validateSchema(_ db: Database) throws {
        guard let version = try Int.fetchOne(db, sql: "PRAGMA user_version"), (9...currentSchemaVersion).contains(version) else {
            throw PersistenceError.unknownSchema
        }
        let expected = try DatabaseQueue()
        try expected.write { try $0.execute(sql: schemaSQL(version: version)) }
        let expectedObjects = try expected.read { try schemaObjects(in: $0) }
        var identifiers = ["swift-v1-contract-v2", "swift-v2-library-annotations", "swift-v3-provider-rate-state",
                           "swift-v4-remove-export-mark", "swift-v5-show-lineage-works", "swift-v6-plugin-names-v2",
                           "swift-v7-saijiki-v3", "swift-v8-draw-options", "swift-v9-effect-digests"]
        if version >= 10 { identifiers.append("swift-v10-saijiki-v4") }
        if version >= 11 { identifiers.append("swift-v11-execution-updated-at") }
        if version >= 12 { identifiers.append("swift-v12-imported-performance-contexts") }
        if version >= 13 { identifiers.append("swift-v13-saved-work-context") }
        if version >= 14 { identifiers.append("swift-v14-saved-context-bodies") }
        if version >= 15 { identifiers.append("swift-v15-draw-route-backfill") }
        if version >= 16 { identifiers.append("swift-v16-execution-checked-revision") }
        if version >= 17 { identifiers.append("swift-v17-work-title") }
        if version >= 18 { identifiers.append("swift-v18-kotei-requested") }
        if version >= 19 { identifiers.append("swift-v19-render-platform-build") }
        if version >= 20 { identifiers.append("swift-v20-saijiki-v5") }
        guard try schemaObjects(in: db) == expectedObjects else { throw PersistenceError.unknownSchema }
        let actualIdentifiers = try String.fetchAll(db, sql: "SELECT identifier FROM schema_migrations ORDER BY identifier")
        let completedIdentifiers = (identifiers + [vacuumMarker]).sorted()
        guard actualIdentifiers == identifiers.sorted() || actualIdentifiers == completedIdentifiers else {
            throw PersistenceError.unknownSchema
        }
    }

    /// Rows checked per short read. Each chunk closes its read, so a writer waiting on the 5 second busy
    /// timeout is never blocked for longer than one chunk (the journal is rollback, not WAL).
    static let verificationChunkRows = 50
    private static let verifiedTables = ["history", "lineage_edges", "auxiliary_colophons"]

    /// Checks every row of the database on a separate read-only connection, in short reads, after startup.
    /// It never touches the actor's queue. `integrity_check` is one statement and cannot be split.
    /// Throws only when damage is found. If the database stays busy past the timeout there is no verdict, and it returns.
    public nonisolated static func verifyInBackground(url: URL) async throws {
        do { try await verifyChunked(url: url) }
        catch let error as DatabaseError where error.resultCode == .SQLITE_BUSY || error.resultCode == .SQLITE_LOCKED { return }
    }

    private nonisolated static func verifyChunked(url: URL) async throws {
        let reader = try backgroundReader(at: url, busyTimeout: 5)
        defer { try? reader.close() }
        try await reader.read { try validateIntegrity($0) }
        for table in verifiedTables {
            var cursor: Int64 = 0
            while true {
                try Task.checkCancellation()
                let after = cursor
                guard let next = try await reader.read({ try validateRows($0, table: table, after: after, limit: verificationChunkRows) }) else { break }
                cursor = next
                try await Task.sleep(nanoseconds: 5_000_000)
            }
        }
        try await reader.read { try validateSmallTables($0) }
    }

    private static func validateIntegrity(_ db: Database) throws {
        guard try String.fetchAll(db, sql: "PRAGMA integrity_check") == ["ok"],
              try Row.fetchAll(db, sql: "PRAGMA foreign_key_check").isEmpty else {
            throw PersistenceError.corruptDatabase
        }
    }

    /// Validates up to `limit` rows after `after` (by rowid) and returns the last rowid, or nil when none are left.
    private static func validateRows(_ db: Database, table: String, after: Int64, limit: Int) throws -> Int64? {
        guard let last = try Int64.fetchOne(db, sql: """
            SELECT max(rowid) FROM (SELECT rowid FROM \(table) WHERE rowid > ? ORDER BY rowid LIMIT ?)
            """, arguments: [after, limit]) else { return nil }
        let bounds: StatementArguments = [after, last]
        switch table {
        case "history":
            let works = try SavedWork.fetchCursor(db, sql: "SELECT * FROM history WHERE rowid > ? AND rowid <= ?", arguments: bounds)
            while let work = try works.next() { try validate(work) }
            let inconsistent = try Int.fetchOne(db, sql: """
                SELECT count(*) FROM history AS h LEFT JOIN lineage_nodes AS n ON n.id = h.lineage_node_id
                WHERE h.rowid > ? AND h.rowid <= ?
                AND h.lineage_node_id IS NOT NULL AND (n.id IS NULL OR n.history_id IS NULL OR n.history_id <> h.id)
                """, arguments: bounds)
            guard inconsistent == 0 else { throw PersistenceError.corruptDatabase }
        case "lineage_edges":
            let edges = try LineageEdge.fetchCursor(db, sql: "SELECT * FROM lineage_edges WHERE rowid > ? AND rowid <= ?", arguments: bounds)
            while let edge = try edges.next() { try validateJSONObject(edge.metadataJSON) }
        default:
            let colophons = try Row.fetchCursor(db, sql: "SELECT * FROM auxiliary_colophons WHERE rowid > ? AND rowid <= ?", arguments: bounds)
            while let row = try colophons.next() { try validate(colophon(row)) }
        }
        return last
    }

    private static func validateSmallTables(_ db: Database) throws {
        let invalidUnread = try Int.fetchOne(db, sql: """
            SELECT count(*) FROM unread_words WHERE length(word) = 0 OR length(word) > 120
            OR length(context) > 1000 OR frequency <= 0
            """)
        guard invalidUnread == 0 else { throw PersistenceError.corruptDatabase }
        for row in try Row.fetchAll(db, sql: "SELECT provider_id, state_json FROM provider_rate_state") {
            let provider: String = row["provider_id"]
            guard !provider.isEmpty else { throw PersistenceError.corruptDatabase }
            let data: Data = row["state_json"]
            try ProviderRateState.decode(data).validate()
        }
    }

    private static func validateRestore(_ db: Database) throws {
        try validateSchema(db)
        try validateIntegrity(db)
        for table in verifiedTables {
            var cursor: Int64 = 0
            while let next = try validateRows(db, table: table, after: cursor, limit: Int.max) { cursor = next }
        }
        try validateSmallTables(db)
    }
}
