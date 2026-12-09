package app.inku.mobile.pipeline

import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import app.inku.mobile.llm.OpenAiCompatibleProvider
import app.inku.mobile.llm.providerHttpFailureMessage
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * I-759: an HTTP refusal carries its status and the provider's own reason,
 * with the keys hidden, to the core's `provider_failed`, as the server's
 * `pipeline_provider.http_failure_message` does.
 */
class ProviderHttpFailureTest {
    @Test
    fun aTextRefusalCarriesItsStatusAndAHiddenMessage() = runBlocking {
        val body = """{"error":{"message":"Bad field. Key $KEY, sk-proj-abcdef123456 and Bearer abc.def-ghi were echoed; ?key=AIzaXYZ1234567 too.","type":"invalid_request_error"}}"""
        val result = perform(provider(400, body))
        assertEquals("provider_failed", result.getString("tag"))
        assertEquals("provider_rejected", result.getString("failure"))
        assertEquals(400, result.getInt("http_status"))
        val message = result.getString("http_message")
        assertTrue(message, message.startsWith("Bad field."))
        for (leaked in listOf(KEY, "sk-proj-abcdef123456", "abc.def-ghi", "AIzaXYZ1234567")) {
            assertFalse(leaked, leaked in message)
        }
        assertEquals("Bad field. Key ***, *** and Bearer *** were echoed; ?key=*** too.", message)
    }

    @Test
    fun aServerErrorWithoutJsonUsesItsBodyCutToOneThousandCodePoints() = runBlocking {
        val result = perform(provider(503, "upstream " + "あ".repeat(2_000)))
        assertEquals(503, result.getInt("http_status"))
        assertEquals("upstream " + "あ".repeat(991), result.getString("http_message"))
    }

    @Test
    fun theMessageHidesAuthorizationQueryKeysAndTheSentKeyAndCountsCodePoints() {
        assertEquals("Authorization: Bearer *** at /v1?key=*** for ***",
            providerHttpFailureMessage("Authorization: Bearer abc.def at /v1?key=plainvalue for $KEY", listOf(KEY)))
        assertEquals("Basic ***", providerHttpFailureMessage("  Basic dXNlcjpwYXNz  "))
        // A character outside the BMP is one, as the core's chars() counts it.
        assertEquals("😀".repeat(1_000), providerHttpFailureMessage("😀".repeat(1_500)))
        assertEquals("plain", providerHttpFailureMessage("""{"error":"plain"}"""))
        assertEquals("top", providerHttpFailureMessage("""{"message":"top"}"""))
        assertEquals("""{"error":{"message":"  "}}""", providerHttpFailureMessage("""{"error":{"message":"  "}}"""))
    }

    @Test
    fun anImageSendCarriesItsStatusOnly() = runBlocking {
        val result = perform(provider(400, """{"error":{"message":"echoed input"}}"""), tag = "write_image_ddl")
        assertEquals(400, result.getInt("http_status"))
        assertFalse(result.has("http_message"))
    }

    @Test
    fun successTransportFailuresAndTimeoutsCarryNoHttpFields() = runBlocking {
        val answer = """{"choices":[{"message":{"tool_calls":[{"function":{"name":"submit_pipeline_response","arguments":"{}"}}]}}]}"""
        val done = perform(provider(200, answer))
        assertEquals("sketch_generated", done.getString("tag"))
        assertFalse(done.has("http_status") || done.has("http_message"))

        for (error in listOf(IOException("down"), SocketTimeoutException("slow"))) {
            val failed = perform(object : ModelProvider {
                override val providerId = "fixture"
                override suspend fun generate(request: ModelRequest): ModelResponse = throw error
            })
            assertEquals("provider_failed", failed.getString("tag"))
            assertFalse(failed.has("http_status") || failed.has("http_message"))
        }

        val late = perform(object : ModelProvider {
            override val providerId = "fixture"
            override suspend fun generate(request: ModelRequest): ModelResponse {
                kotlinx.coroutines.delay(5_000)
                error("not reached")
            }
        }, timeoutMs = "20")
        assertEquals("transport_timeout", late.getString("failure"))
        assertFalse(late.has("http_status"))
    }

    private fun provider(status: Int, body: String) =
        OpenAiCompatibleProvider("nvidia", "https://integrate.api.nvidia.com/v1", KEY) { url -> StatusConnection(url, status, body) }

    private suspend fun perform(provider: ModelProvider, tag: String = "generate_sketch", timeoutMs: String = "5000"): JSONObject {
        val action = JSONObject()
            .put("tag", tag)
            .put("identity", JSONObject().put("action_id", "provider-1").put("attempt", 1).put("request_digest", "digest"))
            .put("timeout_ms", timeoutMs)
            .put("payload", JSONObject().put("prompt", JSONObject()
                .put("action_name", tag).put("system", "system").put("message", "message")
                .put("response_schema", JSONObject().put("type", "object"))))
        return JSONObject(SingleAttemptModelEffectProvider(provider).perform(action.toString(), PipelineModelSelection("stage1", "stage2")))
    }

    private companion object {
        const val KEY = "fixture-secret-value"
    }
}

private class StatusConnection(url: URL, private val status: Int, private val answer: String) : HttpURLConnection(url) {
    private val sent = ByteArrayOutputStream()
    override fun getOutputStream() = sent
    override fun getResponseCode() = status
    override fun getInputStream() = answer.byteInputStream()
    override fun getErrorStream() = answer.byteInputStream()
    override fun connect() = Unit
    override fun disconnect() = Unit
    override fun usingProxy() = false
}
