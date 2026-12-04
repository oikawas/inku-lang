import Foundation
import InkuCore

struct SVGRefusalFact: Codable, Sendable {
    let reason: String
    let limitBytes: UInt64
    let measured: String
    enum CodingKeys: String, CodingKey { case reason, limitBytes = "limit_bytes", measured }

    init(_ value: ExactJSON) throws {
        guard value["reason"].string == "svg_output_too_large",
              let limit = value["limit_bytes"].number.flatMap(UInt64.init), limit > 0,
              let measured = value["measured"].string, ["final", "intermediate"].contains(measured) else {
            throw HostError("pipeline_schema_violation")
        }
        reason = "svg_output_too_large"; limitBytes = limit; self.measured = measured
    }
    var json: ExactJSON { .object(["reason": .string(reason), "limit_bytes": .number(String(limitBytes)), "measured": .string(measured)]) }
    var limitMiB: Int { Int(limitBytes / (1_024 * 1_024)) }
}

/// Resolve only facts owned by the host; the core interprets the snapshot.
enum PipelineProjection {
    static func step(snapshot: Data, input: Data, maxSVGBytes: UInt64) throws -> ExactJSON {
        let request: ExactJSON = .object(["action": .string("step_svg_limited_v2"),
            "snapshot": snapshot.isEmpty ? .null : .string(String(decoding: snapshot, as: UTF8.self)),
            "input": .string(String(decoding: input, as: UTF8.self)), "max_svg_bytes": .number(String(maxSVGBytes))])
        return try decodeStepAnswer(InkuCore.savedWork(request.data))
    }

    static func decodeStepAnswer(_ data: Data) throws -> ExactJSON {
        let answer = try ExactJSON(data: data)
        guard answer["outcome"].string == "ok", answer["envelope"].object != nil else {
            throw HostError(answer["code"].string ?? "pipeline_error")
        }
        return answer
    }

    /// A pending sketch has no saved result yet; do not persist it as a failure.
    static func savedSketch(_ view: ExactJSON) throws -> (text: String?, state: String?) {
        let sketch = view["sketch"]
        guard let state = sketch["state"].string else { throw HostError("pipeline_schema_violation") }
        return state == "pending" ? (nil, nil) : (sketch["text"].string, state)
    }

    static func read(snapshot: Data, facts: ExactJSON) throws -> ExactJSON {
        let request: ExactJSON = .object(["action": .string("pipeline_view"),
                                         "snapshot": .string(String(decoding: snapshot, as: UTF8.self)),
                                         "host_facts": facts])
        let result = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard result["outcome"].string == "ok", result["view"].object != nil,
              result["next"].object != nil else {
            let detail = [result["code"].string, result["reason"].string].compactMap { $0 }.joined(separator: "/")
            throw HostError("pipeline_view_failed", detail: detail.isEmpty ? nil : detail)
        }
        return result
    }
}
