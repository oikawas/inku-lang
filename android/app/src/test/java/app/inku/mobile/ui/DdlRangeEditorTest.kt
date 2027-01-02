package app.inku.mobile.ui

import org.junit.Assert.*
import org.junit.Test

class DdlRangeEditorTest {
    private val phrases = "「円の左」（横0.3、縦0.5）に、点を置く。\n右下（横2/3〜1、縦2/3〜1）に、円。"

    @Test fun readingTogglesBothNamesAndKeepsNumbersOpen() {
        val ranges = ddlNamedRanges(phrases, table, allQuotes = true)
        assertEquals(listOf(true, false), ranges.map { it.quoted })
        var edit: DdlRangeEdit? = null
        fun tap(index: Int, number: Boolean = false) {
            val span = displayDdlRanges(phrases, table, edit?.range?.start, ranges).spans[index]
            edit = span.tap(phrases, edit, if (number) span.end - 2 else span.start)
        }
        for (index in ranges.indices) {
            tap(index)
            assertEquals(ranges[index], edit?.range)
            tap(index, number = true)
            assertEquals(ranges[index], edit?.range)
            tap(index)
            assertNull(edit)
            tap(index)
            assertEquals(ranges[index], edit?.range)
        }
    }

    @Test fun pendingAnalysisMapsOnlyUntouchedPhrasesThroughoutJapaneseComposition() {
        val first = "「円の左」（横0.3、縦0.5）に、点を置く。"
        val second = "「青い円」（横0.8、縦0.5）に、円を置く。"
        val initial = "$first\n$second"
        val rows = ddlNamedRanges(initial, table, allQuotes = true)
        assertEquals(2, rows.size)
        val tags = rows.map { DdlEditorPlacementTag(it.end, " ［まだ置いていない］", it.index, it.start) }
        val before = DdlPresentation(initial, rows, tags)
        val input = "😀かんじ\n$initial"
        val during = before.mapped(input)
        val edited = input.replace("かんじ", "漢字").replace("0.3", "0.42")
        val committed = during.mapped(input.replace("かんじ", "漢字"))
        val changed = committed.mapped(edited)
        assertEquals(edited.indexOf("「青い円」"), changed.ranges.single().start)
        assertNull(changed.placements.single().markIndex)
        assertEquals(changed.ranges.single().end, changed.placements.single().offset)
        val main = displayDdlRanges(edited, table, ranges = changed.ranges)
        assertTrue(main.text.contains("0.42"))
        assertFalse(main.text.contains("0.8"))
        assertEquals(1, main.spans.count { it.folded })
        assertTrue(changed.mapped("別の作品").ranges.isEmpty())
    }

    private val table = CompositionRangeTable.load {
        """{"schema":"inku.composition-ranges.v1","ranges":[
          {"key":"cell-22","words":{"ja":"右下","en":"bottom right"},"bounds":[[2,3],[2,3],[1,1],[1,1]]},
          {"key":"cell-00","words":{"ja":"左上","en":"top left"},"bounds":[[0,1],[0,1],[1,3],[1,3]]},
          {"key":"cell-12","words":{"ja":"下中央","en":"bottom center"},"bounds":[[1,3],[2,3],[2,3],[1,1]]}
        ]}"""
    }
}
