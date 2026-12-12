import Foundation
import CryptoKit
import InkuCore
import InkuPersistence

public enum WorkIdentity {
    static func sha256(_ value: Data) -> String { SHA256.hash(data: value).map { String(format: "%02x", $0) }.joined() }
    public static func description(_ text: String) throws -> String {
        try InkuCore.descriptionHash(text)
    }
    public static func render(score: ExactJSON, options: ExactJSON, metadata: ExactJSON) throws -> String {
        let item: ExactJSON = .object(["score": score, "render_seed": options["render_seed"],
            "render_wild": options["wild"], "render_engine_id": metadata["render_engine_id"],
            "render_engine_version": metadata["render_engine_version"], "render_color_catalog_id": options["catalog_id"]])
        guard let hash = InkuCore.renderHash(itemJSON: item.text) else { throw HostError("invalid_render_identity") }
        return hash
    }
    static func savedID(executionID: String, sequence: String) -> String { executionID + "_" + sequence }
    public static func location(_ workID: String) throws -> (executionID: String, effectID: String) {
        guard let separator = workID.lastIndex(of: "_") else { throw HostError("saved_performance_context_unavailable") }
        let id = String(workID[..<separator]); let sequence = String(workID[workID.index(after: separator)...])
        guard !id.isEmpty, !sequence.isEmpty, sequence.utf8.allSatisfy({ (48...57).contains($0) }) else { throw HostError("saved_performance_context_unavailable") }
        return (id, "save-render:" + sequence)
    }
}

enum SavedPerformance {
    static func core(_ request: ExactJSON) throws -> ExactJSON {
        let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard answer["outcome"].string == "ok" else {
            throw HostError(answer["code"].string ?? "saved_work_refused")
        }
        return answer
    }

    static func coreContext(_ request: ExactJSON) throws -> ExactJSON {
        let answer = try core(request)
        guard let bytes = answer["bytes"].string else { throw HostError("saved_work_invalid_response") }
        return try ExactJSON(data: Data(bytes.utf8))
    }

    static func candidateContext(_ candidate: StoredCandidate, executionID: String) throws -> ExactJSON {
        let old = try ExactJSON(data: candidate.context)
        if ["inku.saved-work-context.v1", "inku.saved-work-context.v2"].contains(old["schema"].string ?? "") {
            return try core(.object(["action": .string("read"), "bytes": .string(old.text),
                "expected": .object(["ddl": .optional(candidate.work.ddl)])])).requiredObject("context")
        }
        let history = try ExactJSON(data: JSONEncoder().encode(candidate.work))
        return try coreContext(.object(["action": .string("upgrade"), "from": .string("swift_performance_v1"),
            "context": old, "facts": .object(["variation_id": .string(executionID), "history": history])]))
    }

    static func acknowledgement(workID: String, context: ExactJSON) -> Data {
        ExactJSON.object(["tag": .string("saved_work_committed"), "work_id": .string(workID), "performance": context]).data
    }
    static func replayComparisonRequest(work: SavedWork, context: ExactJSON) throws -> (request: ExactJSON, provisionalSeed: String?) {
        let seed = work.renderSeed ?? "0"
        let provisionalSeed = work.renderSeed == nil ? "0" : nil
        let request = try coreRenderRequest(work: work, context: context, renderSeed: seed, wild: nil)
        return (request, provisionalSeed)
    }
    static func coreRenderRequest(work: SavedWork, context: ExactJSON, renderSeed: String?, wild: Bool?, replayOptions: ReplayOptions? = nil,
                              compositionSeed: String? = nil) throws -> ExactJSON {
        let encoder = JSONEncoder()
        let history = try ExactJSON(data: encoder.encode(work))
        var overrides: ExactJSON = .object([:])
        if let renderSeed { overrides["render_seed"] = .string(renderSeed) }
        if let compositionSeed { overrides["composition_seed"] = .string(compositionSeed) }
        if let wild { overrides["wild"] = .bool(wild) }
        if let replayOptions {
            overrides["catalog_id"] = .string(replayOptions.catalogID)
            overrides["color_map"] = try ExactJSON(data: replayOptions.colorMap)
            overrides["canvas_aspect_id"] = .string(replayOptions.canvasID)
            overrides["canvas_height"] = .number(String(replayOptions.canvasHeight))
        }
        let answer = try core(.object(["action": .string("render_request"), "bytes": .string(context.text),
                                      "history": history, "overrides": overrides]))
        return try answer.requiredObject("request")
    }

