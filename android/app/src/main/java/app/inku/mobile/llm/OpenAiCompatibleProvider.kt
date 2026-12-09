package app.inku.mobile.llm

import java.net.HttpURLConnection
import java.net.URL
import java.util.Base64
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.json.JSONObject
import org.json.JSONArray

/** An OpenAI-compatible connection. The shared core writes and reads its wire format. */
class OpenAiCompatibleProvider(
    override val providerId: String,
    private val baseUrl: String,
    private val apiKey: String?,
    private val openConnection: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection },
) : ModelProvider {
    override suspend fun generate(request: ModelRequest): ModelResponse =
        ProviderWireTransport.generate("openai_compatible", providerId, baseUrl, apiKey, openConnection, request)

    internal companion object {
        /** Used by routing's qualified model identifiers; provider policy stays in core. */
        internal fun modelForRequest(providerId: String, modelId: String): String =
            modelId.removePrefix("$providerId:").ifBlank { modelId }

        /** Inspection seam for focused tests; production sends the returned body string unchanged. */
        internal fun requestBody(providerId: String, request: ModelRequest, baseUrl: String): JSONObject =
            JSONObject(ProviderWireTransport.build("openai_compatible", providerId, baseUrl, request).getString("body"))

        /** Legacy test seam; extraction is delegated to the same core response reader. */
        internal fun answerText(response: JSONObject, toolName: String?): String =
            try { ProviderWireTransport.testAnswer("openai_chat", response) }
            catch (error: JSONException) { throw MalformedProviderResponseException(error.message.orEmpty()) }

        /** Legacy test seam; extraction is delegated to the same core response reader. */
        internal fun responsesAnswerText(response: JSONObject, toolName: String?): String =
            try { ProviderWireTransport.testAnswer("openai_responses", response) }
            catch (error: JSONException) { throw MalformedProviderResponseException(error.message.orEmpty()) }

        /** Legacy test seam for a message already known to contain a tool call. */
        internal fun extractToolArguments(message: JSONObject?, expectedToolName: String?): String? {
            if (message == null || expectedToolName == null || !message.has("tool_calls")) return null
            val response = JSONObject().put("choices", JSONArray().put(JSONObject().put("message", message)))
            return ProviderWireTransport.testAnswer("openai_chat", response)
        }

        /** Diagnostic fields come from the core's cut record. */
        internal fun outputLimitLine(providerId: String, request: ModelRequest, payload: JSONObject,
                                     response: JSONObject): String =
            ProviderWireTransport.outputLimitLine("openai_compatible", providerId, request, payload, response)
    }
}

