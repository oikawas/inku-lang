package app.inku.mobile.ui.info

import app.inku.mobile.data.db.HistoryItemEntity
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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

    // 2026-12-07: the Build row shows the work's record in Web's form, not the running app.
    @Test
    fun buildRowShowsTheWorksDeviceAndBuild() {
        assertEquals("148533 (android)", buildWithPlatform("android", "148533"))
        assertEquals("android", buildWithPlatform("android", null))
        assertEquals("1597", buildWithPlatform(null, "1597"))
        assertEquals("", buildWithPlatform(null, null))
        assertEquals("", buildWithPlatform("", ""))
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
        assertEquals("", metrics.appBuild)
        assertEquals("148533 (android)", extractWorkExtraMetrics(item.copy(renderMetadataJson =
            """{"render_platform":"android","render_build_number":"148533"}""")).appBuild)
        assertEquals(emptyList<OutputLimitRow>(), metrics.outputLimits)
        assertFalse(metrics.tokensRecorded)

        // 2026-11-27: a work whose answer was cut at the output limit names it.
        // A work saved before I-762 keeps it as `output_limits`, and no token record.
        val cut = extractWorkExtraMetrics(item.copy(renderMetadataJson =
            """{"output_limits":{"colors":{"output_limit_cuts":1},"read_and_draw":{"output_limit_cuts":1,"reduced_sends":2}}}"""))
        val limits = cut.outputLimits
        assertEquals("言葉で描く：1 回切れた、思考を浅くして 2 回送り直した。配色：1 回切れた", outputLimitText(limits, isEn = false))
        assertEquals("In words: cut 1 time, sent again with less thinking 2 times; Colors: cut 1 time", outputLimitText(limits, isEn = true))
        assertFalse(cut.tokensRecorded)
        assertEquals(emptyList<TokenStageRow>(), cut.tokenStages)
        // The total row still shows, as the Web shows it for a work without the record.
        assertEquals("- / -", tokenTotalText(cut.tokensIn, cut.tokensOut))
    }

    /**
     * I-762: a work keeps the server's `provider_usage` and totals, and the
     * generation information writes them as Web's does: the total, a row for
     * each step in Web's order with Stage 1, the sketch and the color catalog
     * in one, and the thinking levels the step's sends carried.
     */
    @Test
    fun aWorkWithItsTokenRecordReadsAsWebWritesIt() {
        val usage = """{
            "stage2":{"sends":1,"unreported_sends":0,"input_tokens":900,"output_tokens":80,"cached_input_tokens":null,
                "thinking_sent":["reasoning_effort=low"]},
            "sketch":{"sends":1,"unreported_sends":0,"input_tokens":1000,"output_tokens":200,"cached_input_tokens":0,
                "thinking_sent":["default:adaptive"]},
            "stage1":{"sends":2,"unreported_sends":1,"input_tokens":1234,"output_tokens":null,"cached_input_tokens":null,
                "output_limit_cuts":1,"reduced_sends":1,"thinking_sent":["default:adaptive","output_config.effort=low"]},
            "colors":{"sends":1,"unreported_sends":1,"input_tokens":null,"output_tokens":null,"cached_input_tokens":null},
            "future":{"sends":1,"unreported_sends":0,"input_tokens":1,"output_tokens":2,"cached_input_tokens":null}
        }"""
        val item = HistoryItemEntity(
            id = "w2", createdAt = 1L, updatedAt = 1L, originalInput = "霧", normalizedDdl = "霧。",
            scoreJson = "{}", displaySvg = "<svg/>", stage1Model = null, stage2Model = null,
            renderMetadataJson = """{"provider_usage":$usage,"tokens_in":3135,"tokens_out":282}""",
            renderHash = null, renderHashShort = "", colorCatalogId = null, canvasAspect = null,
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
        )
        val metrics = extractWorkExtraMetrics(item)
        assertTrue(metrics.tokensRecorded)
        assertEquals("3,135 / 282", tokenTotalText(metrics.tokensIn, metrics.tokensOut))
        assertEquals(listOf("stage1", "colors", "stage2", "future"), metrics.tokenStages.map { it.stage })
        val stage1 = metrics.tokenStages.first().usage
        assertEquals(3, stage1.sends)
        assertEquals(listOf("default:adaptive", "output_config.effort=low"), stage1.thinkingSent)
        assertEquals("型を埋める・写生・色カタログ", tokenStageLabel("stage1", isEn = false))
        assertEquals("Fill the plan, sketch from life and color catalog", tokenStageLabel("stage1", isEn = true))
        assertEquals("2,234 / 200（送信 3 回、うち 1 回は数の報告なし） · 思考レベル: default:adaptive, output_config.effort=low",
            tokenStageText(stage1, isEn = false))
        assertEquals("2,234 / 200（3 sends, 1 without a count） · Thinking level: default:adaptive, output_config.effort=low",
            tokenStageText(stage1, isEn = true))
        val colors = metrics.tokenStages[1].usage
        assertEquals("- / -（送信 1 回、うち 1 回は数の報告なし）", tokenStageText(colors, isEn = false))
        assertEquals("- / -（1 send, 1 without a count）", tokenStageText(colors, isEn = true))
        assertEquals("future", tokenStageLabel("future", isEn = true))
        // The output limit row is read from the same record.
        assertEquals("型を埋める・写生・色カタログ：1 回切れた、思考を浅くして 1 回送り直した", outputLimitText(metrics.outputLimits, isEn = false))

        // A work drawn from DDL sent nothing: the totals are 0 and there is no step row.
        val direct = extractWorkExtraMetrics(item.copy(renderMetadataJson = """{"provider_usage":null,"tokens_in":0,"tokens_out":0}"""))
        assertTrue(direct.tokensRecorded)
        assertEquals("0 / 0", tokenTotalText(direct.tokensIn, direct.tokensOut))
        assertEquals(emptyList<TokenStageRow>(), direct.tokenStages)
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
