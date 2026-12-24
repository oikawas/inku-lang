package app.inku.mobile.pipeline

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.ManagedHistoryRead
import app.inku.mobile.data.db.ManagedMoveInput
import app.inku.mobile.data.db.RoomSharedPipelineStore
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** Holding and moving a thing through the production entry points and the native core; the rows are `WorkGrabSaveTest`'s. */
class WorkGrabJniTest {
    @Before fun installCanvasRegistry() = app.inku.mobile.data.model.installCanvasRegistryForJvmTest()

    private class Fixture {
        var parent: ManagedHistoryRead? = null
        val rendered = mutableListOf<String>()
        private val executions = mutableMapOf<String, ByteArray>()
        private val binding = object : SharedPipelineBinding by NativePipelineBridge {
            override fun renderSavedSvgLimited(inputBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput {
                rendered += inputBytes.decodeToString()
                return NativePipelineBridge.renderSavedSvgLimited(inputBytes, maxSvgBytes)
            }
        }
        val pipeline = AndroidWorkPipeline(binding, object : ModelProvider {
            override val providerId = "fixture"
            override suspend fun generate(request: ModelRequest): ModelResponse = error("Moving a thing must not call a model")
        }, object : PipelineCommitStore {
            override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String {
                val action = JSONObject(actionJson)
                val payload = action.getJSONObject("payload")
                return JSONObject().put("tag", "visible_normalized_ddl_committed").put("identity", action.getJSONObject("identity"))
                    .put("ddl_digest", payload.getString("ddl_digest"))
                    .put("revision", payload.getJSONObject("authority").getJSONObject("next_state").get("revision"))
                    .put("authority_digest", payload.getString("authority_digest")).toString()
            }
        }, object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
                executions[executionId] = stateBytes.copyOf()
            }
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean {
                executions[executionId] = stateBytes.copyOf(); return true
            }
            override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String,
                expectedState: ByteArray, nextState: ByteArray): Boolean {
                executions[executionId] = nextState.copyOf(); return true
            }
            override suspend fun load(ownerId: String, executionId: String) = executions[executionId]?.copyOf()
        }, { parent }, plugins = { PluginInstallation.bundled(false) })

        suspend fun saveParent(): HistoryItemEntity {
            val result = pipeline.composeFromDdl(DDL, request().copy(parentHistoryId = null))
            val link = requireNotNull(result.managedHistoryLink)
            val item = item(result)
            parent = ManagedHistoryRead(item, "ddl_authoritative", variationId = link.variationId,
                forkContextJson = RoomSharedPipelineStore.buildSavedHistoryLink(item, link).forkContextBytes.decodeToString())
            rendered.clear()
            return item
        }

        suspend fun draft(request: PaintRequest = request(), record: WorkCompositionRecord = WorkCompositionRecord.NONE) =
            pipeline.grabDraft(request, record)
    }

    private fun GrabFound.titled(title: String) = units.single { it.title == title }

    private suspend fun refusal(block: suspend () -> Any?): String? =
        (runCatching { block() }.exceptionOrNull() as? GrabRefused)?.reason

    @Test
    fun aHeldThingMovesAndNothingElseOfTheScoreChanges() = runBlocking {
        val fixture = Fixture()
        val parent = fixture.saveParent()
        val draft = fixture.draft()
        val found = draft.units(0.6 to 0.4, 0.036)
        val tower = found.titled("灯台")
        assertEquals(tower.id, found.picked)
        assertTrue(tower.alone.box.left < 0.6 && tower.alone.box.right > 0.6)
        assertNull(draft.units(0.05 to 0.1, 0.036).picked)

        val layers = fixture.pipeline.grabLayers(draft, tower.together.instructions)
        assertTrue(layers.held.startsWith("<svg"))
        assertTrue(layers.below!!.startsWith("<svg"))
        assertNotNull("the waves are painted over the lighthouse", layers.above)

        val moved = draft.shifted(tower.together.lines, GrabTo.By(-0.2, 0.1))
        assertEquals(-0.2, moved.dx, 0.0)
        assertEquals(0.1, moved.dy, 0.0)
        assertEquals("the draft it came from stays", 0, draft.moveCount)
        assertEquals(1, moved.draft.moveCount)
        val before = JSONObject(parent.scoreJson)
        val after = JSONObject(moved.draft.scene.scoreJson)
        val changed = mutableListOf<String>()
        differences(before, after, "", changed)
        assertTrue(changed.isNotEmpty())
        for (path in changed) {
            assertTrue(path, path.split('/')[2].toInt() in tower.together.instructions)
            assertTrue(path, listOf("/center/", "/position/", "/anchor/").any(path::contains))
        }

        val result = fixture.pipeline.renderGrab(moved.draft)
        assertEquals(moved.draft.scene.scoreJson, result.scoreJson)
        assertEquals(moved.draft.scene.ddl, result.normalizedDdl)
        assertTrue(result.displaySvg != parent.displaySvg)
        assertEquals(7L, result.renderSeed)
        assertEquals(11L, result.compositionSeed)
        val parentMetadata = JSONObject(parent.renderMetadataJson)
        val metadata = JSONObject(result.renderMetadataJson)
        for (key in listOf("render_color_map", "catalog_id", "canvas_aspect_id", "render_wild")) {
            assertEquals(key, CoreIdentityJson.canonical(parentMetadata.get(key)), CoreIdentityJson.canonical(metadata.get(key)))
        }
        assertNull(result.managedHistoryReplay)
        assertEquals("parent", requireNotNull(result.managedMove).replay.sourceHistoryId)
    }

    @Test
    fun theSameMovesFromTheSavedParentMakeTheSameWork() = runBlocking {
        val fixture = Fixture()
        val parent = fixture.saveParent()
        val draft = fixture.draft()
        val tower = draft.units(null, null).titled("灯台")
        val first = draft.shifted(tower.together.lines, GrabTo.Place("third_left", tower.alone.lines))
        assertEquals("the middle of the tower itself goes there", 1.0 / 3 - 0.6, first.dx, 0.0001)
        val second = first.draft.shifted(first.draft.units(null, null).titled("波の筋").alone.lines, GrabTo.By(0.0, 0.05))
        val move = requireNotNull(fixture.pipeline.renderGrab(second.draft).managedMove)
        val again = RoomSharedPipelineStore.movedAgain(parent, JSONObject(requireNotNull(fixture.parent?.forkContextJson)), move)
        assertEquals(second.draft.scene.ddl, again.ddl)
        assertEquals(CoreIdentityJson.canonical(JSONObject(second.draft.scene.scoreJson)), CoreIdentityJson.canonical(JSONObject(again.scoreJson)))
        val metadata = LineagePlanner.canonicalJson(GrabScene.derivationMetadata(move.moves))
        assertEquals(metadata, LineagePlanner.canonicalJson(GrabScene.derivationMetadata(again.moves)))
        val saved = JSONObject(metadata)
        assertEquals(setOf("moves"), saved.fields())
        val moves = saved.getJSONArray("moves")
        assertEquals(2, moves.length())
        assertEquals(setOf("titles", "things", "dx", "dy"), moves.getJSONObject(0).fields())
        assertEquals("灯台", moves.getJSONObject(0).getJSONArray("titles").getString(0))
        assertEquals("波の筋", moves.getJSONObject(1).getJSONArray("titles").getString(0))
    }

    @Test
    fun numbersReachTheCoreAsTheyWereWritten() = runBlocking {
        val fixture = Fixture()
        fixture.saveParent()
        // The Score of a pack from another app writes a whole number as 1.0.
        val item = fixture.parent!!.history.let { it.copy(scoreJson = it.scoreJson.replace("[1,0.8]", "[1.0,0.8]")) }
        fixture.parent = fixture.parent!!.copy(history = item)
        // The seed a pack from another app can carry is over a Long.
        val seed = "14859340650796947346"
        val draft = fixture.draft(request().copy(renderSeed = java.lang.Long.parseUnsignedLong(seed)))
        assertTrue(draft.renderInput().contains("\"render_seed\":$seed"))
        assertTrue(draft.renderInput().contains("\"score\":${item.scoreJson}"))
        val moved = draft.shifted(draft.units(null, null).titled("灯台").alone.lines, GrabTo.By(-0.1, 0.0)).draft
        assertTrue(item.scoreJson.contains("1.0") && moved.scene.scoreJson.contains("1.0"))
        fixture.pipeline.renderGrab(moved)
        assertEquals(moved.renderInput(), fixture.rendered.single())
        assertEquals("""{"a":1.0,"b":[2.50]}""", replacingRawValue("""{"a":1.0,"b":0}""", "b", "[2.50]"))
    }

    @Test
    fun theCoresOwnNamesOfRefusalsReachTheCaller() = runBlocking {
        val fixture = Fixture()
        fixture.saveParent()
        val draft = fixture.draft()
        val lines = draft.units(null, null).titled("灯台").alone.lines
        assertEquals("unchanged", refusal { draft.shifted(lines, GrabTo.By(0.0, 0.0)) })
        assertEquals("no_numeric_place", refusal { draft.shifted(listOf(1), GrabTo.By(0.1, 0.0)) })
        assertEquals("unknown_place", refusal { draft.shifted(lines, GrabTo.Place("keep", lines)) })
        assertEquals("a request that cannot be read has only an error", "invalid_request", refusal { draft.shifted(listOf(99), GrabTo.By(0.1, 0.0)) })
        assertEquals("invalid_saved_performance", refusal { fixture.pipeline.grabLayers(draft, listOf(99)) })
        val fitted = fixture.draft(record = WorkCompositionRecord(null, null, "canvas_fit", null))
        assertEquals("fitted", refusal { fitted.units(null, null) })
    }

    @Test
    fun aWorkWithoutItsSavedConditionsIsRefused() = runBlocking {
        val fixture = Fixture()
        fixture.saveParent()
        val saved = requireNotNull(fixture.parent)
        assertNotNull(refusal { fixture.draft(request().copy(renderSeed = null)) })
        assertNotNull(refusal { fixture.draft(request().copy(canvasAspect = "pixel9_landscape_safe")) })
        fixture.parent = saved.copy(history = saved.history.copy(normalizedDdl = null))
        assertNotNull(refusal { fixture.draft() })
        fixture.parent = saved.copy(authority = "legacy_unknown", forkContextJson = null)
        assertNotNull(refusal { fixture.draft() })
        fixture.parent = null
        assertNotNull(refusal { fixture.draft() })
    }

    @Test
    fun aMovedWorkStandsOnItsDdlUnlessItsParentCameFromAPhoto() = runBlocking {
        val fixture = Fixture()
        fixture.saveParent()
        val draft = fixture.draft()
        val moved = draft.shifted(draft.units(null, null).titled("灯台").alone.lines, GrabTo.By(-0.1, 0.0)).draft
        val result = fixture.pipeline.renderGrab(moved)
        val move: ManagedMoveInput = requireNotNull(result.managedMove)
        fun state(origin: String, authority: String) = JSONObject().put("protocol_version", RoomSharedPipelineStore.AUTHORITY_PROTOCOL)
            .put("revision", "3").put("origin", origin).put("authority", authority)
        fun child(authority: JSONObject, records: JSONObject): JSONObject {
            val parent = SavedWorkCore.call(JSONObject().put("action", "derive").put("parent", fixture.parent!!.forkContextJson)
                .put("changes", JSONObject().put("authority", authority).put("records", records))).getString("bytes")
            val context = JSONObject(parent)
            val changes = RoomSharedPipelineStore.movedContextChanges(context, item(result), "child-variation",
                RoomSharedPipelineStore.movedAuthority(context), move.replay)
            val answer = SavedWorkCore.call(JSONObject().put("action", "derive").put("parent", parent).put("changes", changes))
            assertEquals("1", answer.getString("revision"))
            return JSONObject(answer.getString("bytes")).also { assertEquals(moved.scene.ddl, it.getJSONObject("document").getString("source")) }
        }
        val description = JSONObject("""{"description":"灯台と波","reading_state":"read"}""")
        val written = child(state("stage1_generated", "description_authoritative"), JSONObject().put("description_ddl", description))
        assertFalse(written.has("description_ddl"))
        assertEquals("ddl_authoritative", written.getJSONObject("authority").getString("authority"))
        assertEquals("user_authored_ddl", written.getJSONObject("authority").getString("origin"))
        val image = JSONObject("""{"declared_ratio":{"height_units":1,"width_units":1},"image":{"original_height":1,"original_width":1,
            "sent":{"byte_len":1,"height":1,"media_type":"image/png","sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","width":1}},
            "nearest_format_id":"square"}""")
        val photo = child(state("stage1_generated", "description_authoritative"), JSONObject().put("image_ddl", image))
        assertTrue(photo.has("image_ddl"))
        assertEquals("description_authoritative", photo.getJSONObject("authority").getString("authority"))
        assertEquals("stage1_generated", photo.getJSONObject("authority").getString("origin"))
        val held = child(state("stage1_generated", "ddl_authoritative"), JSONObject())
        assertEquals("stage1_generated", held.getJSONObject("authority").getString("origin"))
    }

    private fun JSONObject.fields(): Set<String> = keys().asSequence().toSet()

    private fun differences(a: Any?, b: Any?, at: String, found: MutableList<String>) {
        when {
            a is JSONObject && b is JSONObject && a.fields() == b.fields() ->
                a.fields().forEach { differences(a.get(it), b.get(it), "$at/$it", found) }
            a is JSONArray && b is JSONArray && a.length() == b.length() ->
                (0 until a.length()).forEach { differences(a.get(it), b.get(it), "$at/$it", found) }
            a is Number && b is Number -> if (a.toDouble() != b.toDouble()) found += at
            a != b -> found += at
        }
    }

    private companion object {
        const val DDL = "画面比1:1。\n背景を白で埋める。\n\n「灯台」\n画面の横0.6、縦0.4の位置に、幅0.1、高さ0.3の青の塗りの四角を1個置く。\n" +
            "画面の横0.6、縦0.22の位置に、直径0.08の黄の塗りの円を1個置く。\n\n「波の筋」\n画面の横0.0、縦0.8から横1.0、縦0.8まで、灰の細い線を1本引く。"

        fun request() = PaintRequest("", stage1Model = "fixture:model", stage2Model = "fixture:model",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = false, renderSeed = 7L, compositionSeed = 11L,
            parentHistoryId = "parent")

        fun item(result: PaintResult) = HistoryItemEntity(id = "parent", createdAt = 1, updatedAt = 1, originalInput = "",
            normalizedDdl = result.normalizedDdl, scoreJson = result.scoreJson, displaySvg = result.displaySvg,
            stage1Model = "fixture:model", stage2Model = "fixture:model", renderMetadataJson = result.renderMetadataJson,
            renderHash = result.renderHash, renderHashShort = result.renderHashShort, colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null, lineageNodeId = "parent-node",
            renderSeed = "7", compositionSeed = "11")
    }
}
