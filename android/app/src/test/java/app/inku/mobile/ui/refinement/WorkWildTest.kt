package app.inku.mobile.ui.refinement

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.drawnWild
import app.inku.mobile.data.refinement.RefinementParent
import app.inku.mobile.data.refinement.SeriesReading
import app.inku.mobile.data.refinement.seriesReadingRequest
import app.inku.mobile.data.refinement.seriesWordsRequest
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.withOwnWild
import app.inku.mobile.ui.withRunWild
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A drawing made from a saved work takes the stroke limit the work records, not the app's setting. */
class WorkWildTest {
    private fun work(column: Boolean?, metadata: String = "{}") = HistoryItemEntity(
        id = "work", createdAt = 0, updatedAt = 0, originalInput = "赤い円。",
        normalizedDdl = "赤い円を置く。", scoreJson = "{}", displaySvg = "<svg/>",
        stage1Model = null, stage2Model = null, renderMetadataJson = metadata,
        renderHash = "hash", renderHashShort = "hash", colorCatalogId = "default", canvasAspect = "square",
        starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null, renderWild = column,
    )

    /** Each work beside the value it was drawn with; a work that recorded none was drawn within the limit. */
    private val works = listOf(
        work(true) to true,
        work(false) to false,
        work(null, """{"render_wild":true}""") to true,
        work(null) to false,
    )

    private fun source(relative: String): String =
        listOf(File("src/main/java/app/inku/mobile/$relative"), File("app/src/main/java/app/inku/mobile/$relative"))
            .first(File::exists).readText()

    private fun function(name: String): String = source("ui/InkuViewModel.kt").let { text ->
        assertTrue("$name was not found", text.contains("fun $name("))
        text.substringAfter("fun $name(").split(Regex("\n    (?:private |internal |suspend )*fun "))[0]
    }

    private fun sheet(file: String, name: String): String =
        source("ui/refinement/$file").substringAfter("internal fun $name(").substringBefore("\n}\n")

    @Test
    fun aRefinementOfASavedWorkFollowsItsRecordWhateverTheSettingSays() {
        for ((item, recorded) in works) for (setting in listOf(true, false)) {
            assertEquals(recorded, item.drawnWild)
            assertEquals(recorded, RefinementParent.of(item, item.originalInput).renderWild)
            for (reading in listOf(SeriesReading.Model, SeriesReading.Form("grid"))) {
                assertEquals(recorded, seriesReadingRequest(item, item.originalInput, null, reading, "model", PositionNotation.Words).renderWild)
            }
            val defaults = PaintRequest("", stage1Model = "model", stage2Model = "model",
                colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderWild = setting)
            assertEquals(recorded, seriesWordsRequest(item, "青い円。", defaults).renderWild)
        }
    }

    @Test
    fun theTwoWindowsStartFromTheRecordAndLeaveTheSettingAlone() {
        for ((file, name) in listOf("CompositionAndPlaceSheets.kt" to "CompositionFormSheet", "RefinementSheets.kt" to "WorkSketchBottomSheet")) {
            val body = sheet(file, name)
            assertTrue("$name starts from the record", body.contains("var wild by remember(item.id) { mutableStateOf(item.drawnWild) }"))
            assertTrue("$name shows its own value", body.contains("checked = wild,"))
            assertFalse("$name reads the setting", body.contains("state.renderWild"))
            assertFalse("$name writes the setting", body.contains("setRenderWild"))
        }
        assertTrue(sheet("CompositionAndPlaceSheets.kt", "CompositionFormSheet")
            .contains("viewModel.redrawWithCompositionForm(item, selectedForm, selectedMainLaw, wild)"))
        val sketch = sheet("RefinementSheets.kt", "WorkSketchBottomSheet")
        assertTrue(sketch.contains("viewModel.redrawWorkSketchText(item, draft, wild)"))
        assertTrue(sketch.contains("viewModel.redrawWorkSketch(item, mode, wild)"))
    }

    @Test
    fun theDrawingTakesTheWindowsValue() {
        val composition = function("redrawWithCompositionForm")
        assertTrue(composition.contains("renderWild = wild,"))
        assertFalse(composition.contains("current.renderWild"))
        for (name in listOf("redrawSketch", "redrawSketchText")) {
            val body = function(name)
            assertTrue("$name without a window follows the record", body.contains("wild: Boolean = item.drawnWild"))
            assertTrue("$name hands its value on", Regex("""startSketchRedraw\(.*, wild\)""").containsMatchIn(body))
        }
        val sketch = function("startSketchRedraw")
        assertTrue(Regex("""runSubmit\(current, .*wild = wild\)""").containsMatchIn(sketch))
        assertFalse("the setting is not changed on the way", sketch.contains("renderWild"))
        assertTrue(function("runSubmit").contains("renderWild = wild,"))
    }

    @Test
    fun aStoppedRunOfAWorkGivesTheFieldItsOwnValueBack() {
        for (own in listOf(true, false)) {
            val field = InkuUiState(renderWild = own)
            val stopped = field.withRunWild(!own, ofWork = true)
            assertEquals("the run goes on with its own", !own, stopped.renderWild)
            // Presented again after a declined proposal, the field's value is still the first one.
            assertEquals(field, stopped.withRunWild(!own, ofWork = true).withOwnWild())
            assertEquals("a run of new words is the field's", !own, field.withRunWild(!own, ofWork = false).withOwnWild().renderWild)
            assertEquals(field, field.withRunWild(null, ofWork = true).withOwnWild())
        }
        assertTrue(function("presentPipelineView").contains(".withRunWild("))
        assertTrue("saving or opening a work", function("adoptSavedHistory").contains("update(localState.value.withOwnWild())"))
        assertTrue("going back from a work", function("closeWorkContext").contains(".withOwnWild().restoreAuthoring(source)"))
        assertTrue("stopping", function("stopDrawing").contains("localState.value.withOwnWild()"))
    }
}
