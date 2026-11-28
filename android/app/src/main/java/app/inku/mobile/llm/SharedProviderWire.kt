package app.inku.mobile.llm

import app.inku.mobile.pipeline.CoreIdentityJson
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SharedPipelineBinding
import org.json.JSONObject

/** JSON transport to the core; provider HTTP and secret injection stay with the host. */
internal object SharedProviderWire {
    const val SCHEMA = "inku.provider-wire.v1"

    fun call(request: JSONObject, binding: SharedPipelineBinding = NativePipelineBridge): JSONObject =
        call(CoreIdentityJson.encode(request), binding)

    /** Use this when the prompt carries a raw schema whose member order must survive. */
    fun call(requestJson: String, binding: SharedPipelineBinding = NativePipelineBridge): JSONObject {
        val answer = JSONObject(binding.providerWire(requestJson.encodeToByteArray())
            .toString(Charsets.UTF_8))
        if (answer.has("error")) throw IllegalStateException(answer.getString("error"))
        check(answer.optString("schema") == SCHEMA) { "provider wire schema mismatch" }
        return answer
    }

    /**
     * The core's answer class of a pipeline effect (`stage1`, `stage2` or
     * `written_ddl`) and its `max_tokens` (2026-11-27; each host chose the
     * number itself before, and the copies drifted).
     */
    fun answerBudget(tag: String, binding: SharedPipelineBinding = NativePipelineBridge): Pair<String, Int> {
        val answer = call(JSONObject().put("action", "answer_budget").put("tag", tag), binding)
        check(answer.optString("outcome") == "ok") { "answer budget refused: ${answer.optString("detail")}" }
        return answer.getString("class") to answer.getInt("max_tokens")
    }

    fun effectInfo(tag: String, promptId: String? = null): JSONObject {
        val request = JSONObject().put("action", "effect_info").put("tag", tag)
        if (promptId != null) request.put("prompt_id", promptId)
        val answer = call(request)
        check(answer.optString("outcome") == "ok") { "unknown provider effect: $tag" }
        return answer
    }

    fun promptStages(): List<String> {
        val answer = call(JSONObject().put("action", "effect_list"))
        check(answer.optString("outcome") == "ok") { "effect list refused" }
        val effects = answer.getJSONArray("effects")
        val stages = (0 until effects.length()).mapNotNull { effects.getJSONObject(it).optString("prompt_stage").takeIf { s -> s.isNotEmpty() && s != "null" } }
        val colorReading = effectInfo("select_description_catalog", "inku.description-color-reading-prompt.v1").getString("prompt_stage")
        return (listOf(colorReading) + stages).distinct()
    }
}
