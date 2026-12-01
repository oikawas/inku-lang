import Foundation
import InkuCore

/// Resolve only facts owned by the host; the core interprets the snapshot.
enum PipelineProjection {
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
              result["next"].object != nil else { throw HostError("pipeline_view_failed") }
        return result
    }
}
