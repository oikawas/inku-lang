package app.inku.mobile.pipeline

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class RenderWarningTest {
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
