import CryptoKit
import Foundation
import GRDB
import InkuCore

enum WorkPackRefinement {
    private static let records = ["completion_ranges", "laws_layers", "laws_basis", "description_ddl", "image_ddl", "image_provenance"]
    private static let currentEdition = "inku.saijiki.v4"

    static func exportLine(workID: String, db: Database) throws -> Data? {
        guard let bytes = try InkuDatabase.performanceContext(workID: workID, in: db),
              let context = try? object(bytes),
              let config = context["configuration"] as? [String: Any],
              let doc = context["document"] as? [String: Any],
              let authority = context["authority"] as? [String: Any],
              let kind = authority["authority"] as? String, let origin = authority["origin"] as? String else { return nil }
        var options: [String: Any] = [:]
        options["catalog_mode"] = try String.fetchOne(db, sql: "SELECT catalog_mode FROM history WHERE id = ?", arguments: [workID])
        options["route"] = context["route"] as? String
        options["ui_lang"] = context["ui_lang"] as? String
        var row: [String: Any] = ["history_id": workID, "config": config, "options": options,
            "authority": ["authority": kind, "origin": origin], "saijiki": doc["saijiki"] as? String ?? "inku.saijiki.v1"]
        row["definition_locks"] = doc["macro_locks"]
        for key in records { row[key] = context[key] }
        return try WorkPackWire.encode(["kind": "refinement", "record": row])
    }

    static func importedContext(row: [String: Any], work: SavedWork, edition: String,
                                colorMaps: [String: Data]) throws -> Data? {
        guard let source = work.ddl, !source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
              var config = row["config"] as? [String: Any],
              let language = work.instructionLangResolved ?? config["language"] as? String,
              ["en", "ja"].contains(language),
              let compiler = config["compiler"] as? [String: Any],
              let host = compiler["host"] as? [String: Any],
              let hardPolicy = compiler["hard_resource_policy"] as? [String: Any],
              let budget = compiler["operational_resource_budget"] as? [String: Any],
              let catalog = work.renderColorCatalogID ?? host["resolved_catalog_id"] as? String,
              let canvas = work.renderCanvasAspectID ?? work.renderCanvasAspect ?? host["canvas_format_id"] as? String,
              let authority = row["authority"] as? [String: Any],
              let score = InkuCore.canonicalJSON(work.score) else { return nil }
        let savedMap = work.renderColorMap.map { Data($0.utf8) }
        guard let colorMap = [savedMap, colorMaps[catalog]].compactMap({ $0 }).lazy.compactMap({ try? object($0) }).first else {
            return nil
        }
        let registry = try object(InkuCore.canvasRegistry)
        let formats = (registry["registry"] as? [String: Any])?["formats"] as? [[String: Any]] ?? []
        let format = formats.first { $0["id"] as? String == canvas }
        let registryRatio = ((format?["width_units"] as? Double) ?? 0) / ((format?["height_units"] as? Double) ?? 0)
        let width = (1000 * (work.renderCanvasAspectRatio ?? registryRatio)).rounded(.toNearestOrEven)
        guard width.isFinite, width >= 1, width <= Double(UInt32.max) else { return nil }
        var document: [String: Any] = ["source": source, "language": language, "macro_locks": row["definition_locks"] ?? []]
        if edition != "inku.saijiki.v1" { document["saijiki"] = edition }
        if edition != currentEdition {
            guard let migrated = try migrate(document: document, definitions: config["definitions"] as? [[String: Any]] ?? [], edition: edition) else {
                return nil
            }
            document = migrated.document
            config["definitions"] = migrated.definitions
        }
        let options: [String: Any] = [
            "render_seed": work.renderSeed as Any? ?? NSNull(), "composition_seed": work.compositionSeed as Any? ?? NSNull(),
            "wild": work.renderWild ?? false, "catalog_id": catalog, "resolved_color_map": colorMap,
            "canvas_aspect_id": canvas, "canvas": ["width": width, "height": 1000], "svg_profile": "display",
            "error_policy": compiler["error_policy"] as? String ?? "omit_and_continue",
        ]
        let scoreDigest = SHA256.hash(data: Data(score.utf8)).map { String(format: "%02x", $0) }.joined()
        let clip: [String: Any] = ["max_flattened_points": "200000", "max_nodes": "50000",
            "max_output_vertices": "200000", "max_path_elements": "200000", "max_work": "10000000", "tolerance_pixels": 0.1]
        var context: [String: Any] = ["schema": "inku.swift-saved-performance.v1", "configuration": config,
            "document": document, "score_sha256": scoreDigest, "options": options, "clip": clip, "authority": authority,
            "hard_policy": hardPolicy, "operational_budget": budget]
        let portableOptions = row["options"] as? [String: Any]
        context["route"] = portableOptions?["route"]
        context["ui_lang"] = portableOptions?["ui_lang"]
        for key in records { context[key] = row[key] }
        return try JSONSerialization.data(withJSONObject: context)
    }

    private static func migrate(document: [String: Any], definitions: [[String: Any]], edition: String)
        throws -> (document: [String: Any], definitions: [[String: Any]])? {
        let request = try JSONSerialization.data(withJSONObject: ["document": document, "definitions": definitions])
        let response: Data
        switch edition {
        case "inku.saijiki.v1": response = InkuCore.migrateSaijikiV1(request)
        case "inku.saijiki.v2": response = InkuCore.migrateSaijikiV2(request)
        case "inku.saijiki.v3": response = InkuCore.migrateSaijikiV3(request)
        default: return nil
        }
        guard let result = try? object(response), result["error"] == nil,
              let output = result["document"] as? [String: Any], output["error"] == nil,
              let migrated = output["document"] as? [String: Any], migrated["saijiki"] as? String == currentEdition,
              let entries = result["definitions"] as? [[String: Any]], entries.count == definitions.count,
              let recovered = output["recovered_definitions"] as? [[String: Any]],
              let locks = migrated["macro_locks"] as? [[String: Any]] else { return nil }
        let all = entries + recovered
        let bodies = all.compactMap { $0["definition"] as? [String: Any] }
        let digests = Set(all.compactMap { $0["digest"] as? String })
        guard bodies.count == all.count, all.allSatisfy({ $0["error"] == nil }),
              locks.allSatisfy({ ($0["digest"] as? String).map(digests.contains) == true }) else { return nil }
        return (migrated, bodies)
    }

    private static func object(_ data: Data) throws -> [String: Any] {
        guard let object = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw WorkPackError.invalid("refinement object")
        }
        return object
    }
}
