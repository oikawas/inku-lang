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
}