    /// Server ProductPipelineEffects.onpu: redraw inputs plus the saved DDL, language and Macro catalog.
    static func onpuRequest(work: SavedWork, context: ExactJSON?, drawingLimits: [String: UInt32]?) throws -> ExactJSON {
        guard (work.ddl?.unicodeScalars.count ?? 0) <= 100_000, work.score.utf8.count <= 16 * 1024 * 1024 else {
            throw HostError("input_budget_exceeded")
        }
        let score = try ExactJSON(data: Data((work.score.isEmpty ? "{}" : work.score).utf8))
        guard score.object != nil else { throw HostError("score_unreadable") }
        let language = work.instructionLangResolved.flatMap { ["ja", "en"].contains($0) ? $0 : nil }
        let catalog = work.catalogID ?? work.renderColorCatalogID ?? "default"
        let storedColors = work.renderColorMap.flatMap { text -> ExactJSON? in
            guard let value = try? ExactJSON(data: Data(text.utf8)), value.object?.isEmpty == false else { return nil }
            return value
        }
        let canvas: String
        if let stored = [work.renderCanvasAspectID, work.renderCanvasAspect].compactMap({ $0 }).first(where: { !$0.isEmpty }) {
            let formats = try ExactJSON(data: InkuCore.canvasRegistry)["registry"]["formats"].array ?? []
            canvas = formats.contains { $0["id"].string == stored } ? stored : "square"
        } else {
            canvas = score["canvas"]["aspect"].string ?? score["canvas"].string ?? "square"
        }
        let userLimits = drawingLimits.map { ExactJSON.object($0.mapValues { .number(String($0)) }) } ?? .object([:])
        let rowLimits = work.renderLimits.flatMap { try? ExactJSON(data: Data($0.utf8)) }
        func normalized(_ value: ExactJSON) throws -> ExactJSON {
            try PipelineDefaults.call(.object(["action": .string("normalize_limits"), "mode": .string("round"), "settings": value]))["limits"]
        }
        let currentLimits = try normalized(userLimits)
        let effectiveLimits = try rowLimits.flatMap { $0.object?.isEmpty == false ? $0 : nil }.map(normalized) ?? currentLimits

        let manifest = try PipelineDefaults.call(.object(["action": .string("pipeline_manifest"), "kind": .string("ddl"),
            "language": .string(language ?? "ja"), "canvas_format_id": .string(canvas),
            "catalog": .object(["id": .string(storedColors == nil ? catalog : "default"), "mode": .string("fixed")]), "render_seed": .string("0"),
            "composition_read": .bool(true), "route": .string("stages"), "reads_images": .bool(false), "limits": currentLimits]))
        let compiler = manifest["config"]["compiler"]
        let rendered = try PipelineDefaults.call(.object(["action": .string("render_options"),
            "compiler_options": compiler, "color_maps": manifest["color_maps"], "render": manifest["render"]]))

        var input: ExactJSON
        if let context {
            var redraw = work
            redraw.score = score.text
            redraw.renderColorMap = (storedColors ?? rendered["options"]["resolved_color_map"]).text
            input = try coreRenderRequest(work: redraw, context: context, renderSeed: nil, wild: nil)
            // Like Server's linked branch, consume the Score's saved policy and use row limits for the four
            // portable fields. Older Apple records can carry the saved policy only in their saved context.
            let policy = score["resource_policy"]
            if policy["hard_policy"].object != nil, policy["operational_budget"].object != nil {
                input["hard_policy"] = policy["hard_policy"]
                input["operational_budget"] = policy["operational_budget"]
            }
        } else {
            input = .object(["request": .object(["score": score, "options": rendered["options"]]),
                "hard_policy": compiler["hard_resource_policy"], "operational_budget": compiler["operational_resource_budget"],
                "clip": rendered["clip"]])
        }
        // Server applies the saved row's four effective limits to the operational
        // budget. The hard policy remains the saved one, or the installation default.
        for (budget, setting) in PipelineDefaults.value["limits"]["budget_mapping"].object ?? [:] {
            if let name = setting.string { input["operational_budget"]["maximum"][budget] = effectiveLimits[name] }
        }
        input["request"]["options"]["canvas"] = rendered["options"]["canvas"]
        input["request"]["options"]["canvas_aspect_id"] = rendered["options"]["canvas_aspect_id"]
        if let stored = storedColors {
            input["request"]["options"]["resolved_color_map"] = stored
            input["request"]["options"]["catalog_id"] = .string(work.renderColorCatalogID ?? catalog)
        } else {
            input["request"]["options"]["resolved_color_map"] = rendered["options"]["resolved_color_map"]
            input["request"]["options"]["catalog_id"] = rendered["options"]["catalog_id"]
        }
        // Never invent a performance seed for Onpu, even though the manifest needs one to resolve defaults.
        for (key, seed) in [("render_seed", work.renderSeed), ("composition_seed", work.compositionSeed)] {
            if let seed {
                guard let exact = UInt64(seed) else { throw HostError("invalid_onpu_seed") }
                input["request"]["options"][key] = .number(String(exact))
            } else {
                input["request"]["options"][key] = .null
            }
        }
        input["request"]["options"]["wild"] = .bool(work.renderWild == true)
        input["request"]["options"]["svg_profile"] = .string("display")
        input["ddl"] = .optional(work.ddl)
        if let language { input["language"] = .string(language) }
        if let context {
            for (name, value) in [("macro_definitions", context["config"]["definitions"]),
                                  ("macro_locks", context["document"]["macro_locks"])] {
                let objects = (value.array ?? []).filter { $0.object != nil }
                if !objects.isEmpty { input[name] = .array(objects) }
            }
        }
        return input
    }
}
