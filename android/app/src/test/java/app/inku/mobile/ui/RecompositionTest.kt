package app.inku.mobile.ui

import app.inku.mobile.pipeline.RecompositionInfo
import app.inku.mobile.pipeline.RecompositionMove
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

    @Test
    fun candidatesShowTheAuthorsModeNamesAndMovementsOrWhyTheRangesStay() {
        assertEquals("原理に沿う", InkuStringsJa.recomposeModeLabel("principled"))
        assertEquals("偶然に委ねる", InkuStringsJa.recomposeModeLabel("chance"))
        assertEquals("By principle", InkuStringsEn.recomposeModeLabel("principled"))
        assertEquals("By chance", InkuStringsEn.recomposeModeLabel("chance"))
        assertEquals(
            listOf("1: 右下 → 左上"),
            recompositionLines(RecompositionInfo(moves = listOf(RecompositionMove(0, "右下", "左上"))), InkuStringsJa),
        )
        assertEquals(
            listOf("1: bottom right → top left"),
            recompositionLines(RecompositionInfo(moves = listOf(RecompositionMove(0, "bottom right", "top left"))), InkuStringsEn),
        )
        assertEquals(
            listOf("この作品には数で書いた範囲が無い。", "指示書は変えず、配置の seed を変えて描き直しました。"),
            recompositionLines(RecompositionInfo(unchangedReason = "nothing_to_move"), InkuStringsJa),
        )
        assertEquals(
            listOf("There are too many combinations to find another composition.", "Redrawn with a new composition seed; the instructions are unchanged."),
            recompositionLines(RecompositionInfo(unchangedReason = "unsolved"), InkuStringsEn),
        )
        assertEquals(
            listOf(
                "範囲も場所も書かれていない文があるため、指示書の範囲は選び直せない。",
                "指示書は変えず、配置の seed を変えて描き直しました。",
            ),
            recompositionLines(RecompositionInfo(unchangedReason = "unplaced_sentence"), InkuStringsJa),
        )
        assertEquals(
            listOf(
                "A sentence states no range or place, so the ranges in the instructions cannot be chosen again.",
                "Redrawn with a new composition seed; the instructions are unchanged.",
            ),
            recompositionLines(RecompositionInfo(unchangedReason = "unplaced_sentence"), InkuStringsEn),
        )
    }
}