/** HTTP is local to Android; the request and answer interpretation belong to the core. */
internal object ProviderWireTransport {
    suspend fun estimate(provider: app.inku.mobile.data.db.ProviderSettingEntity, request: ModelRequest,
        limits: JSONObject, openConnection: (URL) -> HttpURLConnection = { it.openConnection() as HttpURLConnection }): Long =
        withContext(Dispatchers.IO) {
            val baseUrl = requireNotNull(provider.baseUrl)
            val kind = provider.kind.replace('-', '_')
            val built = build(kind, provider.providerId, baseUrl, request)
            val input = JSONObject().put("action", "estimate").put("kind", kind).put("tpm", limits.getLong("tpm"))
                .put("body_bytes", built.getString("body").toByteArray(Charsets.UTF_8).size)
            var answer = SharedProviderAdmission.call(input)
            var answerText: String? = null
            if (answer.optString("decision") == "need_count") {
                val count = built.getJSONObject("count_tokens")
                val connection = openConnection(URL(count.getString("url")))
                var sentKey: String? = null
                val result = try { disconnectingOnCancel(connection) {
                    configureRemoteConnection(connection, "POST", null, request.timeoutMs)
                    val headers = built.getJSONObject("headers")
                    headers.keys().forEach { connection.setRequestProperty(it, headers.getString(it)) }
                    val auth = built.getJSONObject("auth")
                    val key = provider.encryptedApiKey?.let(app.inku.mobile.data.AndroidSecretBox::decryptOrPlain)
                        ?.takeIf(String::isNotBlank) ?: auth.getString("missing")
                    sentKey = key
                    connection.setRequestProperty(auth.getString("header"), auth.getString("prefix") + key)
                    connection.doOutput = true
                    connection.outputStream.writer(Charsets.UTF_8).use { it.write(count.getString("body")) }
                    readProviderHttpBody(connection, MAX_PROVIDER_ERROR_BYTES)
                } } finally { connection.disconnect() }
                if (result.status !in 200..299) throw ModelProviderHttpException(result.status,
                    "HTTP ${result.status} from provider", retryAfter = result.retryAfter, retryBody = result.body,
                    httpMessage = providerHttpFailureMessage(result.body, listOfNotNull(sentKey)))
                // Embed the original response so JSON integer/float distinctions survive.
                val prefix = app.inku.mobile.pipeline.CoreIdentityJson.encode(input).removeSuffix("}")
                val raw = "$prefix,\"count_response\":${result.body}}"
                answerText = app.inku.mobile.pipeline.NativePipelineBridge.providerAdmission(raw.toByteArray(Charsets.UTF_8)).toString(Charsets.UTF_8)
                answer = JSONObject(answerText)
            }
            when (answer.optString("decision")) {
                "estimate" -> {
                    val digits = answerText?.let { Regex("\"input_tokens\"\\s*:\\s*(\\d+)").find(it)?.groupValues?.get(1) }
                        ?: answer.get("input_tokens").toString()
                    val value = digits.toBigIntegerOrNull() ?: throw ProviderRateStateException()
                    if (value > java.math.BigInteger.valueOf(Long.MAX_VALUE)) {
                        val preflight = "{\"action\":\"preflight\",\"limits\":${app.inku.mobile.pipeline.CoreIdentityJson.encode(limits)},\"input_tokens\":$digits}"
                        val checked = JSONObject(app.inku.mobile.pipeline.NativePipelineBridge.providerAdmission(preflight.toByteArray(Charsets.UTF_8)).toString(Charsets.UTF_8))
                        if (checked.optString("decision") == "reject") throw ProviderBudgetRejectedException(checked.getString("reason"))
                        throw ProviderRateStateException()
                    }
                    value.toLong()
                }
                "invalid_response" -> throw MalformedProviderResponseException(answer.optString("reason"))
                "reject" -> throw ProviderBudgetRejectedException(answer.optString("reason"))
                else -> throw MalformedProviderResponseException("Invalid token count response")
            }
        }

    fun build(kind: String, providerId: String, baseUrl: String, request: ModelRequest): JSONObject {
        ProviderUrlValidator.validateRemoteBaseUrl(baseUrl)
        val textRequest = request.pipelineAction == null
        val model = OpenAiCompatibleProvider.modelForRequest(providerId, request.modelId)
        val connection = JSONObject()
            .put("id", providerId)
            .put("kind", kind)
            .put("api_profile", "")
            .put("base_url", baseUrl)
        val input = JSONObject()
            .put("action", if (textRequest && kind == "gemini") "text_request_with_count" else if (textRequest) "text_request" else "pipeline_request")
            .put("connection", connection)
            .put("model", model)
            .put("max_tokens", request.maxTokens)
        if (textRequest) {
            val images = JSONArray()
            request.imagePayload()?.let { image ->
                images.put("data:${image.mimeType};base64,${Base64.getEncoder().encodeToString(image.bytes)}")
            }
            input.put("system", request.systemInstruction.orEmpty())
                .put("text", request.prompt)
                .put("images", images)
                .put("temperature", request.temperature)
        } else {
            val tool = requireNotNull(request.tool) { "A pipeline request needs its answer function." }
            // The schema's original member order matters when it has no propertyOrdering.
            // Keep that object raw on the trip to the core.
            val images = request.pipelineImages
            val raw = "{\"action\":\"pipeline_request\",\"connection\":${app.inku.mobile.pipeline.CoreIdentityJson.encode(connection)}," +
                "\"model\":${JSONObject.quote(model)},\"max_tokens\":${request.maxTokens}," +
                "\"prompt\":{\"system\":${JSONObject.quote(request.systemInstruction.orEmpty())}," +
                "\"message\":${JSONObject.quote(request.prompt)}," +
                "\"action_name\":${JSONObject.quote(request.pipelineAction)}," +
                "\"response_schema\":${tool.parametersJson}" +
                (images?.let { ",\"images\":${it.referencesJson}" } ?: "") + "}" +
                (images?.let { ",\"images\":${JSONArray(it.dataUrls)}" } ?: "") +
                (request.thinking?.let { ",\"thinking\":${JSONObject.quote(it)}" } ?: "") + "}"
            return requestAnswer(SharedProviderWire.call(raw))
        }
        return requestAnswer(SharedProviderWire.call(input))
    }

