import Foundation
import GRDB
import InkuCore

public struct WorkPackPreview: Sendable {
    public let id: String
    public let svg: String
    public let sourceText: String
}

extension WorkPackReader {
    public func previews(limit: Int = 4) throws -> [WorkPackPreview] {
        try queue.read { db in
            let rows = try Row.fetchCursor(db, sql: "SELECT payload FROM records WHERE kind = 'history' ORDER BY rowid LIMIT ?", arguments: [max(0, limit)])
            var previews: [WorkPackPreview] = [], totalBytes = 0
            while let row = try rows.next() {
                let data: Data = row[0]
                // The full record remains staged; do not retain several huge SVGs just for the confirmation sheet.
                guard data.count <= 8 * 1024 * 1024, totalBytes + data.count <= 16 * 1024 * 1024 else { continue }
                guard let object = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                      let id = object["id"] as? String, let svg = object["svg"] as? String,
                      let input = object["input"] as? String else { throw WorkPackError.invalid("preview") }
                totalBytes += data.count
                previews.append(WorkPackPreview(id: id, svg: svg, sourceText: object["source_text"] as? String ?? input))
            }
            return previews
        }
    }
    func forEach(kind: String, keys: [String], _ body: ([String: Any]) throws -> Void) throws {
        try queue.read { db in
            let query = try db.cachedStatement(sql: "SELECT payload FROM records WHERE kind = ? AND key = ?")
            for key in keys {
                guard let data = try Data.fetchOne(query, arguments: [kind, key]),
                      let object = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                    throw WorkPackError.invalid("record")
                }
                try body(object)
            }
        }
    }
}

private func workPackColumns(_ table: String, in db: Database) throws -> [String] {
    try db.columns(in: table).map(\.name)
}

extension InkuDatabase {
    private func packDecision(_ reader: WorkPackReader, db: Database) throws -> WorkPackDecision {
        var workIDs = Set<String>(), nodeIDs = Set<String>(), childIDs = Set<String>()
        for record in reader.records {
            switch record.kind {
            case "history":
                workIDs.insert(record.key)
                if let node = record.identity["node_id"] ?? nil { nodeIDs.insert(node) }
            case "lineage_node":
                nodeIDs.insert(record.key)
            case "lineage_edge":
                if let parent = record.identity["parent"] ?? nil { nodeIDs.insert(parent) }
                if let child = record.identity["child"] ?? nil { nodeIDs.insert(child); childIDs.insert(child) }
            default: break
            }
        }

        func lookup(_ ids: Set<String>, prefix: String, each: (Row) -> Void) throws {
            let ordered = ids.sorted()
            // Bound SQL parameters even on SQLite builds with a low variable limit.
            for start in stride(from: 0, to: ordered.count, by: 500) {
                let batch = ordered[start..<min(ordered.count, start + 500)]
                let marks = Array(repeating: "?", count: batch.count).joined(separator: ",")
                let rows = try Row.fetchCursor(db, sql: prefix + "(\(marks))", arguments: StatementArguments(batch))
                while let row = try rows.next() { each(row) }
            }
        }

        var existing = WorkPackExisting()
        try lookup(workIDs, prefix: "SELECT id,trashed FROM history WHERE id IN ") {
            let id: String = $0[0]
            existing.works.append(id)
            if $0[1] as Bool { existing.trashed.append(id) }
        }
        try lookup(nodeIDs, prefix: "SELECT id,root_node_id,state FROM lineage_nodes WHERE id IN ") {
            let id: String = $0[0]
            existing.nodeRoots[id] = ($0[1] as String?) ?? id
            if $0[2] as String == "tombstone" { existing.tombstones.append(id) }
        }
        try lookup(childIDs, prefix: "SELECT child_node_id,parent_node_id FROM lineage_edges WHERE child_node_id IN ") {
            existing.parents[$0[0] as String] = $0[1] as String
        }
        return try reader.plan(existing: existing)
    }

    public func previewWorkPack(_ reader: WorkPackReader) throws -> WorkPackDecision {
        try queue.read { try packDecision(reader, db: $0) }
    }

