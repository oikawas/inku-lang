package app.inku.mobile.ui

import app.inku.mobile.data.db.productFile
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The instructions' heading on the write screen (2026-12-11): with 指示書を新規作成
 * beside it, a fixed row left the 歳時記 pill too little room and cut its word
 * short on a phone. The line now wraps, as Web `DdlViewer` and Swift's phone
 * `WrappingHStack` do. The screen needs a device to run, so the source is read,
 * as InkuIconWiringTest does.
 */
class DdlHeadingRowWrapTest {
    private val app by lazy {
        productFile("android/app/src/main/java/app/inku/mobile/ui/InkuApp.kt").readText()
    }

    private fun body(start: String, end: String): String {
        val from = app.indexOf(start)
        val to = app.indexOf(end, from + start.length)
        assertTrue("$start not found", from >= 0 && to > from)
        return app.substring(from, to)
    }

    @Test
    fun theHeadingLineWrapsAndKeepsItsActionsTogetherAtTheirNaturalWidth() {
        val line = body("if (interpretationOpen) {", "if (state.saijikiOpen)")
        assertTrue(line, line.contains("FlowRow("))
        assertFalse("a fixed row cuts the pill's word short", Regex("""(?m)^\s*Row\(""").containsMatchIn(line))
        assertTrue(line.indexOf("DdlHeading(") in 0 until line.indexOf("DdlActionRow("))
        // Placed on a line by its whole width, then given the rest of that line.
        assertTrue(line, line.contains("Modifier.weight(1f).width(IntrinsicSize.Max)"))
    }

    @Test
    fun theActionsAreNotWrappedInAFullWidthRowOfTheirOwn() {
        val actions = body("private fun DdlActionRow(", "\n}\n")
        assertFalse("a full-width row always pushes the actions under the heading", actions.contains("WrapRow("))
        assertFalse(actions, actions.contains("fillMaxWidth"))
        assertTrue(actions, actions.contains("Alignment.End"))
        assertTrue(actions, actions.contains("if (state.ddlNewAvailable()) DdlNewEntry(state, viewModel)"))
        assertTrue(actions, actions.contains("MiniPill(S.saijiki"))
    }
}
