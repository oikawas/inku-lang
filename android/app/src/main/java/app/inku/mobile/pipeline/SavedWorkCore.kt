package app.inku.mobile.pipeline

import org.json.JSONObject

class SavedWorkException(val code: String, reason: String) : IllegalStateException("$code: $reason")

object SavedWorkCore {
    fun call(request: JSONObject): JSONObject = answer(request).second

    /** The core's answer as it was written, and read. Android's own JSON loses integers over a Long. */
    fun answer(request: JSONObject): Pair<String, JSONObject> {
        val raw = NativePipelineBridge.savedWork(request.toString().encodeToByteArray()).decodeToString()
        val reply = JSONObject(raw)
        if (reply.getString("outcome") == "refused") {
            throw SavedWorkException(reply.getString("code"), reply.getString("reason"))
        }
        return raw to reply
    }
}
