package app.inku.mobile.ui

import android.app.Application
import android.view.inputmethod.EditorInfo
import android.view.inspector.WindowInspector
import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.text.TextLayoutResult
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.ViewModelStore
import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.*
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import kotlinx.coroutines.runBlocking
import org.junit.*
import org.junit.runner.RunWith

/** Real studio and dialog, with only transient test data and no provider. */
@RunWith(AndroidJUnit4::class)
class PlacementEditingDeviceTest {
    @get:Rule val ui = createAndroidComposeRule<ComponentActivity>()
    private val store = ViewModelStore()
    private lateinit var db: InkuDatabase
    private lateinit var repository: InkuRepository
    private lateinit var vm: InkuViewModel
    private val phrase = "「円の左」（横0.3、縦0.5）に、赤い円を1個置く。"
    private val longText = "青い円を1個置く。\n".repeat(300) + "「上」（）に、赤い円を1個置く。\n$phrase\n"
    private var sends = 0

    private fun item(n: Int) = HistoryItemEntity(id = "fixture-$n", createdAt = n.toLong(), updatedAt = n.toLong(),
        originalInput = "test data", normalizedDdl = if (n == 3) longText else phrase, scoreJson = "{}",
        displaySvg = """<svg xmlns="http://www.w3.org/2000/svg" width="500" height="500"><rect width="500" height="500" fill="white"/></svg>""",
        stage1Model = null, stage2Model = null, renderMetadataJson = "{}", renderHash = "test$n",
        renderHashShort = "A00$n", colorCatalogId = "default", canvasAspect = "square",
        starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)