    private fun requestAnswer(built: JSONObject): JSONObject {
        if (built.optString("outcome") == "refused") throw IllegalArgumentException(built.getString("detail"))
        check(built.optString("outcome") == "ok") { "provider wire request outcome missing" }
        return built
    }

    suspend fun generate(kind: String, providerId: String, baseUrl: String, apiKey: String?,
                         openConnection: (URL) -> HttpURLConnection, request: ModelRequest): ModelResponse =
        withContext(Dispatchers.IO) {
            val started = System.currentTimeMillis()
            val built = build(kind, providerId, baseUrl, request)
            // Named before the send, so a send that fails still says what it carried.
            request.sendRecord?.thinkingSent = built.optJSONObject("thinking_sent")
            val url = URL(built.getString("url"))
            val connection = openConnection(url)
            val http = try { disconnectingOnCancel(connection) {
                configureRemoteConnection(connection, "POST", apiKey = null, timeoutMs = request.timeoutMs)
                val headers = built.getJSONObject("headers")
                for (name in headers.keys()) connection.setRequestProperty(name, headers.getString(name))
                val auth = built.getJSONObject("auth")
                val key = apiKey?.takeIf(String::isNotBlank) ?: auth.getString("missing")
                connection.setRequestProperty(auth.getString("header"), auth.getString("prefix") + key)
                connection.doOutput = true
                connection.outputStream.writer(Charsets.UTF_8).use { it.write(built.getString("body")) }
                readProviderHttpBody(connection)
            } } finally {
                connection.disconnect()
            }
            // A cut or malformed answer still used what it reports; a refusal reports nothing
            // (the server reads usage only past `raise_for_status`).
            val usage = if (http.status in 200..299) providerWireUsage(built.getString("format"), http.body) else null
            request.sendRecord?.usage = usage
            val response = SharedProviderWire.call(JSONObject()
                .put("action", if (request.pipelineAction == null) "text_response_with_usage" else "pipeline_response")
                .put("format", built.getString("format"))
                .put("status", http.status)
                .put("body", http.body))
            providerWireModelResponse(response, request, http, System.currentTimeMillis() - started, url.host, usage,
                listOfNotNull(apiKey))
        }

    internal fun testAnswer(format: String, response: JSONObject): String {
        val answer = SharedProviderWire.call(JSONObject().put("action", "pipeline_response")
            .put("format", format).put("status", 200).put("body", response.toString()))
        if (answer.optString("outcome") != "answer") throw JSONException("Provider returned an unexpected answer.")
        return answer.getString("text")
    }

    internal fun outputLimitLine(kind: String, providerId: String, request: ModelRequest,
                                 payload: JSONObject, response: JSONObject): String {
        val answer = SharedProviderWire.call(JSONObject().put("action", "pipeline_response")
            .put("format", if (payload.has("max_output_tokens")) "openai_responses" else "openai_chat")
            .put("status", 200).put("body", response.toString()))
        val fields = JSONObject().put("action", request.pipelineAction).put("provider", providerId)
            .put("model", payload.optString("model"))
            .put("max_tokens", payload.opt("max_output_tokens") ?: payload.opt("max_tokens") ?:
                payload.opt("max_completion_tokens") ?: JSONObject.NULL)
        answer.optJSONObject("cut")?.let { cut ->
            for (key in cut.keys()) fields.put(key, cut.get(key))
        }
        return "provider_output_limit $fields"
    }
}

internal fun configureRemoteConnection(
    connection: HttpURLConnection,
    method: String,
    apiKey: String?,
    timeoutMs: Long? = null,
) {
    connection.requestMethod = method
    // A configured provider URL is the credential boundary. Never replay its
    // Authorization header to an automatic redirect target.
    connection.instanceFollowRedirects = false
    val attemptTimeout = (timeoutMs ?: REMOTE_REQUEST_TIMEOUT_MS.toLong())
        .coerceIn(1L, Int.MAX_VALUE.toLong())
        .toInt()
    connection.connectTimeout = attemptTimeout
    connection.readTimeout = attemptTimeout
    connection.setRequestProperty("Accept", "application/json")
    apiKey?.takeIf { it.isNotBlank() }?.let { connection.setRequestProperty("Authorization", "Bearer $it") }
}

private const val REMOTE_REQUEST_TIMEOUT_MS = 600_000
