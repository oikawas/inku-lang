package app.inku.mobile.ui

import app.inku.mobile.data.db.productFile
import app.inku.mobile.data.model.DerivationKindRegistry
import app.inku.mobile.data.refinement.ComparisonPlanner
import app.inku.mobile.ui.i18n.InkuFailure
import app.inku.mobile.ui.i18n.InkuStringsJa
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ModelComparisonAuthorityTest {
    @Test fun noRecordedModelsDoNotBlockAnyChoice() {
        assertFalse(ComparisonPlanner.isModelChoiceBlocked("fixture:current", "", ""))
        assertFalse(ComparisonPlanner.isModelChoiceBlocked("fixture:other", "", ""))
        assertTrue(ComparisonPlanner.isModelChoiceBlocked("fixture:current", "fixture:current", ""))
    }
    @Test fun coreFixtureSelectsOnlyTheTwoRereads() {
        val cases = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/derivation-kinds.json").readText()).getJSONArray("cases")
        val rows = (0 until cases.length()).map { cases.getJSONObject(it) }
            .single { it.getString("id") == "derivation_kinds" }.getJSONObject("result").getJSONArray("kinds")
        val trueKinds = mutableSetOf<String>()
        for (i in 0 until rows.length()) {
            val row = rows.getJSONObject(i)
            val kind = row.getString("kind")
            assertEquals(kind, row.getBoolean("rereads_unchanged"), DerivationKindRegistry.rereadsUnchanged(kind))
            if (row.getBoolean("rereads_unchanged")) trueKinds += kind
        }
        assertEquals(setOf("composition_form_change", "model_comparison"), trueKinds)
        assertFalse(DerivationKindRegistry.rereadsUnchanged("unknown"))
    }

    @Test fun lockedParentRefusesBeforeDrawingAndUnlockedParentContinues() = runBlocking {
        var draws = 0
        val refusal = try {
            requireModelComparisonAllowed { true }
            draws++
            null
        } catch (error: InkuFailure) { error }
        assertEquals(InkuStringsJa.pipelineDdlAuthority, refusal?.text?.invoke(InkuStringsJa))
        assertEquals(0, draws)
        requireModelComparisonAllowed { false }
        draws++
        assertEquals(1, draws)
    }
}