    @Before fun open() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        db = Room.inMemoryDatabaseBuilder(context, InkuDatabase::class.java).allowMainThreadQueries().build()
        repository = InkuRepository(context, db, modelProviderOverride = object : ModelProvider {
            override val providerId = "test"
            override suspend fun generate(request: ModelRequest): Nothing {
                sends++
                error("Unexpected model call")
            }
        })
        runBlocking {
            for (n in 1..3) {
                db.historyDao().insert(item(n))
                db.workAnnotationDao().upsert(WorkAnnotationEntity(item(n).id, "test data", false, 1))
            }
        }
        vm = ViewModelProvider(store, object : ViewModelProvider.Factory {
            @Suppress("UNCHECKED_CAST")
            override fun <T : ViewModel> create(modelClass: Class<T>): T =
                InkuViewModel(context.applicationContext as Application, repositoryOverride = repository) as T
        })[InkuViewModel::class.java]
        ui.setContent { InkuApp(vm, legacy = true) }
        ui.waitForIdle()
        ui.runOnIdle { vm.selectHistory(item(3)) }
        selected(3)
    }

    @After fun close() {
        ui.runOnIdle { store.clear() }
        runBlocking { repository.close() }
        db.close()
        Assert.assertEquals(0, sends)
    }

    private fun selected(n: Int) {
        ui.waitUntil(15000) { vm.state.value.selectedHistory?.id == item(n).id }
    }

    private fun waitForTag(tag: String) {
        ui.waitUntil(15000) { ui.onAllNodesWithTag(tag).fetchSemanticsNodes().size == 1 }
    }

    @Test fun returningFromPlacementRestoresBothInstructionsAndRecord() {
        val draft = "$longText$phrase"
        val record = """{"schema":"inku.placement-record.v1","placements":[]}"""
        val other = item(2)
        ui.runOnIdle {
            vm.setDdl(draft)
            vm.setPlacementDraft(record)
            vm.openWorkActions(other)
        }
        ui.waitUntil(10000) { vm.state.value.workActionsTarget?.id == other.id }
        ui.runOnIdle {
            val answer = org.json.JSONObject().put("source", phrase.replace("0.3", "0.4"))
            vm.editPlacement(other, phrase, answer, null)
        }
        ui.waitUntil(10000) { vm.state.value.workContextId == other.id && vm.state.value.ddlEditorOpen }
        ui.runOnIdle {
            Assert.assertNull(vm.state.value.placementDraft)
            Assert.assertEquals(phrase.replace("0.3", "0.4"), vm.state.value.ddl)
            vm.applyPlacementAnswer(phrase, org.json.JSONObject().put("source", "stale"))
        }
        ui.runOnIdle {
            Assert.assertEquals(phrase.replace("0.3", "0.4"), vm.state.value.ddl)
            vm.closeDdlEditor()
            vm.closeWorkContext()
        }
        selected(3)
        Assert.assertEquals(draft, vm.state.value.ddl)
        Assert.assertEquals(record, vm.state.value.placementDraft)
    }

    @Test fun drawWhileComposingUsesPlacementNoticeAndReachesCanvasFit() {
        val original = "画面比16:9。\n右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。"
        val edited = original.replace("右下", "星のそば")
        val record = """{"schema":"inku.placement-record.v1","placements":[{"by":"completion","kind":"range",
            "numbers":["2/3","1","2/3","1"],"sentence":"\uFFFCに、赤い円を1個置く","words":"右下"}]}"""
        ui.runOnIdle {
            vm.setDdl(edited)
            vm.setPlacementDraft(record)
            vm.openDdlEditor()
        }
        waitForTag("ddl-range-input")
        val ja = vm.state.value.uiLanguage.code == "ja"
        val badge = placementText("words_changed", ja)
        val field = ui.onNodeWithTag("ddl-range-input")
        ui.waitUntil(15000) {
            val results = mutableListOf<TextLayoutResult>()
            field.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(results) }
            results.singleOrNull()?.layoutInput?.text?.text == edited.replace("）", "） ［$badge］")
        }
        fun capture(name: String, target: SemanticsMatcher) {
            val root = ui.onNode(isDialog() and hasAnyDescendant(target))
            val bitmap = root.captureToImage().asAndroidBitmap()
            java.io.File(ui.activity.cacheDir, name).outputStream().use {
                Assert.assertTrue(bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it))
            }
        }
        val strings = if (ja) app.inku.mobile.ui.i18n.InkuStringsJa else app.inku.mobile.ui.i18n.InkuStringsEn
        val notice = hasText(placementText("llm", ja), substring = true) and
            hasText(if (ja) "計 1 件" else "this edited or unplaced phrase", substring = true)
        ui.onNode(notice).assertIsDisplayed()
        capture("m11b3-notice.png", hasTestTag("ddl-range-input"))

        field.performSemanticsAction(SemanticsActions.RequestFocus)
        val addition = "\n青い円を1個置く。"
        val composing = edited + addition
        ui.runOnIdle {
            val connection = WindowInspector.getGlobalWindowViews().first { it.hasWindowFocus() }.findFocus()!!
                .onCreateInputConnection(EditorInfo())!!
            Assert.assertTrue(connection.setComposingText(addition, 1))
        }
        ui.waitUntil(15000) { vm.state.value.ddl != edited }
        Assert.assertEquals(composing, vm.state.value.ddl)
        ui.waitUntil(15000) { ui.onAllNodes(notice).fetchSemanticsNodes().size == 1 }
        // A different paper must stop the real draw path before rendering or calling any provider.
        Assert.assertNotNull(app.inku.mobile.data.model.canvasFitQuestion(composing, null, null,
            vm.state.value.selectedCanvasAspect, "ja"))
        capture("m11b3-composing.png", hasTestTag("ddl-range-input"))
        ui.onNodeWithTag("placement-draw").assertIsEnabled().performClick()
        ui.waitUntil(10000) { vm.state.value.canvasFitQuestion != null }
        capture("m11b3-fit.png", hasText(strings.canvasFitRun))
        ui.onNode(hasText(strings.cancel) and hasAnyAncestor(isDialog() and
            hasAnyDescendant(hasText(strings.canvasFitRun)))).performClick()
        ui.waitUntil(10000) { vm.state.value.canvasFitQuestion == null }
        Assert.assertEquals(composing, vm.state.value.ddl)
        Assert.assertFalse(vm.state.value.isDrawing)
    }

    @Test fun swipesOffTheMarkNavigateBothWays() {
        for (n in listOf(3, 2)) {
            ui.runOnIdle { vm.openWorkActions(item(n)) }
            waitForTag("show-placements")
            ui.onNodeWithTag("show-placements").performClick()
            ui.runOnIdle { vm.closeWorkActions() }
            waitForTag("placement-overlay")
            ui.onNodeWithTag("placement-overlay").performTouchInput {
                val a = Offset(width * .15f, height * .25f)
                val b = Offset(width * .85f, height * .25f)
                if (n == 3) swipe(b, a, 300) else swipe(a, b, 300)
            }
            selected(if (n == 3) 2 else 3)
            android.os.SystemClock.sleep(500)
        }
    }

    @Test fun composingJapaneseKeepsOtherPhrasesFoldedAndTagged() {
        ui.runOnIdle { vm.openDdlEditor() }
        waitForTag("ddl-range-input")
        val field = ui.onNodeWithTag("ddl-range-input")
        field.performSemanticsAction(SemanticsActions.RequestFocus)
        fun layout(): TextLayoutResult {
            val results = mutableListOf<TextLayoutResult>()
            field.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { Assert.assertTrue(it(results)) }
            return results.single()
        }
        fun checkDisplay(suffix: String) {
            val result = layout()
            val text = result.layoutInput.text.text
            Assert.assertTrue(text.takeLast(110), text.endsWith(suffix))
            Assert.assertTrue(text.takeLast(110), text.contains("「円の左」に"))
            Assert.assertTrue(text.takeLast(110), text.contains("［"))
            // The field scrolls to the caret. Locate the dotted underline by the
            // six-pixel dash period within the quoted label's horizontal bounds.
            val left = result.getBoundingBox(text.lastIndexOf("円の左")).left.toInt()
            val pixels = field.captureToImage().toPixelMap()
            val dotted = (0 until pixels.height).any { y ->
                (left until left + 6).any { x ->
                    (0 until 9).all { i ->
                        val start = x + i * 6
                        start + 3 < pixels.width &&
                            kotlin.math.abs(pixels[start, y].green - pixels[start + 3, y].green) > .2f
                    }
                }
            }
            Assert.assertTrue("Missing dotted label while editing $suffix, left=$left height=${pixels.height}", dotted)
        }
        ui.waitUntil(15000) { layout().layoutInput.text.text.contains("［") }
        val connection = ui.runOnIdle {
            WindowInspector.getGlobalWindowViews().first { it.hasWindowFocus() }.findFocus()!!
                .onCreateInputConnection(EditorInfo())!!
        }
        for (part in listOf("か", "かん", "かんじ", "漢字")) {
            ui.runOnIdle { Assert.assertTrue(connection.setComposingText(part, 1)) }
            checkDisplay(part)
        }
        ui.runOnIdle { Assert.assertTrue(connection.commitText("漢字", 1)) }
        checkDisplay("漢字")
        ui.waitUntil(10000) { vm.state.value.ddl == longText + "漢字" }
    }
}
