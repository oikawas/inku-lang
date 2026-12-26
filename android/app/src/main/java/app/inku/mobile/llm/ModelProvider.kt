package app.inku.mobile.llm

import android.util.Log
import java.io.InputStream
import java.net.HttpURLConnection
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import org.json.JSONObject

interface ModelProvider {
    val providerId: String

    suspend fun generate(request: ModelRequest): ModelResponse
}

data class ModelRequest(
    val modelId: String,
    val prompt: String,
    val temperature: Double,
    val maxTokens: Int,
    val stopSequences: List<String> = emptyList(),
    val systemInstruction: String? = null,
    val tool: ModelTool? = null,
    /** Host-enforced bound for one transport attempt. */
    val timeoutMs: Long? = null,
    /**
     * Shared-pipeline action name (`generate_normalized_ddl`, ...). When set, a
     * remote transport applies the server's per-provider pipeline request shape
     * instead of the generic [temperature].
     */
    val pipelineAction: String? = null,
    /** One normalized JPEG sent with [prompt] for camera/local Vision. */
    val imageJpeg: ByteArray? = null,
    /** Non-secret registration pinned when this shared-pipeline run began. */
    val chatGptSession: ChatGptSessionRef? = null,
    /** The shared-pipeline run this request belongs to (null outside a run); a ChatGPT failure is kept under it. */
    val executionId: String? = null,
    /** The demo's free-text instruction, whose Claude budget follows Server's demo route. */
    val demoInstruction: Boolean = false,
    /**
     * A pipeline request's images (the image stages, SPEC §12.6.6): the
     * prompt's `images` references as the core wrote them, and the `data:`
     * URLs of those images in the same order. The core checks one against the other.
     */
    val pipelineImages: PipelineImages? = null,
    /** Bytes received for this request, observed only for streamed responses. */
    val onReceivedBytes: ((Long) -> Unit)? = null,
    /**
     * The action's thinking mark as the shared core set it (`reduced` on a
     * retry after an answer cut at the output limit, 2026-11-27), relayed
     * unread to its `pipeline_request`.
     */
    val thinking: String? = null,
    /** The shared routing operation; the pipeline supplies its effect tag separately. */
    val routingOperation: String? = null,
    val routingEffect: String? = null,
    val inspectionKind: String? = null,
    /**
     * Filled by the transport while it sends: the thinking it put on the wire
     * and what the answer reported using. Null outside the shared pipeline.
     */
    val sendRecord: ProviderSendRecord? = null,
)

/**
 * One send as its transport saw it, the server's `transport.thinking_sent` and
 * `transport.usage` (`pipeline_provider.py`, I-757/I-762). [thinkingSent] is the
 * core's `thinking_sent` from the request it built, so a send that failed after
 * it was built still names it. [usage] is the core's `usage` reading of the
 * answer (`input_tokens`, `output_tokens`, `cached_input_tokens`); null when no
 * answer came or the answer reported none.
 */
class ProviderSendRecord {
    @Volatile var thinkingSent: JSONObject? = null
    @Volatile var usage: JSONObject? = null
}

/** The core's `usage`: what one answer body reports using, in the dialect's [format]; null when it reports none. */
internal fun providerWireUsage(format: String, body: String): JSONObject? =
    SharedProviderWire.call(JSONObject().put("action", "usage").put("format", format).put("body", body))
        .optJSONObject("usage")

class PipelineImages(val referencesJson: String, val dataUrls: List<String>)

internal data class ModelImage(val bytes: ByteArray, val mimeType: String)

/** The camera's JPEG, sent unchanged. */
internal fun ModelRequest.imagePayload(): ModelImage? = imageJpeg?.let { ModelImage(it, "image/jpeg") }

class ModelProviderHttpException(
    val statusCode: Int,
    message: String,
    /** What the provider said, from [providerRefusal]; empty when it said nothing readable. */
    val refusal: JSONObject = JSONObject(),
    /** The answer's `Retry-After` header, as sent: seconds or an HTTP date. */
    val retryAfter: String? = null,
    /** Bounded raw refusal, for the shared core's retry decision. */
    val retryBody: String = "",
    /** The shared core's failure class, when this answer crossed provider_wire. */
    val failure: String? = null,
    /**
     * The provider's own reason, from [providerHttpFailureMessage] with the
     * keys this send used already hidden; null when the send did not make one.
     */
    val httpMessage: String? = null,
) : IllegalStateException(message) {
    /** The request was over the input budget and sent by itself (I-797); set by [ProviderAdmission]. */
    internal var sentAlone = false
}

