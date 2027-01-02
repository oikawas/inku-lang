package app.inku.mobile.ui

import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.junit.Assert.*
import org.junit.Test

class PipelineStatusPlacementTest {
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
