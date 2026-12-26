package app.inku.mobile.pipeline

import android.util.Log
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.MalformedProviderResponseException
import app.inku.mobile.llm.ProviderOutputLimitException
import app.inku.mobile.llm.ModelProviderHttpException
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelTool
import app.inku.mobile.llm.ProviderSendRecord
import app.inku.mobile.llm.ProviderRateLimitWaitException
import app.inku.mobile.ui.i18n.InkuFailure
import java.io.IOException
import java.net.SocketTimeoutException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.withTimeout
import org.json.JSONException
import org.json.JSONObject

fun interface PipelineProviderEffect {
    suspend fun perform(actionJson: String, models: PipelineModelSelection): String
    suspend fun performObserved(
        actionJson: String,
        models: PipelineModelSelection,
        onUsage: (Int?, Int?) -> Unit,
        onReceived: (Long?) -> Unit,
        /** Told once the send is over, answered or failed: what it carried and reported using. */
        onSent: (ProviderSendRecord) -> Unit = {},
    ): String = perform(actionJson, models)
}

/** Executes one action once. Retry, fallback, and response judgment stay in Rust. */
class SingleAttemptModelEffectProvider(
    private val provider: ModelProvider,
    /** The images an image stage's prompt names; the host stops a run that lost them. */
    private val images: PipelineImageStore? = null,
    /**
     * Told of every failed attempt, with the failure class the core receives
     * and the server's `failure_detail` when one applies
     * (`credentials_unavailable`, `rate_limit_wait`). The core keeps only the
     * class; this is where a screen can still say why.
     */
    private val onFailure: (actionId: String, failure: String, detail: String?, cause: Throwable) -> Unit =
        { _, _, _, _ -> },
) : PipelineProviderEffect {
    override suspend fun perform(actionJson: String, models: PipelineModelSelection): String =
        performObserved(actionJson, models, { _, _ -> }, {})

    override suspend fun performObserved(
        actionJson: String,
        models: PipelineModelSelection,
        onUsage: (Int?, Int?) -> Unit,
        onReceived: (Long?) -> Unit,
        onSent: (ProviderSendRecord) -> Unit,
    ): String {
        val action = JSONObject(actionJson)
        val tag = action.requiredString("tag")
        val resultTag = app.inku.mobile.llm.SharedProviderWire.effectInfo(tag).optString("result_tag")
            .takeIf { it.isNotEmpty() && it != "null" } ?: throw PipelineHostException("unsupported_provider_effect")
        val identity = action.requiredObject("identity")
        val prompt = action.requiredObject("payload").requiredObject("prompt")
        val timeoutMs = action.requiredCanonicalLong("timeout_ms")
        val stage2 = tag == "complete_visible_ddl_holes"
        val modelId = if (stage2) models.stage2ModelId else models.stage1ModelId
        // The core names each effect's answer class and the written DDL's
        // budget; Stage 1 and hole completion keep this host's settings, as
        // the server's manifest does (2026-11-27).
        val (budgetClass, budget) = app.inku.mobile.llm.SharedProviderWire.answerBudget(tag)
        val maxTokens = when (budgetClass) {
            "stage2" -> models.holeMaxTokens
            "written_ddl" -> budget
            else -> models.stage1MaxTokens
        }
        val pipelineImages = prompt.optJSONArray("images")?.takeIf { it.length() > 0 }?.let { references ->
            app.inku.mobile.llm.PipelineImages(
                referencesJson = references.toString(),
                dataUrls = (0 until references.length()).map { index ->
                    val sha256 = references.getJSONObject(index).requiredString("sha256")
                    images?.dataUrl(sha256) ?: throw PipelineHostException("image_missing")
                },
            )
        }
        require(maxTokens > 0) { "positive model token limit required" }
        // The transport fills it as it sends (the server's `transport.usage` and
        // `transport.thinking_sent`); every send reports it, a failed one too.
        val record = ProviderSendRecord()
        fun sent() {
            runCatching { onUsage(record.usage.count("input_tokens"), record.usage.count("output_tokens")) }
            runCatching { onSent(record) }
        }
        val started = System.nanoTime()
        return try {
            val response = withTimeout(timeoutMs) {
                provider.generate(
                    ModelRequest(
                        modelId = modelId,
                        prompt = prompt.requiredString("message"),
                        temperature = 0.0,
                        maxTokens = maxTokens,
                        systemInstruction = prompt.requiredString("system"),
                        tool = ModelTool(
                            name = "submit_pipeline_response",
                            description = "Submit the requested pipeline response.",
                            parametersJson = prompt.requiredObject("response_schema").toString(),
                        ),
                        timeoutMs = timeoutMs,
                        pipelineAction = prompt.requiredString("action_name"),
                        chatGptSession = models.chatGptSession,
                        executionId = models.executionId,
                        pipelineImages = pipelineImages,
                        onReceivedBytes = { bytes -> runCatching { onReceived(bytes) } },
                        thinking = action.optString("thinking").takeIf { it.isNotEmpty() },
                        routingOperation = if (tag in setOf("select_image_catalog", "write_image_ddl", "review_image_ddl")) "camera" else "pipeline",
                        routingEffect = tag,
                        sendRecord = record,
                    ),
                )
            }
            // A provider that reports its counts only on the response (no core reading).
            if (record.usage == null && (response.promptTokens != null || response.completionTokens != null)) {
                record.usage = JSONObject().put("input_tokens", response.promptTokens ?: JSONObject.NULL)
                    .put("output_tokens", response.completionTokens ?: JSONObject.NULL)
                    .put("cached_input_tokens", JSONObject.NULL)
            }
            sent()
            effectResult(resultTag, identity, response.text, elapsedMs(started)).toString()
        } catch (timeout: TimeoutCancellationException) {
            sent()
            // The whole deadline of a Sign in with ChatGPT request is the core's
            // transport timeout, as a read that timed out is (step 4).
            val cause: Throwable = if (modelId.startsWith("chatgpt:")) {
                app.inku.mobile.llm.chatGptTransport("timeout").apply { initCause(timeout) }
            } else timeout
            failed(identity, classifyProviderFailure(JSONObject().put("kind", "deadline").put("rate_wait", false)), cause, elapsedMs(started))
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Throwable) {
            sent()
            if (error is ModelProviderHttpException) {
                Log.w(PROVIDER_LOG_TAG, providerHttpErrorLine(tag, modelId, error))
            }
            failed(identity, classifyProviderFailure(providerFailureEvent(error)), error, elapsedMs(started),
                (error as? ModelProviderHttpException)?.let { providerHttpFields(tag, it) })
        } finally {
            runCatching { onReceived(null) }
        }
    }

    private fun failed(identity: JSONObject, failure: String, cause: Throwable, elapsedMs: Long,
                       http: Pair<Int, String?>? = null): String {
        val detail = (cause as? InkuFailure)?.detail
            ?: when (cause) {
                is ProviderRateLimitWaitException -> "rate_limit_wait"
                is app.inku.mobile.llm.ProviderBudgetRejectedException -> "rate_limit_wait"
                is ProviderOutputLimitException -> "output_limit_reached"
                else -> null
            }
        // An observer is told, never trusted: the core still gets its result.
        runCatching { onFailure(identity.optString("action_id"), failure, detail, cause) }
        return providerFailure(identity, failure, elapsedMs).apply {
            // The core's reading of a cut answer goes back to the core, which
            // names the failure and reduces the retry's thinking (2026-11-27).
            val read = (cause as? ProviderOutputLimitException)?.read
            if (read != null && failure == "malformed_payload") put("read", JSONObject(read.toString()))
            // The refusal's status and the provider's reason, which the core
            // keeps in the run's facts when the stage falls back (I-759).
            if (http != null && http.first !in 200..299 && http.first in 100..599) {
                put("http_status", http.first)
                http.second?.takeIf { it.isNotEmpty() }?.let { put("http_message", it) }
            }
        }.toString()
    }

    private fun effectResult(tag: String, identity: JSONObject, response: String, elapsedMs: Long) =
        JSONObject()
            .put("tag", tag)
            .put("identity", JSONObject(identity.toString()))
            .put("response", response)
            .put("elapsed_ms", elapsedMs.toString())

    private fun providerFailure(identity: JSONObject, failure: String, elapsedMs: Long) =
        JSONObject()
            .put("tag", "provider_failed")
            .put("identity", JSONObject(identity.toString()))
            .put("failure", failure)
            .put("elapsed_ms", elapsedMs.toString())

    private fun elapsedMs(started: Long): Long =
        ((System.nanoTime() - started) / 1_000_000L).coerceAtLeast(0L)
}

