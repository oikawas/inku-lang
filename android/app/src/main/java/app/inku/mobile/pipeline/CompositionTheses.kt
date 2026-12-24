package app.inku.mobile.pipeline

import app.inku.mobile.ui.i18n.InkuFailure
import java.util.UUID
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import org.json.JSONObject

/** Theses to compose a description to, and the digest of the prompt whose answer gave them. */
internal data class ProposedTheses(val theses: List<String>, val promptDigest: String)

/**
 * Asks a model for four theses of a description (Swift
 * `PipelineHost.proposeCompositionTheses`). The core writes the prompt, reads
 * the answer and says whether a refused one is asked for again, once.
 */
internal object CompositionTheses {
    const val COUNT = 4
    const val MAX_TOKENS = 4_096
    private const val TIMEOUT_MS = "120000"

    /** What the core is asked; [context] is the work's saved drawing context, whose reading goes along. */
    fun ask(description: String, language: String?, context: JSONObject?, currentThesis: String?): JSONObject {
        val record = context?.optJSONObject("description_ddl")
            ?: throw InkuFailure("not_a_read_and_draw_work") { it.refinementFailed }
        return JSONObject()
            .put("description", description)
            .put("language", language?.takeIf { it == "ja" || it == "en" } ?: "ja")
            .putOpt("reading", record.optJSONObject("reading"))
            .putOpt("current_thesis", currentThesis?.takeIf(String::isNotBlank))
    }

    /** [send] performs one provider action and returns the model's text. */
    suspend fun propose(ask: JSONObject, send: suspend (JSONObject) -> String): ProposedTheses {
        var prompt = core(JSONObject(ask.toString()).put("action", "request")).getJSONObject("request")
        var digest = core(JSONObject().put("action", "digest").put("request", prompt)).getString("prompt_digest")
        for (attempt in 1..2) {
            currentCoroutineContext().ensureActive()
            val text = send(effect(prompt, "theses-${UUID.randomUUID()}-$attempt"))
            val checked = core(JSONObject().put("action", "retry").put("ask", ask).put("answer", text).put("attempt", attempt))
            if (checked.optString("next") == "accept") {
                val theses = checked.getJSONArray("theses")
                return ProposedTheses(List(theses.length(), theses::getString).also { if (it.size != COUNT) refuse() }, digest)
            }
            if (checked.optString("next") != "send") refuse()
            prompt = checked.getJSONObject("request")
            digest = checked.getString("prompt_digest")
        }
        refuse()
    }

    private fun effect(prompt: JSONObject, actionId: String) = JSONObject()
        .put("tag", "generate_normalized_ddl")
        .put("identity", JSONObject().put("action_id", actionId))
        .put("timeout_ms", TIMEOUT_MS)
        .put("payload", JSONObject().put("prompt", JSONObject()
            .put("system", prompt.getString("system"))
            .put("message", prompt.getString("text"))
            .put("response_schema", prompt.getJSONObject("response_schema"))
            .put("action_name", "generate_normalized_ddl")))

    private fun core(request: JSONObject): JSONObject {
        val answer = JSONObject(NativePipelineBridge.compositionTheses(request.toString().encodeToByteArray()).decodeToString())
        if (answer.optString("outcome") != "ok") refuse()
        return answer
    }

    /** The model answered, but not with four theses that can be drawn. */
    private fun refuse(): Nothing =
        throw InkuFailure("invalid_answer") { it.refinementFailed + it.pipelineFailureCause("schema_violation", 1, null) }
}
