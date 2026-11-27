package app.inku.mobile.ui.camera

import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.model.CameraInputProvenance
import app.inku.mobile.llm.RoutingModelProvider
import app.inku.mobile.llm.requiresApiKey

/** The drawing settings a photo is written into a DDL with ([CameraImageDdl.request]). */
internal data class CameraDrawSettings(
    val stage1ModelId: String,
    val stage2ModelId: String,
    val catalogId: String,
    val sketchRequested: Boolean,
    val renderWild: Boolean = false,
)

internal object CameraDrawRouting {
    fun provenanceFor(state: CameraCaptureState): CameraInputProvenance? =
        (state as? CameraCaptureState.ReadyToEdit)?.inputProvenance
}

internal enum class ModelReadinessIssue {
    LocalModelNotReady,
    ProviderMissingOrDisabled,
    BaseUrlMissing,
    ApiKeyMissing,
}

/**
 * Checks, before a capture, that [modelId] can run: a local model must be
 * downloaded, and a remote model's provider must be enabled with a Base URL and,
 * where the service requires one, an API key.
 */
internal fun modelReadinessIssue(
    modelId: String,
    providers: List<ProviderSettingEntity>,
    assets: List<ModelAssetEntity>,
): ModelReadinessIssue? {
    if (modelId.startsWith("local-litert-lm:")) {
        return if (assets.any { it.modelId == modelId && it.downloadState == "ready" }) {
            null
        } else {
            ModelReadinessIssue.LocalModelNotReady
        }
    }
    val provider = RoutingModelProvider.resolveProviderForRouting(providers, modelId, null)
        ?.takeIf { it.isEnabled && !it.isDefaultLocal }
        ?: return ModelReadinessIssue.ProviderMissingOrDisabled
    if (provider.baseUrl.isNullOrBlank()) return ModelReadinessIssue.BaseUrlMissing
    if (requiresApiKey(provider.providerId) && provider.encryptedApiKey.isNullOrBlank()) {
        return ModelReadinessIssue.ApiKeyMissing
    }
    return null
}

/** Clear only a camera description that is still eligible for the camera draw route. */
internal fun CameraCaptureState.clearCameraOrigin(): CameraCaptureState =
    when (this) {
        is CameraCaptureState.ReadyToEdit,
        is CameraCaptureState.Failed,
        -> CameraCaptureState.Idle
        else -> this
    }
