package app.inku.mobile.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class DrawRouteTest {
    @Test fun flowAndSavedConditionsFollowTheWork() {
        val words = drawFlow(DrawRoute.ReadAndDraw, true, true, app.inku.mobile.ui.i18n.InkuStringsJa)
        assertEquals(listOf("記述", "写生", "構図と法則", "書く", "見比べ", "配色", "画"), words.map { it.label })
        assertEquals(listOf(DrawFlowKind.End, DrawFlowKind.Switch, DrawFlowKind.Switch, DrawFlowKind.Fixed, DrawFlowKind.Fixed, DrawFlowKind.Switch, DrawFlowKind.End), words.map { it.kind })
        assertEquals(listOf("Description", "Fill the plan", "Composition and laws", "Colors", "Picture"),
            drawFlow(DrawRoute.Stages, false, false, app.inku.mobile.ui.i18n.InkuStringsEn).map { it.label })
    }

    /** 2026-12-07: colors with nothing to choose say why in words; other reasons are shown as they are. */
    @Test fun colorsWithNothingToChooseSayWhy() {
        fun colorsRow(fallback: String) = descriptionDetails(
            org.json.JSONObject().put("composition", org.json.JSONObject().put("colors",
                org.json.JSONObject().put("state", "fallback").put("fallback", fallback))),
            app.inku.mobile.ui.i18n.InkuStringsJa,
        ).single { it.first == "配色" }.second
        assertEquals("fallback · 記述が全ての色を言うので、塗り替えない", colorsRow("nothing_to_choose"))
        assertEquals("fallback · prompt", colorsRow("prompt"))
    }
}
