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
}
