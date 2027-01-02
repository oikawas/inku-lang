package app.inku.mobile.ui.camera

import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.ProviderSettingEntity

/** The drawing settings a photo is written into a DDL with ([CameraImageDdl.request]). */
internal data class CameraDrawSettings(
    val stage1ModelId: String,
    val stage2ModelId: String,
    val catalogId: String,
    val sketchRequested: Boolean,
    val renderWild: Boolean = false,
)

internal enum class ModelReadinessIssue {
    LocalModelNotReady,
    ProviderMissingOrDisabled,
    BaseUrlMissing,
    ApiKeyMissing,
}

/**
 * Checks the on-device download before capture. The caller checks the current
 * model and connection with core send_target immediately afterwards.
 */
internal fun modelReadinessIssue(
    modelId: String,
    @Suppress("UNUSED_PARAMETER") providers: List<ProviderSettingEntity>,
    assets: List<ModelAssetEntity>,
): ModelReadinessIssue? {
    if (modelId.startsWith("local-litert-lm:")) {
        return if (assets.any { it.modelId == modelId && it.downloadState == "ready" }) {
            null
        } else {
            ModelReadinessIssue.LocalModelNotReady
        }
    }

    return null
}
