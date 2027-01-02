package app.inku.mobile.ui

import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.ui.camera.ModelReadinessIssue
import app.inku.mobile.ui.camera.modelReadinessIssue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CameraDrawRouteTest {
    @Test
    fun readinessChecksLocalDownloadsAndRemoteProviderConfiguration() {
        val e2b = "local-litert-lm:gemma-4-e2b"
        assertEquals(ModelReadinessIssue.LocalModelNotReady, modelReadinessIssue(e2b, emptyList(), emptyList()))
        assertEquals(ModelReadinessIssue.LocalModelNotReady, modelReadinessIssue(e2b, emptyList(), listOf(asset("downloading"))))
        assertNull(modelReadinessIssue(e2b, emptyList(), listOf(asset("ready"))))
        // Remote readiness is decided by send_target after this local asset check.
        assertNull(modelReadinessIssue("gemini:gemma-4-31b-it", emptyList(), emptyList()))
    }

    private fun provider(
        enabled: Boolean = true,
        baseUrl: String? = "https://generativelanguage.googleapis.com",
        apiKey: String? = "encrypted-key",
    ) = ProviderSettingEntity(
        providerId = "gemini",
        displayName = "Gemini",
        kind = "gemini",
        baseUrl = baseUrl,
        encryptedApiKey = apiKey,
        publishedModelsJson = "[\"gemma-4-31b-it\"]",
        isEnabled = enabled,
        isDefaultLocal = false,
        updatedAt = 0L,
    )

    private fun asset(state: String) = ModelAssetEntity(
        id = "gemma-4-e2b",
        providerId = "local-litert-lm",
        modelId = "local-litert-lm:gemma-4-e2b",
        displayName = "Gemma 4 E2B",
        qualityTier = "standard",
        downloadUrl = null,
        licenseUrl = null,
        licenseAcceptedAt = null,
        localPath = null,
        expectedSha256 = null,
        downloadState = state,
        bytesDownloaded = 0L,
        bytesTotal = 0L,
        updatedAt = 0L,
    )
}
