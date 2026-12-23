package app.inku.mobile.data

import app.inku.mobile.data.refinement.RefinementRoute
import app.inku.mobile.llm.ModelRoutingDefaults
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ModelRecordTest {
    @Test fun rowNullDoesNotBecomeTextOrFallback() {
        val row = JSONObject().put("stage1_model", JSONObject.NULL).put("stage2_model", "fixture:used")
        assertNull(recordedModel(row, "stage1_model", "fixture:selected"))
        assertEquals("fixture:used", recordedModel(row, "stage2_model", "fixture:selected"))
        assertNull(recordedModel(row, "missing", "fixture:selected"))
        assertEquals("fixture:selected", recordedModel(null, "stage1_model", "fixture:selected"))
        assertNull(savedRefinementModel(null, null))
        assertEquals("fixture:used", savedRefinementModel(null, "fixture:used"))
    }

    @Test fun refinementUsesTheVisibleModelWhenTheParentHasNone() {
        assertEquals("fixture:selected", refinementModel(null, "", "fixture:selected", RefinementRoute.ComposeFromDdl))
        assertEquals(ModelRoutingDefaults.stage1, refinementModel(null, "", null, RefinementRoute.Paint))
        assertEquals("fixture:recorded", refinementModel(null, "fixture:recorded", "fixture:selected", RefinementRoute.Paint))
        assertEquals("fixture:comparison", refinementModel("fixture:comparison", "", "fixture:selected", RefinementRoute.Paint))
        assertEquals("", refinementModel(null, "", "fixture:selected", RefinementRoute.RenderFromScore))
    }
}
