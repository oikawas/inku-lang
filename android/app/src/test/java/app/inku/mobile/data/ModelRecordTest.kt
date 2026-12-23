package app.inku.mobile.data

import app.inku.mobile.data.refinement.RefinementRoute
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.llm.ModelRoutingDefaults
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ModelRecordTest {
    @Test fun retainedWorkCopiesBothParentModelFieldsExactly() {
        val parent = HistoryItemEntity(id = "parent", createdAt = 0, updatedAt = 0, originalInput = "",
            normalizedDdl = "", scoreJson = "{}", displaySvg = "<svg/>", stage1Model = null, stage2Model = null,
            renderMetadataJson = "{}", renderHash = "hash", renderHashShort = "hash", colorCatalogId = "default",
            canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        assertEquals(null to null, retainedModels(parent))
        assertEquals("first" to "second", retainedModels(parent.copy(stage1Model = "first", stage2Model = "second")))
        assertEquals("first" to null, retainedModels(parent.copy(stage1Model = "first")))
    }
    @Test fun rowNullDoesNotBecomeTextOrFallback() {
        val row = JSONObject().put("stage1_model", JSONObject.NULL).put("stage2_model", "fixture:used")
        assertNull(recordedModel(row, "stage1_model", "fixture:selected"))
        assertEquals("fixture:used", recordedModel(row, "stage2_model", "fixture:selected"))
        assertNull(recordedModel(row, "missing", "fixture:selected"))
        assertEquals("fixture:selected", recordedModel(null, "stage1_model", "fixture:selected"))
        assertEquals(null to null, savedRefinementModels(null, null, RefinementRoute.RenderFromScore))
        assertEquals(null to "fixture:used", savedRefinementModels(null, "fixture:used", RefinementRoute.RenderFromScore))
        assertEquals("fixture:first" to "fixture:second", savedRefinementModels("fixture:first", "fixture:second", RefinementRoute.RenderFromScore))
        assertEquals("fixture:used" to "fixture:used", savedRefinementModels(null, "fixture:used", RefinementRoute.Paint))
    }

    @Test fun refinementUsesTheVisibleModelWhenTheParentHasNone() {
        assertEquals("fixture:selected", refinementModel(null, "", "fixture:selected", RefinementRoute.ComposeFromDdl))
        assertEquals(ModelRoutingDefaults.stage1, refinementModel(null, "", null, RefinementRoute.Paint))
        assertEquals("fixture:recorded", refinementModel(null, "fixture:recorded", "fixture:selected", RefinementRoute.Paint))
        assertEquals("fixture:comparison", refinementModel("fixture:comparison", "", "fixture:selected", RefinementRoute.Paint))
        assertEquals("", refinementModel(null, "", "fixture:selected", RefinementRoute.RenderFromScore))
    }
}