private const val HTTP_MESSAGE_CHARS = 1000
private val KEY_LIKE = Regex("""\b(?:sk|key|AIza)[-_A-Za-z0-9*]{6,}""")
private val KEY_QUERY = Regex("""([?&](?:key|api_key|apikey|access_token)=)[^\s&"']+""", RegexOption.IGNORE_CASE)
private val BEARER = Regex("""\b(Bearer|Basic)\s+[-._~+/A-Za-z0-9=]+""", RegexOption.IGNORE_CASE)

/**
 * The provider's own reason for an HTTP refusal, safe to record: the server's
 * `pipeline_provider.http_failure_message` (I-759). A JSON `error.message` is
 * used when there is one, else the body text. The keys this send used,
 * anything shaped like a key, a key in a query and an Authorization value
 * become `***` before the text is cut to 1,000 code points (the core's
 * `chars().take(1000)`, Python's `[:1000]`).
 */
internal fun providerHttpFailureMessage(body: String, secrets: Collection<String> = emptyList()): String {
    var text = body
    val document = try { org.json.JSONTokener(body).nextValue() } catch (_: org.json.JSONException) { null }
    if (document is JSONObject) {
        val message = when (val error = document.opt("error")) {
            is JSONObject -> error.opt("message")
            is String -> error
            else -> document.opt("message")
        }
        if (message is String && message.isNotBlank()) text = message
    }
    for (secret in secrets.filter(String::isNotEmpty).toSet().sortedByDescending(String::length)) {
        text = text.replace(secret, "***")
    }
    text = BEARER.replace(text, "$1 ***")
    text = KEY_QUERY.replace(text, "$1***")
    text = KEY_LIKE.replace(text, "***")
    text = text.trim()
    val count = text.codePointCount(0, text.length)
    return if (count <= HTTP_MESSAGE_CHARS) text else text.substring(0, text.offsetByCodePoints(0, HTTP_MESSAGE_CHARS))
}

/**
 * A provider answered 2xx without the part that carries the answer: no
 * choices, message, candidates or content, or only empty text. The server reads
 * the same answers with `data["choices"][0]["message"]` and a non-empty text
 * check, whose KeyError/IndexError/TypeError it classifies `malformed_payload`.
 */
internal interface ProviderInputUsage { val inputTokens: Long? }

class MalformedProviderResponseException(message: String, override val inputTokens: Long? = null) :
    IllegalStateException(message), ProviderInputUsage

/** A cut-off tool input cannot become a complete pipeline answer. */
/**
 * The shared core read the answer as cut at the output limit. [read] is that
 * answer, relayed back to the core, which names the failure (2026-11-27).
 */
class ProviderOutputLimitException(override val inputTokens: Long? = null, val read: JSONObject? = null) :
    IllegalStateException("Provider output reached its token limit."), ProviderInputUsage

/**
 * The builtin services that need a key, as the server's builtin definitions
 * mark `requires_api_key` (`model_settings.py`). Local Ollama and connections
 * added by hand do not.
 */
internal fun requiresApiKey(providerId: String): Boolean {
    val row = JSONObject().put("kind", "openai_compatible").put("active", true)
        .put("models", org.json.JSONArray().put(JSONObject().put("id", "__key_check__")))
    val providers = JSONObject()
    if (!app.inku.mobile.data.SignInServices.isSignIn(providerId)) providers.put(providerId, row)
    val answer = app.inku.mobile.data.catalogRequest("send_target", JSONObject().put("host", "android")
        .put("operation", "pipeline").put("effect", "generate_normalized_ddl").put("stage", "stage1")
        .put("ref", "$providerId:__key_check__").put("providers", providers)
        .put("keys", JSONObject()).put("user_settings", JSONObject()))
    return answer.optJSONObject("connection")?.optBoolean("requires_api_key") ?: false
}

/** The server's `failure_detail` for a connection whose key is missing. */
internal const val CREDENTIALS_UNAVAILABLE = "credentials_unavailable"

/**
 * The most a provider's 2xx answer may carry: the shared pipeline's
 * `prompt_limits.max_response_bytes`, which the server's transport also reads
 * as its response bound. A larger answer is refused, as the server's
 * "provider response limit exceeded" ValueError is.
 */
internal const val MAX_PROVIDER_RESPONSE_BYTES = 1024 * 1024

/** The server reads a refusal's first 16 KiB to say why (`pipeline_provider.py`). */
internal const val MAX_PROVIDER_ERROR_BYTES = 16_384

internal data class ProviderHttpBody(
    val status: Int,
    val body: String,
    val retryAfter: String?,
)

/**
 * Runs a blocking exchange on [connection] so that cancelling the caller (a
 * stopped drawing, or the per-call `withTimeout`) disconnects the socket and
 * ends the blocked read, as `ChatGptHttp` does. Before, a stop waited for the
 * provider's answer or the read timeout. The read under a disconnected socket
 * throws an IOException; the caller's cancellation is reported instead.
 */
