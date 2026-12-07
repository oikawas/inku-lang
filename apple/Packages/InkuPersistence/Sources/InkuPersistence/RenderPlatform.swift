import Foundation
import GRDB

/// The device that draws a work, as the work pack header's `producer.host` spells it (2026-12-07): macOS is
/// `apple-macos`; iPhone and iPad are both `apple-ios`. The Server writes `server` and Android `android`.
public enum RenderPlatform {
    #if os(macOS)
    public static let current = "apple-macos"
    #else
    public static let current = "apple-ios"
    #endif

    /// The running app's build number (CFBundleVersion) as text; nil when the bundle has none.
    public static var currentBuildNumber: String? { buildNumber(Bundle.main.infoDictionary) }

    static func buildNumber(_ info: [String: Any]?) -> String? {
        guard let value = info?["CFBundleVersion"] as? String, !value.isEmpty else { return nil }
        return value
    }
}

extension SavedWork {
    /// A drawn work and every child record the device and build of the drawing, never their parent's
    /// (Server PLAN 2026-12-07 「親から継がない」). Not part of the saved context, so no digest moves.
    public mutating func recordRenderHost(platform: String = RenderPlatform.current,
                                          build: String? = RenderPlatform.currentBuildNumber) {
        renderPlatform = platform
        renderBuildNumber = build.flatMap { $0.isEmpty ? nil : $0 }
    }
}

/// The v19 migration, once inside its step (as v15 `DrawRouteBackfill`). A work drawn on this database whose saved
/// context holds `performance.host.presentation.provenance.build` (the CFBundleVersion of the app that drew it)
/// gains that build and this database's device. A replay-family child keeps both empty: its saved provenance is
/// copied from its parent (`SavedPresentation.replay`), so the build is not the one that drew the child. Imported
/// works are not read (no acknowledgement of this database). Only the two columns are written; contexts stay.
enum RenderPlatformBackfill {
    /// `lineage_edges.derivation_kind` values whose saved provenance is the parent's (author's answer 2026-12-07).
    static let replayKinds = ["replay", "catalog_change", "color_arrangement_change", "ground_change", "tool_change", "canvas_fit"]

    struct Report: Codable, Equatable {
        var platform = ""
        /// Works given the build and the device.
        var filled = 0
        /// Replay-family children left empty even though their context holds a build.
        var replayChildren = 0
        /// Works whose saved contexts name different builds (left empty).
        var conflicting = 0
        /// Works with no saved build (no context, or a context without provenance.build).
        var withoutBuild = 0
    }

    static func migrate(_ db: Database, platform: String) throws -> Report {
        var report = Report(platform: platform)
        let targets = try String.fetchAll(db, sql: """
            SELECT id FROM history WHERE render_platform IS NULL AND render_build_number IS NULL ORDER BY id
            """)
        guard !targets.isEmpty else { return report }
        let wanted = Set(targets)
        var builds: [String: Set<String>] = [:]
        let rows = try Row.fetchCursor(db, sql: """
            SELECT json_extract(CAST(acknowledgement AS TEXT), '$.work_id') AS work_id,
                json_extract(CAST(acknowledgement AS TEXT), '$.performance.host.presentation.provenance.build') AS build,
                json_type(CAST(acknowledgement AS TEXT), '$.performance.host.presentation.provenance.build') AS build_type
            FROM effect_acknowledgements WHERE json_valid(CAST(acknowledgement AS TEXT))
            """)
        while let row = try rows.next() {
            guard let workID: String = row["work_id"], wanted.contains(workID) else { continue }
            let type: String? = row["build_type"]
            let build: String?
            switch type {
            case "text": build = row["build"]
            case "integer": build = (row["build"] as Int64?).map(String.init)
            default: build = nil
            }
            guard let build, !build.isEmpty else { continue }
            builds[workID, default: []].insert(build)
        }
        let marks = replayKinds.map { _ in "?" }.joined(separator: ",")
        let replayChildren = Set(try String.fetchAll(db, sql: """
            SELECT h.id FROM history h JOIN lineage_edges e ON e.child_node_id = h.lineage_node_id
            WHERE e.derivation_kind IN (\(marks))
            """, arguments: StatementArguments(replayKinds)))
        for id in targets {
            guard let found = builds[id] else { report.withoutBuild += 1; continue }
            if replayChildren.contains(id) { report.replayChildren += 1; continue }
            guard found.count == 1, let build = found.first else { report.conflicting += 1; continue }
            try db.execute(sql: """
                UPDATE history SET render_platform = ?, render_build_number = ?
                WHERE id = ? AND render_platform IS NULL AND render_build_number IS NULL
                """, arguments: [platform, build, id])
            report.filled += 1
        }
        return report
    }
}
