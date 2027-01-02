package app.inku.mobile.pipeline

import org.json.JSONObject
import org.json.JSONArray
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class RenderWarningTest {
    @Test
    fun scoreVersionNoticesMatchTheSharedContract() {
        val json = JSONArray(File(System.getProperty("inku.renderNoticeKinds")!!).readText())
        val expected = (0 until json.length()).map { json.getString(it) }
        assertEquals(expected.size, expected.toSet().size)
        assertEquals(expected.toSet(), renderNoticeKinds)
        val ja = app.inku.mobile.ui.i18n.InkuStringsJa
        val en = app.inku.mobile.ui.i18n.InkuStringsEn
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
    fun passesTheWarningsOfTheMakingProcesses() {
        val kinds = listOf(
            "process_scrape_residue_small", "process_reserve_unused", "process_reserve_covers",
            "process_dropped_on_arc_pair", "process_reserve_too_complex", "process_scrape_kept", "process_reserve_kept",
        )
        val metadata = JSONObject(
            """{"render_warnings":[""" + kinds.joinToString(",") { """{"kind":"$it","instruction_index":2,"reason":"bytes"}""" } + "]}",
        )
        assertEquals(kinds, RenderWarning.listFrom(metadata).map { it.kind })
    }
}
