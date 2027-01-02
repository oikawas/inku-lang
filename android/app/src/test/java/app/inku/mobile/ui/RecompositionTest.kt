package app.inku.mobile.ui

import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.junit.Assert.assertEquals
import org.junit.Test

class RecompositionTest {
    @Test
    fun placementReasonsAndNumberDiagnosticsHaveTranslations() {
        val reasons = listOf(
            "missing_placement_record", "no_eligible_placement", "nothing_to_move", "laws_placed",
            "not_canonical", "unsupported_sentence", "unplaced_sentence", "author_range", "no_other_answer",
            "same_ranges", "unsolved", "not_canonical_after", "binding_unavailable", "invalid_request",
            "internal_invariant", "internal", "invalid_response", "recompose_failed",
        )
        for (strings in listOf(InkuStringsJa, InkuStringsEn)) {
            for (reason in reasons) {
                org.junit.Assert.assertNotEquals(reason, strings.recomposeReason("unknown"), strings.recomposeReason(reason))
            }
            for (reason in listOf("unsupported_surface_without_face", "unsupported_surface_brushmarks", "unsupported_process", "unsupported_surface_fineness", "unsupported_surface_underlayer", "unsupported_continuity_without_line", "unsupported_fade", "fade_direction_off_axis", "saijiki_migration_required", "edition_not_migrated", "edition_unknown", "invalid_exact_decimal", "invalid_numeric_position", "unsupported_numeric_position", "geometry_extent_out_of_bounds", "missing_entity_head", "missing_action_entity", "missing_position_entity", "missing_layout_direction_entity")) {
                org.junit.Assert.assertNotEquals(reason, strings.pipelineDiagnostic(reason))
            }
            assertEquals("unknown", strings.pipelineDiagnostic("unknown"))
        }
    }

}
