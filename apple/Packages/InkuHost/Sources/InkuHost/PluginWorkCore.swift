import Foundation
import InkuCore

/// The work-local plugin and portable DDL decisions belong to saved_work.
public enum PluginWorkCore {
    public static func call(_ request: ExactJSON) throws -> ExactJSON {
        let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard answer["outcome"].string == "ok" else {
            throw HostError(answer["reason"].string ?? answer["code"].string ?? "plugin_work_refused")
        }
        return answer
    }
}
