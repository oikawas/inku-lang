import Foundation
import InkuCore

enum PromptRecordPolicy {
    static func answer(_ send: ExactJSON) -> ExactJSON? {
        let request: ExactJSON = .object(["action": .string("system_prompt_record"), "system_prompts": .null, "send": send])
        return try? ExactJSON(data: InkuCore.savedWork(request.data))
    }

    static func record(_ send: ExactJSON) -> ExactJSON {
        var prompt = send["payload"]["prompt"]
        if let answer = answer(send), answer["outcome"].string == "ok", answer["recorded"] == .bool(true),
           let stage = answer["stage"].string, answer["system_prompts"][stage].object?["message"] == nil,
           var fields = prompt.object {
            fields.removeValue(forKey: "message")
            prompt = .object(fields)
        }
        return .object(["action": send["tag"], "identity": send["identity"], "prompt": prompt])
    }
}
