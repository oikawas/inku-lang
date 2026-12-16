package app.inku.mobile.ui

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.*
import app.inku.mobile.data.lineage.LineageGraphNode
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.pipeline.*
import app.inku.mobile.ui.i18n.*
import app.inku.mobile.ui.settings.*
import app.inku.mobile.ui.theme.inkuColorScheme
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import org.junit.Rule
import org.junit.runner.RunWith

/** Real settings and history sheets, isolated from the author's database. No draw or provider. */
@RunWith(AndroidJUnit4::class)
class PositionNotationDeviceTest {
    @get:Rule val ui = createAndroidComposeRule<ComponentActivity>()

    private fun capture(name: String, target: SemanticsMatcher) {
        ui.waitForIdle()
        ui.onNode(target).assertIsDisplayed()
        // The modal sheet lives in a separate window from the activity.
        val bitmap = if (name == "info" || name == "lineage") {
            val automation = InstrumentationRegistry.getInstrumentation().uiAutomation
            ui.onNodeWithText(if (name == "info") "a20-work" else "a20-node").assertExists()
            ui.runOnIdle { check(ui.activity.lifecycle.currentState == androidx.lifecycle.Lifecycle.State.RESUMED) }
            checkNotNull(automation.takeScreenshot())
        } else ui.onNode(isRoot() and hasAnyDescendant(target)).captureToImage().asAndroidBitmap()
        java.io.File(ui.activity.cacheDir, "a20-$name.png").outputStream().use {
            assertTrue(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it))
        }
    }

    @Test fun independentSettingsAndRecordedWork() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val db = Room.inMemoryDatabaseBuilder(context, InkuDatabase::class.java).allowMainThreadQueries().build()
        val store = ViewModelStore()
        var calls = 0
        val repository = InkuRepository(context, db, modelProviderOverride = object : ModelProvider {
            override val providerId = "test"
            override suspend fun generate(request: ModelRequest): Nothing {
                calls++
                error("No model expected")
            }
        })
        try {
            val work = runBlocking { savedWork(db) }
            val saved = runBlocking { repository.readManagedHistory(AndroidWorkPipeline.OWNER_ID, work.id) }
            assertNotNull(saved?.warning ?: "Expected saved context", saved?.forkContextJson)
            val history = runBlocking { repository.loadLineage(work.lineageNodeId!!) }!!
            assertEquals(PositionNotation.Words, (history.nodes.single() as LineageGraphNode.Work).history?.placement)
            assertTrue(runBlocking { db.historyDao().positionLinks("other", listOf(work.id)) }.isEmpty())
            val vm = ViewModelProvider(store, object : ViewModelProvider.Factory {
                @Suppress("UNCHECKED_CAST")
                override fun <T : ViewModel> create(modelClass: Class<T>): T =
                    InkuViewModel(context.applicationContext as Application, repositoryOverride = repository) as T
            })[InkuViewModel::class.java]
            var details by mutableStateOf(false)
            var info by mutableStateOf(false)
            var english by mutableStateOf(false)
            ui.setContent {
                val state by vm.state.collectAsState()
                MaterialTheme(colorScheme = inkuColorScheme(true)) {
                    if (details) app.inku.mobile.ui.lineage.LineageDetailSheet(
                        history.nodes.single(), history, {}, {}, {}, { details = false },
                    )
                    else if (info) GenerationInfoSheet(work, vm) { info = false }
                    else CompositionLocalProvider(
                        LocalUiLanguage provides if (english) UiLanguage.En else UiLanguage.Ja,
                        LocalStrings provides if (english) InkuStringsEn else InkuStringsJa,
                    ) {
                        androidx.compose.material3.Surface { DrawDefaultsSettingsPanel(state, vm) }
                    }
                }
            }
            val words = hasText("言葉と数")
            val numbers = hasText("数だけ")
            fun assertChoice(chosen: SemanticsMatcher, other: SemanticsMatcher) {
                ui.onNodeWithText(if (english) "Position notation" else "位置の書き方").performScrollTo().assertIsDisplayed()
                ui.onNode(chosen).performScrollTo().assertIsDisplayed().assertIsSelected()
                ui.onNode(other).assertIsDisplayed().assertIsNotSelected()
            }
            assertChoice(words, numbers)
            capture("words", words)
            ui.onNode(numbers).performClick()
            ui.waitUntil(10000) {
                val raw = runBlocking { repository.getSetting(SETTING_KEY_DRAW_DEFAULTS) }
                DrawDefaultsState.fromJson(raw).describe.placement == PositionNotation.Numbers
            }
            assertChoice(numbers, words)
            capture("numbers", numbers)
            ui.onNodeWithText("記述バッチ").performScrollTo().performClick()
            assertChoice(words, numbers)
            ui.onNodeWithText("画像").performScrollTo().performClick()
            ui.onNode(hasText("位置の書き方", substring = true)).assertDoesNotExist()
            ui.onNodeWithText("記述").performScrollTo().performClick()
            assertChoice(numbers, words)
            ui.runOnIdle { english = true }
            val wordsEn = hasText("Words and coordinates")
            val numbersEn = hasText("Coordinates only")
            assertChoice(numbersEn, wordsEn)
            capture("numbers-en", numbersEn)
            ui.onNode(wordsEn).performClick()
            assertChoice(wordsEn, numbersEn)
            capture("words-en", wordsEn)
            ui.onNode(numbersEn).performClick()
            assertChoice(numbersEn, wordsEn)
            ui.runOnIdle { english = false; info = true }
            val label = hasText("位置の書き方")
            ui.waitForIdle()
            val record = runBlocking { vm.savedWorkContext(work.id) }
            assertEquals(PositionNotation.Words, PositionNotation.forWork(work.drawRoute, record))
            val sheet = ui.onNode(hasScrollAction())
            sheet.performTouchInput { swipeUp() }
            ui.waitForIdle()
            ui.waitUntil(10000) { ui.onAllNodes(label).fetchSemanticsNodes().isNotEmpty() }
            ui.onNode(label).performScrollTo().assertIsDisplayed()
            ui.onNodeWithText("言葉と数").assertIsDisplayed()
            capture("info", label)
            ui.runOnIdle { details = true }
            ui.onNodeWithText("a20-node").assertIsDisplayed()
            ui.onNode(label).assertIsDisplayed()
            ui.onNode(words).assertIsDisplayed()
            capture("lineage", label)
            assertEquals(0, calls)
        } finally {
            ui.runOnIdle { store.clear() }
            runBlocking { repository.close() }
            db.close()
        }
    }

    private suspend fun savedWork(db: InkuDatabase): HistoryItemEntity {
        val source = "画面の横0.5、縦0.5の位置に、直径0.3の赤い円を1個置く。"
        val work = HistoryItemEntity(id = "a20-work", createdAt = 1, updatedAt = 1, originalInput = "test data",
            normalizedDdl = source, scoreJson = "{}", displaySvg = """<svg xmlns="http://www.w3.org/2000/svg"/>""",
            stage1Model = null, stage2Model = null, renderMetadataJson = """{"render_canvas_aspect_ratio":1}""",
            renderHash = "test", renderHashShort = "test", colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
            drawRoute = "read_and_draw", lineageNodeId = "a20-node")
        val config = SharedPipelineConfigBuilder(NativePipelineBridge).build(SharedPipelineConfigRequest(
            "ja", "square", "default", renderSeed = 7, route = "read_and_draw", plugins = PluginInstallation.bundled(false)))
        val hash = java.security.MessageDigest.getInstance("SHA-256").digest(source.encodeToByteArray())
            .joinToString("") { "%02x".format(it) }
        val snapshot = JSONObject("""{"variation_id":"a20","authority":{"authority":"description_authoritative",
            "origin":"stage1_generated","protocol_version":"inku.variation-authority.v1","revision":"1"},
            "document":{"language":"ja","macro_locks":[],"saijiki":"inku.saijiki.v5","source":"$source"},
            "delivery":{"source_digest":"$hash"}}""").put("config", JSONObject(config.configJson))
        val host = """{"host_options":{},"color_maps":{},"macro_catalog":{"definition_locks":[],"diagnostics":[]}}"""
        val diagnostics = """{"downstream_diagnostics":[],"relation_omissions":[],"render_diagnostics":null,
            "resource_execution":null,"resource_omissions":[],"upstream_diagnostics":[]}"""
        val link = RoomSharedPipelineStore.buildSavedHistoryLink(work, ManagedHistoryLinkInput(
            AndroidWorkPipeline.OWNER_ID, "a20", "1", hash, snapshot.toString(), host, diagnostics))
        db.historyDao().insert(work.copy(renderMetadataJson = JSONObject(work.renderMetadataJson)
            .put("pipeline_diagnostics", JSONObject(diagnostics)).toString()))
        db.workAnnotationDao().upsert(WorkAnnotationEntity(work.id, "test data", false, 1))
        db.lineageDao().insertNode(LineageNodeEntity(id = work.lineageNodeId!!, historyId = work.id))
        val compact = SavedContextStorage.compact(link.forkContextBytes.decodeToString())
        db.sharedPipelineDao().insertHistoryLink(SavedContextStorage.storageLink(link, compact))
        SavedContextStorage.writeBodies(db.openHelper.writableDatabase, link.ownerId, work.id, compact.getJSONArray("bodies"))
        return work
    }
}
