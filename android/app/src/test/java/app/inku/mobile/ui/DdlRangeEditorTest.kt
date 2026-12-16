package app.inku.mobile.ui

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.toTextFieldBuffer
import androidx.compose.ui.text.TextRange
import org.junit.Assert.*
import org.junit.Test

class DdlRangeEditorTest {
    @Test
    fun pluginCompletionMatchesEitherLanguageWithCompatibilityNormalizationAndConsumesOneCloser() {
        val entry = org.json.JSONObject()
            .put("surface_ja", org.json.JSONArray().put("若葉").put("わかば").put("ワカバ"))
            .put("surface_en", org.json.JSONArray().put("young leaves"))
        assertTrue(pluginCompletionMatches(entry, "ＹＯＵＮＧ"))
        assertTrue(pluginCompletionMatches(entry, "ﾜｶﾊﾞ"))
        assertTrue(pluginCompletionMatches(entry, "LeAvEs"))
        assertFalse(pluginCompletionMatches(entry, "other"))
        assertEquals(5, pluginCompletionEnd("{abc}.", 4))
        assertEquals(5, pluginCompletionEnd("｛abc｝。", 4))
        assertEquals(4, pluginCompletionEnd("{abc.", 4))
        assertEquals(4, pluginCompletionEnd("{abc", 4))
        val ja = app.inku.mobile.ui.i18n.InkuStringsJa
        val en = app.inku.mobile.ui.i18n.InkuStringsEn
        assertEquals("入っていない名前です。", ja.pluginEditorReason("plugin_name_mismatch", null, emptyList()))
        assertEquals("This name is not installed.", en.pluginEditorReason("plugin_not_installed", null, emptyList()))
        assertEquals("物の語", pluginKindLabel("object", ja))
        assertEquals("Object word", pluginKindLabel("object", en))
        assertEquals("Scene word", pluginKindLabel("scene", en))
    }
    @Test
    fun completionTagsKeepUtf16OffsetsRawClipboardAndImeAndOnlyEditedWordsHaveANote() {
        val ja = app.inku.mobile.ui.i18n.InkuStringsJa
        val en = app.inku.mobile.ui.i18n.InkuStringsEn
        val source = "🖼\n右下（横2/3〜1、縦2/3〜1）に、円。\n左上（横0〜1/3、縦0〜1/3）に、点。\n下中央（横1/3〜2/3、縦2/3〜1）に、線。"
        val names = listOf("右下", "左上", "下中央")
        val ranges = names.mapIndexed { index, name ->
            val start = source.indexOf(name)
            app.inku.mobile.pipeline.CompletionRangeState(start, source.indexOf('）', start) + 1,
                listOf("completed", "numbers_changed", "words_changed")[index])
        }
        val state = TextFieldState(source, initialSelection = TextRange(source.length))
        val projection = ddlEditorProjection(DdlEditorSnapshot(source, state.selection, focused = false), table,
            completionRangeEditorTags(ranges, ja))
        val output = state.toTextFieldBuffer()
        projection.applyTo(output)
        assertEquals("🖼\n右下 ［補完］に、円。\n左上 ［数を直した］に、点。\n下中央 ［言葉を直した］に、線。", output.toString())
        assertEquals(source, state.text.toString())
        assertEquals("言葉を直した範囲が 1 つあります。描くと補完がその範囲の数を書き直し、承認を求めます。", completionRangeEditorNote(ranges, ja))
        assertEquals("One range has edited words. Drawing asks the completion to rewrite its numbers and asks for your approval.", completionRangeEditorNote(ranges, en))
        assertEquals("2 ranges have edited words. Drawing asks the completion to rewrite their numbers and asks for your approval.", completionRangeEditorNote(listOf(ranges.last(), ranges.last()), en))
        assertNull(completionRangeEditorNote(ranges.take(2), ja))
        assertEquals(listOf(" ［completion］", " ［numbers edited］", " ［words edited］"), completionRangeEditorTags(ranges, en).map { it.text })
        val selected = TextFieldState(source, initialSelection = TextRange(0, source.length))
        val selectedOutput = selected.toTextFieldBuffer()
        ddlEditorProjection(DdlEditorSnapshot(source, selected.selection), table, completionRangeEditorTags(ranges, ja)).applyTo(selectedOutput)
        assertEquals(source, selectedOutput.toString())
        val composing = ddlEditorProjection(DdlEditorSnapshot(source, TextRange(source.length), TextRange(3, 5)), table,
            completionRangeEditorTags(ranges, ja))
        assertEquals(listOf(" ［数を直した］", " ［言葉を直した］"), composing.tags.map { it.text })
        assertEquals(source, state.text.toString())
    }