private fun JSONObject?.count(name: String): Int? = (this?.opt(name) as? Number)?.toInt()

internal fun providerFailureEvent(error: Throwable): JSONObject {
    val event = JSONObject()
    when (error) {
        is app.inku.mobile.llm.ChatGptException -> event.put("kind", "classified").put("failure", error.failure)
        is ModelProviderHttpException -> if (error.sentAlone) {
            event.put("kind", "http").put("status", error.statusCode).put("format", "openai_chat").put("body", error.retryBody).put("alone", true)
        } else if (error.failure != null) {
            event.put("kind", "classified").put("failure", error.failure)
        } else {
            // Unclassified HTTP failures originate in the OpenAI-compatible token-count path.
            event.put("kind", "http").put("status", error.statusCode).put("format", "openai_chat").put("body", error.retryBody)
        }
        is ProviderRateLimitWaitException -> event.put("kind", "rate_limit_unavailable")
        is app.inku.mobile.llm.ProviderBudgetRejectedException -> event.put("kind", "budget_rejected")
        is app.inku.mobile.llm.ProviderRateStateException -> event.put("kind", "accounting_unavailable")
        is MalformedProviderResponseException, is ProviderOutputLimitException, is JSONException -> event.put("kind", "malformed")
        is InkuFailure, is IllegalArgumentException -> event.put("kind", "configuration")
        is SocketTimeoutException -> event.put("kind", "timeout")
        is IOException -> event.put("kind", "transport")
        else -> event.put("kind", "unexpected")
    }
    return event
}

