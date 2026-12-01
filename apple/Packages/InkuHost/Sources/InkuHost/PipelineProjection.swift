import Foundation
import InkuCore

/// Resolve only facts owned by the host; the core interprets the snapshot.
enum PipelineProjection {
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