    @Test fun pendingAnalysisMapsOnlyUntouchedPhrasesThroughoutJapaneseComposition() {
        val first = "「円の左」（横0.3、縦0.5）に、点を置く。"
        val second = "「青い円」（横0.8、縦0.5）に、円を置く。"
        val initial = "$first\n$second"
        val rows = ddlNamedRanges(initial, table, allQuotes = true)
        assertEquals(2, rows.size)
        val tags = rows.map { DdlEditorCompletionTag(it.end, " ［まだ置いていない］", it.index, it.start) }
        val before = DdlPresentation(initial, rows, tags)
        val input = "😀かんじ\n$initial"
        val during = before.mapped(input)
        val edited = input.replace("かんじ", "漢字").replace("0.3", "0.42")
        val composing = DdlEditorSnapshot(input, TextRange(5), TextRange(2, 5))
        val view = before.project(composing, table)
        assertEquals(2, view.labels.count { it.dotted && it.range.quoted })
        assertEquals(2, view.tags.size)
        val out = TextFieldState(input).toTextFieldBuffer()
        view.applyTo(out)
        assertTrue(out.toString().contains("「青い円」 ［まだ置いていない］"))
        assertFalse(out.toString().contains("横"))
        assertEquals("青い円", out.toString().substring(view.labels.last().start, view.labels.last().end))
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

    @Test
    fun externalDdlIsAdoptedWithoutSelectionRepublishingOrInterruptingComposition() {
        val initial = "右下（横2/3〜1、縦2/3〜1）に、円。"
        val state = TextFieldState(initial)
        val synchronization = DdlEditorSynchronization(initial)
        val external = "左上（横0〜1/3、縦0〜1/3）に、円。\r\n"
        assertNull(synchronization.publish(initial, editable = true))
        val replacement = synchronization.external(external, composing = false)!!
        state.edit { replace(0, length, replacement); selection = TextRange(4) }
        state.edit { selection = TextRange(6) }
        assertEquals(external, state.text.toString())
        assertNull(synchronization.publish(state.text.toString(), editable = true))
        state.edit { replace(0, 2, "右下") }
        assertNull(synchronization.publish(state.text.toString(), editable = false))
        assertEquals("右下（横0〜1/3、縦0〜1/3）に、円。\r\n", synchronization.publish(state.text.toString(), editable = true))
        assertNull(synchronization.external(external, composing = true))
        assertEquals("右下（横0〜1/3、縦0〜1/3）に、円。\r\n", state.text.toString())
        assertEquals(external, synchronization.external(external, composing = false))
    }

    @Test
    fun presentationDeletionsKeepRawTextAndSdkSelectionOffsets() {
        val raw = "🖼\n［構図］右下（横2/3〜1、縦2/3〜1）に、円。\r\n左上（横0〜1/3、縦0〜1/3）に、点。\n独自（横0.2〜0.5、縦0〜0.3）に、線。"
        val folded = "🖼\n右下に、円。\r\n左上に、点。\n独自（横0.2〜0.5、縦0〜0.3）に、線。"
        val selection = TextRange(raw.indexOf("独自"))
        val state = TextFieldState(raw, initialSelection = selection)
        val output = state.toTextFieldBuffer()
        val projection = ddlEditorProjection(DdlEditorSnapshot(raw, selection, focused = false), table)
        projection.applyTo(output)
        assertEquals(folded, output.toString())
        assertEquals(TextRange(folded.indexOf("独自")), output.selection)
        assertEquals(raw, state.text.toString())
        assertEquals(selection, state.selection)
        val selected = TextFieldState(raw, initialSelection = TextRange(raw.length, 0))
        val copyOutput = selected.toTextFieldBuffer()
        ddlEditorProjection(DdlEditorSnapshot(raw, selected.selection, focused = false), table).applyTo(copyOutput)
        assertEquals(raw, copyOutput.asCharSequence().substring(copyOutput.selection.min, copyOutput.selection.max))
        assertEquals(TextRange(raw.length, 0), selected.selection)
        val open = state.toTextFieldBuffer()
        ddlEditorProjection(DdlEditorSnapshot(raw, TextRange(raw.indexOf("横") + 1)), table).applyTo(open)
        assertEquals("🖼\n［構図］右下（横2/3〜1、縦2/3〜1）に、円。\r\n左上に、点。\n独自（横0.2〜0.5、縦0〜0.3）に、線。", open.toString())

        val english = "Place a circle at the [composition] bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).\r\nKeep this line."
        val englishFolded = "Place a circle at the bottom right.\r\nKeep this line."
        val englishState = TextFieldState(english, initialSelection = TextRange(english.indexOf("Keep")))
        val englishOutput = englishState.toTextFieldBuffer()
        ddlEditorProjection(DdlEditorSnapshot(english, englishState.selection), table).applyTo(englishOutput)
        assertEquals(englishFolded, englishOutput.toString())
        assertEquals(TextRange(englishFolded.indexOf("Keep")), englishOutput.selection)
        assertEquals(english, englishState.text.toString())
    }

    @Test
    fun namesFollowOnlyOnLeavingAndSdkReplacementKeepsTheCaretAndOtherText() {
        val source = "🖼 Place a circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1).\r\nKeep this line."
        val session = DdlRangeEditorSession(table)
        session.update(DdlEditorSnapshot(source, TextRange(source.indexOf("horizontal") + 12)))
        val edited = source.replace("horizontal 2/3 to 1, vertical 2/3 to 1", "horizontal 1/3-2/3, vertical 2/3–1")
        val typing = session.update(DdlEditorSnapshot(edited, TextRange(edited.indexOf("horizontal") + 12)))
        assertTrue(typing.names.isEmpty())
        assertEquals(edited, typing.snapshot.source)
        assertEquals(table.ranges.single { it.key == "cell-12" }.bounds, typing.status.bounds)
        val state = TextFieldState(edited, initialSelection = TextRange(edited.indexOf("Keep")))
        val leaving = session.update(DdlEditorSnapshot(edited, state.selection))
        assertEquals(1, leaving.names.size)
        state.edit { leaving.applyTo(this) }
        val expected = edited.replace("bottom right", "bottom center")
        assertEquals(expected, state.text.toString())
        assertEquals(TextRange(expected.indexOf("Keep")), state.selection)
        assertEquals(state.selection, leaving.snapshot.selection)
        assertEquals("🖼 Place a circle at the bottom center.\r\nKeep this line.", displayDdlRanges(expected, table).text)

        val unmodified = DdlRangeEditorSession(table)
        val entering = unmodified.update(DdlEditorSnapshot(edited, TextRange(edited.indexOf("horizontal") + 12)))
        assertTrue(entering.names.isEmpty())
        val exiting = unmodified.update(DdlEditorSnapshot(edited, TextRange(edited.length)))
        assertEquals(edited, exiting.snapshot.source)
        assertTrue(exiting.names.isEmpty())
    }

    @Test
    fun incompleteAxesKeepTheLastFrameAndCustomBoundsRemainUnfolded() {
        val source = "右下（横2/3〜1、縦2/3〜1）に、円。"
        val session = DdlRangeEditorSession(table)
        val initial = session.update(DdlEditorSnapshot(source, TextRange(5)))
        val broken = source.replace("縦", "?")
        val incomplete = session.update(DdlEditorSnapshot(broken, TextRange(15)))
        assertTrue(incomplete.status.invalid)
        assertEquals(initial.status.bounds, incomplete.status.bounds)
        assertTrue(incomplete.names.isEmpty())
        val unclosed = source.replace("）", "")
        val atEnd = session.update(DdlEditorSnapshot(unclosed, TextRange(unclosed.indexOf("に"))))
        assertTrue(atEnd.status.invalid)
        assertEquals(initial.status.bounds, atEnd.status.bounds)
        assertTrue(atEnd.names.isEmpty())
        val custom = "右下（横0.2〜0.5、縦0〜0.3）に、円。"
        val editing = session.update(DdlEditorSnapshot(custom, TextRange(6)))
        assertFalse(editing.status.invalid)
        assertNotNull(editing.status.bounds)
        val leaving = session.update(DdlEditorSnapshot(custom, TextRange(custom.length)))
        assertEquals(1, leaving.names.size)
        assertEquals("指定の範囲（横0.2〜0.5、縦0〜0.3）に、円。", leaving.snapshot.source)
        assertEquals(TextRange(leaving.snapshot.source.length), leaving.snapshot.selection)
        assertTrue(ddlEditorProjection(leaving.snapshot, table).deletions.isEmpty())
    }

    @Test
    fun uneditedCustomRangesAndUserWrittenWordsArePreservedOnLeaving() {
        val source = "右下（横0.9〜1、縦0.1〜0.2）に、円。"
        val session = DdlRangeEditorSession(table)
        session.update(DdlEditorSnapshot(source, TextRange(source.indexOf("横") + 1)))
        val unedited = session.update(DdlEditorSnapshot(source, TextRange(source.length)))
        assertTrue(unedited.names.isEmpty())
        assertEquals(source, unedited.snapshot.source)

        session.reset()
        session.update(DdlEditorSnapshot(source, TextRange(source.indexOf("横") + 1)))
        val numbers = source.replace("横0.9〜1", "横0.2〜0.5")
        session.update(DdlEditorSnapshot(numbers, TextRange(numbers.indexOf("横") + 1)))
        val words = numbers.replace("右下", "月のあたり")
        session.update(DdlEditorSnapshot(words, TextRange(words.indexOf("横") + 1)))
        val leaving = session.update(DdlEditorSnapshot(words, TextRange(words.length)))
        assertTrue(leaving.names.isEmpty())
        assertEquals(words, leaving.snapshot.source)
    }

    @Test
    fun compositionAndReadOnlyDeferNameChangesAndNeverHideComposingText() {
        val source = "右下（横2/3〜1、縦2/3〜1）に、円。"
        val session = DdlRangeEditorSession(table)
        session.update(DdlEditorSnapshot(source, TextRange(5)))
        val edited = "右下（横0〜1/3、縦0〜1/3）に、円。"
        val composition = TextRange(edited.indexOf("横"), edited.indexOf("横") + 3)
        val composing = session.update(DdlEditorSnapshot(edited, TextRange(edited.length), composition))
        assertTrue(composing.names.isEmpty())
        assertEquals(edited, composing.snapshot.source)
        assertTrue(ddlEditorProjection(composing.snapshot, table).deletions.isEmpty())
        val readOnly = session.update(DdlEditorSnapshot(edited, TextRange(edited.length), editable = false))
        assertTrue(readOnly.names.isEmpty())
        val finished = session.update(DdlEditorSnapshot(edited, TextRange(edited.length)))
        assertEquals(1, finished.names.size)
        assertEquals("左上（横0〜1/3、縦0〜1/3）に、円。", finished.snapshot.source)
        assertNull(finished.status.active)
    }
}
