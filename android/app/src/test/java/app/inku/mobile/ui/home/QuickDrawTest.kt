package app.inku.mobile.ui.home

import app.inku.mobile.pipeline.ProgressCurrent
import app.inku.mobile.pipeline.ProgressUsage
import app.inku.mobile.pipeline.RunProgress
import app.inku.mobile.ui.InkuUiState
import app.inku.mobile.ui.SettingsPane
import org.junit.Assert.assertEquals
import org.junit.Test

class QuickDrawTest {

    @Test
    fun resolveQuickDrawBarStateHandlesEveryStatusPriority() {
        val base = InkuUiState()
        assertEquals(QuickDrawBarState.Ready, resolveQuickDrawBarState(base, null))
        assertEquals(QuickDrawBarState.Running, resolveQuickDrawBarState(base.copy(isDrawing = true), "err"))
        assertEquals(QuickDrawBarState.NeedsReview, resolveQuickDrawBarState(base.copy(quickDrawNeedsReview = true), "err"))
        assertEquals(
            QuickDrawBarState.ModelUnavailable("no key", SettingsPane.Models),
            resolveQuickDrawBarState(base.copy(selectedModelId = "openai:gpt-5"), "no key"),
        )
        assertEquals(
            QuickDrawBarState.ModelUnavailable("sign in", SettingsPane.ChatGpt),
            resolveQuickDrawBarState(base.copy(selectedModelId = "chatgpt:terra"), "sign in"),
        )
        assertEquals(
            QuickDrawBarState.Failed("timeout"),
            resolveQuickDrawBarState(base.copy(quickDrawFailure = "timeout"), null),
        )
    }

    @Test
    fun countDescriptionMeterCountsNonWhitespaceCharsAndNonBlankLines() {
        assertEquals(DescriptionMeter(0, 0), countDescriptionMeter("   \n  "))
        assertEquals(DescriptionMeter(5, 2), countDescriptionMeter("春 の\n\n風 が 吹"))
        assertEquals(DescriptionMeter(0, 0), countDescriptionMeter("\ufeff\u0085\u2028\u3000\u2029"))
        assertEquals(DescriptionMeter(4, 4), countDescriptionMeter("\ufeff雪\r\n海\u0085山\u2028\ufeff\u2029空\ufeff"))
        assertEquals(DescriptionMeter(4, 1), countDescriptionMeter("\ufeff\u001c\u200b\u180e\u2060\ufeff"))
        assertEquals(DescriptionMeter(2, 1), countDescriptionMeter("🌸\uD83F\uDEFF"))
    }

    private fun progress(action: String, kind: String) = RunProgress(
        executionId = "exec-1",
        current = ProgressCurrent(kind = kind, action = action),
        finished = emptyList(),
        stageTokens = emptyMap(),
        total = ProgressUsage(0L, 0L),
        receivedBytes = null,
    )

    @Test
    fun resolveWaitPrincipleStepMapsPipelineActionsToFourSteps() {
        assertEquals(0, resolveWaitPrincipleStep(null))
        assertEquals(0, resolveWaitPrincipleStep(progress("read_description", "llm")))
        assertEquals(1, resolveWaitPrincipleStep(progress("write_description_ddl", "llm")))
        assertEquals(2, resolveWaitPrincipleStep(progress("render", "local")))
        assertEquals(3, resolveWaitPrincipleStep(progress("save", "local")))
    }
}
