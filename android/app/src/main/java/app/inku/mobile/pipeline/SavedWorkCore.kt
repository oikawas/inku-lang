package app.inku.mobile.pipeline

import org.json.JSONObject

class SavedWorkException(val code: String, reason: String) : IllegalStateException("$code: $reason")

object SavedWorkCore {
    fun call(request: JSONObject): JSONObject {
        val reply = JSONObject(NativePipelineBridge.savedWork(request.toString().encodeToByteArray()).decodeToString())
        if (reply.getString("outcome") == "refused") {
            throw SavedWorkException(reply.getString("code"), reply.getString("reason"))
        }
        return reply
    }
}
