package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import java.util.Base64
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class PipelineViewJniTest {
    private val fixture get() = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/pipeline-view-execution.json").readText())
    private fun request(snapshot: JSONObject, facts: JSONObject = JSONObject()) = SavedWorkCore.call(
        JSONObject().put("action", "pipeline_view").put("snapshot", snapshot.toString()).put("host_facts", facts))

    @Test fun technicalPenDirectDdlReachesScoreWithoutProvider() = runBlocking {
        val config = SharedPipelineConfigBuilder(NativePipelineBridge).build(SharedPipelineConfigRequest(
            resolvedLanguage = "en", canvasFormatId = "square", catalogSelectionId = "default", renderSeed = 7L,
        ))
        val states = mutableMapOf<String, ByteArray>()
        val store = object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) { states[executionId] = stateBytes }
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean { states[executionId] = stateBytes; return true }
            override suspend fun load(ownerId: String, executionId: String): ByteArray? = states[executionId]
        }
        val commits = object : PipelineCommitStore {
            override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String {
                val action = JSONObject(actionJson)
                val payload = action.getJSONObject("payload")
                return JSONObject().put("tag", "visible_normalized_ddl_committed").put("identity", action.getJSONObject("identity"))
                    .put("ddl_digest", payload.getString("ddl_digest"))
                    .put("revision", payload.getJSONObject("authority").getJSONObject("next_state").getString("revision"))
                    .put("authority_digest", payload.getString("authority_digest")).toString()
            }
        }
        val host = SharedPipelineHost(NativePipelineBridge, PipelineProviderEffect { _, _ -> error("provider must not be called") }, commits, store)
        val view = host.start(PipelineStartRequest("technical-pen-test", config.configJson,
            PipelineAuthoring.DirectDdl("Draw one blue thin technical pen line at horizontal 0.5, vertical 0.5."),
            PipelineModelSelection("none", "none"), AuthoringContext("")))
        assertEquals(view.eventsJson, "score_ready", view.phaseTag)
        assertTrue(view.deliveryJson ?: "missing delivery", view.deliveryJson?.contains("technical_pen") == true)
        assertTrue(view.deliveryJson ?: "missing delivery", view.deliveryJson?.contains("0.27.0") == true)
    }

    @Test fun pendingSketchDoesNotBecomeFailureDuringOrAfterStep() {
        val config = fixture.getJSONObject("pending_snapshot").getJSONObject("config")
        val start = JSONObject().put("tag", "start").put("version", 1).put("variation_id", "sketch-test")
            .put("authoring_nonce", "sketch-test").put("config", config)
            .put("authority", JSONObject().put("protocol_version", "inku.variation-authority.v1")
                .put("revision", "0").put("origin", "stage1_generated").put("authority", "description_authoritative"))
            .put("authoring", JSONObject().put("tag", "description").put("description", "A crane stands alone")
                .put("auto_catalog", false).put("sketch", JSONObject().put("mode", "on")))
        val envelope = JSONObject().put("protocol", "inku.pipeline").put("version", "1.0.0").put("kind", "input")
            .put("execution_id", "new").put("message_id", "sketch-start").put("sequence", "0").put("payload", start)
        val output = JSONObject(NativePipelineBridge.step(ByteArray(0), envelope.toString().encodeToByteArray()).decodeToString())
        assertEquals(output.toString(), "output", output.getString("kind"))
        val payload = output.getJSONObject("payload")
        val stepSketch = payload.getJSONObject("view").getJSONObject("sketch")
        assertEquals("pending", stepSketch.getString("state")); assertTrue(stepSketch.isNull("text"))
        val snapshot = payload.getJSONObject("result").getJSONObject("snapshot")
        val projected = request(snapshot, JSONObject().put("send_mark", false).put("svg_refusal", false)
            .put("has_rendered", false).put("provider_failure", false)).getJSONObject("view").getJSONObject("sketch")
        val ui = PipelineSketchResult.from(projected)
        assertEquals("pending", ui.state); assertEquals(null, ui.text)
    }

    @Test fun fixtureRequiresFactsAndNeverResendsMarkedRequest() {
        val snapshot = fixture.getJSONObject("pending_snapshot")
        assertEquals("host_facts_required", request(snapshot).getJSONObject("next").getString("kind"))
        val facts = JSONObject().put("svg_refusal", false).put("send_mark", false)
        assertEquals("send", request(snapshot, facts).getJSONObject("next").getString("kind"))
        facts.put("send_mark", true)
        assertEquals("cancel_interrupted_send", request(snapshot, facts).getJSONObject("next").getString("kind"))
        val failed = fixture.getJSONObject("failed_step").getJSONObject("payload")
        val saved = request(failed.getJSONObject("result").getJSONObject("snapshot"),
            JSONObject().put("provider_failure", failed.getJSONObject("view").getJSONObject("provider_observation")))
        assertEquals(failed.getJSONObject("view").toString(), saved.getJSONObject("view").toString())
        assertEquals(failed.getJSONObject("next").toString(), saved.getJSONObject("next").toString())
        assertTrue(failed.getBoolean("render_invalidated"))
    }

    @Test fun sharedStopAndHoleCasesMatch() {
        val rows = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/pipeline-view-cases.json").readText()).getJSONArray("cases")
        for (i in 0 until rows.length()) {
            val row = rows.getJSONObject(i); val reason = row.getJSONObject("phase").getString("reason")
            if (row.has("expected_message_key")) {
                val failure = PipelineProviderFailure("provider_rejected", "image", 1, 10, null)
                val fake = PipelineView("run", "variation", "1", "1", "origin", "authority", "failed", null,
                    null, null, null, null, false, true, "[]", phaseReason = reason, providerFailure = failure,
                    coreMessageKey = row.getString("expected_message_key"), coreShowProviderCause = false)
                val strings = app.inku.mobile.ui.i18n.InkuStringsJa
                val suffix = if (fake.coreMessageKey == "imageDdlFailed") " ${strings.imageProviderRejected}" else ""
                assertEquals(row.getString("id"), "${strings.pipelineNeedsAttention} ${strings.pipelineAttentionReason(reason)}$suffix",
                    app.inku.mobile.ui.pipelineAttentionFromView(fake, strings))
            }
            if (row.has("expected_stage")) {
                val stage = row.getString("expected_stage")
                val failure = PipelineProviderFailure("transport_timeout", stage, 1, 10, null)
                val isImage = row.has("expected_message_key")
                val view = PipelineView("run", "variation", "1", "1", "origin", "authority", "failed", null,
                    null, null, null, null, false, true, "[]", phaseReason = reason, providerFailure = failure,
                    coreStage = stage, coreMessageKey = row.optString("expected_message_key", reason), coreShowProviderCause = !isImage)
                val message = app.inku.mobile.ui.pipelineAttentionFromView(view, app.inku.mobile.ui.i18n.InkuStringsJa)
                assertEquals(row.getString("id"), !isImage, message.contains("モデルの応答が制限時間内に返りませんでした"))
            }
            if (row.has("issues")) {
                val actual = HoleCompletionResult.fromCheck(row.getJSONObject("check"))
                val expected = row.getJSONArray("issues")
                assertEquals(expected.length(), actual.size)
                for (n in actual.indices) assertEquals(expected.getJSONObject(n).getString("source"), actual[n].source)
            }
        }
    }

    @Test fun restoredMarkedSendRequiresCancellationWithoutCallingProvider() = runBlocking {
        val snapshot = fixture.getJSONObject("pending_snapshot")
        val state = JSONObject().put("schema", "inku.android-pipeline-execution.v1").put("owner_id", "test")
            .put("snapshot_base64", Base64.getEncoder().encodeToString(snapshot.toString().encodeToByteArray()))
            .put("models", JSONObject().put("stage1_model_id", "model").put("stage2_model_id", "model")
                .put("stage1_max_tokens", 100).put("hole_max_tokens", 100))
            .put("context", JSONObject().put("description", "x")).put("host_context", JSONObject())
            .put("fresh", true).put("send_mark", true).put("events_json", "[]")
        var bytes = state.toString().encodeToByteArray()
        val store = object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) { bytes = stateBytes }
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean { bytes = stateBytes; return true }
            override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String, expectedState: ByteArray, nextState: ByteArray): Boolean {
                if (!bytes.contentEquals(expectedState)) return false
                bytes = nextState.copyOf(); return true
            }
            override suspend fun load(ownerId: String, executionId: String): ByteArray = bytes
        }
        var calls = 0
        val host = SharedPipelineHost(NativePipelineBridge, PipelineProviderEffect { _, _ -> calls++; error("must not send") },
            object : PipelineCommitStore { override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String = error("must not commit") }, store)
        val view = host.restore("test", snapshot.getString("execution_id"))
        assertTrue(view.interruptedSend)
        assertEquals(0, calls)
        state.put("send_mark", JSONObject.NULL)
        bytes = state.toString().encodeToByteArray()
        val older = SharedPipelineHost(NativePipelineBridge, PipelineProviderEffect { _, _ -> calls++; error("must not send") },
            object : PipelineCommitStore { override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String = error("must not commit") }, store)
        assertTrue(older.restore("test", snapshot.getString("execution_id")).interruptedSend)
        assertEquals(0, calls)
    }

    @Test fun markIsDurableBeforeSendAndSurvivesInterruptedHost() = runBlocking {
        val snapshot = fixture.getJSONObject("pending_snapshot")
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
            override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String, expectedState: ByteArray, nextState: ByteArray): Boolean {
                if (!bytes.contentEquals(expectedState)) return false
                bytes = nextState.copyOf(); return true
            }
            override suspend fun load(ownerId: String, executionId: String): ByteArray = bytes
        }
        var calls = 0
        val provider = PipelineProviderEffect { _, _ ->
            calls++
            assertTrue(JSONObject(bytes.decodeToString()).getBoolean("send_mark"))
            throw IllegalStateException("simulated_interruption")
        }
        val commit = object : PipelineCommitStore { override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String = error("unexpected commit") }
        val first = SharedPipelineHost(NativePipelineBridge, provider, commit, store)
        try { first.restore("test", snapshot.getString("execution_id")); fail("expected interruption") }
        catch (error: IllegalStateException) { assertEquals("simulated_interruption", error.message) }
        val restored = SharedPipelineHost(NativePipelineBridge, provider, commit, store).restore("test", snapshot.getString("execution_id"))
        assertEquals(1, calls)
        assertTrue(restored.interruptedSend)
    }

    @Test fun failedMarkWritePreventsAnySend() = runBlocking {
        val snapshot = fixture.getJSONObject("pending_snapshot")
        val state = JSONObject().put("schema", "inku.android-pipeline-execution.v1").put("owner_id", "test")
            .put("snapshot_base64", Base64.getEncoder().encodeToString(snapshot.toString().encodeToByteArray()))
            .put("models", JSONObject().put("stage1_model_id", "model").put("stage2_model_id", "model")
                .put("stage1_max_tokens", 100).put("hole_max_tokens", 100))
            .put("context", JSONObject().put("description", "x")).put("host_context", JSONObject())
            .put("fresh", true).put("send_mark", false).put("events_json", "[]").toString().encodeToByteArray()
        val store = object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) = error("unexpected")
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray) = false
            override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String, expectedState: ByteArray, nextState: ByteArray) = false
            override suspend fun load(ownerId: String, executionId: String): ByteArray = state
        }
        var calls = 0
        val host = SharedPipelineHost(NativePipelineBridge, PipelineProviderEffect { _, _ -> calls++; error("must not send") },
            object : PipelineCommitStore { override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String = error("must not commit") }, store)
        host.restore("test", snapshot.getString("execution_id"))
        assertEquals(0, calls)
    }
}
