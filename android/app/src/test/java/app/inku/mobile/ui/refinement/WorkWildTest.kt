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
import org.junit.Assert.assertEquals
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
    }
}
