package app.inku.mobile.pipeline

import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.data.DdlSource
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.ManagedHistoryRead
import app.inku.mobile.data.db.LineageNodeEntity
import app.inku.mobile.data.lineage.LineageDeclaration
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.render.SvgRenderer
import app.inku.mobile.render.RenderResult
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.InkuViewModel
import app.inku.mobile.ui.beginDescriptionDrawing
import app.inku.mobile.ui.descriptionDrawingParent
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.Job
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.fail
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.Before

class SharedPipelineHostTest {
    @Before fun installCanvasRegistry() = app.inku.mobile.data.model.installCanvasRegistryForJvmTest()

    @Test fun savedReplayRefusesMissingOrUnknownCanvasWithoutUsingFallback() = runBlocking {
        val score = """{"version":"0.1.0","canvas":{"aspect":"square"},"instructions":[]}"""
        val parent = HistoryItemEntity(
            id = "parent", createdAt = 1, updatedAt = 1, originalInput = "", normalizedDdl = null,
            scoreJson = score, displaySvg = "<svg/>", stage1Model = null, stage2Model = null,
            renderMetadataJson = "{}", renderHash = null, renderHashShort = "", colorCatalogId = null,
            canvasAspect = null, starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
        )
        for (aspect in listOf(null, "unknown-format")) {
            val stored = ManagedHistoryRead(parent.copy(canvasAspect = aspect), "legacy_unknown")
            try {
                androidPipeline(ScriptedBinding(), readHistory = { stored })
                    .renderFromScore(score, describe("").copy(parentHistoryId = parent.id))
                fail("invalid recorded canvas must not fall back to the Score")
            } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
                assertEquals("unknown_canvas_format", failure.detail)
                assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.renderInvalidCanvas, failure.message)
            }
        }
    }

    @Test fun d3bExistingRenderHashMatchesSharedCases() {
        val cases = JSONObject(app.inku.mobile.data.db.productFile("persistence/fixtures/d3b-render-hash-cases.json").readText()).getJSONArray("cases")
        val method = AndroidWorkPipeline::class.java.getDeclaredMethod("renderHash", JSONObject::class.java, JSONObject::class.java, String::class.java)
        method.isAccessible = true
        val pipeline = androidPipeline(ScriptedBinding())
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i); val performance = row.getJSONObject("performance")
            val options = performance.getJSONObject("options"); val catalog = options.getString("catalog_id")
            val metadata = JSONObject(performance.getJSONObject("metadata").toString())
                .put("render_seed", options.get("render_seed")).put("render_wild", options.getBoolean("wild"))
                .put("render_color_catalog_id", catalog)
            assertEquals(row.getString("id"), row.getString("expected"),
                method.invoke(pipeline, performance.getJSONObject("score"), metadata, catalog))
        }
    }
    @Test fun cleanupKeepsStartingAndRunningChildAndItsParent() = runBlocking {
        val starting = CompletableDeferred<Unit>()
        val register = CompletableDeferred<Unit>()
        val driving = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        val memory = MemoryExecutionStore()
        val executions = object : PipelineExecutionStore by memory {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
                starting.complete(Unit)
                register.await()
                memory.create(ownerId, executionId, variationId, sequence, stateBytes)
            }
        }
        val provider = object : PipelineProviderEffect {
            override suspend fun perform(actionJson: String, models: PipelineModelSelection): String {
                driving.complete(Unit)
                finish.await()
                error("test provider stopped")
            }
        }
        val host = host(ScriptedBinding(), provider, RecordingCommitStore(), executions)
        val job = async { runCatching { host.start(startRequest(PipelineAuthoring.Description("mist", false)).copy(
            context = AuthoringContext("mist", parentVariationId = "parent"))) } }
        starting.await()
        val cleanup = async { host.withIdleVariation(OWNER, "parent", { it }) { "removed" } }
        yield()
        assertFalse("cleanup waits while the start holds the gate", cleanup.isCompleted)
        register.complete(Unit)
        driving.await()
        assertEquals("parent_of_running", withTimeout(5000) { cleanup.await() })
        assertEquals("parent_of_running", host.withIdleVariation(OWNER, "parent", { it }) { "removed" })
        assertEquals("busy", host.withIdleVariation(OWNER, "variation", { it }) { "removed" })
        finish.complete(Unit)
        job.await()
        Unit
    }

    @Test fun cleanupGateReleasesWaitingCommandAndSessionFinally() = runBlocking {
        val driving = CompletableDeferred<Unit>()
        val finish = CompletableDeferred<Unit>()
        val entered = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        val delegate = RecordingEffectProvider()
        val provider = object : PipelineProviderEffect {
            override suspend fun perform(actionJson: String, models: PipelineModelSelection): String {
                driving.complete(Unit)
                finish.await()
                return delegate.perform(actionJson, models)
            }
        }
        val host = host(ScriptedBinding(), provider, RecordingCommitStore(), MemoryExecutionStore())
        val running = async { host.start(startRequest(PipelineAuthoring.Description("mist", false))) }
        driving.await()
        val cleanup = async { host.withIdleVariation(OWNER, "unrelated", { it }) {
            entered.complete(Unit); release.await(); "done"
        } }
        entered.await()
        val command = async { host.cancel(OWNER, EXECUTION_ID) }
        finish.complete(Unit)
        repeat(3) { yield() }
        assertFalse("session command waits for cleanup", command.isCompleted)
        release.complete(Unit)
        assertEquals("done", withTimeout(5000) { cleanup.await() })
        withTimeout(5000) { command.await(); running.await() }
        Unit
    }
    @Test
    fun approvalProposalProjectsUnreadWordsInOrderAndDefaultsToEmpty() = runBlocking {
        suspend fun proposal(unread: JSONArray?): PipelinePatchProposal {
            val binding = ScriptedBinding().apply { unreadWordsNotKept = unread }
            return requireNotNull(host(binding, RecordingEffectProvider(), RecordingCommitStore(), MemoryExecutionStore())
                .start(startRequest(PipelineAuthoring.Description("mist", false))).patchProposal)
        }
        val unread = JSONArray()
            .put(JSONObject().put("hole_id", "first").put("words", JSONArray().put(" 霞 ").put("雨")))
            .put(JSONObject().put("hole_id", "second").put("words", JSONArray().put("fog")))
        assertEquals(listOf(" 霞 ", "雨", "fog"), proposal(unread).unreadWordsNotKept)
        assertTrue(proposal(null).unreadWordsNotKept.isEmpty())
    }

    @Test
    fun descriptionRouteFieldsAreOnlySentForReadAndDraw() = runBlocking {
        val binding = ScriptedBinding(uniqueExecutions = true)
        val host = host(binding, RecordingEffectProvider(), RecordingCommitStore(), MemoryExecutionStore())
        host.start(startRequest(PipelineAuthoring.Description("mist", false)))
        val old = binding.inputs.first().getJSONObject("authoring")
        assertEquals(JSONObject().put("tag", "description").put("description", "mist")
            .put("auto_catalog", false).put("sketch", PipelineSketchRequest.Off.toJson()).toString(), old.toString())
        assertFalse(old.has("route"))
        assertFalse(old.has("source_labels"))
        assertFalse(old.has("composition"))
        host.start(startRequest(PipelineAuthoring.Description("mist", false, PipelineSketchRequest.On,
            "read_and_draw", "[\"source\"]", "{\"mode\":\"on\"}")))
        val next = binding.inputs.last { it.optString("tag") == "start" }.getJSONObject("authoring")
        assertEquals("read_and_draw", next.getString("route"))
        assertEquals("source", next.getJSONArray("source_labels").getString(0))
        assertEquals("on", next.getJSONObject("composition").getString("mode"))
    }

    @Test
    fun descriptionRedrawKeepsItsSavedParentAfterOnePrecommitStop() = descriptionRedrawAfterStops(true, 1)

    @Test
    fun descriptionRedrawKeepsItsSavedParentAfterRepeatedPrecommitStops() = descriptionRedrawAfterStops(true, 2)

    @Test
    fun descriptionRedrawWithoutAParentRemainsARootAfterAPrecommitStop() = descriptionRedrawAfterStops(false, 1)

    @Test
    fun descriptionRedrawParentDoesNotSurviveSaveDetachOrAnotherDrawingOperation() {
        val parent = HistoryItemEntity(
            id = "saved-parent", createdAt = 1, updatedAt = 2, originalInput = "old mist",
            normalizedDdl = "place one circle.", scoreJson = "{}", displaySvg = "<svg/>",
            stage1Model = "fixture:model", stage2Model = "fixture:model", renderMetadataJson = "{}",
            renderHash = "hash", renderHashShort = "0000", colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null, lineageNodeId = "saved-parent-node",
        )
        val stopped = InkuUiState(selectedHistory = parent).beginDescriptionDrawing().copy(isDrawing = false)
        assertEquals(parent, stopped.descriptionDrawingParent)
        assertEquals("newly-saved", stopped.copy(selectedHistory = parent.copy(id = "newly-saved")).descriptionDrawingParent?.id)
        assertNull(stopped.copy(lineageDetached = true).descriptionDrawingParent)
        val state = MutableStateFlow(stopped)
        val viewModel = unconstructedViewModel(state)
        val saved = InkuViewModel::class.java.getDeclaredMethod("descriptionPerformanceSaved", Long::class.javaPrimitiveType)
            .apply { isAccessible = true }
        saved.invoke(viewModel, -1L)
        assertEquals("a stale run cannot clear a newer run's parent", parent, state.value.descriptionDrawingParent)
        saved.invoke(viewModel, 0L)
        assertNull("the first successful save ends retention", state.value.descriptionDrawingParent)
        state.value = stopped
        viewModel.detachLineage()
        assertNull(state.value.pendingDescriptionParent)
        assertNull(state.value.descriptionDrawingParent)
        state.value = stopped
        InkuViewModel::class.java.getDeclaredMethod("beginDrawingRun", Boolean::class.javaPrimitiveType)
            .apply { isAccessible = true }.invoke(viewModel, false)
        assertNull("another drawing operation cannot inherit the pending description parent", state.value.pendingDescriptionParent)
    }

    /** Exercise the UI start/stop boundary without constructing the application or opening SQLite. */
    private fun descriptionRedrawAfterStops(hasSavedParent: Boolean, stopCount: Int) = runBlocking {
        val binding = ScriptedBinding(uniqueExecutions = true).apply { holeDelivers = true }
        val memoryExecutions = MemoryExecutionStore()
        var latestExecutionId: String? = null
        val executions = object : PipelineExecutionStore by memoryExecutions {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
                latestExecutionId = executionId
                memoryExecutions.create(ownerId, executionId, variationId, sequence, stateBytes)
            }
        }
        val recording = RecordingCommitStore()
        val contexts = mutableListOf<AuthoringContext>()
        val commits = object : PipelineCommitStore {
            override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String {
                contexts += context
                return recording.commit(ownerId, actionJson, createIfMissing, context)
            }
        }
        val entered = Channel<Unit>(Channel.UNLIMITED)
        var stage1Calls = 0
        val provider = object : ModelProvider {
            override val providerId = "fixture-only"
            override suspend fun generate(request: ModelRequest): ModelResponse {
                if (request.pipelineAction == "generate_normalized_ddl" && ++stage1Calls <= stopCount) {
                    entered.send(Unit)
                    awaitCancellation()
                }
                return ModelResponse("{}", request.modelId)
            }
        }
        val parent = HistoryItemEntity(
            id = "saved-parent", createdAt = 1, updatedAt = 2, originalInput = "old mist",
            normalizedDdl = "place one circle.", scoreJson = "{}", displaySvg = "<svg/>",
            stage1Model = "fixture:model", stage2Model = "fixture:model", renderMetadataJson = "{}",
            renderHash = "hash", renderHashShort = "0000", colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null, lineageNodeId = "saved-parent-node",
        )
        val config = SharedPipelineConfigBuilder(binding).build(
            SharedPipelineConfigRequest("en", "square", "default", renderSeed = 7L, plugins = PluginInstallation.bundled(false)),
        )
        val forkContext = JSONObject()
            .put("config", JSONObject(config.configJson))
            .put("host", JSONObject()
                .put("color_maps", JSONObject().put("default", JSONObject(config.renderColorMaps.getValue("default"))))
                .put("macro_catalog", JSONObject().put("diagnostics", JSONArray()))
                .put("host_options", JSONObject().put("render_seed", "7")))
            .put("document", JSONObject().put("macro_locks", JSONArray()))
        val safeResults = mutableListOf<PaintResult>()
        val pipeline = AndroidWorkPipeline(
            binding = binding, modelProvider = provider, commitStore = commits, executionStore = executions,
            readHistory = { id ->
                check(id == parent.id)
                ManagedHistoryRead(parent, "description_authoritative", variationId = "saved-parent-variation", forkContextJson = forkContext.toString())
            },
            legacyRenderer = object : SvgRenderer {
                override fun render(request: RenderRequest): RenderResult = error("legacy renderer must not run")
            },
            plugins = { PluginInstallation.bundled(false) },
            saveSafePerformance = { safeResults += it },
        )
        fun request(parentId: String?) = PaintRequest(
            description = "new mist", originalText = "new mist", stage1Model = "fixture:model", stage2Model = "fixture:model",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderSeed = 7, instructionLang = "en", parentHistoryId = parentId,
        )
        val state = MutableStateFlow(InkuUiState(prompt = "new mist", selectedHistory = parent.takeIf { hasSavedParent }))
        val viewModel = unconstructedViewModel(state)
        val stoppedParents = mutableListOf<String?>()
        val stoppedVariations = mutableListOf<String>()
        repeat(stopCount) {
            val source = state.value
            val savedParentId = source.descriptionDrawingParent?.id
            state.value = source.beginDescriptionDrawing()
            val drawing = async { pipeline.paint(request(savedParentId)) }
            InkuViewModel::class.java.getDeclaredField("drawingJob").apply { isAccessible = true }.set(viewModel, drawing as Job)
            withTimeout(5_000) { entered.receive() }
            assertTrue("no commit before each stop", contexts.isEmpty())
            assertTrue("no saved performance before each stop", safeResults.isEmpty())
            viewModel.stopDrawing()
            withTimeout(5_000) { drawing.join() }
            assertTrue(drawing.isCancelled)
            assertFalse(state.value.isDrawing)
            assertNull("a stopped run is not a displayed saved work", state.value.selectedHistory)
            val stopped = pipeline.view(requireNotNull(latestExecutionId))
            assertEquals("cancelled", stopped.phaseTag)
            stoppedVariations += stopped.variationId
            val stored = JSONObject(executions.load(AndroidWorkPipeline.OWNER_ID, stopped.executionId)!!.toString(Charsets.UTF_8))
            stoppedParents += stored.getJSONObject("context").optString("parent_variation_id").takeIf(String::isNotEmpty)
        }
        val source = state.value
        val declaration = InkuViewModel::class.java.getDeclaredMethod("describeLineage", InkuUiState::class.java)
            .apply { isAccessible = true }.invoke(viewModel, source) as LineageDeclaration
        val nextParentId = source.descriptionDrawingParent?.id
        state.value = source.beginDescriptionDrawing()
        val interaction = runCatching { pipeline.paint(request(nextParentId)) }.exceptionOrNull()
        assertTrue("the scripted core reached approval after its first commit", interaction is PipelineInteractionRequired)
        val awaiting = (interaction as PipelineInteractionRequired).view
        assertFalse(stoppedVariations.contains(awaiting.variationId))
        assertEquals(1, contexts.size)
        assertTrue("the first committed work can be performed and saved", safeResults.isNotEmpty())
        val finished = pipeline.approvePatch(awaiting.executionId, awaiting.revision, awaiting.patchProposal!!.proposalDigest)
        assertEquals("completed", finished.pipelineView!!.phaseTag)
        val parentNode = parent.takeIf { hasSavedParent }?.let {
            LineageNodeEntity(id = it.lineageNodeId!!, historyId = it.id, state = "active", descriptionHash = "parent-description",
                renderHash = "hash", at = 1, rootNodeId = it.lineageNodeId)
        }
        val write = LineagePlanner.plan(
            nodeId = "redrawn-node", edgeId = "redrawn-edge", historyId = "redrawn-history", at = 3,
            descriptionHash = "description", renderHash = finished.renderHash, historyVisibility = null,
            declaration = declaration, parentNode = parentNode,
        )
        println("DESCRIPTION_REDRAW " + JSONObject()
            .put("saved_parent", hasSavedParent).put("stop_count", stopCount)
            .put("stopped_parent_variations", JSONArray(stoppedParents.map { it ?: JSONObject.NULL }))
            .put("commits_before_redraw", 0).put("redraw_parent_history_id", nextParentId ?: JSONObject.NULL)
            .put("redraw_parent_variation_id", contexts.first().parentVariationId ?: JSONObject.NULL)
            .put("redraw_phase", finished.pipelineView.phaseTag)
            .put("lineage_parent_node_id", write.edge?.parentNodeId ?: JSONObject.NULL)
            .put("lineage_root_node_id", write.node.rootNodeId)
            .put("fake_stage1_calls", stage1Calls).put("llm_calls", 0).put("real_db_writes", 0))
        val expectedVariationParent = "saved-parent-variation".takeIf { hasSavedParent }
        assertEquals("the next run must keep the saved history", parent.id.takeIf { hasSavedParent }, nextParentId)
        assertEquals(List(stopCount) { expectedVariationParent }, stoppedParents)
        assertTrue(contexts.all { it.parentVariationId == expectedVariationParent && it.parentLegacyHistoryId == null })
        assertTrue(contexts.none { stoppedVariations.contains(it.parentVariationId) })
        assertEquals(if (hasSavedParent) "description_fork" else "new", contexts.first().derivationKind)
        assertEquals(parent.lineageNodeId.takeIf { hasSavedParent }, write.edge?.parentNodeId)
        assertEquals(if (hasSavedParent) parent.lineageNodeId else "redrawn-node", write.node.rootNodeId)
        assertEquals(nextParentId.orEmpty(), JSONObject(finished.renderMetadataJson).optString("parent_history_id"))
    }

    private fun unconstructedViewModel(state: MutableStateFlow<InkuUiState>): InkuViewModel {
        val unsafeType = Class.forName("sun.misc.Unsafe")
        val unsafe = unsafeType.getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null)
        val viewModel = unsafeType.getMethod("allocateInstance", Class::class.java).invoke(unsafe, InkuViewModel::class.java) as InkuViewModel
        InkuViewModel::class.java.getDeclaredField("localState").apply { isAccessible = true }.set(viewModel, state)
        return viewModel
    }

    @Test
    fun svgLimitRefusalPersistsWithoutStaleSuccessAndRerenderReadsCurrentAllowance() = runBlocking {
        val scripted = ScriptedBinding()
        var limit = app.inku.mobile.render.SvgOutputLimit.BYTES_PER_MIB
        val boundarySvg = "<svg>" + "あ".repeat(349521) + "ab</svg>"
        assertEquals(limit, boundarySvg.toByteArray(Charsets.UTF_8).size.toLong())
        var svg = boundarySvg
        val allowances = mutableListOf<Long>()
        val binding = object : SharedPipelineBinding by scripted {
            override fun stepSvgLimitedV2(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput {
                allowances += maxSvgBytes
                val output = JSONObject(scripted.step(snapshotBytes, inputEnvelopeBytes).toString(Charsets.UTF_8))
                val rendered = output.getJSONObject("payload").getJSONObject("result").optJSONObject("rendered")
                if (rendered != null && svg.toByteArray().size > maxSvgBytes) {
                    val result = output.getJSONObject("payload").getJSONObject("result")
                    result.put("snapshot", JSONObject(snapshotBytes.decodeToString())).put("events", JSONArray()).remove("rendered")
                    output.getJSONObject("payload").put("svg_refusal", JSONObject().put("reason", "svg_output_too_large")
                        .put("limit_bytes", maxSvgBytes).put("measured", "final"))
                    return NativeSvgOutput(output.toString().encodeToByteArray(), null)
                }
                rendered?.put("svg", "")
                return NativeSvgOutput(output.toString().encodeToByteArray(), if (rendered != null) svg else null)
            }
        }
        val executions = MemoryExecutionStore()
        val commits = RecordingCommitStore()
        val provider = RecordingEffectProvider()
        val render = PipelineCommand.Render("{}", "{}")
        var safeSaves = 0
        fun newHost() = SharedPipelineHost(binding, provider, commits, executions, readSvgLimitBytes = { limit },
            safePerformance = object : SafePerformancePort {
                override fun renderCommand(view: PipelineView) = render
                override suspend fun save(view: PipelineView) { safeSaves += 1 }
            })
        val host = newHost()
        val ready = host.start(startRequest(PipelineAuthoring.DirectDdl("place one circle.")))
        val success = host.command(OWNER, ready.executionId, render)
        assertEquals(boundarySvg, JSONObject(success.renderedJson!!).getString("svg"))
        val beforeRefusal = host.snapshotJson(OWNER, ready.executionId)
        svg += "!"
        val refused = host.command(OWNER, ready.executionId, render)
        assertEquals("failed", refused.phaseTag)
        assertEquals("svg_output_too_large", refused.phaseReason)
        assertTrue(refused.terminal)
        assertFalse(refused.busy)
        assertEquals(false, refused.coreCanCancel)
        assertEquals(true, refused.coreCanResume)
        assertEquals(true, refused.coreLogClosed)
        assertFalse("the interrupted-send cancel button is not shown", refused.interruptedSend)
        val display = app.inku.mobile.ui.pipelineStatusPresentation(InkuUiState(pipelineView = refused), app.inku.mobile.ui.i18n.InkuStringsJa)
        assertTrue(display.canResume)
        assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.svgOutputTooLarge(1), display.attentionText)
        assertNull(refused.renderedJson)
        assertEquals(1, refused.svgOutputLimitMiB)
        assertEquals(0, safeSaves)
        val stored = JSONObject(executions.load(OWNER, ready.executionId)!!.toString(Charsets.UTF_8))
        assertEquals("svg_output_too_large", stored.getJSONObject("svg_refusal").getString("reason"))
        assertEquals("final", stored.getJSONObject("svg_refusal").getString("measured"))
        assertEquals(beforeRefusal, newHost().snapshotJson(OWNER, ready.executionId))
        assertFalse(stored.has("rendered_json"))
        val calls = allowances.size
        val restored = newHost().restore(OWNER, ready.executionId)
        assertEquals("failed", restored.phaseTag)
        assertEquals(1, restored.svgOutputLimitMiB)
        assertNull(restored.renderedJson)
        assertEquals(calls, allowances.size)
        executions.useLegacySvgFailure(OWNER, ready.executionId)
        assertEquals("svg_output_too_large", newHost().restore(OWNER, ready.executionId).phaseReason)
        val refusedAgain = newHost().command(OWNER, ready.executionId, render)
        assertEquals("svg_output_too_large", refusedAgain.phaseReason)
        assertEquals(false, refusedAgain.coreCanCancel)
        assertFalse(refusedAgain.interruptedSend)
        limit *= 2
        assertEquals(1, newHost().restore(OWNER, ready.executionId).svgOutputLimitMiB)
        assertTrue(app.inku.mobile.ui.pipelineAttentionText("svg_output_too_large", null,
            app.inku.mobile.ui.i18n.InkuStringsEn, 1).contains("1 MiB"))
        val retried = newHost().command(OWNER, ready.executionId, render)
        assertEquals("completed", retried.phaseTag)
        assertEquals(svg, JSONObject(retried.renderedJson!!).getString("svg"))
        assertEquals(limit, allowances.last())
        assertEquals(0, safeSaves)
        assertEquals(CONFIG.toString(), JSONObject(newHost().snapshotJson(OWNER, ready.executionId)).getJSONObject("config").toString())
        assertFalse(JSONObject(executions.load(OWNER, ready.executionId)!!.toString(Charsets.UTF_8)).has("svg_refusal"))

        val exportAllowances = mutableListOf<Long>()
        var exportError: String? = null
        val exportBinding = object : SharedPipelineBinding by ScriptedBinding() {
            override fun renderSavedSvgLimited(inputBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput {
                exportAllowances += maxSvgBytes
                val error = exportError ?: if (maxSvgBytes < svg.toByteArray().size) "svg_output_too_large" else null
                if (error != null) return NativeSvgOutput(
                    JSONObject().put("error", error).put("limit_bytes", maxSvgBytes).put("measured", "final")
                        .put("message", "core refused").toString().encodeToByteArray(), null,
                )
                return NativeSvgOutput("""{"svg":"","metadata":{}}""".encodeToByteArray(), svg)
            }
        }
        val pipeline = androidPipeline(exportBinding, readSvgLimitBytes = { app.inku.mobile.render.SvgOutputLimit.BYTES_PER_MIB })
        val work = pipeline.composeFromDdl("place one circle.", describe(""))
        assertEquals(svg, pipeline.renderExportSvg(work.scoreJson, describe(""), "editable"))
        assertEquals(app.inku.mobile.render.SvgOutputLimit.CONSUMER_BYTES, exportAllowances.last())
        try {
            pipeline.renderFromScore(work.scoreJson, describe(""))
            fail("a fresh replay still uses the current generation allowance")
        } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
            assertEquals("svg_output_too_large", failure.detail)
        }
        assertEquals(app.inku.mobile.render.SvgOutputLimit.BYTES_PER_MIB, exportAllowances.last())
        for (code in listOf("svg_output_too_large", "output_too_large")) {
            exportError = code
            try {
                pipeline.renderExportSvg(work.scoreJson, describe(""), "editable")
                fail("a saved render refusal must come from core")
            } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
                assertNull(failure.detail)
                assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.savedRenderRefused("output_too_large"), failure.message)
            }
        }
    }

    @Test
    fun svgLimitSettingsAcceptOnlyIntegerMiBAndDefaultSafely() {
        val policy = app.inku.mobile.render.SvgOutputLimit
        assertEquals(12, policy.storedMiB(null))
        assertEquals(1, policy.parseMiB("1"))
        assertEquals(32, policy.parseMiB("32"))
        listOf("0", "33", "12.0", "", "-1", "NaN").forEach { assertNull(policy.parseMiB(it)) }
        assertEquals(32, policy.storedMiB("""{"value":33554432}"""))
        listOf("{}", "broken", """{"value":33554433}""", """{"value":12582912.0}""", """{"value":"12582912"}""")
            .forEach { assertEquals(12, policy.storedMiB(it)) }
    }

    @Test
    fun maxSizeSvgJsonPassesThroughHost() = runBlocking {
        val scripted = ScriptedBinding()
        val wire = object : SharedPipelineBinding by scripted {
            override fun savedWork(inputBytes: ByteArray): ByteArray {
                val req = JSONObject(inputBytes.decodeToString())
                val snapshot = if (req.isNull("snapshot")) ByteArray(0) else req.getString("snapshot").encodeToByteArray()
                val envelope = JSONObject(scripted.step(snapshot, req.getString("input").encodeToByteArray()).decodeToString())
                val rendered = envelope.getJSONObject("payload").getJSONObject("result").optJSONObject("rendered")
                val svg = if (rendered != null) "<svg>" + "x".repeat(32 * 1024 * 1024 - 11) + "</svg>" else null
                return JSONObject().put("outcome", "ok").put("envelope", envelope).put("svg", svg ?: JSONObject.NULL)
                    .toString().encodeToByteArray()
            }
            override fun stepSvgLimitedV2(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput {
                return super<SharedPipelineBinding>.stepSvgLimitedV2(snapshotBytes, inputEnvelopeBytes, maxSvgBytes)
            }
        }
        val store = MemoryExecutionStore()
        val h = host(wire, RecordingEffectProvider(), RecordingCommitStore(), store)
        val ready = h.start(startRequest(PipelineAuthoring.DirectDdl("place one circle.")))
        val result = h.command(OWNER, ready.executionId, PipelineCommand.Render("{}", "{}"))
        assertEquals(32 * 1024 * 1024, JSONObject(result.renderedJson!!).getString("svg").length)
    }

    @Test
    fun completionRecordSurvivesSavedWorkForkAndExecutionForkButNotANewImportedRun() = runBlocking {
        val record = JSONObject("""{"schema":"inku.completion-ranges.v1","ranges":[{"words":"右下","horizontal":["2/3","1"],"vertical":["2/3","1"],"sentence":"\uFFFCに、赤い円。"}]}""")
        val binding = ScriptedBinding(uniqueExecutions = true).apply { completionRecord = record }
        val source = "右下（横2/3〜1、縦2/3〜1）に、赤い円。"
        val initial = androidPipeline(binding).composeFromDdl(source, describe(""))
        assertFalse(JSONObject(initial.renderMetadataJson).has("completion_ranges"))
        val link = initial.managedHistoryLink!!
        assertEquals(record.toString(), JSONObject(link.snapshotJson).getJSONObject("completion_ranges").toString())
        val hostContext = JSONObject(link.contextJson)
        val fixture = JSONObject(app.inku.mobile.data.db.productFile("persistence/fixtures/saved-context/derive-records.request.json").readText())
        val savedContext = JSONObject(fixture.getString("parent")).put("host", hostContext)
            .put("completion_ranges", record)
        savedContext.getJSONObject("config").getJSONObject("compiler").getJSONObject("host").put("resolved_catalog_id", "default")
        val parent = HistoryItemEntity(
            id = "parent", createdAt = 1, updatedAt = 2, originalInput = "", normalizedDdl = source,
            scoreJson = initial.scoreJson, displaySvg = initial.displaySvg, stage1Model = null, stage2Model = null,
            renderMetadataJson = initial.renderMetadataJson, renderHash = "hash", renderHashShort = "0000",
            colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false,
            elapsedMs = null, tokenMetadataJson = null,
        )
        val saved = ManagedHistoryRead(parent, "ddl_authoritative", variationId = link.variationId, forkContextJson = savedContext.toString())
        val replayBinding = object : SharedPipelineBinding by binding {
            override fun renderSaved(inputBytes: ByteArray) =
                """{"svg":"<svg/>","metadata":{}}""".encodeToByteArray()
            override fun renderSavedSvgLimited(inputBytes: ByteArray, maxSvgBytes: Long) =
                NativeSvgOutput(renderSaved(inputBytes), null)
        }
        val replay = androidPipeline(replayBinding) { saved }
            .renderFromScore(initial.scoreJson, describe("").copy(parentHistoryId = "parent"))
        assertFalse(JSONObject(replay.renderMetadataJson).has("completion_ranges"))
        assertNotNull(replay.managedHistoryReplay)
        val safe = mutableListOf<PaintResult>()
        val safeBinding = ScriptedBinding().apply { completionRecord = record; holeDelivers = true }
        val waiting = runCatching { answeringPipeline(safeBinding) { safe += it }.paint(describe("a circle")) }.exceptionOrNull()
        assertTrue(waiting is PipelineInteractionRequired)
        assertFalse(JSONObject(safe.single().renderMetadataJson).has("completion_ranges"))
        binding.completionRecord = null
        val pipeline = androidPipeline(binding) { saved }
        pipeline.completionRangeStates(source, null, "parent")
        assertEquals(record.toString(), binding.completionStatesRequests.single().getJSONObject("completion_ranges").toString())
        assertEquals(savedContext.getJSONObject("config").toString(), binding.completionStatesRequests.single().getJSONObject("config").toString())
        val fork = pipeline.composeFromDdl(source, describe("").copy(parentHistoryId = "parent"))
        assertEquals(record.toString(), binding.inputs.last { it.optString("tag") == "start" }
            .getJSONObject("authoring").getJSONObject("completion_ranges").toString())
        assertFalse(JSONObject(fork.renderMetadataJson).has("completion_ranges"))
        val starts = binding.inputs.count { it.optString("tag") == "start" }
        pipeline.composeFromDdl(source, describe("").copy(parentHistoryId = "parent", executionId = fork.pipelineView!!.executionId))
        assertEquals(starts, binding.inputs.count { it.optString("tag") == "start" })

        val currentRecord = JSONObject(record.toString()).put("ranges", JSONArray())
        binding.completionRecord = currentRecord
        val current = pipeline.composeFromDdl(source, describe("").copy(parentHistoryId = "parent"))
        binding.completionRecord = null
        pipeline.composeFromDdl(source, describe("").copy(parentHistoryId = "parent",
            executionId = current.pipelineView!!.executionId, compositionSeed = 43L))
        assertEquals(currentRecord.toString(), binding.inputs.last { it.optString("tag") == "start" }
            .getJSONObject("authoring").getJSONObject("completion_ranges").toString())

        androidPipeline(binding).composeFromDdl(source, describe(""))
        assertFalse(binding.inputs.last { it.optString("tag") == "start" }.getJSONObject("authoring").has("completion_ranges"))
        val older = saved.copy(forkContextJson = JSONObject(savedContext.toString()).apply { remove("completion_ranges") }.toString())
        androidPipeline(binding) { older }.composeFromDdl(source, describe("").copy(parentHistoryId = "parent"))
        assertFalse(binding.inputs.last { it.optString("tag") == "start" }.getJSONObject("authoring").has("completion_ranges"))
    }

    @Test
    fun completionRangeStatesPassTheWorksConfigAndOpaqueRecordWithCoreUtf16Positions() = runBlocking {
        val record = JSONObject("""{"schema":"inku.completion-ranges.v1","ranges":[],"future":"keep"}""")
        val binding = ScriptedBinding(uniqueExecutions = true).apply { completionRecord = record }
        val pipeline = androidPipeline(binding)
        val work = pipeline.composeFromDdl("place one red circle.", describe(""))
        val source = "🖼 completed range, numbers range, words range"
        binding.completionStatesResponse = """{"schema":"inku.completion-range-states.v1","ranges":[
            {"utf16_start":3,"utf16_end":18,"state":"completed"},
            {"utf16_start":20,"utf16_end":33,"state":"numbers_changed"},
            {"utf16_start":35,"utf16_end":46,"state":"words_changed"}
        ]}"""
        val answer = pipeline.completionRangeStates(source, work.pipelineView!!.executionId, null)
        assertEquals(listOf(CompletionRangeState(3, 18, "completed"), CompletionRangeState(20, 33, "numbers_changed"),
            CompletionRangeState(35, 46, "words_changed")), answer)
        val input = binding.completionStatesRequests.single()
        assertEquals(source, input.getString("source"))
        assertEquals(record.toString(), input.getJSONObject("completion_ranges").toString())
        assertEquals(JSONObject(work.managedHistoryLink!!.snapshotJson).getJSONObject("config").toString(), input.getJSONObject("config").toString())
        assertTrue(completionRangeStates(binding, "{}", source, null).isEmpty())
        assertEquals(1, binding.completionStatesRequests.size)
        binding.completionStatesResponse = null
        assertTrue(pipeline.completionRangeStates(source, work.pipelineView!!.executionId, null).isEmpty())
        binding.completionStatesResponse = """{"error":"invalid_request"}"""
        assertTrue(pipeline.completionRangeStates(source, work.pipelineView!!.executionId, null).isEmpty())
    }

    @Test
    fun aHolesAuthorSourceAndCheckSurviveViewProjectionAndReload() = runBlocking {
        val original = "  右下に、赤い円。\n"
        val binding = ScriptedBinding().apply {
            holeCompletionCheck = JSONObject().put("results", JSONArray().put(
                JSONObject().put("hole_id", "hole-1").put("source", original)
                    .put("status", "rejected").put("reason", "numeric_range_outside_words")
                    .put("replacement", "a different model proposal"),
            ))
        }
        val provider = RecordingEffectProvider()
        val executions = MemoryExecutionStore()
        val runningHost = host(binding, provider, RecordingCommitStore(), executions)
        val pending = runningHost.start(startRequest(PipelineAuthoring.Description("mist", false)))
        val expected = listOf(HoleCompletionResult("hole-1", original, "", "numeric_range_outside_words"))
        assertEquals("awaiting_patch_approval", pending.phaseTag)
        assertEquals(expected, pending.holeCompletionResults)

        val calls = provider.tags.toList()
        val restored = host(binding, provider, RecordingCommitStore(), executions).restore(OWNER, pending.executionId)
        assertEquals(expected, restored.holeCompletionResults)
        assertEquals("reload must not call the model", calls, provider.tags)
    }

    @Test
    fun compositionRecordsTravelWithTheirCandidateAndRefuseBrokenReplies() = runBlocking {
        val record = JSONObject("""{"schema":"inku.placement-record.v1","placements":[{"kind":"range","by":"composition","words":"上","layer":1,"numbers":["0","1","0","1/3"],"sentence":"￼に、円。","reader":"script/model","extra":7}]}""")
        val binding = ScriptedBinding(uniqueExecutions = true)
        val pipeline = androidPipeline(binding)
        val request = layoutRequest(RecomposeMode.Chance, 42L).copy(placementRecordJson = record.toString())
        val source = "「上」（横0〜1、縦0〜1/3）に、円。"
        val answer = JSONObject().put("schema", "inku.composition-recompose.v1").put("outcome", "recomposed")
            .put("source", source.replace("上", "下"))
            .put("moves", JSONArray().put(JSONObject().put("layer", 0).put("from", "上").put("to", "下")))
        for (broken in listOf(JSONObject().put("error", "internal"), JSONObject(), answer)) {
            binding.recompositionResponse = broken
            assertTrue(runCatching { pipeline.composeFromDdl(source, request) }.exceptionOrNull() is LayoutUnavailable)
        }
        assertTrue(binding.inputs.isEmpty())
        val newRecord = record.toString().replace("上", "下")
        binding.recompositionResponse = answer.put("placement_record", JSONObject(newRecord))
        pipeline.composeFromDdl(source, request)
        assertEquals(record.toString(), binding.recompositionRequests.last().getJSONObject("placement_record").toString())
        val author = binding.inputs.first().getJSONObject("authoring")
        assertEquals(newRecord, author.getJSONObject("placement_record").toString())
        assertFalse(author.getBoolean("allow_placement"))
    }

    @Test
    fun recompositionRewritesANewRunWithTheSamePreparedSeedWithoutAModelCall() = runBlocking {
        val binding = ScriptedBinding(uniqueExecutions = true)
        val original = "Place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val selected = "Place one red circle at the top left (horizontal 0 to 1/3, vertical 0 to 1/3)."
        binding.recompositionResponse = JSONObject()
            .put("schema", "inku.composition-recompose.v1").put("outcome", "recomposed")
            .put("source", selected).put("answer", "chance")
            .put("moves", JSONArray().put(JSONObject().put("layer", 0).put("from", "bottom right").put("to", "top left")))
        val result = androidPipeline(binding).composeFromDdl(original, layoutRequest(RecomposeMode.Chance, 42L))

        val input = binding.recompositionRequests.single()
        assertEquals(original, input.getString("source"))
        assertEquals("chance", input.getString("mode"))
        assertEquals("42", input.getString("seed"))
        assertEquals("42", input.getJSONObject("config").getJSONObject("compiler").getString("composition_seed"))
        assertEquals("sha256:" + sha256(original), input.getString("work_id"))
        val start = binding.inputs.first()
        assertEquals(selected, start.getJSONObject("authoring").getString("source"))
        assertEquals(input.getJSONObject("config").toString(), start.getJSONObject("config").toString())
        assertEquals(selected, result.normalizedDdl)
        assertEquals(42L, result.compositionSeed)
        assertEquals(listOf(RecompositionMove(0, "bottom right", "top left")), result.recomposition!!.moves)
        assertNull(result.recomposition!!.unchangedReason)
    }

    @Test
    fun recompositionOfAnExecutionForkKeepsUnmarkedInstructionsAndTheParent() = runBlocking {
        val binding = ScriptedBinding(uniqueExecutions = true)
        val pipeline = androidPipeline(binding)
        val original = "place one red circle."
        val request = layoutRequest(RecomposeMode.Principled, 42L)
        val parent = pipeline.composeFromDdl(original, request.copy(recomposeMode = null))
        binding.recompositionResponse = JSONObject()
            .put("schema", "inku.composition-recompose.v1").put("outcome", "unchanged").put("reason", "nothing_to_move")
        val result = pipeline.composeFromDdl(
            original,
            request.copy(executionId = parent.pipelineView!!.executionId, compositionSeed = 43L),
        )

        val input = binding.recompositionRequests.single()
        assertEquals("principled", input.getString("mode"))
        assertEquals("43", input.getString("seed"))
        assertEquals("sha256:" + sha256(original), input.getString("work_id"))
        val starts = binding.inputs.filter { it.optString("tag") == "start" }
        assertEquals(2, starts.size)
        assertEquals("42", starts.first().getJSONObject("config").getJSONObject("compiler").getString("composition_seed"))
        assertEquals("43", starts.last().getJSONObject("config").getJSONObject("compiler").getString("composition_seed"))
        assertEquals(original, starts.last().getJSONObject("authoring").getString("source"))
        assertEquals(original, result.normalizedDdl)
        assertEquals(43L, result.compositionSeed)
        assertEquals("nothing_to_move", result.recomposition!!.unchangedReason)
        assertTrue(parent.pipelineView!!.variationId != result.pipelineView!!.variationId)
    }

    @Test
    fun recompositionStopsBeforeStartingWhenPlacementCannotChange() = runBlocking {
        for (reason in listOf("missing_placement_record", "no_eligible_placement")) {
            val binding = ScriptedBinding(uniqueExecutions = true)
            binding.recompositionResponse = JSONObject()
                .put("schema", "inku.composition-recompose.v1").put("outcome", "unchanged").put("reason", reason)
            val failure = runCatching {
                androidPipeline(binding).composeFromDdl(
                    """Place one red circle at "moon" (horizontal 1/3, vertical 0.5).""",
                    layoutRequest(RecomposeMode.Principled, 42L),
                )
            }.exceptionOrNull()
            assertEquals(reason, (failure as LayoutUnavailable).reason)
            assertTrue(binding.inputs.isEmpty())
            assertTrue(!binding.recompositionRequests.single().has("placement_record"))
        }
    }

    @Test
    fun recompositionErrorsKeepTheNormalComposePath() = runBlocking {
        val binding = ScriptedBinding(uniqueExecutions = true)
        binding.recompositionResponse = JSONObject().put("error", "invalid_request")
        val original = "place one red circle."
        val result = androidPipeline(binding).composeFromDdl(original, layoutRequest(RecomposeMode.Principled, 44L))

        assertEquals(original, result.normalizedDdl)
        assertEquals(44L, result.compositionSeed)
        assertEquals("invalid_request", result.recomposition!!.unchangedReason)
        assertEquals("completed", result.pipelineView!!.phaseTag)
    }

    @Test
    fun recompositionWithoutACompositionSeedUsesTheRenderSeed() = runBlocking {
        val binding = ScriptedBinding(uniqueExecutions = true)
        binding.recompositionResponse = JSONObject()
            .put("schema", "inku.composition-recompose.v1").put("outcome", "unchanged").put("reason", "nothing_to_move")
        androidPipeline(binding).composeFromDdl(
            "place one red circle.",
            layoutRequest(RecomposeMode.Chance, 42L).copy(compositionSeed = null, renderSeed = 7L),
        )

        assertEquals("7", binding.recompositionRequests.single().getString("seed"))
    }

    @Test
    fun theDescriptionReachesTheCoreWithoutItsLabelsAndTheWorkKeepsThemAsWritten() = runBlocking {
        val binding = ScriptedBinding()
        binding.labelCut = { if (it == "1. 春の雪 [出典]") "春の雪" else it }
        runCatching { androidPipeline(binding).interpret(describe("1. 春の雪 [出典]")) }

        val start = binding.inputs.first()
        assertEquals("春の雪", start.getJSONObject("authoring").getString("description"))
    }

    @Test
    fun aDescriptionThatIsOnlyLabelsIsRefusedBeforeTheCore() = runBlocking {
        val binding = ScriptedBinding()
        binding.labelCut = { "" }
        try {
            androidPipeline(binding).interpret(describe("1. [出典]"))
            fail("a description of labels alone must not start a drawing")
        } catch (error: app.inku.mobile.ui.i18n.InkuFailure) {
            assertEquals(app.inku.mobile.ui.i18n.InkuStringsEn.descriptionOnlyLabels, error.text(app.inku.mobile.ui.i18n.InkuStringsEn))
        }
        assertTrue(binding.inputs.isEmpty())
    }

    @Test
    fun handWrittenDdlIsReadInItsOwnLanguageNotTheDescriptions() = runBlocking {
        val binding = ScriptedBinding()
        val result = androidPipeline(binding).composeFromDdl(
            "Place one red circle.",
            describe("雨の日").copy(instructionLang = "auto"),
        )

        assertEquals("en", binding.inputs.first().getJSONObject("config").getString("language"))
        assertEquals("en", result.instructionLangResolved)
    }

    @Test
    fun anUnstatedLanguageIsAutoAsTheServerReadsIt() = runBlocking {
        val binding = ScriptedBinding()
        val result = androidPipeline(binding).composeFromDdl("Place one red circle.", describe("").copy(instructionLang = null))

        assertEquals("auto", result.instructionLangRequested)
        assertEquals("en", result.instructionLangResolved)
    }

    @Test
    fun drawingRequestsUseTheirRenderSeedWithoutSendingRetiredSeedInputs() = runBlocking {
        val binding = ScriptedBinding()
        val store = MemoryExecutionStore()
        val pipeline = AndroidWorkPipeline(
            binding = binding,
            modelProvider = object : ModelProvider {
                override val providerId = "fixture"
                override suspend fun generate(request: ModelRequest): ModelResponse = error("no model call expected")
            },
            commitStore = RecordingCommitStore(), executionStore = store, readHistory = { null },
            legacyRenderer = object : SvgRenderer {
                override fun render(request: RenderRequest): RenderResult = error("shared renderer expected")
            }, plugins = { PluginInstallation.bundled(false) },
        )
        val result = pipeline.composeFromDdl(
            "place one red circle.",
            describe("").copy(renderSeed = 9L),
        )

        assertEquals(9L, result.renderSeed)
        assertNull(result.seedText)
        assertNull(result.interpretationSeed)
        val options = JSONObject(store.load(AndroidWorkPipeline.OWNER_ID, result.pipelineView!!.executionId)!!
            .toString(Charsets.UTF_8)).getJSONObject("host_context").getJSONObject("result_options")
        assertFalse(options.has("seed_text"))
        assertFalse(options.has("interpretation_seed"))
    }

    @Test
    fun aSavedWorkWithSeedWordsReplaysItsStoredSeedWithoutDerivingTheWords() = runBlocking {
        val delegate = ScriptedBinding()
        val renderInputs = mutableListOf<JSONObject>()
        val binding = object : SharedPipelineBinding by delegate {
            override fun renderSaved(inputBytes: ByteArray): ByteArray {
                renderInputs += JSONObject(inputBytes.toString(Charsets.UTF_8))
                return """{"svg":"<svg/>","metadata":{"render_engine_id":"","render_engine_version":""}}""".encodeToByteArray()
            }
            override fun renderSavedSvgLimited(inputBytes: ByteArray, maxSvgBytes: Long) =
                NativeSvgOutput(renderSaved(inputBytes), null)
        }
        val initial = androidPipeline(binding).composeFromDdl("place one red circle.", describe("").copy(renderSeed = 9L))
        val link = initial.managedHistoryLink!!
        val fixture = JSONObject(app.inku.mobile.data.db.productFile("persistence/fixtures/saved-context/derive-records.request.json").readText())
        val savedContext = JSONObject(fixture.getString("parent")).put("host", JSONObject(link.contextJson))
        savedContext.getJSONObject("config").getJSONObject("compiler").getJSONObject("host").put("resolved_catalog_id", "default")
        val parent = HistoryItemEntity(
            id = "word-parent", createdAt = 1, updatedAt = 2, originalInput = "", normalizedDdl = initial.normalizedDdl,
            scoreJson = initial.scoreJson, displaySvg = initial.displaySvg, stage1Model = null, stage2Model = null,
            renderMetadataJson = initial.renderMetadataJson, renderHash = "hash", renderHashShort = "0000",
            colorCatalogId = "default", canvasAspect = "square", starred = false, trashed = false,
            elapsedMs = null, tokenMetadataJson = null, renderSeed = "14859340650796947346", seedText = "しずかに",
            interpretationSeed = "historic-reading",
        )
        val stored = ManagedHistoryRead(parent, "ddl_authoritative", variationId = link.variationId, forkContextJson = savedContext.toString())
        val replay = androidPipeline(binding, readHistory = { stored }).renderFromScore(
            initial.scoreJson, describe("").copy(parentHistoryId = parent.id),
        )
        assertEquals(parent.renderSeed, renderInputs.single().getJSONObject("request").getJSONObject("options").get("render_seed").toString())
        assertEquals(parent.renderSeed, java.lang.Long.toUnsignedString(replay.renderSeed!!))
        assertEquals(parent.seedText, replay.seedText)
        assertEquals(parent.interpretationSeed, replay.interpretationSeed)
        assertEquals(parent.seedText, JSONObject(replay.renderMetadataJson).getString("seed_text"))
        // Frozen Server identity for this Score and unsigned stored seed.
        assertEquals("rh3:1bcca60a82d7d52e23d01d7bba1ca0a8f908fda2c2df078a39c8b57be1117392", replay.renderHash)
    }

    @Test
    fun anInputPastTheRequestLimitIsRefusedBeforeTheCore() = runBlocking {
        val binding = ScriptedBinding()
        try {
            androidPipeline(binding).composeFromDdl("円".repeat(100_001), describe(""))
            fail("an over-long DDL must be refused")
        } catch (error: app.inku.mobile.ui.i18n.InkuFailure) {
            assertTrue(error.text(app.inku.mobile.ui.i18n.InkuStringsEn).contains("100001"))
        }
        assertTrue(binding.inputs.isEmpty())
    }

    @Test
    fun aForkFromASavedWorkDrawsInTodaysCatalogsEvenOnesItsParentNeverSaved() = runBlocking {
        val binding = ScriptedBinding()
        val builder = SharedPipelineConfigBuilder(binding)
        val parentConfig = builder.build(
            SharedPipelineConfigRequest("en", "square", "default", renderSeed = 7L, plugins = PluginInstallation.bundled(false)),
        )
        val forkContext = JSONObject()
            .put("config", JSONObject(parentConfig.configJson))
            .put("host", JSONObject()
                .put("color_maps", JSONObject().put("default", JSONObject(parentConfig.renderColorMaps.getValue("default"))))
                .put("macro_catalog", JSONObject().put("diagnostics", JSONArray()))
                .put("host_options", JSONObject().put("render_seed", "7")))
            .put("document", JSONObject().put("macro_locks", JSONArray()))
        val parent = HistoryItemEntity(
            id = "parent", createdAt = 1, updatedAt = 2, originalInput = "",
            normalizedDdl = "place one red circle.", ddlSourceOrigin = null,
            scoreJson = "{}", displaySvg = "<svg/>", stage1Model = null, stage2Model = null,
            renderMetadataJson = "{}", renderHash = "hash", renderHashShort = "0000",
            colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
        )
        val pipeline = AndroidWorkPipeline(
            binding = binding,
            modelProvider = object : ModelProvider {
                override val providerId = "test"
                override suspend fun generate(request: ModelRequest): ModelResponse = error("no model call expected")
            },
            commitStore = RecordingCommitStore(), executionStore = MemoryExecutionStore(),
            readHistory = {
                ManagedHistoryRead(parent, "ddl_authoritative", variationId = "parent-variation", forkContextJson = forkContext.toString())
            },
            legacyRenderer = object : SvgRenderer {
                override fun render(request: RenderRequest): RenderResult = error("the shared pipeline renders this run")
            },
            plugins = { PluginInstallation.bundled(false) },
        )
        val result = pipeline.composeFromDdl(
            "place one red circle.",
            describe("").copy(colorCatalogId = "moss_bark", parentHistoryId = "parent"),
        )

        val moss = app.inku.mobile.data.model.ColorCatalogs.find("moss_bark")!!.renderMap
        assertEquals(JSONObject(moss).toString(), JSONObject(result.renderMetadataJson).getJSONObject("render_color_map").toString())
        assertEquals("work", JSONObject(result.renderMetadataJson).getString("render_limits_source"))
    }

    @Test
    fun aSavedWorkRecordsTheServersProfileLimitsAndOutcome() = runBlocking {
        val pipeline = androidPipeline(ScriptedBinding())
        val result = pipeline.composeFromDdl("place one red circle.", describe("").copy(uiLang = "en", renderSeed = 9L))

        val metadata = JSONObject(result.renderMetadataJson)
        assertEquals("srgb", metadata.getJSONObject("render_color_profile").getString("id"))
        assertEquals(64, metadata.getJSONObject("render_limits").getInt("max_instructions"))
        assertEquals("settings", metadata.getString("render_limits_source"))
        assertEquals("complete", metadata.getString("compiler_outcome"))
        assertEquals("en", metadata.getString("ui_lang"))
        assertEquals("rh3:f5d92055bd74eaaa8a1e09ae43ece8fc421926b22370c97abd29a0979d9445af", result.renderHash)
        assertEquals("dh1:bd7047b26f1bd7621f777be30166e2664e60e776fca021a32498e666d26528f7",
            pipeline.descriptionHash("\u0085花の色\u0085"))
    }

    @Test
    fun aScoreIsDrawnAndSavedBeforeItsHolesAreCompleted() = runBlocking {
        val binding = ScriptedBinding()
        binding.holeDelivers = true
        val saved = mutableListOf<PaintResult>()
        val pipeline = answeringPipeline(binding) { saved += it }
        val waiting = try {
            pipeline.paint(describe("a circle"))
            fail("the proposal waits for the author")
            error("unreachable")
        } catch (interaction: PipelineInteractionRequired) {
            interaction.view
        }

        val render = binding.inputs.indexOfFirst { it.optString("tag") == "render" }
        val hole = binding.inputs.indexOfFirst {
            it.optJSONObject("result")?.optJSONObject("identity")?.optString("action_id") == "provider-2"
        }
        assertTrue("drawn before the hole call returned", render in 0 until hole)
        assertEquals("awaiting_llm", saved.single().pipelineView!!.phaseTag)
        assertTrue(JSONObject(saved.single().renderMetadataJson).has("elapsed_stage1_ms"))
        assertEquals("awaiting_patch_approval", waiting.phaseTag)
        assertNotNull("the drawing stays while the proposal waits", waiting.renderedJson)
    }

    @Test
    fun legacyUnmarkedApprovalCanProceedToSend() = runBlocking {
        val binding = ScriptedBinding()
        val executions = MemoryExecutionStore()
        val commits = RecordingCommitStore()
        val initial = host(binding, RecordingEffectProvider(), commits, executions)
        val waiting = initial.start(startRequest(PipelineAuthoring.Description("mist", false)))
        assertEquals("awaiting_patch_approval", waiting.phaseTag)
        executions.removeSendMark(OWNER, waiting.executionId)
        binding.sendAfterApproval = true
        var sent = false
        val provider = PipelineProviderEffect { _, _ -> sent = true; error("sent after approval") }
        val restoredHost = host(binding, provider, commits, executions)
        val restored = restoredHost.restore(OWNER, waiting.executionId)
        assertEquals("awaiting_patch_approval", restored.phaseTag)
        try {
            restoredHost.command(OWNER, waiting.executionId,
                PipelineCommand.ApprovePatch(restored.revision, restored.patchProposal!!.proposalDigest))
            fail("expected provider interruption")
        } catch (error: IllegalStateException) {
            assertEquals("sent after approval", error.message)
        }
        assertTrue("approval of an old unmarked execution reaches the provider", sent)
    }

    @Test
    fun theProposalOnScreenIsTheOneApproved() = runBlocking {
        val binding = ScriptedBinding()
        val pipeline = answeringPipeline(binding)
        val waiting = runCatching { pipeline.paint(describe("a circle")) }.exceptionOrNull() as PipelineInteractionRequired
        pipeline.approvePatch(waiting.view.executionId, "0", "stale")

        val approve = binding.inputs.single { it.optString("tag") == "approve_patch" }
        assertEquals("0", approve.getString("expected_revision"))
        assertEquals("stale", approve.getString("proposal_digest"))
    }

    @Test
    fun anEditWhileAProposalWaitsIsLeftToTheCore() = runBlocking {
        val binding = ScriptedBinding()
        val pipeline = answeringPipeline(binding)
        val waiting = runCatching { pipeline.paint(describe("a circle")) }.exceptionOrNull() as PipelineInteractionRequired
        try {
            pipeline.composeFromDdl("an edited DDL.", describe("a circle").copy(executionId = waiting.view.executionId))
            fail("the core refuses an edit while a proposal waits")
        } catch (error: app.inku.mobile.ui.i18n.InkuFailure) {
            assertEquals(
                app.inku.mobile.ui.i18n.InkuStringsEn.pipelineAnswerProposalFirst,
                error.text(app.inku.mobile.ui.i18n.InkuStringsEn),
            )
        }
        assertTrue("the host declined nothing", binding.inputs.none { it.optString("tag") == "decline_patch" })
    }

    @Test
    fun aStoppedRunSaysWhyAsWebDoes() {
        val text = app.inku.mobile.ui.pipelineAttentionText(
            "stage1_failed",
            PipelineProviderFailure("transport_timeout", "stage1", 3, 1000),
            app.inku.mobile.ui.i18n.InkuStringsJa,
            showProviderCause = true,
        )
        assertEquals(
            "処理の結果を確認してください。 理由: 記述の解釈を完了できませんでした（モデルの応答が制限時間内に返りませんでした。3回試しました）",
            text,
        )
    }

    private fun answeringPipeline(binding: SharedPipelineBinding, saveSafe: suspend (PaintResult) -> Unit = {}) = AndroidWorkPipeline(
        binding = binding,
        modelProvider = object : ModelProvider {
            override val providerId = "test"
            override suspend fun generate(request: ModelRequest): ModelResponse = ModelResponse("{}", "test")
        },
        commitStore = RecordingCommitStore(), executionStore = MemoryExecutionStore(), readHistory = { null },
        legacyRenderer = object : SvgRenderer {
            override fun render(request: RenderRequest): RenderResult = error("the shared pipeline renders this run")
        },
        plugins = { PluginInstallation.bundled(false) },
        saveSafePerformance = saveSafe,
    )

    private fun describe(text: String) = PaintRequest(
        description = text, stage1Model = "local-litert-lm:gemma-4-e2b", stage2Model = "local-litert-lm:gemma-4-e2b",
        colorCatalogId = "default", canvasAspect = "square", autoRepair = false,
    )

    private fun layoutRequest(mode: RecomposeMode, seed: Long) = PaintRequest(
        description = "a red circle", stage1Model = "local-litert-lm:gemma-4-e2b", stage2Model = "local-litert-lm:gemma-4-e2b",
        colorCatalogId = "default", canvasAspect = "square", autoRepair = false,
        compositionSeed = seed, recomposeMode = mode, instructionLang = "en",
    )

    private fun androidPipeline(binding: SharedPipelineBinding,
        readSvgLimitBytes: suspend () -> Long = { app.inku.mobile.render.SvgOutputLimit.DEFAULT_BYTES },
        readHistory: suspend (String) -> ManagedHistoryRead? = { null }) = AndroidWorkPipeline(
        binding = binding,
        modelProvider = object : ModelProvider {
            override val providerId = "test"
            override suspend fun generate(request: ModelRequest): ModelResponse = error("recomposition must not call a model")
        },
        commitStore = RecordingCommitStore(), executionStore = MemoryExecutionStore(), readHistory = readHistory,
        legacyRenderer = object : SvgRenderer {
            override fun render(request: RenderRequest): RenderResult = error("the shared pipeline renders this run")
        },
        plugins = { PluginInstallation.bundled(false) },
        readSvgLimitBytes = readSvgLimitBytes,
    )

    @Test
    fun newRunOmitsRetiredVariationSettingsAndStoredConfigRemainsReadable() = runBlocking {
        val binding = object : SharedPipelineBinding by ScriptedBinding() {
            override fun canvasRegistry() = """{"digest":"registry-digest","registry":{"schema":"inku.canvas-format-registry.v1","formats":[{"id":"square","width_units":1,"height_units":1}]}}"""
            override fun resolvePalette(inputBytes: ByteArray) = "{}".encodeToByteArray()
            override fun resolveMacroCatalog(inputBytes: ByteArray) =
                """{"schema":"inku.macro-catalog-resolution.v1","entries":[],"locks":[],"diagnostics":[]}""".encodeToByteArray()
        }
        val builder = SharedPipelineConfigBuilder(binding)
        val prepared = builder.build(
            SharedPipelineConfigRequest("ja", "square", "default", renderSeed = 7L, plugins = PluginInstallation.bundled(false)),
        )
        assertFalse(JSONObject(prepared.configJson).getJSONObject("compiler").has("stage15_variation"))

        val host = host(binding, RecordingEffectProvider(), RecordingCommitStore(), MemoryExecutionStore())
        val view = SharedAuthoringPipeline(host, builder).startDirectDdlView(
            SharedPipelineRunRequest(
                ownerId = OWNER, text = "place one circle.", config = prepared,
                models = MODELS, context = AuthoringContext("one circle"),
            ),
        )
        val resultOptions = JSONObject(host.executionContext(OWNER, view.executionId).hostContextJson)
            .getJSONObject("result_options")
        assertFalse(resultOptions.has("variation_amplitude"))
        assertFalse(resultOptions.has("variation_seed"))

        val oldConfig = JSONObject(prepared.configJson).also {
            it.getJSONObject("compiler").put("stage15_variation", JSONObject().put("amplitude", "large").put("seed", "7"))
        }.toString()
        val restored = builder.fromSavedConfig(oldConfig, prepared.renderColorMaps)
        assertEquals(oldConfig, restored.configJson)
        assertEquals("7", JSONObject(oldConfig).getJSONObject("compiler").getJSONObject("stage15_variation").getString("seed"))
    }

    @Test
    fun chatGptRegistrationIsPinnedAcrossProviderEffectsAndHostReloadWithoutCredentials() = runBlocking {
        val ref = app.inku.mobile.llm.ChatGptSessionRef("personal-registration", 7)
        val executions = MemoryExecutionStore()
        val provider = PipelineProviderEffect { actionJson, models ->
            assertEquals(ref, models.chatGptSession)
            RecordingEffectProvider().perform(actionJson, models)
        }
        val first = host(ScriptedBinding(), provider, RecordingCommitStore(), executions)
            .start(startRequest(PipelineAuthoring.Description("mist", false)).copy(models = MODELS.copy(chatGptSession = ref)))
        val resumed = host(ScriptedBinding(), provider, RecordingCommitStore(), executions).view(OWNER, first.executionId)
        assertEquals(ref, resumed.models?.chatGptSession)
        val saved = executions.load(OWNER, first.executionId)!!.toString(Charsets.UTF_8)
        assertTrue(saved.contains("personal-registration"))
        assertFalse(saved.contains("access_token")); assertFalse(saved.contains("refresh_token"))
    }

    @Test
    fun legacyWorkUsesItsRecordedLimitsWhenNoSavedConfigExists() = runBlocking {
        val binding = ScriptedBinding()
        val parent = HistoryItemEntity(
            id = "legacy-limits", createdAt = 1, updatedAt = 2, originalInput = "old",
            normalizedDdl = "place one circle.", scoreJson = "{}", displaySvg = "<svg/>",
            stage1Model = null, stage2Model = null,
            renderMetadataJson = """{"render_limits":{"max_expanded_primitives":123,"max_expanded_per_instruction":45,"schema_count_max":67,"max_instructions":8}}""",
            renderHash = "hash", renderHashShort = "0000", colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null, compositionSeed = "9",
        )
        val pipeline = androidPipeline(binding, readHistory = { ManagedHistoryRead(parent, "legacy_unknown") })
        val result = pipeline.composeFromDdl("place one circle.", describe("").copy(parentHistoryId = parent.id))
        val compiler = binding.inputs.first().getJSONObject("config").getJSONObject("compiler")
        val maximum = compiler.getJSONObject("operational_resource_budget").getJSONObject("maximum")
        assertEquals(123, maximum.getInt("primitive_marks"))
        assertEquals(45, maximum.getInt("maximum_per_template_primitive_marks"))
        assertEquals(67, maximum.getInt("maximum_resolved_count"))
        assertEquals(8, maximum.getInt("object_templates"))
        assertEquals("9", compiler.getString("composition_seed"))
        assertEquals("work", JSONObject(result.renderMetadataJson).getString("render_limits_source"))
    }

    @Test
    fun savedScoreReplayKeepsTheUnifiedSourceAndOriginAndBlankDdlNeverFallsBackToDescription() = runBlocking {
        var saved = HistoryItemEntity(
            id = "legacy", createdAt = 1, updatedAt = 2, originalInput = "description",
            normalizedDdl = " \ncenter: circle\n ", ddlSourceOrigin = DdlSource.LEGACY_EXPANDED,
            scoreJson = "{}", displaySvg = "<svg/>", stage1Model = null, stage2Model = null,
            renderMetadataJson = "{}", renderHash = "hash", renderHashShort = "0000",
            colorCatalogId = "default", canvasAspect = "pixel9_landscape_safe",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
        )
        val pipeline = AndroidWorkPipeline(
            binding = ScriptedBinding(),
            modelProvider = object : ModelProvider {
                override val providerId: String = "test"
                override suspend fun generate(request: ModelRequest): ModelResponse = error("no model call expected")
            },
            commitStore = RecordingCommitStore(),
            executionStore = MemoryExecutionStore(),
            readHistory = { ManagedHistoryRead(saved, "legacy_unknown") },
            legacyRenderer = object : SvgRenderer {
                override fun render(request: RenderRequest): RenderResult {
                    assertEquals(saved.scoreJson, request.scoreJson)
                    return RenderResult("<svg/>", "{}", "test")
                }
            },
        )
        val request = PaintRequest(
            description = "never use this description as DDL", stage1Model = "test", stage2Model = "test",
            colorCatalogId = "default", canvasAspect = "pixel9_landscape_safe", autoRepair = false,
            parentHistoryId = saved.id,
        )
        val replay = pipeline.renderFromScore(saved.scoreJson, request)
        assertEquals(saved.normalizedDdl, replay.normalizedDdl)
        assertEquals(saved.ddlSourceOrigin, replay.ddlSourceOrigin)
        assertEquals("{}", replay.scoreJson)
        assertFalse(JSONObject(replay.renderMetadataJson).has("ddl_version"))
        assertFalse(JSONObject(replay.renderMetadataJson).has("ddl_engine_version"))
        saved = saved.copy(renderMetadataJson = """{"ddl_version":"36","ddl_engine_version":"84"}""")
        val versions = JSONObject(pipeline.renderFromScore(saved.scoreJson, request).renderMetadataJson)
        assertEquals("36", versions.getString("ddl_version"))
        assertEquals("84", versions.getString("ddl_engine_version"))
        saved = saved.copy(normalizedDdl = null, ddlSourceOrigin = null)
        val absent = pipeline.renderFromScore(saved.scoreJson, request)
        assertNull(absent.normalizedDdl)
        assertNull(absent.ddlSourceOrigin)
        try {
            pipeline.composeFromDdl("\u0085\u00a0\u3000", request)
            fail("A DDL without a body must not start a drawing")
        } catch (error: IllegalArgumentException) {
            assertEquals("ddl_body_required", error.message)
        }
    }

    @Test
    fun sketchChoiceReachesCoreAndGeneratedRecordSurvivesReloadAndRegeneration() = runBlocking {
        val binding = ScriptedBinding()
        val provider = RecordingEffectProvider()
        val executions = MemoryExecutionStore()
        val host = host(binding, provider, RecordingCommitStore(), executions)

        val pending = host.start(startRequest(PipelineAuthoring.Description("mist", false, PipelineSketchRequest.On)))

        assertEquals("on", binding.inputs.first().getJSONObject("authoring").getJSONObject("sketch").getString("mode"))
        assertEquals(listOf("generate_sketch", "generate_normalized_ddl", "complete_visible_ddl_holes"), provider.tags)
        assertEquals(PipelineSketchResult("light over mist", "supplemented"), pending.sketch)
        assertEquals(pending.sketch, host.view(OWNER, pending.executionId).sketch)

        val regenerated = host.command(
            OWNER,
            pending.executionId,
            PipelineCommand.GenerateFromDescription(pending.revision, "new mist", false, PipelineSketchRequest.Supplied("saved light")),
        )

        val command = binding.inputs.first { it.optString("tag") == "generate_from_description" }
        assertEquals("supplied", command.getJSONObject("sketch").getString("mode"))
        assertEquals("saved light", command.getJSONObject("sketch").getString("text"))
        assertEquals(1, provider.tags.count { it == "generate_sketch" })
        assertEquals(PipelineSketchResult("saved light", "supplied"), regenerated.sketch)
        assertEquals(PipelineSketchResult("saved light", "supplemented"), AndroidWorkPipeline.savedSketchResult(regenerated.sketch))
    }

    @Test
    fun savedPromptRecordIsFrozenBeforeLaterStageTwoSend() = runBlocking {
        val binding = ScriptedBinding().apply { holeDelivers = true }
        val executions = MemoryExecutionStore()
        val safeResults = mutableListOf<PaintResult>()
        val sent = mutableListOf<ModelRequest>()
        val pipeline = AndroidWorkPipeline(
            binding = binding,
            modelProvider = object : ModelProvider {
                override val providerId = "fixture"
                override suspend fun generate(request: ModelRequest): ModelResponse {
                    sent += request
                    return ModelResponse("{}", request.modelId)
                }
            },
            commitStore = RecordingCommitStore(), executionStore = executions, readHistory = { null },
            legacyRenderer = object : SvgRenderer {
                override fun render(request: RenderRequest): RenderResult = error("shared pipeline must render")
            },
            plugins = { PluginInstallation.bundled(false) },
            saveSafePerformance = { safeResults += it },
        )
        val pending = runCatching {
            pipeline.paint(PaintRequest(
                description = "mist", originalText = "mist", stage1Model = "fixture:model", stage2Model = "fixture:model",
                colorCatalogId = "default", canvasAspect = "square", autoRepair = true,
                renderSeed = 7, instructionLang = "en",
            ))
        }.exceptionOrNull() as PipelineInteractionRequired

        assertEquals("awaiting_patch_approval", pending.view.phaseTag)
        assertEquals(listOf("generate_normalized_ddl", "read_composition", "complete_visible_ddl_holes"),
            sent.map { it.pipelineAction })
        assertTrue(safeResults.isNotEmpty())
        // The first save is the immutable history row. A later safe-save retry
        // may offer richer sidecar data, but the row's identity keeps these bytes.
        val savedMetadata = JSONObject(safeResults.first().renderMetadataJson)
        val savedPrompts = savedMetadata.getJSONObject("sent_system_prompts")
        assertEquals("system", savedPrompts.getJSONObject("stage1").getString("system"))
        assertEquals("prompt-provider-1", savedPrompts.getJSONObject("stage1").getString("prompt_id"))
        assertEquals("prompt-provider-composition", savedPrompts.getJSONObject("composition").getString("prompt_id"))
        assertEquals("message", savedPrompts.getJSONObject("composition").getString("message"))
        assertFalse("Stage 2 had not been sent when the first work was saved", savedPrompts.has("stage2"))

        val persisted = JSONObject(executions.load(AndroidWorkPipeline.OWNER_ID, pending.view.executionId)!!.toString(Charsets.UTF_8))
            .getJSONObject("host_context").getJSONObject("system_prompts")
        assertEquals("prompt-provider-2", persisted.getJSONObject("stage2").getString("prompt_id"))
        assertFalse("the saved history metadata must not become the latest sidecar", savedMetadata.getJSONObject("sent_system_prompts").has("stage2"))
        val completed = pipeline.approvePatch(pending.view.executionId, pending.view.revision, pending.view.patchProposal!!.proposalDigest)
        assertEquals("prompt-provider-2", JSONObject(completed.renderMetadataJson)
            .getJSONObject("sent_system_prompts").getJSONObject("stage2").getString("prompt_id"))
        assertFalse(savedMetadata.getJSONObject("sent_system_prompts").has("stage2"))
    }

    @Test
    fun resentStageOnePromptReplacesItsFirstAttemptInPersistedSidecar() = runBlocking {
        val binding = ScriptedBinding().apply { retryStage1Once = true }
        val executions = MemoryExecutionStore()
        val sentSystems = mutableListOf<String>()
        var stage1Calls = 0
        val provider = PipelineProviderEffect { actionJson, models ->
            val action = JSONObject(actionJson)
            if (action.getString("tag") == "generate_normalized_ddl") {
                sentSystems += action.getJSONObject("payload").getJSONObject("prompt").getString("system")
                if (++stage1Calls == 1) {
                    JSONObject().put("tag", "provider_failed").put("identity", action.getJSONObject("identity"))
                        .put("failure", "provider_rejected").put("elapsed_ms", "1").toString()
                } else {
                    effectResult(action, "normalized_ddl_generated", "{}")
                }
            } else {
                RecordingEffectProvider().perform(actionJson, models)
            }
        }
        val host = host(binding, provider, RecordingCommitStore(), executions)
        val pending = host.start(startRequest(PipelineAuthoring.Description("mist", false)))

        assertEquals("awaiting_patch_approval", pending.phaseTag)
        assertEquals(listOf("system", "system retry"), sentSystems)
        val record = JSONObject(executions.load(OWNER, pending.executionId)!!.toString(Charsets.UTF_8))
            .getJSONObject("host_context").getJSONObject("system_prompts").getJSONObject("stage1")
        assertEquals("system retry", record.getString("system"))
        assertEquals("digest-retry", record.getString("prompt_digest"))
        assertEquals(2, record.getInt("attempt"))
    }

    @Test
    fun sketchResultsWithoutTextPreserveTheCoreOutcome() {
        assertEquals("off", PipelineSketchResult.from(null).state)
        assertEquals("off", PipelineSketchResult.from(JSONObject().put("state", "off")).state)
        assertEquals("pending", PipelineSketchResult.from(JSONObject().put("state", "pending")).state)
        assertEquals("not_needed", PipelineSketchResult.from(JSONObject().put("state", "not_needed")).state)
        assertEquals(PipelineSketchResult(state = "fallback"), PipelineSketchResult.from(JSONObject().put("state", "fallback")))
        assertEquals(PipelineSketchRequest.Off, PipelineSketchRequest.from(SketchInput()))
        assertEquals(PipelineSketchRequest.On, PipelineSketchRequest.from(SketchInput(requested = true)))
        assertEquals(PipelineSketchRequest.Supplied("saved"), PipelineSketchRequest.from(SketchInput(text = " saved ")))
        val blankSupplied = PipelineSketchResult.from(JSONObject().put("state", "supplied").put("text", " \n "))
        assertEquals(PipelineSketchResult(state = "supplied"), blankSupplied)
        assertEquals(PipelineSketchResult(state = "fallback"), AndroidWorkPipeline.savedSketchResult(blankSupplied))
    }

    @Test
    fun descriptionRunCommitsThenRequestsKnownHoleAndWaitsForApproval() = runBlocking {
        val binding = ScriptedBinding()
        val provider = RecordingEffectProvider()
        val commits = RecordingCommitStore()
        val executions = MemoryExecutionStore()
        val host = host(binding, provider, commits, executions)

        val pending = host.start(startRequest(PipelineAuthoring.Description("mist", false)))

        assertEquals("awaiting_patch_approval", pending.phaseTag)
        assertEquals("off", binding.inputs.first().getJSONObject("authoring").getJSONObject("sketch").getString("mode"))
        assertEquals(listOf("generate_normalized_ddl", "complete_visible_ddl_holes"), provider.tags)
        assertEquals(1, provider.tags.count { it == "generate_normalized_ddl" })
        assertEquals(1, provider.tags.count { it == "complete_visible_ddl_holes" })
        assertEquals(1, commits.actions.size)
        assertNotNull(pending.patchProposal)
        assertFalse(pending.busy)

        val ready = host.command(
            OWNER,
            pending.executionId,
            PipelineCommand.ApprovePatch(pending.revision, pending.patchProposal!!.proposalDigest),
        )

        assertEquals("score_ready", ready.phaseTag)
        assertEquals("patched DDL", ready.visibleDdl)
        assertEquals(2, commits.actions.size)
        assertTrue(host.snapshotJson(OWNER, ready.executionId).contains("\"delivery\""))
        assertEquals(ready.sequence, JSONObject(executions.load(OWNER, ready.executionId)!!.toString(Charsets.UTF_8))
            .let { state -> JSONObject(String(java.util.Base64.getDecoder().decode(state.getString("snapshot_base64")))) }
            .getString("sequence"))
    }

    @Test
    fun directDdlUsesNoProviderAndReachesSharedScore() = runBlocking {
        val provider = RecordingEffectProvider()
        val commits = RecordingCommitStore()
        val host = host(ScriptedBinding(), provider, commits, MemoryExecutionStore())

        val ready = host.start(startRequest(PipelineAuthoring.DirectDdl("place one circle.")))

        assertEquals("score_ready", ready.phaseTag)
        assertTrue(provider.tags.isEmpty())
        assertEquals(1, commits.actions.size)
        assertEquals("user_authored_ddl", ready.origin)
        assertEquals("ddl_authoritative", ready.authority)
    }

    @Test
    fun cancellationInvalidatesLateProviderResult() = runBlocking {
        val started = CompletableDeferred<Unit>()
        val release = CompletableDeferred<Unit>()
        val provider = PipelineProviderEffect { actionJson, _ ->
            started.complete(Unit)
            release.await()
            effectResult(JSONObject(actionJson), "normalized_ddl_generated", "{}")
        }
        val host = host(ScriptedBinding(), provider, RecordingCommitStore(), MemoryExecutionStore())
        val running = async { host.start(startRequest(PipelineAuthoring.Description("mist", false))) }
        started.await()

        val cancelled = host.cancel(OWNER, EXECUTION_ID)
        release.complete(Unit)
        val completed = running.await()

        assertEquals("cancelled", cancelled.phaseTag)
        assertEquals("cancelled", completed.phaseTag)
        assertEquals(null, completed.visibleDdl)
    }

    /**
     * The start-up restore reads the latest execution, which can be a drawing
     * started a moment earlier. A second drive of it would race the first for
     * the next effect, and the drive that lost would hand its caller a view from
     * the middle of the run. The commit is held so that the restore queues on
     * the session between two effects, where the race is decided.
     */
    @Test
    fun restoringARunThatIsAlreadyBeingDrivenOnlyViewsIt() = runBlocking {
        val commitEntered = CompletableDeferred<Unit>()
        val releaseCommit = CompletableDeferred<Unit>()
        val recording = RecordingCommitStore()
        val commits = object : PipelineCommitStore {
            override suspend fun commit(
                ownerId: String,
                actionJson: String,
                createIfMissing: Boolean,
                context: AuthoringContext,
            ): String {
                commitEntered.complete(Unit)
                releaseCommit.await()
                return recording.commit(ownerId, actionJson, createIfMissing, context)
            }
        }
        // The call after the commit is held too: a real one takes seconds, and
        // it is while it is out that a losing drive returns mid-run.
        val holeEntered = CompletableDeferred<Unit>()
        val releaseHole = CompletableDeferred<Unit>()
        val recordingProvider = RecordingEffectProvider()
        val provider = PipelineProviderEffect { actionJson, models ->
            if (JSONObject(actionJson).getString("tag") == "complete_visible_ddl_holes") {
                holeEntered.complete(Unit)
                releaseHole.await()
            }
            recordingProvider.perform(actionJson, models)
        }
        val host = host(ScriptedBinding(), provider, commits, MemoryExecutionStore())
        val running = async { host.start(startRequest(PipelineAuthoring.Description("mist", false))) }
        commitEntered.await()

        val restoring = async { host.restore(OWNER, EXECUTION_ID) }
        repeat(10) { yield() }
        releaseCommit.complete(Unit)
        holeEntered.await()
        repeat(10) { yield() }

        assertFalse("the drawing is still driving its own run", running.isCompleted)
        releaseHole.complete(Unit)
        val finished = withTimeout(5_000) { running.await() }
        val restored = withTimeout(5_000) { restoring.await() }
        assertFalse("the restore reports the run, it does not finish it", restored.terminal)
        assertEquals("awaiting_patch_approval", finished.phaseTag)
        assertEquals(listOf("generate_normalized_ddl", "complete_visible_ddl_holes"), recordingProvider.tags)
    }

    @Test
    fun compositionReadUsesCloudStageOneTransportAndReachesTheVisibleCommit() = runBlocking {
        val modelId = "gemini:gemma-4-31b-it"
        val binding = ScriptedBinding()
        val requests = mutableListOf<ModelRequest>()
        val adapter = SingleAttemptModelEffectProvider(object : ModelProvider {
            override val providerId = "fixture"
            override suspend fun generate(request: ModelRequest): ModelResponse {
                requests += request
                return ModelResponse("exact response", request.modelId)
            }
        })
        val commits = RecordingCommitStore()
        val host = host(binding, adapter, commits, MemoryExecutionStore())
        val config = JSONObject(CONFIG.toString()).put("composition", compositionForModel(modelId))
        val pending = host.start(
            startRequest(PipelineAuthoring.Description("mist", false)).copy(
                configJson = config.toString(),
                models = MODELS.copy(stage1ModelId = modelId, stage2ModelId = modelId),
            ),
        )

        assertEquals("awaiting_patch_approval", pending.phaseTag)
        assertEquals(listOf("generate_normalized_ddl", "read_composition", "complete_visible_ddl_holes"), requests.map { it.pipelineAction })
        assertEquals(listOf(modelId, modelId, modelId), requests.map { it.modelId })
        val reading = requests[1]
        assertEquals(modelId, reading.modelId)
        assertEquals(MODELS.stage1MaxTokens, reading.maxTokens)
        assertEquals(0.0, reading.temperature, 0.0)
        assertEquals(1_000L, reading.timeoutMs)
        assertEquals("system", reading.systemInstruction)
        val result = binding.inputs.first { it.optJSONObject("result")?.optString("tag") == "composition_read" }.getJSONObject("result")
        assertEquals("provider-composition", result.getJSONObject("identity").getString("action_id"))
        assertEquals("exact response", result.getString("response"))
        assertTrue(result.getString("elapsed_ms").toLong() >= 0L)
        assertEquals(1, commits.actions.size)
    }

    @Test
    fun localVisionSkipsCompositionWhileCloudKeepsIt() = runBlocking {
        assertTrue(compositionForModel("gemini:gemma-4-31b-it").getBoolean("read"))
        val modelId = "local-litert-lm:gemma-4-e2b"
        assertFalse(compositionForModel(modelId).getBoolean("read"))
        val binding = ScriptedBinding()
        val provider = RecordingEffectProvider()
        val commits = RecordingCommitStore()
        val host = host(binding, provider, commits, MemoryExecutionStore())
        val pending = host.start(
            startRequest(PipelineAuthoring.Description("mist", false)).copy(
                configJson = JSONObject(CONFIG.toString()).put("composition", compositionForModel(modelId)).toString(),
                models = MODELS.copy(stage1ModelId = modelId, stage2ModelId = modelId),
            ),
        )
        assertEquals("awaiting_patch_approval", pending.phaseTag)
        assertEquals(listOf("generate_normalized_ddl", "complete_visible_ddl_holes"), provider.tags)
        assertTrue(binding.inputs.none { it.optJSONObject("result")?.optString("tag") == "composition_read" })
        assertEquals(1, commits.actions.size)
    }

    @Test
    fun singleAttemptAdapterPassesCorePromptAndTimeoutOnce() = runBlocking {
        val requests = mutableListOf<ModelRequest>()
        val adapter = SingleAttemptModelEffectProvider(object : ModelProvider {
            override val providerId = "fixture"
            override suspend fun generate(request: ModelRequest): ModelResponse {
                requests += request
                return ModelResponse("exact response", request.modelId)
            }
        })
        val action = providerAction("generate_sketch", "provider-1")

        val result = JSONObject(adapter.perform(action.toString(), MODELS))

        assertEquals("sketch_generated", result.getString("tag"))
        assertEquals(1, requests.size)
        assertEquals("system", requests.single().systemInstruction)
        assertEquals("message", requests.single().prompt)
        assertEquals(
            JSONObject().put("type", "object").put("properties", JSONObject()).toString(),
            requests.single().tool?.parametersJson,
        )
        assertEquals(1_000L, requests.single().timeoutMs)
        assertEquals(MODELS.stage1ModelId, requests.single().modelId)
        assertEquals(MODELS.stage1MaxTokens, requests.single().maxTokens)
        assertEquals("generate_sketch", requests.single().pipelineAction)
    }

    private fun host(
        binding: SharedPipelineBinding,
        provider: PipelineProviderEffect,
        commits: PipelineCommitStore,
        executions: PipelineExecutionStore,
    ): SharedPipelineHost {
        val ids = ArrayDeque(listOf("variation", "nonce", "message-0") + (1..100).map { "message-$it" })
        return SharedPipelineHost(
            binding = binding,
            providerEffect = provider,
            commitStore = commits,
            executionStore = executions,
            newId = { ids.removeFirst() },
        )
    }

    private fun startRequest(authoring: PipelineAuthoring) = PipelineStartRequest(
        ownerId = OWNER,
        configJson = CONFIG.toString(),
        authoring = authoring,
        models = MODELS,
        context = AuthoringContext("mist"),
    )

    private class RecordingEffectProvider : PipelineProviderEffect {
        val tags = mutableListOf<String>()

        override suspend fun perform(actionJson: String, models: PipelineModelSelection): String {
            val action = JSONObject(actionJson)
            val tag = action.getString("tag")
            tags += tag
            return when (tag) {
                "generate_sketch" -> effectResult(action, "sketch_generated", "{\"sketch\":\"light over mist\"}")
                "generate_normalized_ddl" -> effectResult(action, "normalized_ddl_generated", "{}")
                "read_composition" -> effectResult(action, "composition_read", "{}")
                "complete_visible_ddl_holes" -> effectResult(action, "visible_ddl_hole_patch_generated", "{}")
                else -> error("unexpected provider action")
            }
        }
    }

    private class RecordingCommitStore : PipelineCommitStore {
        val actions = mutableListOf<JSONObject>()

        override suspend fun commit(
            ownerId: String,
            actionJson: String,
            createIfMissing: Boolean,
            context: AuthoringContext,
        ): String {
            val action = JSONObject(actionJson)
            actions += action
            return JSONObject()
                .put("tag", "visible_normalized_ddl_committed")
                .put("identity", action.getJSONObject("identity"))
                .put("ddl_digest", action.getJSONObject("payload").getString("ddl_digest"))
                .put("revision", actions.size.toString())
                .put("authority_digest", "authority-${actions.size}")
                .toString()
        }
    }

    private class MemoryExecutionStore : PipelineExecutionStore {
        private val states = ConcurrentHashMap<String, Pair<String, ByteArray>>()

        override suspend fun create(
            ownerId: String,
            executionId: String,
            variationId: String,
            sequence: String,
            stateBytes: ByteArray,
        ) {
            check(states.putIfAbsent("$ownerId:$executionId", sequence to stateBytes.copyOf()) == null)
        }

        override suspend fun compareAndSet(
            ownerId: String,
            executionId: String,
            expectedSequence: String,
            nextSequence: String,
            stateBytes: ByteArray,
        ): Boolean {
            val key = "$ownerId:$executionId"
            val current = states[key] ?: return false
            if (current.first != expectedSequence) return false
            return states.replace(key, current, nextSequence to stateBytes.copyOf())
        }

        override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String,
            expectedState: ByteArray, nextState: ByteArray): Boolean {
            val key = "$ownerId:$executionId"; val current = states[key] ?: return false
            if (current.first != sequence || !current.second.contentEquals(expectedState)) return false
            return states.replace(key, current, sequence to nextState.copyOf())
        }

        fun removeSendMark(ownerId: String, executionId: String) {
            val key = "$ownerId:$executionId"
            val current = states.getValue(key)
            val state = JSONObject(current.second.decodeToString())
            state.remove("send_mark")
            states[key] = current.first to state.toString().encodeToByteArray()
        }

        fun useLegacySvgFailure(ownerId: String, executionId: String) {
            val key = "$ownerId:$executionId"; val current = states.getValue(key)
            val state = JSONObject(current.second.decodeToString())
            val refusal = state.getJSONObject("svg_refusal")
            state.remove("svg_refusal")
            state.put("svg_output_failure", true).put("svg_output_failure_limit_bytes", refusal.getLong("limit_bytes"))
            states[key] = current.first to state.toString().encodeToByteArray()
        }

        override suspend fun load(ownerId: String, executionId: String): ByteArray? =
            states["$ownerId:$executionId"]?.second?.copyOf()
    }

    private class ScriptedBinding(private val uniqueExecutions: Boolean = false) : SharedPipelineBinding {
        override fun savedWork(inputBytes: ByteArray): ByteArray {
            val input = JSONObject(inputBytes.decodeToString())
            if (input.optString("action") == "build") {
                val snapshot = input.getJSONObject("snapshot")
                snapshot.optJSONObject("completion_ranges")?.remove("future")
                val source = snapshot.getJSONObject("document").getString("source")
                val digest = java.security.MessageDigest.getInstance("SHA-256").digest(source.encodeToByteArray())
                    .joinToString("") { "%02x".format(it.toInt() and 0xff) }
                snapshot.getJSONObject("delivery").put("source_digest", digest)
            }
            if (input.optString("action") == "read") {
                val context = JSONObject(input.getString("bytes"))
                if (!context.has("schema")) return JSONObject().put("outcome", "ok")
                    .put("inherit", JSONObject().put("completion_ranges", context.opt("completion_ranges") ?: JSONObject.NULL)
                        .put("laws_layers", context.opt("laws_layers") ?: JSONObject.NULL)
                        .put("laws_basis", context.opt("laws_basis") ?: JSONObject.NULL)).toString().encodeToByteArray()
            }
            return NativePipelineBridge.savedWork(CoreIdentityJson.encode(input).encodeToByteArray())
        }
        override fun stepSvgLimitedV2(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray, maxSvgBytes: Long) =
            NativeSvgOutput(step(snapshotBytes, inputEnvelopeBytes), null)
        val inputs = mutableListOf<JSONObject>()
        /** The shared label cut, scripted; the rule itself is tested in Rust. */
        var labelCut: (String) -> String = { it }
        /** A known-hole run whose Score is delivered while it waits, as the core delivers one. */
        var holeDelivers = false
        var sendAfterApproval = false
        var retryStage1Once = false
        var holeCompletionCheck: JSONObject? = null
        var unreadWordsNotKept: JSONArray? = null
        var completionRecord: JSONObject? = null
        val completionStatesRequests = mutableListOf<JSONObject>()
        var completionStatesResponse: String? = null
        override fun completionRangeStates(inputBytes: ByteArray): ByteArray {
            completionStatesRequests += JSONObject(inputBytes.toString(Charsets.UTF_8))
            return completionStatesResponse?.encodeToByteArray() ?: super.completionRangeStates(inputBytes)
        }
        override fun pipelineDescription(text: String) = labelCut(text)
        val recompositionRequests = mutableListOf<JSONObject>()
        var recompositionResponse: JSONObject? = null
        override fun versionReport() = """{"binding_version":"1.1.0","protocol_version":"1.0.0"}"""

        // The scripted snapshots are intentionally not signed Rust snapshots; this test double
        // supplies the same projection contract while JNI tests use the real core and fixtures.
        override fun pipelineView(requestBytes: ByteArray): ByteArray {
            val request = JSONObject(requestBytes.decodeToString())
            val snapshot = JSONObject(request.getString("snapshot"))
            val facts = request.getJSONObject("host_facts")
            val phase = snapshot.getJSONObject("phase"); val tag = phase.getString("tag")
            val action = snapshot.optJSONObject("action"); val actionTag = action?.optString("tag")
            val refusal = facts.optJSONObject("svg_refusal") != null
            val rendered = facts.optBoolean("has_rendered", false)
            val canRender = snapshot.optJSONObject("delivery")?.optJSONObject("score") != null &&
                (tag in setOf("score_ready", "completed", "failed", "needs_user_edit") || actionTag == "complete_visible_ddl_holes")
            val provider = actionTag != null && actionTag != "commit_visible_normalized_ddl" && actionTag != "draw_image_review"
            val sendMark = if (facts.isNull("send_mark")) null else facts.optBoolean("send_mark")
            val kind = when {
                provider && sendMark == true -> "cancel_interrupted_send"
                refusal -> "stopped"
                provider && sendMark == null -> "host_facts_required"
                canRender && !rendered -> "render"
                tag == "failed" -> "stopped"
                actionTag == "commit_visible_normalized_ddl" -> "commit"
                actionTag == "draw_image_review" -> "draw_image_review"
                provider -> "send"
                tag in setOf("cancelled", "completed") -> "finished"
                else -> "wait_for_author"
            }
            val images = action?.optJSONObject("payload")?.optJSONObject("prompt")?.optJSONArray("images") ?: JSONArray()
            val required = JSONArray(); val missing = JSONArray(); val available = facts.optJSONArray("image_sha256_present") ?: JSONArray()
            for (i in 0 until images.length()) {
                val id = images.getJSONObject(i).getString("sha256"); required.put(id)
                if ((0 until available.length()).none { available.getString(it) == id }) missing.put(id)
            }
            val sketch = snapshot.optJSONObject("sketch") ?: JSONObject().put("state", "off").put("text", JSONObject.NULL)
            val holeRows = snapshot.optJSONObject("hole_completion_check")?.optJSONArray("results") ?: JSONArray()
            val holes = JSONArray()
            if (tag == "awaiting_patch_approval" || phase.optString("reason") in setOf("hole_completion_failed", "hole_completion_context_limit")) {
                for (i in 0 until holeRows.length()) { val row = holeRows.getJSONObject(i)
                    if (row.optString("status") in setOf("rejected", "unresolved")) holes.put(JSONObject().put("hole_id", row.getString("hole_id"))
                        .put("source", row.optString("source")).put("reason", row.optString("reason", "unknown"))) }
            }
            val terminal = tag in setOf("completed", "cancelled", "failed", "needs_user_edit") || refusal
            val view = JSONObject().put("phase", if (refusal) "failed" else tag).put("reason", if (refusal) "svg_output_too_large" else phase.opt("reason") ?: JSONObject.NULL)
                .put("proposal", if (tag == "awaiting_patch_approval") phase else JSONObject.NULL)
                .put("running", action != null && !terminal).put("can_cancel", !terminal).put("log_closed", terminal)
                .put("can_resume", if (refusal || tag == "score_ready") true else if (tag == "completed") !facts.optBoolean("saved_revision", false) else false)
                .put("message_key", phase.opt("reason") ?: JSONObject.NULL).put("show_provider_cause", false)
                .put("hole_completion_issues", holes).put("sketch", sketch)
            val next = JSONObject().put("kind", kind).put("action", actionTag ?: JSONObject.NULL)
                .put("needs", if (kind == "host_facts_required") JSONArray().put("send_mark") else JSONArray())
                .put("required_image_sha256", required).put("missing_image_sha256", missing)
            return JSONObject().put("outcome", "ok").put("view", view).put("next", next).toString().encodeToByteArray()
        }

        override fun step(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray): ByteArray {
            val input = JSONObject(inputEnvelopeBytes.toString(Charsets.UTF_8))
            val payload = input.getJSONObject("payload")
            inputs += payload
            val previous = snapshotBytes.takeIf { it.isNotEmpty() }
                ?.let { JSONObject(it.toString(Charsets.UTF_8)) }
            val direct = payload.optString("tag") == "start" &&
                payload.getJSONObject("authoring").optString("tag") == "direct_ddl"
            val resultTag = payload.optJSONObject("result")?.optString("tag")
            val previousActionId = previous?.optJSONObject("action")
                ?.optJSONObject("identity")
                ?.optString("action_id")
            val sketchRequest = if (payload.optString("tag") == "start") {
                payload.getJSONObject("authoring").optJSONObject("sketch")
            } else if (payload.optString("tag") == "generate_from_description") {
                payload.optJSONObject("sketch")
            } else null
            val config = if (previous == null) payload.getJSONObject("config") else previous.getJSONObject("config")
            val previousPhase = previous?.optJSONObject("phase")?.optString("tag")
            if (payload.optString("tag") == "commit_user_ddl" && previousPhase == "awaiting_patch_approval") {
                return JSONObject()
                    .put("protocol", "inku.pipeline").put("version", "1.0.0").put("kind", "error")
                    .put("payload", JSONObject().put("code", "invalid_state"))
                    .toString().encodeToByteArray()
            }
            val previousState = when {
                previousPhase == "awaiting_patch_approval" -> State.AwaitingPatch
                previousActionId == "provider-2" -> State.Hole
                else -> null
            }
            val state = when {
                payload.optString("tag") == "render" && holeDelivers && previousState != null -> previousState
                payload.optString("tag") == "cancel" -> State.Cancelled
                payload.optString("tag") == "approve_patch" -> if (sendAfterApproval) State.Stage1 else State.SecondCommit
                direct -> State.FirstCommit
                sketchRequest?.optString("mode") == "on" -> State.Sketch
                payload.optString("tag") == "generate_from_description" -> State.Stage1
                payload.optString("tag") == "start" -> State.Stage1
                resultTag == "sketch_generated" -> State.Stage1
                resultTag == "provider_failed" && retryStage1Once && previousActionId == "provider-1" &&
                    previous?.optJSONObject("action")?.optJSONObject("identity")?.optInt("attempt") == 1 -> State.Stage1
                resultTag == "normalized_ddl_generated" -> if (config.optJSONObject("composition")?.optBoolean("read") == true) State.Composition else State.FirstCommit
                resultTag == "composition_read" -> State.FirstCommit
                resultTag == "visible_ddl_hole_patch_generated" -> State.AwaitingPatch
                resultTag == "visible_normalized_ddl_committed" && previousActionId == "commit-1" -> {
                    if (previous?.optString("origin_fixture") == "direct") State.Ready else State.Hole
                }
                resultTag == "visible_normalized_ddl_committed" -> State.Ready
                payload.optString("tag") == "render" -> State.Completed
                else -> error("unexpected transition: $payload")
            }
            val variationId = previous?.getString("variation_id") ?: payload.getString("variation_id")
            val executionId = previous?.getString("execution_id")
                ?: if (uniqueExecutions) "execution-$variationId" else EXECUTION_ID
            val origin = if (direct || previous?.optString("origin_fixture") == "direct") "direct" else "description"
            val directSource = if (direct) payload.getJSONObject("authoring").getString("source") else
                previous?.optJSONObject("document")?.optString("source") ?: "place one circle."
            val retryStage1 = resultTag == "provider_failed" && retryStage1Once && previousActionId == "provider-1"
            val snapshot = snapshot(state, input.getString("sequence"), variationId, executionId, config, origin, directSource,
                holeDelivers, retryStage1)
            val sketch = when {
                sketchRequest?.optString("mode") == "supplied" -> JSONObject()
                    .put("state", "supplied").put("text", sketchRequest.getString("text"))
                sketchRequest != null -> if (state == State.Sketch) JSONObject().put("state", "pending") else null
                resultTag == "sketch_generated" -> JSONObject().put("state", "supplemented")
                    .put("text", JSONObject(payload.getJSONObject("result").getString("response")).getString("sketch"))
                else -> previous?.optJSONObject("sketch")
            }
            snapshot.put("sketch", sketch ?: JSONObject.NULL)
            val record = completionRecord ?: if (payload.optString("tag") == "start")
                payload.getJSONObject("authoring").optJSONObject("completion_ranges") else previous?.optJSONObject("completion_ranges")
            if (record != null) snapshot.put("completion_ranges", record)
            if (state == State.AwaitingPatch) snapshot.put("hole_completion_check", holeCompletionCheck)
            val rendered = if (state == State.Completed || payload.optString("tag") == "render") {
                JSONObject().put("svg", "<svg/>").put("metadata", JSONObject())
            } else {
                JSONObject.NULL
            }
            return JSONObject()
                .put("protocol", "inku.pipeline")
                .put("version", "1.0.0")
                .put("kind", "output")
                .put("execution_id", executionId)
                .put("message_id", input.getString("message_id"))
                .put("sequence", input.getString("sequence"))
                .put(
                    "payload",
                    JSONObject()
                        .put("tag", "step_result")
                        .put("version", 1)
                        .put("render_invalidated", previous?.optJSONObject("document")?.toString() != snapshot.optJSONObject("document")?.toString() || snapshot.optJSONObject("delivery") == null)
                        .put(
                            "result",
                            JSONObject()
                                .put("snapshot", snapshot)
                                .put("events", JSONArray())
                                .put("rendered", rendered),
                        ),
                )
                .toString()
                .encodeToByteArray()
        }

        private fun snapshot(
            state: State,
            sequence: String,
            variationId: String,
            executionId: String,
            config: JSONObject,
            originFixture: String,
            directSource: String,
            holeDelivers: Boolean = false,
            retryStage1: Boolean = false,
        ): JSONObject {
            val direct = originFixture == "direct"
            val revision = when (state) {
                State.Sketch, State.Stage1, State.Composition, State.FirstCommit -> "0"
                State.Hole, State.AwaitingPatch, State.SecondCommit -> "1"
                State.Ready, State.Completed -> if (direct) "1" else "2"
                State.Cancelled -> "0"
            }
            val document = when (state) {
                State.Sketch, State.Stage1, State.Composition, State.Cancelled -> null
                State.FirstCommit, State.Hole, State.AwaitingPatch -> if (direct) directSource else "DDL with hole"
                State.SecondCommit, State.Ready, State.Completed -> if (direct) directSource else "patched DDL"
            }
            val action = when (state) {
                State.Sketch -> providerAction("generate_sketch", "provider-sketch")
                State.Stage1 -> providerAction("generate_normalized_ddl", "provider-1").also { action ->
                    if (retryStage1) {
                        action.getJSONObject("identity").put("attempt", 2).put("request_digest", "digest-retry")
                        action.getJSONObject("payload").getJSONObject("prompt")
                            .put("system", "system retry").put("prompt_digest", "digest-retry")
                    }
                }
                State.Composition -> providerAction("read_composition", "provider-composition")
                State.FirstCommit -> commitAction("commit-1", document!!, revision)
                State.Hole -> providerAction("complete_visible_ddl_holes", "provider-2")
                State.SecondCommit -> commitAction("commit-2", document!!, revision)
                else -> null
            }
            val phase = when (state) {
                State.Sketch, State.Stage1, State.Composition, State.Hole -> JSONObject().put("tag", "awaiting_llm")
                State.FirstCommit, State.SecondCommit -> JSONObject().put("tag", "awaiting_visible_ddl_commit")
                State.AwaitingPatch -> JSONObject()
                    .put("tag", "awaiting_patch_approval")
                    .put("patch", JSONObject().put("edits", JSONArray()))
                    .put("candidate", visibleDocument("patched DDL"))
                    .put("proposal_digest", "proposal")
                    .put("base_revision", "1")
                    .also { phase -> unreadWordsNotKept?.let { phase.put("unread_words_not_kept", it) } }
                State.Ready -> JSONObject().put("tag", "score_ready")
                State.Completed -> JSONObject().put("tag", "completed")
                State.Cancelled -> JSONObject().put("tag", "cancelled")
            }
            val delivered = setOf(State.Ready, State.Completed) +
                if (holeDelivers) setOf(State.Hole, State.AwaitingPatch) else emptySet()
            val delivery = if (state in delivered) {
                JSONObject()
                    .put("score", JSONObject().put("schema", "inku.score.v1").put("instructions", JSONArray()))
                    .put(
                        "compiler_options",
                        config.optJSONObject("compiler") ?: JSONObject()
                            .put("host", JSONObject().put("canvas_format_id", "square").put("resolved_catalog_id", "default"))
                            .put("composition_seed", JSONObject.NULL)
                            .put("error_policy", "omit_and_continue"),
                    )
                    .put("source_digest", "ddl-fixture")
                    .put("outcome", "complete")
                    .put("upstream_diagnostics", JSONArray()).put("downstream_diagnostics", JSONArray())
                    .put("resource_omissions", JSONArray()).put("relation_omissions", JSONArray())
            } else {
                null
            }
            return JSONObject()
                .put("protocol", "inku.pipeline")
                .put("version", "1.0.0")
                .put("execution_id", executionId)
                .put("variation_id", variationId)
                .put("sequence", sequence)
                .put("event_sequence", sequence)
                .put("action_ordinal", sequence)
                .put(
                    "authority",
                    JSONObject()
                        .put("protocol_version", "inku.variation-authority.v1")
                        .put("revision", revision)
                        .put("origin", if (direct) "user_authored_ddl" else "stage1_generated")
                        .put("authority", if (direct) "ddl_authoritative" else "description_authoritative"),
                )
                .put("config", JSONObject(config.toString()))
                .put("composition", if (config.has("composition")) JSONObject().put("state", "fixture") else JSONObject.NULL)
                .put("stage1_fallback_plan", if (state == State.Composition) JSONObject() else JSONObject.NULL)
                .put("document", document?.let(::visibleDocument) ?: JSONObject.NULL)
                .put("phase", phase)
                .put("action", action ?: JSONObject.NULL)
                .put("delivery", delivery ?: JSONObject.NULL)
                .put("snapshot_digest", "fixture")
                .put("origin_fixture", originFixture)
        }

        override fun canvasRegistry() = """{"digest":"registry-digest","registry":{"schema":"inku.canvas-format-registry.v1","formats":[{"id":"square","width_units":1,"height_units":1}]}}"""
        override fun resolvePalette(inputBytes: ByteArray) = "{}".encodeToByteArray()
        override fun resolveMacroCatalog(inputBytes: ByteArray) =
            """{"schema":"inku.macro-catalog-resolution.v1","entries":[],"locks":[],"diagnostics":[]}""".encodeToByteArray()
        override fun recompose(inputBytes: ByteArray): ByteArray {
            recompositionRequests += JSONObject(inputBytes.toString(Charsets.UTF_8))
            return recompositionResponse?.toString()?.encodeToByteArray() ?: super.recompose(inputBytes)
        }
        override fun renderSaved(inputBytes: ByteArray) = error("not used")

        private enum class State { Sketch, Stage1, Composition, FirstCommit, Hole, AwaitingPatch, SecondCommit, Ready, Completed, Cancelled }
    }

    private companion object {
        const val OWNER = "owner"
        const val EXECUTION_ID = "execution"
        val MODELS = PipelineModelSelection("stage1", "stage2")
        val CONFIG = JSONObject().put(
            "envelope_limits",
            JSONObject()
                .put("max_input_bytes", 100_000)
                .put("max_snapshot_bytes", 100_000)
                .put("max_output_bytes", 100_000),
        )
        fun providerAction(tag: String, id: String) = JSONObject()
            .put("tag", tag)
            .put("version", 1)
            .put(
                "identity",
                JSONObject().put("action_id", id).put("attempt", 1).put("request_digest", "digest-$id"),
            )
            .put("timeout_ms", "1000")
            .put("delay_ms", "0")
            .put(
                "payload",
                JSONObject().put(
                    "prompt",
                    JSONObject()
                        .put("action_name", tag)
                        .put("system", "system")
                        .put("message", "message")
                        .put("prompt_id", "prompt-$id")
                        .put("prompt_digest", "digest-$id")
                        .put("instruction_language", "en")
                        .put("response_schema", JSONObject().put("type", "object").put("properties", JSONObject())),
                ),
            )

        fun commitAction(id: String, source: String, revision: String) = JSONObject()
            .put("tag", "commit_visible_normalized_ddl")
            .put("version", 1)
            .put(
                "identity",
                JSONObject().put("action_id", id).put("attempt", 1).put("request_digest", "digest-$id"),
            )
            .put("timeout_ms", "0")
            .put("delay_ms", "0")
            .put(
                "payload",
                JSONObject()
                    .put("ddl_digest", "ddl-$id")
                    .put("document", visibleDocument(source))
                    .put("reason", "fixture")
                    .put(
                        "authority",
                        JSONObject()
                            .put("expected_revision", revision)
                            .put(
                                "next_state",
                                JSONObject()
                                    .put("protocol_version", "inku.variation-authority.v1")
                                    .put("revision", (revision.toInt() + 1).toString())
                                    .put("origin", "stage1_generated")
                                    .put("authority", "description_authoritative"),
                            ),
                    ),
            )

        fun sha256(value: String): String = java.security.MessageDigest.getInstance("SHA-256")
            .digest(value.encodeToByteArray())
            .joinToString("") { byte -> "%02x".format(byte.toInt() and 0xff) }

        fun visibleDocument(source: String) = JSONObject()
            .put("source", source)
            .put("language", "en")
            .put("macro_locks", JSONArray())

        fun effectResult(action: JSONObject, tag: String, response: String) = JSONObject()
            .put("tag", tag)
            .put("identity", action.getJSONObject("identity"))
            .put("response", response)
            .put("elapsed_ms", "1")
            .toString()
    }
}