/**
 * An HTTP refusal's status and the provider's own reason for `provider_failed`,
 * as the server's `pipeline_provider` passes them (I-759). An image send's
 * refusal may echo the image, so it carries the status only; without the
 * core's list of image effects a send counts as an image one.
 */
internal fun providerHttpFields(tag: String, error: ModelProviderHttpException): Pair<Int, String?> {
    val imageEffects = runCatching {
        app.inku.mobile.llm.ChatGptCore.call("sign_in_auth_constants").getJSONArray("image_effects")
    }.getOrNull()
    val textSend = imageEffects != null && (0 until imageEffects.length()).none { imageEffects.optString(it) == tag }
    return error.statusCode to (if (textSend) error.httpMessage else null)
}

internal fun classifyProviderFailure(event: JSONObject): String {
    val answer = app.inku.mobile.llm.SharedProviderWire.call(JSONObject().put("action", "classify_attempt_failure").put("event", event))
    check(answer.getString("outcome") == "failure") { "provider failure classification refused" }
    return answer.getString("failure")
}

/**
 * The pipeline keeps only the failure class; this line is where the provider's
 * own reason survives (a 400 for a field, a 403 for access), as the server's
 * `provider_http_error` log line does. The model id names the connection
 * (`openai:gpt-5.6-luna`).
 */
internal fun providerHttpErrorLine(
    action: String,
    modelId: String,
    error: ModelProviderHttpException,
): String {
    val fields = JSONObject()
        .put("action", action)
        .put("model", modelId)
        .put("status", error.statusCode)
    error.refusal.keys().forEach { key -> fields.put(key, error.refusal.get(key)) }
    return "provider_http_error $fields"
}

private const val PROVIDER_LOG_TAG = "InkuProvider"

internal fun JSONObject.requiredObject(name: String): JSONObject =
    optJSONObject(name) ?: throw PipelineHostException("pipeline_schema_violation")

internal fun JSONObject.requiredString(name: String): String =
    optString(name).takeIf { it.isNotEmpty() }
        ?: throw PipelineHostException("pipeline_schema_violation")

internal fun JSONObject.requiredCanonicalLong(name: String): Long {
    val value = requiredString(name)
    if (!value.all { it in '0'..'9' } || (value.length > 1 && value.startsWith('0'))) {
        throw PipelineHostException("pipeline_schema_violation")
    }
    return value.toLongOrNull()?.takeIf { it > 0L }
        ?: throw PipelineHostException("pipeline_schema_violation")
}