    /// All accepted records are inserted in one transaction; any failed constraint rolls it back.
    /// `colorMaps` (catalog id to render color map) fills an older work that left `render_color_map` empty.
    public func importWorkPack(_ reader: WorkPackReader, renderDefaults: Data? = nil, colorMaps: Data? = nil) throws -> WorkPackDecision {
        let colorMaps = try colorMaps.map { try JSONSerialization.jsonObject(with: $0) }
        let result = try queue.write { db in
            var plan = try packDecision(reader, db: db)
            func insert(_ object: [String: Any], columns: [String], table: String,
                        overrides: [String: DatabaseValue] = [:], upsert: Bool = false) throws {
                let present = columns.filter { object[$0] != nil || overrides[$0] != nil }
                let values: [DatabaseValue] = try present.map { column in
                    if let override = overrides[column] { return override }
                    let item = object[column]
                    if item is NSNull { return .null }
                    if let text = item as? String { return text.databaseValue }
                    if let number = item as? NSNumber {
                        // The canvas aspect ratio has REAL affinity. Other portable numbers are signed integers.
                        return column == "render_canvas_aspect_ratio" ? number.doubleValue.databaseValue : number.int64Value.databaseValue
                    }
                    throw WorkPackError.invalid("unsupported value")
                }
                let names = present.map { "\"" + $0.replacingOccurrences(of: "\"", with: "\"\"") + "\"" }.joined(separator: ",")
                let marks = Array(repeating: "?", count: present.count).joined(separator: ",")
                // A tombstone left by a permanent deletion keeps its ID; the core names it only to bring it back.
                let update = upsert ? " ON CONFLICT(id) DO UPDATE SET " + present.filter { $0 != "id" }.map {
                    let name = "\"" + $0.replacingOccurrences(of: "\"", with: "\"\"") + "\""
                    return name + "=excluded." + name
                }.joined(separator: ",") : ""
                try db.execute(sql: "INSERT INTO \(table) (\(names)) VALUES (\(marks))" + update, arguments: StatementArguments(values))
            }

            let historyColumns = try workPackColumns("history", in: db)
            let nodeColumns = try workPackColumns("lineage_nodes", in: db)
            let edgeColumns = try workPackColumns("lineage_edges", in: db)
            var refinements: [String: [String: Any]] = [:]
            try reader.forEach(kind: "refinement", keys: plan.refinementIDs) { row in
                if let id = row["history_id"] as? String { refinements[id] = row }
            }
            // One pass per work: insert the row, then let the core fill its derived columns from the same object.
            try reader.forEach(kind: "history", keys: plan.workIDs) { history in
                guard let id = history["id"] as? String else { throw WorkPackError.invalid("history id") }
                // Server `stored_title`: another host's title is kept when the core's rule accepts it, else dropped.
                var overrides: [String: DatabaseValue] = [:]
                if let title = history["title"] as? String, case .title(let kept)? = try? InkuCore.workTitle(title), let kept {
                    overrides["title"] = kept.databaseValue
                } else if history["title"] != nil {
                    overrides["title"] = .null
                }
                try insert(history, columns: historyColumns, table: "history", overrides: overrides)
                var request: [String: Any] = ["action": "import_work", "history": history,
                    "variation_id": UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()]
                if let colorMaps { request["color_maps"] = colorMaps }
                if let refinement = refinements[id] {
                    guard let renderDefaults else { throw WorkPackError.invalid("render defaults unavailable") }
                    request["refinement"] = refinement
                    request["render_defaults"] = try JSONSerialization.jsonObject(with: renderDefaults)
                }
                let input = try JSONSerialization.data(withJSONObject: request)
                guard let result = try JSONSerialization.jsonObject(with: InkuCore.savedWork(input)) as? [String: Any],
                      result["outcome"] as? String == "ok", let fields = result["history"] as? [String: Any] else {
                    throw WorkPackError.invalid("import_work")
                }
                for column in ["ddl", "draw_route", "sketch_requested", "composition_requested", "catalog_mode", "render_color_map"] {
                    guard let value = fields[column], !(value is NSNull) else { continue }
                    let json = try JSONSerialization.data(withJSONObject: [value])
                    try db.execute(sql: "UPDATE history SET \"\(column)\" = json_extract(?, '$[0]') WHERE id = ?",
                                   arguments: [String(decoding: json, as: UTF8.self), id])
                }
                // A pack already on v5 carries the original one-shot state, including consumption.
                // Older editions receive their newly derived marker from import_work.
                if let marker = (history["migration_placement"] ?? result["migration_placement"]) as? [String: Any] {
                    try SaijikiV5Migration.store(marker, id: id, db: db)
                }
                if let context = result["context"] as? [String: Any], let bytes = context["bytes"] as? String {
                    if let definitions = result["definitions"] {
                        let saved = try JSONSerialization.jsonObject(with: Data(bytes.utf8)) as? [String: Any]
                        let config = saved?["config"] as? [String: Any]
                        guard let configured = config?["definitions"],
                              NSDictionary(dictionary: ["definitions": definitions]).isEqual(to: ["definitions": configured]) else {
                            throw WorkPackError.invalid("migrated definitions")
                        }
                    }
                    let compact = try SavedContextBodies.compact(Data(bytes.utf8))
                    try db.execute(sql: "INSERT INTO imported_performance_contexts (work_id, context) VALUES (?, ?)", arguments: [id, Data(compact.bytes.utf8)])
                    try SavedContextBodies.insert(compact.bodies, workID: id, in: db)
                } else if refinements[id] != nil {
                    plan.refinementContextsSkipped += 1
                }
            }
            // The reply's node_roots is an object; preserve the file order from the validated identity rows.
            let nodeIDs = reader.records.filter { $0.kind == "lineage_node" && plan.nodeRoots[$0.key] != nil }.map(\.key)
            try reader.forEach(kind: "lineage_node", keys: nodeIDs) {
                // The core never names a live stored node, so this overwrites only a tombstone, as a live node.
                try insert($0, columns: nodeColumns, table: "lineage_nodes", overrides: ["root_node_id": .null], upsert: true)
            }
            for id in nodeIDs {
                try db.execute(sql: "UPDATE lineage_nodes SET root_node_id = ? WHERE id = ?", arguments: [plan.nodeRoots[id], id])
            }
            try reader.forEach(kind: "lineage_edge", keys: plan.edgeIDs) {
                try insert($0, columns: edgeColumns, table: "lineage_edges")
            }
            // A permanent deletion emptied the metadata of the edges it touched; the lineage itself stays as stored.
            try reader.forEach(kind: "lineage_edge", keys: plan.restoredEdgeIDs) { row in
                guard let parent = row["parent_node_id"] as? String, let child = row["child_node_id"] as? String,
                      let metadata = row["metadata_json"] as? String else { throw WorkPackError.invalid("lineage_edge") }
                try db.execute(sql: "UPDATE lineage_edges SET metadata_json = ? WHERE parent_node_id = ? AND child_node_id = ?",
                               arguments: [metadata, parent, child])
            }
            try reader.forEach(kind: "annotation", keys: plan.annotationIDs) { row in
                guard let id = row["history_id"] as? String, let forRevision = row["for_revision"] as? NSNumber else {
                    throw WorkPackError.invalid("annotation")
                }
                let note = (row["note"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines)
                try db.execute(sql: "INSERT INTO library_annotations (history_id,note,for_revision) VALUES (?,?,?)", arguments: [id, note, forRevision.int64Value])
            }
            try reader.forEach(kind: "colophon", keys: plan.colophonIDs) { row in
                guard let colophonID = row["id"] as? String, let target = row["target_node_id"] as? String,
                      let model = row["model"] as? String, let language = row["language"] as? String,
                      let atNumber = row["at"] as? NSNumber,
                      let branchSnapshot = row["branch_snapshot"] as? String,
                      let generatedBody = (row["generated_body"] as? String) ?? (row["body"] as? String),
                      let warnings = row["warnings_json"] as? String, let factSheet = row["fact_sheet_json"] as? String else {
                    throw WorkPackError.invalid("colophon")
                }
                let at = atNumber.int64Value
                let formatter = DateFormatter(); formatter.dateFormat = "yyyy-MM-dd"
                formatter.locale = Locale(identifier: "en_US_POSIX"); formatter.timeZone = TimeZone(identifier: "Asia/Tokyo")
                let date = formatter.string(from: Date(timeIntervalSince1970: Double(at) / 1000))
                let signature = row["signature"] as? String ?? (language == "en" ? "Reader: \(model) / \(date)" : "読み手: \(model) / \(date)")
                // A colophon kept on a revived tombstone is overwritten. The same ID on another node is
                // a collision, as before: the import fails and rolls back.
                try db.execute(sql: """
                    INSERT INTO auxiliary_colophons (id,target_node_id,branch_snapshot,model,at,language,generated_body,adopted_body,signature,warnings_json,fact_sheet_json) VALUES (?,?,?,?,?,?,?,?,?,?,?)
                    ON CONFLICT(id) DO UPDATE SET branch_snapshot=excluded.branch_snapshot, model=excluded.model, at=excluded.at,
                        language=excluded.language, generated_body=excluded.generated_body, adopted_body=excluded.adopted_body,
                        signature=excluded.signature, warnings_json=excluded.warnings_json, fact_sheet_json=excluded.fact_sheet_json
                    WHERE auxiliary_colophons.target_node_id = excluded.target_node_id
                    """, arguments: [colophonID, target, branchSnapshot, model, at, language, generatedBody, row["adopted_body"] as? String, signature, warnings, factSheet])
                guard db.changesCount == 1 else { throw WorkPackError.invalid("colophon") }
            }
            return plan
        }
        libraryWriteGeneration &+= 1
        return result
    }
}

extension InkuDatabase {
    /// History fields a pack leaves out rather than writing null (optional common fields added after the format).
    static let omittedWhenAbsent: Set<String> = Set(["title", "kotei_requested"]).union(renderHostColumns)
    /// The device and the build that drew a work (Swift v19, 2026-12-07).
    static let renderHostColumns: Set<String> = ["render_platform", "render_build_number"]

