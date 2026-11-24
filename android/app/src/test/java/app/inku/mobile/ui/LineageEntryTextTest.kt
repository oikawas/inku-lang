package app.inku.mobile.ui

import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.junit.Assert.assertEquals
import org.junit.Test

class LineageEntryTextTest {
    @Test
    fun matchesTheWebLabelAndTooltip() {
        val ja = InkuStringsJa
        val en = InkuStringsEn
        assertEquals(
            LineageEntryText("系譜 3-2", "作品の派生関係を表示します。3-2 は、この系譜のいちばん深い世代が 3、表示中の作品が 2 世代目であることを表します（起点が 1）。"),
            lineageEntryText(ja, true, false, 3, 2),
        )
        assertEquals(
            LineageEntryText("Lineage 3-2", "Shows how this work was derived. 3-2 means the deepest generation in this lineage is 3 and the displayed work is generation 2 (the origin is 1)."),
            lineageEntryText(en, true, false, 3, 2),
        )
        assertEquals(
            LineageEntryText("系譜 1-1", "作品の派生関係を表示します。1-1 は、この系譜のいちばん深い世代が 1、表示中の作品が 1 世代目であることを表します（起点が 1）。"),
            lineageEntryText(ja, true, false, null, null),
        )
        assertEquals(
            LineageEntryText("Lineage 1-1", "Shows how this work was derived. 1-1 means the deepest generation in this lineage is 1 and the displayed work is generation 1 (the origin is 1)."),
            lineageEntryText(en, true, false, null, null),
        )
        for ((hasWork, pending) in listOf(true to true, false to false)) {
            assertEquals(LineageEntryText("系譜", "作品の派生関係を表示します。"), lineageEntryText(ja, hasWork, pending, null, null))
            assertEquals(LineageEntryText("Lineage", "Shows how this work was derived."), lineageEntryText(en, hasWork, pending, null, null))
        }
        assertEquals("系譜 3-3", lineageEntryText(ja, true, false, 2, 3).label)
    }
}
