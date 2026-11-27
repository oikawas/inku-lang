package app.inku.mobile.ui.info

import app.inku.mobile.data.db.HistoryItemEntity
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class WorkInfoAndRefinementTest {

    private fun readSource(rel: String): String {
        var file = File("src/main/java/$rel")
        if (!file.isFile) file = File("app/src/main/java/$rel")
        assertTrue("$rel must exist", file.isFile)
        return file.readText()
    }

    @Test
    fun formatByteSizeCoversBytesKilobytesAndMegabytes() {
        assertEquals("0 B", formatByteSize(0))
        assertEquals("512 B", formatByteSize(512))
        assertEquals("2.0 KB", formatByteSize(2048))
        assertEquals("1.50 MB", formatByteSize((1.5 * 1024 * 1024).toInt()))
    }

    @Test
    fun extractWorkExtraMetricsReadsSvgSizeScoreVersionAndTokens() {
        val item = HistoryItemEntity(
            id = "w1",
            createdAt = 1000L,
            updatedAt = 1000L,
            originalInput = "静かな海",
            normalizedDdl = "海を描く。",
            scoreJson = """{"schema":"inku.score.v12"}""",
            displaySvg = "<svg>1234567890</svg>",
            stage1Model = "openai:gpt-5",
            stage2Model = "openai:gpt-5",
            renderMetadataJson = """{"input_provenance":{"origin":"camera"}}""",
            renderHash = "abcdef1234567890",
            renderHashShort = "abcdef12",
            colorCatalogId = "default",
            canvasAspect = "square",
            starred = false,
            trashed = false,
            elapsedMs = 1234L,
            tokenMetadataJson = """{"input_tokens":120,"output_tokens":80}""",
        )
        val metrics = extractWorkExtraMetrics(item)
        assertEquals(item.displaySvg.toByteArray(Charsets.UTF_8).size, metrics.svgByteLength)
        assertEquals("inku.score.v12", metrics.scoreVersion)
        assertEquals(200, metrics.totalTokens)
        assertEquals("camera", metrics.originSummary)
        assertEquals(null, metrics.outputLimits)

        // 2026-11-27: a work whose answer was cut at the output limit names it.
        val cut = extractWorkExtraMetrics(item.copy(renderMetadataJson =
            """{"output_limits":{"colors":{"output_limit_cuts":1},"read_and_draw":{"output_limit_cuts":1,"reduced_sends":2}}}"""))
        val limits = requireNotNull(cut.outputLimits)
        assertEquals("言葉で描く：1 回切れた、思考を浅くして 2 回送り直した。配色：1 回切れた", outputLimitText(limits, isEn = false))
        assertEquals("In words: cut 1 time, sent again with less thinking 2 times; Colors: cut 1 time", outputLimitText(limits, isEn = true))
    }

    @Test
    fun step6SheetsAndDdlEditorContractsAreWired() {
        val app = readSource("app/inku/mobile/ui/InkuApp.kt")
        val viewer = readSource("app/inku/mobile/ui/viewer/WorkViewer.kt")
        val refinement = readSource("app/inku/mobile/ui/refinement/RefinementSheets.kt")
        val toolChange = readSource("app/inku/mobile/ui/ToolChangeDialog.kt")

        assertTrue("GenerationInfoSheet has 3 tabs", app.contains("GenerationInfoTab.Details") && app.contains("GenerationInfoTab.Prompt") && app.contains("GenerationInfoTab.ScoreJson"))
        assertTrue("WorkViewer opens WorkInfoSheet", viewer.contains("WorkInfoSheet("))
        assertTrue("WorkActionsBottomSheet uses ModalBottomSheet with LLM badge", refinement.contains("ModalBottomSheet") && refinement.contains("\"LLM\""))
        assertTrue("RefinementPanel shows target work card and compare dialog", app.contains("RefinementTargetWorkCard(") && app.contains("RefinementCandidateCompareDialog("))
        assertTrue("ToolChangeDialog shares target work card and compare dialog", toolChange.contains("RefinementTargetWorkCard(") && toolChange.contains("RefinementCandidateCompareDialog("))
        assertTrue("DdlEditorDialog offers discard edits action", app.contains("Text(S.discardEdits)"))
    }
}
