package app.inku.mobile.pipeline

import org.json.JSONObject
import org.json.JSONArray
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class RenderWarningTest {
    @Test
    fun scoreVersionWarningsAndNoticesMatchTheSharedContract() {
        val json = JSONArray(File(System.getProperty("inku.renderNoticeKinds")!!).readText())
        val expected = (0 until json.length()).map { json.getString(it) }
        assertEquals(expected.size, expected.toSet().size)
        assertEquals(expected.toSet(), renderNoticeKinds)
        val ja = app.inku.mobile.ui.i18n.InkuStringsJa
        val en = app.inku.mobile.ui.i18n.InkuStringsEn
        assertEquals("この作品は、このアプリが読める最新より新しい版（Score 0.27.0）で保存されています。読めない部分は省いて描いたため、元の絵と違って見えることがあります。アプリを更新すると正しく描けます。", ja.pipelineRenderWarning("newer_score_version", "0.27.0"))
        assertEquals("この作品の Score の版（0.9.5）は、このアプリが知らない版です。読めた部分だけで描いたため、元の絵と違って見えることがあります。", ja.pipelineRenderWarning("unsupported_score_version", "0.9.5"))
        assertEquals("この作品は、記された Score の版（0.1.0）より新しい欄を使っています。そのまま描きました。", ja.pipelineRenderWarning("score_version_mismatch", "0.1.0"))
        assertEquals("This work was saved in a newer Score version (0.27.0) than this app reads. Parts it cannot read were left out, so it may look different from the original. Update the app to draw it correctly.", en.pipelineRenderWarning("newer_score_version", "0.27.0"))
        assertEquals("This work's Score version (0.9.5) is not one this app knows. It was drawn from the parts that could be read, so it may look different from the original.", en.pipelineRenderWarning("unsupported_score_version", "0.9.5"))
        assertEquals("This work uses fields newer than its stated Score version (0.1.0). It was drawn as is.", en.pipelineRenderWarning("score_version_mismatch", "0.1.0"))
        assertEquals("このアプリより新しい版の作品です。一部を省いて描きました。アプリを更新してください。", ja.pipelineRenderNotice("newer_score_version"))
        assertEquals("このアプリが知らない版の作品です。読めた部分だけで描きました。", ja.pipelineRenderNotice("unsupported_score_version"))
        assertEquals("A newer version of this work than this app reads. Some parts were left out. Update the app.", en.pipelineRenderNotice("newer_score_version"))
        assertEquals("A version of this work this app does not know. Only the readable parts were drawn.", en.pipelineRenderNotice("unsupported_score_version"))
        assertEquals(null, ja.pipelineRenderNotice("score_version_mismatch"))
        assertEquals(null, en.pipelineRenderNotice("score_version_mismatch"))
    }
    @Test
    fun readsKindsAndNamesAndSkipsWhatItCannotRead() {
        val metadata = JSONObject(
            """{"render_warnings":[{"kind":"invalid_color","name":"black"},{"kind":"future_kind"},{"name":"no kind"},"text"]}""",
        )
        assertEquals(
            listOf(RenderWarning("invalid_color", "black"), RenderWarning("future_kind", null)),
            RenderWarning.listFrom(metadata),
        )
        assertEquals(emptyList<RenderWarning>(), RenderWarning.listFrom(JSONObject("{}")))
    }

    @Test
    fun noticesSelectOnlyDistinctContractKindsFromReplayMetadata() {
        val metadata = JSONObject("""{"render_warnings":[{"kind":"newer_score_version","name":"0.27.0"},{"kind":"score_version_mismatch"},{"kind":"newer_score_version"},{"kind":"unsupported_score_version","name":"9.x"},{"kind":"invalid_color"}]}""")
        assertEquals(listOf("newer_score_version", "unsupported_score_version"), renderNoticeKindsFor(RenderWarning.listFrom(metadata)))
        assertEquals(emptyList<String>(), renderNoticeKindsFor(RenderWarning.listFrom(JSONObject("{}"))))
    }

    @Test
    fun passesTheWarningsOfTheMakingProcessesAndGivesEachItsOwnText() {
        val kinds = listOf(
            "process_scrape_residue_small", "process_reserve_unused", "process_reserve_covers",
            "process_dropped_on_arc_pair", "process_reserve_too_complex", "process_scrape_kept", "process_reserve_kept",
        )
        val metadata = JSONObject(
            """{"render_warnings":[""" + kinds.joinToString(",") { """{"kind":"$it","instruction_index":2,"reason":"bytes"}""" } + "]}",
        )
        assertEquals(kinds, RenderWarning.listFrom(metadata).map { it.kind })
        for (strings in listOf<app.inku.mobile.ui.i18n.InkuStrings>(
            app.inku.mobile.ui.i18n.InkuStringsJa, app.inku.mobile.ui.i18n.InkuStringsEn,
        )) {
            val texts = kinds.map { strings.pipelineRenderWarning(it, null) }
            assertEquals(kinds.size, texts.toSet().size)
            texts.forEachIndexed { index, text -> assertEquals(false, text.contains(kinds[index])) }
            assertEquals(true, strings.pipelineRenderWarning("process_future", null).contains("process_future"))
        }
    }
}
