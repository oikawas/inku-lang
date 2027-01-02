package app.inku.mobile.ui.home

import app.inku.mobile.llm.SharedProviderWire
import app.inku.mobile.pipeline.classifyProviderFailure
import app.inku.mobile.pipeline.providerFailureEvent
import java.io.File
import java.io.IOException
import java.net.SocketTimeoutException
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SharedC2FixtureTest {
    private fun fixture(name: String) = JSONObject(File(requireNotNull(System.getProperty("inku.workPackFixtures")), name).readText())

    @Test fun providerFailuresMatchSharedFixtureAndHostEvents() {
        val cases = fixture("provider-failure-cases.json").getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val event = row.getJSONObject("event")
            val expected = row.getJSONObject("expected")
            val answer = SharedProviderWire.call(JSONObject().put("action", "classify_attempt_failure").put("event", event))
            assertEquals(row.getString("name"), expected.getString("outcome"), answer.getString("outcome"))
            if (expected.has("failure")) assertEquals(row.getString("name"), expected.getString("failure"), classifyProviderFailure(event))
        }
        assertEquals("provider_rejected", classifyProviderFailure(providerFailureEvent(IllegalArgumentException())))
        assertEquals("transport_timeout", classifyProviderFailure(providerFailureEvent(SocketTimeoutException())))
        assertEquals("transport_unavailable", classifyProviderFailure(providerFailureEvent(IOException())))
        assertEquals("rate_limited", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderRateLimitWaitException())))
        assertEquals("rate_limited", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderBudgetRejectedException("budget"))))
        assertEquals("transport_unavailable", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderRateStateException())))
        assertEquals("malformed_payload", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderOutputLimitException())))
        assertEquals("semantic_violation", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ChatGptException("test", "semantic_violation", "retry"))))
        assertEquals("rate_limited", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ModelProviderHttpException(429, "test"))))
        assertEquals("schema_violation", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ModelProviderHttpException(400, "test", failure = "schema_violation"))))
    }
}