    public func exportWorkPack(ids: [String], to destination: URL, host: String, appVersion: String, build: Int) throws {
        try exportWorkPack(ids: ids, to: destination, host: host, appVersion: appVersion, build: build, byteLimit: 256 * 1024 * 1024)
    }

    /// `byteLimit` is the pack's size cap; a test passes a small one to make the export fail partway.
    func exportWorkPack(ids: [String], to destination: URL, host: String, appVersion: String, build: Int, byteLimit: Int) throws {
        try queue.read { db in
            var works: [String] = [], nodes: [String] = [], edges: [String] = [], annotations: [String] = [], colophons: [String] = []
            var seen = Set<String>()
            for id in ids where seen.insert(id).inserted {
                guard let row = try Row.fetchOne(db, sql: "SELECT id,lineage_node_id FROM history WHERE id = ? AND trashed = 0", arguments: [id]) else { continue }
                works.append(id); if let node: String = row[1] { nodes.append(node) }
            }
            let nodeSet = Set(nodes)
            for node in nodes {
                if let row = try Row.fetchOne(db, sql: "SELECT id,parent_node_id FROM lineage_edges WHERE child_node_id = ?", arguments: [node]) {
                    let id: String = row[0], parent: String = row[1]; if nodeSet.contains(parent) { edges.append(id) }
                }
                colophons += try String.fetchAll(db, sql: "SELECT id FROM auxiliary_colophons WHERE target_node_id = ? ORDER BY at,id", arguments: [node])
            }
            func annotationLine(_ id: String) throws -> Data? {
                guard let row = try Row.fetchOne(db, sql: "SELECT note,for_revision FROM library_annotations WHERE history_id = ?", arguments: [id]) else { return nil }
                let note: String? = row[0]
                return try WorkPackWire.encode(["kind": "annotation", "record": [
                    "history_id": id, "note": note as Any? ?? NSNull(), "for_revision": row[1] as Int
                ]])
            }
            // Count only rows that core will emit; retain their IDs, not their encoded bodies.
            for id in works where try annotationLine(id) != nil { annotations.append(id) }
            func refinementLine(_ id: String) throws -> Data? {
                guard let context = try Self.performanceContext(workID: id, in: db),
                      let row = try Row.fetchOne(db, sql: "SELECT id,catalog_mode,draw_route FROM history WHERE id = ?", arguments: [id]) else { return nil }
                let history: [String: Any] = ["id": id, "catalog_mode": (row["catalog_mode"] as String?) as Any? ?? NSNull(),
                    "draw_route": (row["draw_route"] as String?) as Any? ?? NSNull()]
                let request = try JSONSerialization.data(withJSONObject: ["action": "export_refinement",
                    "bytes": String(decoding: context, as: UTF8.self), "history": history])
                guard let answer = try JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any] else {
                    throw WorkPackError.invalid("export_refinement")
                }
                if answer["outcome"] as? String == "omit" { return nil }
                guard answer["outcome"] as? String == "ok", let record = answer["record"] as? [String: Any] else {
                    throw WorkPackError.invalid("export_refinement")
                }
                return try WorkPackWire.encode(["kind": "refinement", "record": record])
            }
            let refinements = try works.filter { try refinementLine($0) != nil }
            var counts = ["history": works.count, "lineage_node": nodes.count, "lineage_edge": edges.count, "annotation": annotations.count, "colophon": colophons.count]
            if !refinements.isEmpty { counts["refinement"] = refinements.count }
            let header: [String: Any] = ["kind": "header", "exported_at": Int64(Date().timeIntervalSince1970 * 1000), "producer": ["host": host, "app_version": appVersion, "build": build, "schema_version": Self.currentSchemaVersion], "counts": counts]
            // Write a temporary file beside the destination and put it in place only when complete: a failed
            // export that replaces an existing pack leaves that pack as it was.
            let fileManager = FileManager.default
            let temporary = destination.deletingLastPathComponent()
                .appendingPathComponent(".\(destination.lastPathComponent).\(UUID().uuidString).tmp")
            guard fileManager.createFile(atPath: temporary.path, contents: nil) else { throw WorkPackError.invalid("cannot create file") }
            let output: FileHandle
            do { output = try FileHandle(forWritingTo: temporary) } catch { try? fileManager.removeItem(at: temporary); throw error }
            var written = 0
            func write(_ data: Data) throws {
                written += data.count + 1
                guard written <= byteLimit else { throw WorkPackError.tooLarge }
                try output.write(contentsOf: data); try output.write(contentsOf: Data([10]))
            }
            func writeRecord(_ kind: String, _ record: [String: Any]) throws {
                guard let data = try WorkPackWire.encode(["kind": kind, "record": record]) else {
                    throw WorkPackError.invalid("missing export record")
                }
                try write(data)
            }
            let hasMigration = try db.tableExists("saijiki_migration")
            func common(_ kind: String, table: String, columns: [String], id: String) throws {
                guard let row = try Row.fetchOne(db, sql: "SELECT * FROM \(table) WHERE id = ?", arguments: [id]) else { throw WorkPackError.invalid("missing export record") }
                var object: [String: Any] = [:]
                for column in columns {
                    let value: DatabaseValue = row[column]
                    switch value.storage {
                    case .null:
                        // Server omits an absent title, process-words record, device and build from the pack
                        // (optional common fields added after the format), not a null: a pack of works without them
                        // keeps its bytes.
                        if !Self.omittedWhenAbsent.contains(column) { object[column] = NSNull() }
                    case .int64(let n): object[column] = n
                    case .double(let n): object[column] = n
                    case .string(let s):
                        // The device and build are never written as an empty string (left out as when absent).
                        if s.isEmpty && Self.renderHostColumns.contains(column) { continue }
                        object[column] = s
                    case .blob: throw WorkPackError.invalid("unexpected binary field")
                    }
                }
                if hasMigration, kind == "history", let marker = try String.fetchOne(db,
                    sql: "SELECT placement FROM saijiki_migration WHERE work_id = ?", arguments: [id]) {
                    object["migration_placement"] = try JSONSerialization.jsonObject(with: Data(marker.utf8))
                }
                try writeRecord(kind, object)
            }
            do {
                guard let headerLine = try WorkPackWire.encode(header) else { throw WorkPackError.invalid("header") }
                try write(headerLine)
                let historyColumns = try workPackColumns("history", in: db)
                let nodeColumns = try workPackColumns("lineage_nodes", in: db)
                let edgeColumns = try workPackColumns("lineage_edges", in: db)
                for id in works { try common("history", table: "history", columns: historyColumns, id: id) }
                for id in nodes { try common("lineage_node", table: "lineage_nodes", columns: nodeColumns, id: id) }
                for id in edges { try common("lineage_edge", table: "lineage_edges", columns: edgeColumns, id: id) }
                for id in annotations {
                    guard let line = try annotationLine(id) else { throw WorkPackError.invalid("missing export record") }
                    try write(line)
                }
                for id in colophons {
                    guard let row = try Row.fetchOne(db, sql: "SELECT * FROM auxiliary_colophons WHERE id = ?", arguments: [id]) else { continue }
                    let generated: String = row["generated_body"], adopted: String? = row["adopted_body"]
                    let object: [String: Any] = ["id": id, "target_node_id": row["target_node_id"] as String, "branch_snapshot": row["branch_snapshot"] as String, "model": row["model"] as String, "at": row["at"] as Int64, "language": row["language"] as String, "body": adopted ?? generated, "generated_body": generated, "adopted_body": adopted as Any? ?? NSNull(), "signature": row["signature"] as String, "warnings_json": row["warnings_json"] as String, "fact_sheet_json": row["fact_sheet_json"] as String]
                    try writeRecord("colophon", object)
                }
                for id in refinements {
                    guard let line = try refinementLine(id) else { throw WorkPackError.invalid("missing refinement") }
                    try write(line)
                }
                try output.close()
                if fileManager.fileExists(atPath: destination.path) {
                    _ = try fileManager.replaceItemAt(destination, withItemAt: temporary)
                } else {
                    try fileManager.moveItem(at: temporary, to: destination)
                }
            } catch {
                try? output.close()
                try? fileManager.removeItem(at: temporary)
                throw error
            }
        }
    }
}
