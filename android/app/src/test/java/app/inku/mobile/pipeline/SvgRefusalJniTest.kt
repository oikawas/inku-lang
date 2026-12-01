package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import java.util.Base64
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SvgRefusalJniTest {
    @Test fun realRefusalRestoresAndRefusesSameLimitAgain() = runBlocking {
        val cases = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/svg-refusal-cases.json").readText()).getJSONArray("cases")
        val request = cases.getJSONObject(0).getJSONObject("request")
        val snapshot = request.getJSONObject("snapshot")
        val state = JSONObject().put("schema", "inku.android-pipeline-execution.v1").put("owner_id", "test")
            .put("snapshot_base64", Base64.getEncoder().encodeToString(snapshot.toString().encodeToByteArray()))
            .put("models", JSONObject().put("stage1_model_id", "model").put("stage2_model_id", "model")
                .put("stage1_max_tokens", 100).put("hole_max_tokens", 100))
            .put("context", JSONObject().put("description", "x")).put("host_context", JSONObject())
            .put("fresh", true).put("send_mark", false).put("events_json", "[]")
        var bytes = state.toString().encodeToByteArray()
        val store = object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) { bytes = stateBytes }
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean { bytes = stateBytes; return true }
            override suspend fun load(ownerId: String, executionId: String) = bytes
        }
        val commit = object : PipelineCommitStore {
            override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String = error("unexpected commit")
        }
        fun host() = SharedPipelineHost(NativePipelineBridge, PipelineProviderEffect { _, _ -> error("unexpected send") }, commit, store,
            readSvgLimitBytes = { 1L })
        val id = snapshot.getString("execution_id")
        val payload = request.getJSONObject("input").getJSONObject("payload")
        val render = PipelineCommand.Render(payload.getJSONObject("options").toString(), payload.getJSONObject("clip").toString())
        val first = host().command("test", id, render)
        assertEquals("svg_output_too_large", first.phaseReason)
        assertEquals(false, first.coreCanCancel)
        assertEquals(true, first.coreCanResume)
        assertEquals(true, first.coreLogClosed)
        assertFalse(first.interruptedSend)
        val fact = JSONObject(bytes.decodeToString()).getJSONObject("svg_refusal")
        assertEquals("final", fact.getString("measured"))
        assertEquals("svg_output_too_large", host().restore("test", id).phaseReason)
        assertEquals("svg_output_too_large", host().command("test", id, render).phaseReason)
    }

    @Test fun sharedCasesPassThroughAndroidBinding() {
        val cases = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/svg-refusal-cases.json").readText()).getJSONArray("cases")
        assertEquals(3, cases.length())
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val request = case.getJSONObject("request")
            if (case.getString("id") == "legacy-name") {
                val response = JSONObject(NativePipelineBridge.pipelineView(request.toString().encodeToByteArray()).decodeToString())
                assertEquals("svg_output_too_large", response.getJSONObject("view").getString("reason"))
                assertEquals("stopped", response.getJSONObject("next").getString("kind"))
                continue
            }
            val snapshot = request.getJSONObject("snapshot")
            val out = NativePipelineBridge.stepSvgLimitedV2(snapshot.toString().encodeToByteArray(),
                request.getJSONObject("input").toString().encodeToByteArray(), request.getLong("max_svg_bytes"))
            val payload = JSONObject(out.jsonBytes.decodeToString()).getJSONObject("payload")
            if (case.getString("id") == "final-too-large") {
                val refusal = payload.getJSONObject("svg_refusal")
                assertEquals("svg_output_too_large", refusal.getString("reason"))
                assertEquals("final", refusal.getString("measured"))
                assertEquals(1, refusal.getInt("limit_bytes"))
                assertFalse(payload.getJSONObject("view").getBoolean("can_cancel"))
                assertTrue(payload.getJSONObject("view").getBoolean("can_resume"))
                assertNull(out.svg)
                assertEquals(0, payload.getJSONObject("result").getJSONArray("events").length())
                assertEquals(snapshot.toString(), payload.getJSONObject("result").getJSONObject("snapshot").toString())
            } else {
                assertTrue(payload.isNull("svg_refusal"))
                assertTrue(out.svg!!.startsWith("<svg"))
                assertEquals("completed", payload.getJSONObject("result").getJSONObject("snapshot").getJSONObject("phase").getString("tag"))
            }
        }
    }
}
