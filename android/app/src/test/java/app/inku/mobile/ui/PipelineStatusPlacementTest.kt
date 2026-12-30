package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.PipelinePatchProposal
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.junit.Assert.*
import org.junit.Test

class PipelineStatusPlacementTest {
    @Test
    fun aSafePerformanceKeepsApprovalAndStoppedRunAnswersOutsideTheEditor() {
        val proposal = PipelinePatchProposal("exact-proposal", "1", "{}", "左下（横0〜1/3、縦2/3〜1）に円。")
        val view = PipelineView("run", "variation", "1", "1", "user_committed", "ddl_authoritative",
            "awaiting_patch_approval", "左下に円。", null, null, null, proposal, false, false, "[]")
        val work = HistoryItemEntity(id = "safe", createdAt = 0, updatedAt = 0, originalInput = "",
            normalizedDdl = view.visibleDdl, scoreJson = "{}", displaySvg = "<svg/>",
            stage1Model = null, stage2Model = null,
            renderMetadataJson = """{"pipeline_execution_id":"run","pipeline_revision":"1"}""",
            renderHash = "hash", renderHashShort = "hash", colorCatalogId = "default", canvasAspect = "square",
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        val showingWork = InkuUiState(selectedHistory = work, pipelineView = view)
        assertTrue(composeScreenLayout(showingWork).showEditor)
        assertTrue(composeScreenLayout(showingWork).showPipelineStatus)
        assertFalse(composeScreenLayout(showingWork.copy(canvasPresentationMode = true)).presentationOnly)
        assertSame(proposal, showingWork.pipelineView!!.patchProposal)
        assertEquals("左下に円。", showingWork.pipelineView.visibleDdl)
        assertFalse(pipelineStatusPresentation(showingWork, InkuStringsJa).canResume)
        assertTrue(composeScreenLayout(showingWork.copy(descriptionEditing = true)).showEditor)
        assertTrue(composeScreenLayout(showingWork.copy(composeMode = ComposeMode.Batch)).showEditor)
        assertTrue(composeScreenLayout(showingWork.copy(selectedHistory = null)).showEditor)

        val stopped = showingWork.copy(pipelineView = view.copy(phaseTag = "needs_user_edit",
            patchProposal = null, phaseReason = "hole_completion_context_limit"), message = null)
        assertTrue(composeScreenLayout(stopped).showEditor)
        assertTrue(composeScreenLayout(stopped).showPipelineStatus)
        assertFalse(composeScreenLayout(stopped.copy(canvasPresentationMode = true)).presentationOnly)
        assertEquals("${InkuStringsJa.pipelineNeedsAttention} ${InkuStringsJa.pipelineAttentionReason("hole_completion_context_limit")}",
            pipelineStatusPresentation(stopped, InkuStringsJa).attentionText)
        assertFalse(pipelineStatusPresentation(stopped, InkuStringsJa).canResume)
        assertTrue(composeScreenLayout(stopped.copy(pipelineView = stopped.pipelineView!!.copy(
            phaseTag = "failed", phaseReason = "stage1_failed"))).showPipelineStatus)
        val ready = showingWork.copy(pipelineView = view.copy(phaseTag = "score_ready", patchProposal = null, coreCanResume = true))
        assertTrue(pipelineStatusPresentation(ready, InkuStringsJa).canResume)
        assertFalse(composeScreenLayout(ready.copy(canvasPresentationMode = true)).presentationOnly)
        val completed = ready.copy(pipelineView = ready.pipelineView!!.copy(phaseTag = "completed", coreCanResume = false))
        assertFalse(pipelineStatusPresentation(completed, InkuStringsJa).canResume)
        assertFalse(composeScreenLayout(completed).showPipelineStatus)
        assertFalse(composeScreenLayout(showingWork.copy(pipelineView = null)).showPipelineStatus)
        val noticeWork = work.copy(renderMetadataJson = """{"render_warnings":[{"kind":"newer_score_version","name":"0.27.0"}]}""")
        assertTrue(composeScreenLayout(showingWork.copy(selectedHistory = noticeWork, pipelineView = null)).showPipelineStatus)
        val mismatchWork = work.copy(renderMetadataJson = """{"render_warnings":[{"kind":"score_version_mismatch","name":"0.1.0"}]}""")
        assertTrue(composeScreenLayout(showingWork.copy(selectedHistory = mismatchWork, pipelineView = null)).showPipelineStatus)
        assertTrue(composeScreenLayout(completed.copy(canvasPresentationMode = true)).presentationOnly)
        assertTrue(pipelineStatusPresentation(completed.copy(selectedHistory = null, pipelineView = completed.pipelineView!!.copy(coreCanResume = true)), InkuStringsJa).canResume)
    }

    @Test fun coreMessageAndCauseDecisionsDriveTheAttentionText() {
        val failure = app.inku.mobile.pipeline.PipelineProviderFailure("transport_timeout", "image", 2, 1)
        val base = PipelineView("run", "variation", "1", "1", "origin", "authority", "failed",
            null, null, null, null, null, false, true, "[]", phaseReason = "image_ddl_undrawable",
            providerFailure = failure, coreMessageKey = "imageDdlFailed", coreShowProviderCause = false)
        assertEquals("処理の結果を確認してください。 理由: 写真から書いた指示書では何も描けませんでした", pipelineAttentionFromView(base, InkuStringsJa))
        assertEquals("処理の結果を確認してください。 理由: 写真から指示書を書けませんでした",
            pipelineAttentionFromView(base.copy(phaseReason = "image_ddl_failed"), InkuStringsJa))
        val rejection = failure.copy(failure = "provider_rejected")
        val image = base.copy(phaseReason = "image_ddl_failed", providerFailure = rejection)
        val original = pipelineAttentionFromView(image.copy(providerFailure = null), InkuStringsJa)
        assertEquals("$original ${InkuStringsJa.imageProviderRejected}", pipelineAttentionFromView(image, InkuStringsJa))
        assertEquals(original, pipelineAttentionFromView(image, InkuStringsJa, "chatgpt_quota"))
        assertEquals(original, pipelineAttentionFromView(image.copy(providerFailure = rejection.copy(detail = "quota")), InkuStringsJa))
        assertEquals(original, pipelineAttentionFromView(image.copy(providerFailure = failure.copy(failure = "api_key_missing")), InkuStringsJa))
        val description = base.copy(phaseReason = "description_ddl_failed", coreMessageKey = "description_ddl_failed",
            coreShowProviderCause = true, providerFailure = failure.copy(stage = "read_and_draw"))
        assertTrue(pipelineAttentionFromView(description, InkuStringsJa).contains("モデルの応答が制限時間内に返りませんでした"))
        assertFalse(pipelineAttentionFromView(description.copy(coreShowProviderCause = false), InkuStringsJa).contains("モデルの応答"))
        // A ChatGPT failure of the run stands in for the generic cause, after one space (Web, macOS); without the cause it adds nothing.
        val base1 = pipelineAttentionFromView(description.copy(providerFailure = null, coreShowProviderCause = true), InkuStringsJa)
        val withCode = pipelineAttentionFromView(description, InkuStringsJa, "chatgpt_quota")
        assertEquals("処理の結果を確認してください。 " + InkuStringsJa.pipelineAttentionReason("description_ddl_failed") + " " + InkuStringsJa.chatGptError("chatgpt_quota"), withCode)
        assertFalse(withCode.contains("モデルの応答"))
        assertEquals(withCode, pipelineAttentionFromView(description.copy(providerFailure = null), InkuStringsJa, "chatgpt_quota"))
        assertFalse(base1.contains(InkuStringsJa.chatGptError("chatgpt_quota")))
        assertFalse(pipelineAttentionFromView(description.copy(coreShowProviderCause = false), InkuStringsJa, "chatgpt_quota").contains(InkuStringsJa.chatGptError("chatgpt_quota")))
    }
}