internal suspend fun <T> disconnectingOnCancel(connection: HttpURLConnection, block: () -> T): T = coroutineScope {
    val watcher = launch(start = CoroutineStart.UNDISPATCHED) {
        suspendCancellableCoroutine<Unit> { continuation ->
            continuation.invokeOnCancellation { connection.disconnect() }
        }
    }
    try {
        block()
    } catch (error: Throwable) {
        currentCoroutineContext().ensureActive()
        throw error
    } finally {
        watcher.cancel()
    }
}

/** HTTP framing and bounded I/O stay in the host; the core judges the response. */
internal fun readProviderHttpBody(connection: HttpURLConnection, successLimit: Int = MAX_PROVIDER_RESPONSE_BYTES): ProviderHttpBody {
    val status = connection.responseCode
    val success = status in 200..299
    val limit = if (success) successLimit else MAX_PROVIDER_ERROR_BYTES
    val (bytes, over) = readBounded(if (success) connection.inputStream else connection.errorStream, limit)
    require(!success || !over) { "Remote response was too large." }
    val body = try {
        Charsets.UTF_8.newDecoder().decode(java.nio.ByteBuffer.wrap(bytes)).toString().removePrefix("\uFEFF")
    } catch (error: java.nio.charset.CharacterCodingException) {
        if (success) throw MalformedProviderResponseException("Provider response was not UTF-8.")
        ""
    }
    return ProviderHttpBody(status, body, connection.getHeaderField("Retry-After"))
}

/** Map the core's decision to the host's existing effect and observation types. */
internal fun providerWireModelResponse(
    answer: JSONObject,
    request: ModelRequest,
    http: ProviderHttpBody,
    elapsedMs: Long,
    host: String,
    /** The core's `usage` of the same answer: where the output count comes from. */
    usage: JSONObject? = null,
    /** The key this send used, hidden from a refusal's [ModelProviderHttpException.httpMessage]. */
    secrets: Collection<String> = emptyList(),
): ModelResponse = when (answer.getString("outcome")) {
    "answer" -> ModelResponse(
        text = answer.getString("text"), modelId = request.modelId,
        promptTokens = (answer.opt("input_tokens") as? Number)?.toInt(),
        completionTokens = (usage?.opt("output_tokens") as? Number)?.toInt(),
        outputTruncated = answer.optJSONObject("cut") != null,
        elapsedMs = elapsedMs,
    )
    "cut" -> {
        Log.w("InkuProvider", "provider_output_limit " + JSONObject()
            .put("action", request.pipelineAction).put("model", request.modelId)
            .put("cut", answer.getJSONObject("cut")))
        throw ProviderOutputLimitException((answer.opt("input_tokens") as? Number)?.toLong(), answer)
    }
    "malformed" -> throw MalformedProviderResponseException(answer.getString("detail"), (answer.opt("input_tokens") as? Number)?.toLong())
    "http_error" -> throw ModelProviderHttpException(
        http.status, "HTTP ${http.status} from $host: ${answer.getString("failure")}",
        answer.getJSONObject("refusal"), http.retryAfter, http.body,
        failure = answer.getString("failure"),
        httpMessage = providerHttpFailureMessage(http.body, secrets),
    )
    "refused" -> throw IllegalArgumentException(answer.getString("detail"))
    else -> error("unknown provider wire outcome")
}

/** At most [limit] bytes, and whether the stream held more. */
private fun readBounded(stream: InputStream?, limit: Int): Pair<ByteArray, Boolean> {
    if (stream == null) return ByteArray(0) to false
    stream.use { input ->
        val buffer = ByteArray(limit + 1)
        var size = 0
        while (size < buffer.size) {
            val read = input.read(buffer, size, buffer.size - size)
            if (read < 0) break
            size += read
        }
        return if (size > limit) buffer.copyOf(limit) to true else buffer.copyOf(size) to false
    }
}

/** Diagnostics use the same redacted refusal as the core's HTTP-response action. */
internal fun providerRefusal(body: String): JSONObject = SharedProviderWire.call(JSONObject()
    .put("action", "pipeline_response").put("format", "openai_chat")
    .put("status", 400).put("body", body)).getJSONObject("refusal")

data class ModelResponse(
    val text: String,
    val modelId: String,
    val promptTokens: Int? = null,
    val completionTokens: Int? = null,
    val elapsedMs: Long? = null,
    /** The transport reported an output-token limit rather than a complete answer. */
    val outputTruncated: Boolean = false,
)

data class ModelTool(
    val name: String,
    val description: String,
    val parametersJson: String,
)
