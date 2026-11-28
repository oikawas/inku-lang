import Foundation
import InkuCore

enum PipelineDefaults {
    static func call(_ request: ExactJSON) throws -> ExactJSON {
        let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard answer["outcome"].string == "ok" else { throw HostError(answer["code"].string ?? "pipeline_defaults_invalid") }
        return answer
    }

    static let value: ExactJSON = {
        guard let value = try? call(.object(["action": .string("pipeline_defaults")])) else {
            preconditionFailure("Core pipeline defaults unavailable")
        }
        return value
    }()
}
