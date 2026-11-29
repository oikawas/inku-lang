import Foundation
import InkuCore

public enum PipelineDefaults {
    public static func call(_ request: ExactJSON) throws -> ExactJSON {
        let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard answer["outcome"].string == "ok" else { throw HostError(answer["code"].string ?? "pipeline_defaults_invalid") }
        return answer
    }

    public static let value: ExactJSON = {
        guard let value = try? call(.object(["action": .string("pipeline_defaults")])) else {
            preconditionFailure("Core pipeline defaults unavailable")
        }
        return value
    }()

    public static let settings: ExactJSON = {
        guard let value = try? call(.object(["action": .string("settings_defaults")])) else {
            preconditionFailure("Core settings defaults unavailable")
        }
        return value
    }()
}
