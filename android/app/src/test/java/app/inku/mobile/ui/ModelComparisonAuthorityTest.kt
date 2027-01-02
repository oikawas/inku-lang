package app.inku.mobile.ui

import app.inku.mobile.data.refinement.ComparisonPlanner
import org.junit.Assert.*
import org.junit.Test

class ModelComparisonAuthorityTest {
    @Test fun noRecordedModelsDoNotBlockAnyChoice() {
        assertFalse(ComparisonPlanner.isModelChoiceBlocked("fixture:current", "", ""))
        assertFalse(ComparisonPlanner.isModelChoiceBlocked("fixture:other", "", ""))
        assertTrue(ComparisonPlanner.isModelChoiceBlocked("fixture:current", "fixture:current", ""))
    }
}
