package app.inku.mobile.data

import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.refinement.PaintSeeds
import app.inku.mobile.data.workpack.WorkPackReader
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import app.inku.mobile.pipeline.AndroidWorkPipeline
import app.inku.mobile.pipeline.CoreIdentityJson
import app.inku.mobile.pipeline.GrabDraft
import app.inku.mobile.pipeline.GrabRefused
import app.inku.mobile.pipeline.GrabTo
import app.inku.mobile.pipeline.GrabUnit
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.phone.phoneRefineKinds
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** What moving a thing by hand writes: the rows of a real Room database, saved through `InkuRepository`. */
@RunWith(AndroidJUnit4::class)
class WorkGrabSaveTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private lateinit var database: InkuDatabase
    private lateinit var repository: InkuRepository

    private object NoModel : ModelProvider {
        override val providerId: String = "test-fixture"
        override suspend fun generate(request: ModelRequest): ModelResponse = error("Moving a thing must not call a model")
    }

    private fun openDatabase() = Room.inMemoryDatabaseBuilder(context, InkuDatabase::class.java).allowMainThreadQueries().build()

    @Before
    fun setUp() {
        database = openDatabase()
        repository = InkuRepository(context, database, modelProviderOverride = NoModel)
    }

    @After
    fun tearDown() = runBlocking {
        repository.close()
        database.close()
    }

    private suspend fun saveParent(): HistoryItemEntity {
        val saved = repository.composeFromDdl(
            description = "灯台と波", ddl = DDL, catalogId = "ink_season", canvasAspect = "square",
            stage1ModelId = "test-model", stage2ModelId = "test-model",
            seeds = PaintSeeds(renderSeed = 4242L, compositionSeed = 77L),
        )
        return requireNotNull(repository.getHistoryById(saved.id))
    }

    private suspend fun GrabDraft.unit(title: String): GrabUnit = repository.grabUnits(this, null, null).units.single { it.title == title }

    private suspend fun GrabDraft.moved(title: String, dx: Double, dy: Double): GrabDraft =
        repository.shiftGrab(this, unit(title).together.lines, GrabTo.By(dx, dy)).draft

    private suspend fun contextOf(id: String): JSONObject =
        JSONObject(requireNotNull(repository.readManagedHistory(AndroidWorkPipeline.OWNER_ID, id)?.forkContextJson))

    private suspend fun edgeOf(item: HistoryItemEntity) = requireNotNull(database.lineageDao().getEdgeByChildId(requireNotNull(item.lineageNodeId)))

    private fun works(): Int = database.openHelper.readableDatabase.query("SELECT COUNT(*) FROM history_items").use {
        it.moveToFirst()
        it.getInt(0)
    }

    /** Makes [id] stand on its description, as a work written from words or from a photo does, with [records] in its context. */
    private suspend fun standOnDescription(id: String, records: JSONObject) {
        val dao = database.sharedPipelineDao()
        val link = requireNotNull(dao.getHistoryLink(AndroidWorkPipeline.OWNER_ID, id))
        val saved = contextOf(id)
        val authority = JSONObject(saved.getJSONObject("authority").toString())
            .put("origin", "stage1_generated").put("authority", "description_authoritative")
        val answer = SavedWorkCore.call(JSONObject().put("action", "derive").put("parent", saved.toString())
            .put("changes", JSONObject().put("authority", authority).put("records", records)))
        val db = database.openHelper.writableDatabase
        db.execSQL("UPDATE pipeline_history_links SET fork_context_bytes = ?, fork_context_digest = ? WHERE history_id = ?",
            arrayOf<Any>(answer.getString("bytes").encodeToByteArray(), answer.getString("digest"), id))
        db.execSQL("UPDATE variation_authority SET origin = 'stage1_generated', authority = 'description_authoritative' WHERE variation_id = ?",
            arrayOf<Any>(link.variationId))
    }

    @Test
    fun aMovedThingIsSavedAsOneWorkUnderItsParentsConditions() = runBlocking {
        // A Score from another app writes a whole number as 1.0, which Android's own JSON would make 1.
        val parent = saveParent().let {
            database.openHelper.writableDatabase.execSQL(
                "UPDATE history_payloads SET score_json = replace(replace(score_json, '[1.0,0.8]', '[1,0.8]'), '[1,0.8]', '[1.0,0.8]') WHERE id = ?",
                arrayOf<Any>(it.id))
            requireNotNull(repository.getHistoryById(it.id))
        }
        assertTrue(parent.scoreJson, parent.scoreJson.contains("[1.0,0.8]"))
        standOnDescription(parent.id, JSONObject("""{"description_ddl":{"description":"灯台と波","reading_state":"read"}}"""))
        assertFalse(repository.isDescriptionLocked(parent))
        val before = requireNotNull(repository.getHistoryById(parent.id))
        val draft = repository.grabDraft(parent.id)
        val found = repository.grabUnits(draft, 0.6 to 0.4, 0.036)
        val tower = found.units.single { it.id == found.picked }
        assertEquals("灯台", tower.title)
        val layers = repository.grabLayers(draft, tower.together.instructions)
        assertTrue(layers.held.startsWith("<svg"))
        val moved = repository.shiftGrab(draft, tower.together.lines, GrabTo.By(-0.2, 0.1))
        assertEquals("nothing is written before the save", 1, works())

        val saved = repository.saveGrab(moved.draft)
        assertEquals(2, works())
        val child = requireNotNull(repository.getHistoryById(saved.id))
        assertEquals("the parent is not touched", before.copy(thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null, updatedAt = 0),
            requireNotNull(repository.getHistoryById(parent.id)).copy(thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null, updatedAt = 0))
        assertTrue(child.scoreJson.contains("[1.0,0.8]"))
        assertNotEquals(parent.normalizedDdl, child.normalizedDdl)
        assertNotEquals(parent.displaySvg, child.displaySvg)
        val old = JSONObject(parent.scoreJson).getJSONArray("instructions")
        val new = JSONObject(child.scoreJson).getJSONArray("instructions")
        assertEquals(old.length(), new.length())
        for (index in 0 until old.length()) {
            assertEquals("instruction $index", index !in tower.together.instructions,
                CoreIdentityJson.canonical(old.getJSONObject(index)) == CoreIdentityJson.canonical(new.getJSONObject(index)))
        }
        assertEquals(parent.colorCatalogId, child.colorCatalogId)
        assertEquals(parent.canvasAspect, child.canvasAspect)
        assertEquals("4242", child.renderSeed)
        assertEquals("77", child.compositionSeed)
        assertEquals(parent.renderWild, child.renderWild)
        assertEquals(parent.stage1Model, child.stage1Model)
        assertEquals(parent.stage2Model, child.stage2Model)
        assertEquals(parent.originalInput, child.originalInput)
        assertEquals(CoreIdentityJson.canonical(JSONObject(parent.renderMetadataJson).getJSONObject("render_color_map")),
            CoreIdentityJson.canonical(JSONObject(child.renderMetadataJson).getJSONObject("render_color_map")))

        val edge = edgeOf(child)
        assertEquals(parent.lineageNodeId, edge.parentNodeId)
        assertEquals("layout_change", edge.derivationKind)
        val metadata = JSONObject(edge.metadataJson)
        assertFalse(metadata.has("place"))
        val move = metadata.getJSONArray("moves").getJSONObject(0)
        assertEquals("灯台", move.getJSONArray("titles").getString(0))
        assertEquals(-0.2, move.getDouble("dx"), 0.0)
        assertEquals(0.1, move.getDouble("dy"), 0.0)

        assertTrue(repository.isDescriptionLocked(child))
        assertEquals("only the colors and the touch are left to refine", emptyList<Any>(), phoneRefineKinds(child, locked = true))
        val link = requireNotNull(database.sharedPipelineDao().getHistoryLink(AndroidWorkPipeline.OWNER_ID, child.id))
        val authority = requireNotNull(database.sharedPipelineDao().getAuthority(AndroidWorkPipeline.OWNER_ID, link.variationId))
        assertEquals("ddl_authoritative", authority.authority)
        assertEquals("user_authored_ddl", authority.origin)
        assertEquals("1", authority.revision)
        assertEquals(child.normalizedDdl, authority.source)
        assertEquals("1", contextOf(child.id).getString("revision"))
        assertFalse(contextOf(child.id).has("description_ddl"))
        assertNotNull("the saved work can be held again", repository.grabUnits(repository.grabDraft(child.id), 0.4 to 0.5, 0.036).picked)
    }

    @Test
    fun twoThingsMovedInOneDraftAreOneWorkWithTwoMoves() = runBlocking {
        val parent = saveParent()
        val draft = repository.grabDraft(parent.id).moved("灯台", -0.2, 0.0).moved("波の筋", 0.0, 0.05)
        assertEquals(2, draft.moveCount)
        val child = repository.saveGrab(draft)
        assertEquals(2, works())
        val moves = JSONObject(edgeOf(child).metadataJson).getJSONArray("moves")
        assertEquals(listOf("灯台", "波の筋"), (0 until moves.length()).map { moves.getJSONObject(it).getJSONArray("titles").getString(0) })
    }

    @Test
    fun aWorkFromAPhotoKeepsItsParentsAuthority() = runBlocking {
        val parent = saveParent()
        standOnDescription(parent.id, JSONObject().put("image_ddl", JSONObject(IMAGE_DDL)))
        val child = repository.saveGrab(repository.grabDraft(parent.id).moved("灯台", -0.2, 0.0))
        val saved = contextOf(child.id)
        assertTrue(saved.has("image_ddl"))
        assertEquals("description_authoritative", saved.getJSONObject("authority").getString("authority"))
        assertEquals("stage1_generated", saved.getJSONObject("authority").getString("origin"))
        val link = requireNotNull(database.sharedPipelineDao().getHistoryLink(AndroidWorkPipeline.OWNER_ID, child.id))
        val authority = requireNotNull(database.sharedPipelineDao().getAuthority(AndroidWorkPipeline.OWNER_ID, link.variationId))
        assertEquals("description_authoritative", authority.authority)
        assertEquals("stage1_generated", authority.origin)
        assertTrue(repository.isDescriptionLocked(child))
    }

    @Test
    fun nothingIsSavedWithoutAMoveOrFromAWorkThatChanged() = runBlocking {
        val parent = saveParent()
        val draft = repository.grabDraft(parent.id)
        assertEquals("unchanged", (runCatching { repository.saveGrab(draft) }.exceptionOrNull() as? GrabRefused)?.reason)
        val moved = draft.moved("灯台", -0.2, 0.0)
        database.openHelper.writableDatabase.execSQL("UPDATE history_payloads SET score_json = replace(score_json, '0.8', '0.7') WHERE id = ?",
            arrayOf<Any>(parent.id))
        assertTrue(runCatching { repository.saveGrab(moved) }.isFailure)
        repository.phoneLibrary.trashWork(parent.id)
        assertTrue(runCatching { repository.saveGrab(moved) }.isFailure)
        assertTrue(runCatching { repository.grabDraft(parent.id) }.exceptionOrNull() is GrabRefused)
        assertEquals(1, works())
    }

    @Test
    fun aWorkPackCarriesAMovedWorkAndItsAuthority() = runBlocking {
        val parent = saveParent()
        val child = repository.saveGrab(repository.grabDraft(parent.id).moved("灯台", -0.2, 0.0))
        val pack = java.io.ByteArrayOutputStream()
        requireNotNull(app.inku.mobile.data.workpack.WorkPackExport(database).all(context.cacheDir)).use { it.writeTo(pack) }
        val otherDatabase = openDatabase()
        val other = InkuRepository(context, otherDatabase, modelProviderOverride = NoModel)
        try {
            WorkPackReader.read(pack.toByteArray().inputStream(), context.cacheDir).use { assertEquals(2, other.importWorkPack(it)) }
            val back = requireNotNull(other.getHistoryById(child.id))
            assertEquals(child.normalizedDdl, back.normalizedDdl)
            assertTrue(other.isDescriptionLocked(back))
            val read = requireNotNull(other.readManagedHistory(AndroidWorkPipeline.OWNER_ID, back.id))
            assertNull(read.warning)
            assertEquals("ddl_authoritative", read.authority)
            val edge = requireNotNull(otherDatabase.lineageDao().getEdgeByChildId(requireNotNull(back.lineageNodeId)))
            assertEquals("layout_change", edge.derivationKind)
            assertEquals(1, (JSONObject(edge.metadataJson).get("moves") as JSONArray).length())
        } finally {
            other.close()
            otherDatabase.close()
        }
    }

    private companion object {
        const val DDL = "画面比1:1。\n背景を白で埋める。\n\n「灯台」\n画面の横0.6、縦0.4の位置に、幅0.1、高さ0.3の青の塗りの四角を1個置く。\n" +
            "画面の横0.6、縦0.22の位置に、直径0.08の黄の塗りの円を1個置く。\n\n「波の筋」\n画面の横0.0、縦0.8から横1.0、縦0.8まで、灰の細い線を1本引く。"

        const val IMAGE_DDL = """{"declared_ratio":{"height_units":1,"width_units":1},"image":{"original_height":1,"original_width":1,
            "sent":{"byte_len":1,"height":1,"media_type":"image/png","sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855","width":1}},
            "nearest_format_id":"square"}"""
    }
}
