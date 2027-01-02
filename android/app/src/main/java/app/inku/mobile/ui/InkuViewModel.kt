package app.inku.mobile.ui

import android.app.Application
import app.inku.mobile.ui.export.SETTING_KEY_SHARE_CARD
import app.inku.mobile.ui.export.ShareCardSettings
import app.inku.mobile.ui.export.WatermarkSettings
import app.inku.mobile.ui.settings.DrawDefaultEntry
import app.inku.mobile.ui.settings.DrawDefaultPurpose
import app.inku.mobile.ui.settings.DrawDefaultsState
import app.inku.mobile.ui.settings.SETTING_KEY_DRAW_DEFAULTS
import app.inku.mobile.ui.settings.SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.inku.mobile.InkuApplication
import app.inku.mobile.ui.i18n.InkuStrings
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.theme.ThemePreference
import app.inku.mobile.ui.i18n.messageFor
import app.inku.mobile.ui.i18n.stringsFor
import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.ModelAssetEntity
import app.inku.mobile.data.db.ProviderSettingEntity
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.model.CatalogSelection
import app.inku.mobile.llm.DefaultModelDownloads
import app.inku.mobile.llm.ModelProviderHttpException
import app.inku.mobile.llm.isLocalVisionModel
import app.inku.mobile.pipeline.ImageDdlInputs
import app.inku.mobile.ui.camera.CameraCaptureFileStore
import app.inku.mobile.ui.camera.CameraOriginalPhotoStore
import app.inku.mobile.ui.camera.CameraCaptureRequest
import app.inku.mobile.ui.camera.CameraCaptureState
import app.inku.mobile.ui.camera.CameraFailure
import app.inku.mobile.ui.camera.ModelReadinessIssue
import app.inku.mobile.ui.camera.modelReadinessIssue
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlin.math.abs
import org.json.JSONObject

/** The prose that determines a history row's parent description. */
internal fun sourceTextOf(item: HistoryItemEntity): String =
    trimDescription(item.sourceText ?: item.originalInput)

const val SETTING_KEY_MASCOT_KIND = "mascot_kind"
const val SETTING_KEY_UI_LANGUAGE = "ui_lang"
const val SETTING_KEY_UI_TEXT_SCALE = "ui_text_scale"
const val SETTING_KEY_UI_THEME = "ui_theme"
const val SETTING_KEY_DRAW_MOTION_ENABLED = "draw_motion_enabled"
const val SETTING_KEY_LAST_BACKUP_AT = "last_backup_at"
val UI_TEXT_SCALE_CHOICES: List<Float> = listOf(0.9f, 1f, 1.1f, 1.2f, 1.3f)

private fun normalizeUiTextScale(scale: Float): Float =
    if (scale.isFinite()) UI_TEXT_SCALE_CHOICES.minBy { abs(it - scale) } else 1f

const val SETTING_KEY_DISPLAY_SAFE_MARGINS = "display_safe_margins"

/**
 * Swift `showTooltips` (DisplaySettings.swift:37) and Web `tooltips_enabled`
 * (session/state.svelte.ts:114-115): `{"enabled": bool}`, on for one who never chose.
 * Off, no tooltip opens on a long press.
 */
const val SETTING_KEY_SHOW_TOOLTIPS = "show_tooltips"
const val SETTING_KEY_DEVELOPER_MODE = "developer_mode"

/** [SETTING_KEY_SHOW_TOOLTIPS] read back: anything unreadable is the default, on. */
internal fun parseShowTooltips(json: String?): Boolean =
    json?.let { runCatching { JSONObject(it).optBoolean("enabled", true) }.getOrNull() } ?: true

/** What [SETTING_KEY_SHOW_TOOLTIPS] stores. */
internal fun showTooltipsSetting(enabled: Boolean): String = JSONObject().put("enabled", enabled).toString()

/**
 * Web's `generation_info_token_detail` (`generation-info-tokens.ts`): whether
 * the generation information shows a row for each step under the token total.
 * Off for one who never chose, as Web's default is (I-762).
 */
const val SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL = "generation_info_token_detail"

data class ProviderModelFetchState(
    val message: String,
    val loading: Boolean = false,
    val failed: Boolean = false,
)

data class InkuUiState(
    val activeModelDownloadId: String? = null,
    val developerMode: Boolean = false,
    val onpuPlaying: Boolean = false,
    val onpuPreparing: Boolean = false,
    val modelAssets: List<ModelAssetEntity> = emptyList(),
    val providerSettings: List<ProviderSettingEntity> = emptyList(),
    val chatGptPlan: app.inku.mobile.llm.ChatGptPlanView = app.inku.mobile.llm.ChatGptPlanView(),
    val providerModelCandidates: Map<String, List<String>> = emptyMap(),
    val modelCatalog: app.inku.mobile.data.ModelCatalog = app.inku.mobile.data.ModelCatalog.EMPTY,
    val modelCatalogObservations: Map<String, app.inku.mobile.data.ModelCatalogObservation> = emptyMap(),
    val providerModelFetchStates: Map<String, ProviderModelFetchState> = emptyMap(),
    val selectedModelId: String = app.inku.mobile.llm.ModelRoutingDefaults.stage1,
    val selectedStage2ModelId: String = app.inku.mobile.llm.ModelRoutingDefaults.stage2,
    val selectedCatalogId: String = "default",
    val selectedCanvasAspect: String = "square",
    val workNotice: String? = null,
    val showTooltips: Boolean = true,
    val watermarkSettings: WatermarkSettings = WatermarkSettings(),
    val shareCardSettings: ShareCardSettings = ShareCardSettings(),
    val generationInfoTokenDetail: Boolean = false,
    val maxSvgMiB: Int = app.inku.mobile.render.SvgOutputLimit.DEFAULT_MIB,
    val cameraCaptureState: CameraCaptureState = CameraCaptureState.Idle,
    val bundledPluginsEnabled: Boolean = true,
    val message: String? = null,
    val settingsPane: SettingsPane = SettingsPane.Home,
    val uiLanguage: UiLanguage = UiLanguage.DEFAULT,
    val uiTextScale: Float = 1f,
    val uiTheme: ThemePreference = ThemePreference.System,
    val drawMotionEnabled: Boolean = true,
    val lastBackupAt: Long? = null,
    val mascotKind: String = "incu",
    val drawDefaults: DrawDefaultsState = DrawDefaultsState(),
    val imageUploadNoticeAcknowledged: Boolean = false,
    val pendingImageUploadConfirm: PendingImageUploadAction? = null,
    val imageProvenanceOptions: ImageProvenanceOptions = ImageProvenanceOptions(),
    val phoneRunning: Boolean = false,
    val phoneExhibitId: String? = null,
) {
    val isRunning: Boolean get() = phoneRunning
}

/** The state with the phone's run begun, or null while any operation runs. */
internal fun InkuUiState.withPhoneRun(): InkuUiState? = if (isRunning) null else copy(phoneRunning = true)

/** Whether the Onpu of [target] stops: the app left the front, a run began, or the work left the screen. */
internal fun InkuUiState.stopsOnpu(target: String, foreground: Boolean): Boolean {
    if (!foreground || isRunning) return true
    return phoneExhibitId != target
}

enum class PendingImageUploadAction {
    Camera,
}

enum class SettingsPane {
    Home,
    DrawDefaults,
    /** The texts 「作る」 of the phone offers. */
    Examples,
    DrawingLog,
    Models,
    ChatGpt,
    Demo,
    /** Swift `.image`, Web `image`: what a chosen picture writes into the source note. */
    Image,
    Export,
    Limits,
    /** Swift `.plugins`, Web `plugins`: the vocabulary plugin packages (plan 2d-3). */
    Plugins,
    Saijiki,
    DataManagement,
    Misc,
    Version,
}

/**
 * `@JvmOverloads` is what makes the app start.
 *
 * `androidx.lifecycle`'s default factory looks the constructor up by
 * reflection, as `<init>(Application)`. Kotlin does not emit that signature for
 * a constructor with a defaulted second parameter -- it emits the two-argument
 * one plus a synthetic bridge -- so from the day [repositoryOverride] was added
 * (`4c5e82f6`, 2026-08-06) `viewModel()` in `InkuApp` threw
 * `NoSuchMethodException` and the app died on launch. Nothing caught it: every
 * test builds the view model from Kotlin, which calls the bridge.
 * `AppStartupTest` composes `InkuApp` instead and walks the same reflective
 * path the running app does.
 */

class InkuViewModel @JvmOverloads constructor(
    application: Application,
    // Injectable so an instrumented test can drive the drawing paths against a
    // repository it built itself, with a throwaway database and no language
    // model. The server stubs `_ask_model` for the same reason: what is under
    // test is which catalogue the run reaches, not what the models write.
    repositoryOverride: InkuRepository? = null,
) : AndroidViewModel(application) {
    private val repository = repositoryOverride
        ?: InkuRepository(application.applicationContext, (application as? InkuApplication)?.database ?: app.inku.mobile.data.db.InkuDatabase.open(application))
    private val localState = MutableStateFlow(InkuUiState())
    /**
     * The scope this model's work runs in: viewModelScope's job, with a
     * handler that turns an unexpected failure (a database or file error in a
     * star, trash, setting or lineage write) into a message rather than ending
     * the app. Actions with their own failure text still catch their errors.
     */
    private val guardedScope = CoroutineScope(viewModelScope.coroutineContext + CoroutineExceptionHandler { _, error ->
        android.util.Log.w("InkuViewModel", "unhandled failure", error)
        localState.update { it.copy(message = messageFor(error, strings(), strings().operationFailed)) }
    })
    private val history = repository.history()
    private val modelAssets = repository.modelAssets()
    private val providerSettings = repository.providerSettings()
    private val providerModelCandidates = repository.providerModelCandidates()
    private val exportTemplates = repository.exportTemplates()
    private var modelDownloadJob: Job? = null
    private var onpuJob: Job? = null
    private var onpuWorkId: String? = null
    private val onpuPlayer = app.inku.mobile.audio.OnpuPlayer(application, viewModelScope) { interrupted ->
        onpuWorkId = null
        localState.update { state ->
            state.copy(onpuPlaying = false, onpuPreparing = false,
                message = if (interrupted) strings().onpuInterrupted else state.message)
        }
    }
    private var litertWarmupJob: Job? = null
    private var cameraJob: Job? = null
    private val cameraFiles = CameraCaptureFileStore(application.applicationContext)
    private val originalPhotos = CameraOriginalPhotoStore(application.filesDir).also { it.cleanupStagedOnce() }
    private var pendingCameraFile: java.io.File? = null
    private var cameraRunSerial: Long = 0L

    private val mutableCameraCaptureRequests = MutableSharedFlow<CameraCaptureRequest>(extraBufferCapacity = 1)
    val cameraCaptureRequests: SharedFlow<CameraCaptureRequest> = mutableCameraCaptureRequests.asSharedFlow()
    private val mutableChatGptAuthorizationRequests = MutableSharedFlow<String>()
    val chatGptAuthorizationRequests: SharedFlow<String> = mutableChatGptAuthorizationRequests.asSharedFlow()

    private val providerConfig = combine(providerSettings, providerModelCandidates, repository.chatGptPlan.state, repository.modelCatalogObservations()) { providers, candidates, plan, observations ->
        val personalCandidates = candidates - "chatgpt" + (plan.models?.let { mapOf("chatgpt" to it.map { model -> model.id }) } ?: emptyMap())
        Triple(providers, personalCandidates, plan) to observations
    }

    // The history list is not an input: the state never read it, and as one
    // the list was queried twice for every write to the works table.
    val state: StateFlow<InkuUiState> = combine(localState, modelAssets, providerConfig, exportTemplates) { state, assets, providerPair, templates ->
        val (providers, candidates, plan) = providerPair.first
        state.copy(
            modelAssets = assets,
            providerSettings = providers,
            providerModelCandidates = candidates,
            modelCatalog = repository.modelCatalog,
            modelCatalogObservations = providerPair.second,
            chatGptPlan = plan,
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5000), InkuUiState())

    /** The generation information's sheets read this one choice, not the whole state. */
    val generationInfoTokenDetail: StateFlow<Boolean> = localState.map { it.generationInfoTokenDetail }
        .distinctUntilChanged().stateIn(viewModelScope, SharingStarted.Eagerly, localState.value.generationInfoTokenDetail)

    val historyItems: StateFlow<List<HistoryListItem>> = history.stateIn(
        viewModelScope,
        SharingStarted.Eagerly,
        emptyList(),
    )

    val trashedItems: StateFlow<List<HistoryListItem>> = repository.trashedHistory().stateIn(
        viewModelScope,
        SharingStarted.Eagerly,
        emptyList(),
    )

    /** What the phone screens ask of this model; everything else they own themselves. */
    private val phoneHost = object : app.inku.mobile.ui.phone.PhoneHost {
        override fun beginRun(): Boolean {
            while (true) {
                val current = localState.value
                val next = current.withPhoneRun() ?: return false
                if (localState.compareAndSet(current, next)) return true
            }
        }

        override fun endRun() = localState.update { it.copy(phoneRunning = false) }

        override fun showMessage(text: String) = localState.update { it.copy(message = text) }

        override fun clearNotices() = localState.update {
            it.copy(message = null, workNotice = null,
                cameraCaptureState = if (it.cameraCaptureState is CameraCaptureState.Failed) CameraCaptureState.Idle else it.cameraCaptureState)
        }

        override fun takePhoto() {
            requestCameraCaptureDirect()
        }

        override fun enterExhibit(workId: String) {
            if (localState.value.isRunning) {
                localState.update { it.copy(message = strings().tooltipCanvasListenDrawing) }
                return
            }
            stopOnpuImmediately()
            localState.update { it.copy(phoneExhibitId = workId, message = null) }
            playOnpu(workId, announced = false)
        }

        override fun toggleExhibitSound() {
            val current = localState.value
            val workId = current.phoneExhibitId ?: return
            when {
                current.onpuPlaying -> onpuPlayer.fadeOut()
                current.onpuPreparing -> stopOnpuImmediately()
                current.isRunning -> localState.update { it.copy(message = strings().tooltipCanvasListenDrawing) }
                else -> playOnpu(workId, announced = false)
            }
        }

        override fun leaveExhibit() {
            if (localState.value.phoneExhibitId == null) return
            localState.update { it.copy(phoneExhibitId = null) }
            stopOnpuImmediately()
        }
    }

    /** The phone screens' session: their pages, drawing, review and refinement. */
    internal val phone = app.inku.mobile.ui.phone.PhoneSession(
        scope = guardedScope,
        repository = repository,
        application = application,
        ui = state,
        works = historyItems,
        trashed = trashedItems,
        host = phoneHost,
    )

    init {
        val applicationInstance = application as? InkuApplication
        if (applicationInstance != null) {
            viewModelScope.launch {
                combine(localState, applicationInstance.activityForeground) { state, foreground -> state to foreground }
                    .collect { (state, foreground) ->
                        val target = onpuWorkId ?: return@collect
                        if (state.stopsOnpu(target, foreground)) stopOnpuImmediately()
                    }
            }
        }
        guardedScope.launch {
            // Also normalizes the provider settings (it calls
            // ensureDefaultProviderSettings first); calling that again here
            // repeated the transaction and its reads at every start.
            repository.ensureDefaultModelAssets()
            repository.ensureDefaultExportTemplates()
            restorePersistedSettings()
            val restored = runCatching { withContext(Dispatchers.IO) { repository.restoreActivePipeline() } }
                .onSuccess { view ->
                    // The latest execution is read after the settings above,
                    // and by then the reader can have started one of their
                    // own: a refinement run writes its execution too, and
                    // presenting that as the drawing to resume closed the
                    // refinement under the run that was still going.
                    if (view != null && view.phaseTag != "cancelled" && !localState.value.phoneRunning
                    ) {
                        // The band offers it; no screen moves.
                        phone.review.present(view)
                    }
                }
                .onFailure { error -> localState.value = localState.value.copy(message = messageFor(error, strings(), strings().restoreDrawingFailed)) }
            // After the restore, which reads the newest execution.
            if (restored.isSuccess) {
                runCatching { withContext(Dispatchers.IO) { repository.pruneSettledExecutions(restored.getOrNull()?.executionId) } }
                    .onSuccess { count -> android.util.Log.i("InkuViewModel", "startup cleanup removed $count drafts and executions") }
                    .onFailure { error -> android.util.Log.w("InkuViewModel", "startup cleanup failed", error) }
            }
            withContext(Dispatchers.IO) {
                var offset = 0
                var refreshedInPass = 0
                while (true) {
                    val batch = repository.backfillMissingThumbnails(limit = 2, offset = offset)
                    if (batch.scanned == 0) {
                        if (refreshedInPass == 0) {
                            // Every thumbnail is current; the files they replaced can go.
                            runCatching { repository.removeStaleThumbnails() }
                            break
                        }
                        offset = 0
                        refreshedInPass = 0
                    } else {
                        // Refreshed rows leave the query; only failed rows remain before the cursor.
                        offset += batch.scanned - batch.refreshed
                        refreshedInPass += batch.refreshed
                    }
                    delay(750)
                }
            }
        }
    }

    override fun onCleared() {
        stopOnpuImmediately()
        repository.chatGptPlan.cancelAuthorization()
        modelDownloadJob?.cancel()
        litertWarmupJob?.cancel()
        cameraRunSerial += 1
        cameraJob?.cancel()
        cameraFiles.delete(pendingCameraFile)
        pendingCameraFile = null
        (getApplication() as InkuApplication).applicationScope.launch {
            repository.close()
        }
        super.onCleared()
    }

    fun updateDrawDefault(purpose: DrawDefaultPurpose, entry: DrawDefaultEntry) {
        val updated = localState.value.drawDefaults.withPurpose(purpose, entry)
        localState.value = localState.value.copy(drawDefaults = updated)
        persistSetting(SETTING_KEY_DRAW_DEFAULTS, updated.toJson())
    }

    fun resetDrawDefault(purpose: DrawDefaultPurpose) {
        updateDrawDefault(purpose, DrawDefaultsState.defaultFor(purpose))
    }

    /**
     * The note a picture gives under the image settings: its name ([fileName],
     * null for the camera's photo) and the Exif of its original bytes in [file].
     * A picture over [ImageProvenance.MAX_EXIF_BYTES] is not read for Exif.
     */
    private fun imageProvenanceOf(
        file: java.io.File,
        fileName: String?,
        options: ImageProvenanceOptions,
        fileNameLabel: String,
    ): String {
        val facts = if (options.includeExif && ImageProvenance.readsExif(file.length())) {
            runCatching { ImageProvenance.exifFacts(file.readBytes()) }.getOrNull()
        } else {
            null
        }
        return ImageProvenance.text(fileName, facts, options, fileNameLabel)
    }

    fun confirmImageUploadNotice() {
        val action = localState.value.pendingImageUploadConfirm ?: return
        localState.value = localState.value.copy(
            imageUploadNoticeAcknowledged = true,
            pendingImageUploadConfirm = null,
        )
        persistSetting(SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK, JSONObject().put("acknowledged", true).toString())
        when (action) {
            PendingImageUploadAction.Camera -> launchSystemCameraCapture()
        }
    }

    fun cancelImageUploadNotice() {
        localState.value = localState.value.copy(pendingImageUploadConfirm = null)
    }

    fun requestCameraCaptureDirect() {
        if (!canRequestCameraInput()) return
        val current = localState.value
        val visionModelId = resolvedDrawDefaultModel(state.value, DrawDefaultPurpose.Image) ?: run {
            val notice = strings().drawDefaultsChooseVisionModel
            localState.value = current.copy(message = notice)
            return
        }
        localState.value = current
        guardedScope.launch {
            val providers = providerSettings.first()
            val assets = modelAssets.first()
            modelReadinessIssue(visionModelId, providers, assets)?.let { issue ->
                val notice = readinessMessage(issue, visionModelId, providers)
                localState.value = localState.value.copy(message = notice)
                return@launch
            }
            try {
                repository.requireCameraTarget(visionModelId)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Throwable) {
                val notice = messageFor(error, strings(), strings().cameraAnalysisFailed)
                localState.value = localState.value.copy(message = notice)
                return@launch
            }
            if (!isLocalVisionModel(visionModelId) && !localState.value.imageUploadNoticeAcknowledged) {
                localState.value = localState.value.copy(pendingImageUploadConfirm = PendingImageUploadAction.Camera)
                return@launch
            }
            launchSystemCameraCapture()
        }
    }

    private fun launchSystemCameraCapture() {
        cameraRunSerial += 1
        val serial = cameraRunSerial
        cameraJob?.cancel()
        cameraFiles.delete(pendingCameraFile)
        pendingCameraFile = null
        cameraJob = guardedScope.launch {
            try {
                val file = withContext(Dispatchers.IO) { cameraFiles.createPendingCapture() }
                if (serial != cameraRunSerial) {
                    cameraFiles.delete(file)
                    return@launch
                }
                pendingCameraFile = file
                localState.value = localState.value.copy(
                    cameraCaptureState = CameraCaptureState.Capturing,
                    message = null,
                )
                mutableCameraCaptureRequests.emit(CameraCaptureRequest(file, cameraFiles.contentUri(file)))
            } catch (error: CancellationException) {
                throw error
            } catch (_: Throwable) {
                cameraFiles.delete(pendingCameraFile)
                pendingCameraFile = null
                if (serial == cameraRunSerial) {
                    localState.value = localState.value.copy(
                        cameraCaptureState = CameraCaptureState.Idle,
                        message = strings().cameraCaptureUnavailable,
                    )
                }
            }
        }
    }

    private fun canRequestCameraInput(): Boolean {
        val current = localState.value
        return !current.isRunning && current.cameraCaptureState != CameraCaptureState.Capturing
    }

    fun onCameraCaptureResult(success: Boolean) {
        val file = pendingCameraFile
        pendingCameraFile = null
        localState.value = localState.value.copy(cameraCaptureState = CameraCaptureState.Idle)
        if (!success) {
            cameraFiles.delete(file)
            return
        }
        if (file == null || !file.isFile || file.length() == 0L) {
            cameraFiles.delete(file)
            localState.value = localState.value.copy(message = strings().cameraEmptyImage)
            return
        }
        val provenanceOptions = localState.value.imageProvenanceOptions
        val fileNameLabel = strings().imageProvenanceFileName
        handPhotoToPhone(file, provenanceOptions, fileNameLabel)
    }

    private fun handPhotoToPhone(file: java.io.File, options: ImageProvenanceOptions, fileNameLabel: String) {
        guardedScope.launch {
            try {
                val photo = withContext(Dispatchers.IO) {
                    app.inku.mobile.ui.phone.PhonePhoto(
                        image = ImageDdlInputs.prepare(file),
                        provenance = imageProvenanceOf(file, fileName = null, options = options, fileNameLabel = fileNameLabel),
                    )
                }
                phone.drawing.draw(photo)
            } catch (error: CancellationException) {
                throw error
            } catch (_: Throwable) {
                localState.update { it.copy(message = strings().cameraDecodeFailed) }
            } finally {
                cameraFiles.delete(file)
            }
        }
    }

    private fun readinessMessage(
        issue: ModelReadinessIssue,
        modelId: String,
        providers: List<ProviderSettingEntity>,
    ): String {
        val providerName = providers.firstOrNull { modelId.startsWith("${it.providerId}:") }?.displayName
            ?: modelId.substringBefore(':')
        return when (issue) {
            ModelReadinessIssue.LocalModelNotReady -> strings().cameraModelNotReady
            ModelReadinessIssue.ProviderMissingOrDisabled -> strings().errorProviderNotFoundForModel(modelId)
            ModelReadinessIssue.BaseUrlMissing -> strings().errorProviderBaseUrlMissing(providerName)
            ModelReadinessIssue.ApiKeyMissing -> strings().errorProviderApiKeyMissing(providerName)
        }
    }

    fun onCameraCaptureLaunchFailed() {
        cameraRunSerial += 1
        cameraJob?.cancel()
        cameraFiles.delete(pendingCameraFile)
        pendingCameraFile = null
        localState.value = localState.value.copy(
            cameraCaptureState = CameraCaptureState.Failed(CameraFailure.CaptureUnavailable),
        )
    }

    suspend fun loadHistoryEntity(historyId: String): HistoryItemEntity? =
        withContext(Dispatchers.IO) { repository.getHistoryById(historyId) }

    internal suspend fun previewWorkPack(pack: app.inku.mobile.data.workpack.WorkPack): JSONObject =
        withContext(Dispatchers.IO) { repository.previewWorkPack(pack) }

    internal suspend fun importWorkPack(pack: app.inku.mobile.data.workpack.WorkPack): Int =
        withContext(Dispatchers.IO) { repository.importWorkPack(pack) }

    fun recordBackupTimestamp(timestamp: Long) {
        localState.value = localState.value.copy(lastBackupAt = timestamp)
        persistSetting(SETTING_KEY_LAST_BACKUP_AT, JSONObject().put("value", timestamp).toString())
    }

    fun setSettingsPane(panel: SettingsPane) {
        if (panel != SettingsPane.ChatGpt) repository.chatGptPlan.cancelAuthorization()
        localState.value = localState.value.copy(settingsPane = panel, message = null)
    }

    /**
     * The connection's one action that signs in (the core's `primary`):
     * `sign_in`, `grant_plan` ([consent]) or `new_sign_in` ([newRegistration]).
     * A failure is the connection's status, not a message kept on screen.
     */
    fun authorizeChatGpt(consent: Boolean = false, newRegistration: Boolean = false) {
        guardedScope.launch {
            try {
                val url = withContext(Dispatchers.IO) {
                    repository.chatGptPlan.authorize(consent, newRegistration, !state.value.uiLanguage.isEnglish)
                }
                mutableChatGptAuthorizationRequests.emit(url)
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (error: Exception) { repository.chatGptPlan.showFailure((error as? app.inku.mobile.llm.ChatGptException)?.code ?: "chatgpt_auth_unavailable") }
        }
    }

    fun cancelChatGptAuthorization() = repository.chatGptPlan.cancelAuthorization()
    fun chatGptBrowserUnavailable() = repository.chatGptPlan.browserUnavailable()

    /** 「利用枠を確認して再試行」 (the core's `retry`: its `resume`). */
    fun retryChatGptQuota() {
        val id = state.value.chatGptPlan.activeProfileId ?: return
        guardedScope.launch {
            try { withContext(Dispatchers.IO) { repository.chatGptPlan.retryQuota(id) } }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (error: app.inku.mobile.llm.ChatGptException) { repository.chatGptPlan.showFailure(error.code) }
        }
    }

    /** 「サインアウト」, asked first: revokes and drops the tokens, keeping the registration (its `client_id`). */
    fun signOutChatGpt() {
        stopOnpuImmediately()
        val id = state.value.chatGptPlan.activeProfileId ?: return
        guardedScope.launch {
            try { withContext(Dispatchers.IO) { repository.chatGptPlan.signOut(id) } }
            catch (cancelled: CancellationException) { throw cancelled }
            catch (error: app.inku.mobile.llm.ChatGptException) { repository.chatGptPlan.showFailure(error.code) }
        }
    }

    fun publishChatGptModels(session: app.inku.mobile.llm.ChatGptSessionRef, models: List<String>) {
        guardedScope.launch {
            try {
                withContext(Dispatchers.IO) { repository.chatGptPlan.publishModels(session, models) }
                localState.value = localState.value.copy(message = strings().modelSettingsSaved)
            } catch (error: app.inku.mobile.llm.ChatGptException) { localState.value = localState.value.copy(message = strings().chatGptError(error.code)) }
        }
    }

    fun setDeveloperMode(enabled: Boolean) {
        localState.update { it.copy(developerMode = enabled) }
        persistSetting(SETTING_KEY_DEVELOPER_MODE, JSONObject().put("enabled", enabled).toString())
    }

    /** [announced]: the studio says on screen that the Onpu is prepared and playing; the exhibit shows it itself. */
    private fun playOnpu(id: String, announced: Boolean) {
        onpuWorkId = id
        localState.update { it.copy(onpuPreparing = true, message = if (announced) strings().onpuPreparing else it.message) }
        onpuJob = viewModelScope.launch {
            try {
                val bytes = withContext(Dispatchers.IO) { repository.onpuForWork(id) }
                if (onpuWorkId != id) return@launch
                localState.update { it.copy(onpuPreparing = false, onpuPlaying = true, message = if (announced) strings().onpuPlaying else it.message) }
                onpuPlayer.play(bytes)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                android.util.Log.w("OnpuPlayer", "Could not prepare Onpu", error)
                if (onpuWorkId == id) {
                    onpuWorkId = null
                    localState.update { it.copy(onpuPreparing = false, onpuPlaying = false, message = strings().onpuUnavailable) }
                }
            }
        }
    }

    private fun stopOnpuImmediately() {
        onpuJob?.cancel()
        onpuJob = null
        onpuWorkId = null
        onpuPlayer.cut()
        localState.update { it.copy(onpuPlaying = false, onpuPreparing = false) }
    }

    fun setWatermarkSettings(settings: WatermarkSettings) {
        localState.value = localState.value.copy(watermarkSettings = settings)
        persistSetting("watermark_settings", settings.toJson().toString())
    }

    fun setShareCardSettings(settings: ShareCardSettings) {
        localState.value = localState.value.copy(shareCardSettings = settings)
        persistSetting(SETTING_KEY_SHARE_CARD, settings.toJson().toString())
    }

    fun setGenerationInfoTokenDetail(detail: Boolean) {
        localState.value = localState.value.copy(generationInfoTokenDetail = detail)
        persistSetting(SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL, JSONObject().put("enabled", detail).toString())
    }

    /**
     * The reader picks the language the interface speaks.
     *
     * Three things change together, which is why this is one call and not three:
     * the wording, the saijiki words, and -- through [InkuUiState.uiLanguage]
     * reaching `resolveWithUiLang` -- which language a work asking for `auto`
     * gets drawn in. On the web the third one is the server's answer to the
     * `ui_lang` the page sends; here the same judgement is made on the device.
     */
    fun setUiLanguage(language: UiLanguage) {
        localState.value = localState.value.copy(uiLanguage = language, message = null)
        persistSetting(SETTING_KEY_UI_LANGUAGE, JSONObject().put("value", language.code).toString())
    }

    fun setUiTextScale(scale: Float) {
        val normalized = normalizeUiTextScale(scale)
        localState.value = localState.value.copy(uiTextScale = normalized)
        persistSetting(SETTING_KEY_UI_TEXT_SCALE, JSONObject().put("value", normalized).toString())
    }

    fun setUiTheme(theme: ThemePreference) {
        localState.value = localState.value.copy(uiTheme = theme, message = null)
        persistSetting(SETTING_KEY_UI_THEME, JSONObject().put("value", theme.storageValue).toString())
    }

    fun setDrawMotionEnabled(enabled: Boolean) {
        localState.value = localState.value.copy(drawMotionEnabled = enabled)
        persistSetting(SETTING_KEY_DRAW_MOTION_ENABLED, JSONObject().put("enabled", enabled).toString())
    }

    fun acceptModelLicense() {
        acceptModelLicense(localState.value.selectedModelId)
    }

    fun acceptModelLicense(modelId: String) {
        guardedScope.launch {
            runCatching {
                repository.acceptModelLicense(modelId)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().licenseUpdateFailed))
            }
        }
    }

    fun refreshModelCatalog() {
        guardedScope.launch {
            runCatching {
                repository.ensureDefaultModelAssets()
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().modelCatalogRefreshed)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().modelListFetchFailed))
            }
        }
    }

    fun fetchProviderModels(providerId: String) {
        if (localState.value.providerModelFetchStates[providerId]?.loading == true) return
        fun setFetchState(next: ProviderModelFetchState) {
            val current = localState.value
            localState.value = current.copy(
                providerModelFetchStates = current.providerModelFetchStates + (providerId to next),
            )
        }
        setFetchState(ProviderModelFetchState(strings().modelListFetching(providerId), loading = true))
        guardedScope.launch {
            runCatching {
                repository.fetchProviderModels(providerId)
            }.onSuccess { models ->
                val gemma31b = models.firstOrNull { it.equals("google/gemma-4-31b-it", ignoreCase = true) }
                val suffix = if (providerId == "nvidia" && gemma31b != null) strings().modelListNvidiaSuffix else ""
                setFetchState(ProviderModelFetchState(strings().modelListFetched(models.size, suffix)))
            }.onFailure { error ->
                val message = if (error is ModelProviderHttpException && error.statusCode in setOf(401, 403)) {
                    strings().modelListAccessDenied(error.statusCode)
                } else {
                    messageFor(error, strings(), strings().modelListFetchFailed)
                }
                setFetchState(ProviderModelFetchState(message, failed = true))
            }
        }
    }

    fun saveProviderSetting(
        providerId: String,
        displayName: String,
        kind: String,
        baseUrl: String,
        apiKey: String,
        publishedModelsText: String,
        // Told whether the save went through: null when it did, otherwise the
        // reason, so the screen that asked can stay open and say why.
        onResult: (String?) -> Unit,
    ) {
        guardedScope.launch {
            runCatching {
                repository.saveProviderSetting(
                    providerId = providerId,
                    displayName = displayName,
                    kind = kind,
                    baseUrl = baseUrl,
                    apiKey = apiKey,
                    publishedModels = publishedModelsText.lines().map { it.trim() }.filter { it.isNotBlank() },
                )
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().modelSettingsSaved)
                onResult(null)
            }.onFailure { error ->
                val message = messageFor(error, strings(), strings().modelSettingsSaveFailed)
                localState.value = localState.value.copy(message = message)
                onResult(message)
            }
        }
    }

    fun clearProviderApiKey(providerId: String) {
        guardedScope.launch {
            runCatching {
                repository.clearProviderApiKey(providerId)
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().apiKeyDeleted)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().apiKeyDeleteFailed))
            }
        }
    }

    fun deleteProvider(providerId: String) {
        guardedScope.launch {
            runCatching {
                repository.deleteProvider(providerId)
            }.onSuccess {
                localState.value = localState.value.copy(message = strings().serviceDeleted)
            }.onFailure { error ->
                localState.value = localState.value.copy(message = messageFor(error, strings(), strings().serviceDeleteFailed))
            }
        }
    }

    fun downloadDefaultModel() {
        downloadModel(state.value.selectedModelId, force = false)
    }

    fun downloadModel(modelId: String, force: Boolean = false) {
        val current = state.value
        val selectedModel = current.modelAssets.firstOrNull { it.modelId == modelId }
        if (selectedModel?.licenseAcceptedAt == null) {
            localState.value = localState.value.copy(message = strings().modelLicenseFirst(selectedModel?.displayName ?: "Gemma"))
            return
        }
        if (modelDownloadInFlight(modelDownloadJob)) {
            localState.value = localState.value.copy(message = strings().modelDownloadAlreadyRunning)
            return
        }
        modelDownloadJob = guardedScope.launch {
            localState.value = localState.value.copy(
                activeModelDownloadId = modelId,
                message = if (force) strings().modelRedownloadStarting else strings().modelDownloadStarting,
            )
            runCatching {
                repository.markModelDownloadQueued(modelId)
                repository.downloadModel(modelId, force = force)
            }.onSuccess {
                localState.value = localState.value.copy(
                    activeModelDownloadId = null,
                    message = if (force) strings().modelRedownloadFinished else strings().modelDownloadFinished,
                )
                warmupLiteRtModels(modelId)
            }.onFailure { error ->
                if (error is CancellationException) {
                    withContext(NonCancellable) {
                        repository.markModelDownloadCancelled(modelId)
                        localState.value = localState.value.copy(activeModelDownloadId = null, message = strings().modelDownloadCancelled)
                    }
                } else {
                    repository.markModelDownloadFailed(modelId, "failed")
                    localState.value = localState.value.copy(activeModelDownloadId = null, message = messageFor(error, strings(), strings().modelDownloadFailed))
                }
            }
        }
    }

    fun redownloadModel(modelId: String) {
        downloadModel(modelId, force = true)
    }

    fun cancelModelDownload() {
        modelDownloadJob?.cancel()
    }

    fun toggleStar(item: HistoryItemEntity) {
        guardedScope.launch {
            val nextStarred = !item.starred
            repository.setStarred(item.id, nextStarred)
        }
    }

    fun toggleStar(item: HistoryListItem) {
        guardedScope.launch {
            repository.setStarred(item.id, !item.starred)
        }
    }

    fun deleteHistoryItemsPermanently(ids: Set<String>) {
        if (ids.isEmpty() || state.value.isRunning) return
        guardedScope.launch {
            ids.forEach { id ->
                if (!repository.deleteHistoryPermanently(id, requireTrashed = true)) return@forEach
                localState.update { it.copy(workNotice = strings().workDeleted) }
            }
        }
    }

    private suspend fun restorePersistedSettings() {
        val settings = repository.getSettingsMap()
        // `autonomous_refinement_settings` (AI refinement and 取り合わせ, removed
        // 2026-11-13) stays in the table unread.
        val bundledPluginsEnabled = repository.isBundledPluginPackageEnabled()
        val modelSelection = settings["model_selection"]?.let { raw ->
            val old = JSONObject(raw)
            val migrated = app.inku.mobile.llm.migratePlanOnlySelection(old, repository.providerSettings().first(),
                repository.chatGptPlan.state.value.publishedModels)
            if (migrated.toString() != old.toString()) JSONObject(repository.migratePlanSelection(raw, migrated.toString())) else old
        }
        // Read after suspended lookups so startup keeps changes made in the meantime.
        val current = localState.value
        val catalog = settings["color_catalog"]?.let { JSONObject(it).optString("value", current.selectedCatalogId) } ?: current.selectedCatalogId
        val canvas = settings["canvas_aspect"]?.let { JSONObject(it).optString("value", current.selectedCanvasAspect) } ?: current.selectedCanvasAspect
        val legacyPixel9Paper = canvas == CanvasAspects.LEGACY_PIXEL9_LANDSCAPE_SAFE_ID
        val showTooltips = settings[SETTING_KEY_SHOW_TOOLTIPS]?.let(::parseShowTooltips) ?: current.showTooltips
        val developerMode = settings[SETTING_KEY_DEVELOPER_MODE]
            ?.let { runCatching { JSONObject(it).optBoolean("enabled", false) }.getOrDefault(false) } ?: false
        val imageProvenanceOptions = settings[SETTING_KEY_IMAGE_PROVENANCE]?.let(ImageProvenanceOptions::fromJson)
            ?: current.imageProvenanceOptions
        val watermark = WatermarkSettings.fromJson(settings["watermark_settings"])
        val tokenDetail = settings[SETTING_KEY_GENERATION_INFO_TOKEN_DETAIL]
            ?.let { JSONObject(it).optBoolean("enabled", current.generationInfoTokenDetail) } ?: current.generationInfoTokenDetail
        val maxSvgMiB = app.inku.mobile.render.SvgOutputLimit.storedMiB(settings[app.inku.mobile.render.SvgOutputLimit.SETTING_KEY])
        // A stored code that is not one of the two falls back to Japanese
        // rather than being rejected -- the same thing the server does with an
        // unrecognised `ui_lang` (`api_core/common.py:68-70`).
        val uiLanguage = settings[SETTING_KEY_UI_LANGUAGE]
            ?.let { UiLanguage.fromCode(JSONObject(it).optString("value")) }
            ?: current.uiLanguage
        val uiTextScale = settings[SETTING_KEY_UI_TEXT_SCALE]
            ?.let { normalizeUiTextScale(JSONObject(it).optDouble("value", 1.0).toFloat()) }
            ?: current.uiTextScale
        val uiTheme = settings[SETTING_KEY_UI_THEME]
            ?.let { ThemePreference.fromStorage(JSONObject(it).optString("value")) }
            ?: current.uiTheme
        val drawMotionEnabled = settings[SETTING_KEY_DRAW_MOTION_ENABLED]
            ?.let { JSONObject(it).optBoolean("enabled", current.drawMotionEnabled) }
            ?: current.drawMotionEnabled
        val lastBackupAt = settings[SETTING_KEY_LAST_BACKUP_AT]
            ?.let { JSONObject(it).optLong("value", 0L).takeIf { ts -> ts > 0L } }
            ?: current.lastBackupAt
        val drawDefaults = DrawDefaultsState.fromJson(settings[SETTING_KEY_DRAW_DEFAULTS])
        val imageUploadNoticeAcknowledged = settings[SETTING_KEY_IMAGE_UPLOAD_NOTICE_ACK]
            ?.let { runCatching { JSONObject(it).optBoolean("acknowledged", false) }.getOrDefault(false) }
            ?: current.imageUploadNoticeAcknowledged
        val mascotKind = settings[SETTING_KEY_MASCOT_KIND]?.let { JSONObject(it).optString("value", current.mascotKind) } ?: current.mascotKind
        val restoredStage1Model = modelSelection?.optString("stage1_model")?.takeIf { it.isNotBlank() }
        val restoredStage2Model = modelSelection?.optString("stage2_model")?.takeIf { it.isNotBlank() }
        val restoredUnifiedModel = (restoredStage1Model ?: restoredStage2Model)
            ?.let(DefaultModelDownloads::offeredOrStandard)
            ?: current.selectedModelId
        localState.value = current.copy(
            selectedCatalogId = CatalogSelection.normalizedSelectionId(catalog),
            selectedCanvasAspect = CanvasAspects.newSelectionOrDefault(canvas),
            showTooltips = showTooltips,
            developerMode = developerMode,
            imageProvenanceOptions = imageProvenanceOptions,
            watermarkSettings = watermark,
            shareCardSettings = ShareCardSettings.fromJson(settings[SETTING_KEY_SHARE_CARD]),
            generationInfoTokenDetail = tokenDetail,
            maxSvgMiB = maxSvgMiB,
            bundledPluginsEnabled = bundledPluginsEnabled,
            uiLanguage = uiLanguage,
            uiTextScale = uiTextScale,
            uiTheme = uiTheme,
            drawMotionEnabled = drawMotionEnabled,
            lastBackupAt = lastBackupAt,
            drawDefaults = drawDefaults,
            imageUploadNoticeAcknowledged = imageUploadNoticeAcknowledged,
            mascotKind = mascotKind,
            selectedModelId = restoredUnifiedModel,
            selectedStage2ModelId = restoredUnifiedModel,
        )
        if (legacyPixel9Paper) {
            repository.saveSetting(
                "canvas_aspect",
                JSONObject().put("value", CanvasAspects.DEFAULT_ID).toString(),
            )
            if (SETTING_KEY_DISPLAY_SAFE_MARGINS !in settings) {
                repository.saveSetting(
                    SETTING_KEY_DISPLAY_SAFE_MARGINS,
                    JSONObject().put("enabled", true).toString(),
                )
            }
        }
        warmupLiteRtModels(restoredUnifiedModel)
    }

    private fun warmupLiteRtModels(vararg modelIds: String) {
        val targets = modelIds.distinct().filter { it.startsWith("local-litert-lm:") }
        if (targets.isEmpty()) return
        litertWarmupJob?.cancel()
        litertWarmupJob = guardedScope.launch(Dispatchers.IO) {
            targets.forEach { modelId ->
                runCatching {
                    repository.warmupLocalModelIfReady(modelId)
                }
            }
        }
    }

    /**
     * The pack for the language the reader has chosen, read when a message is built.
     *
     * The ViewModel sits above the composition and cannot read `LocalStrings`.
     * Reading the state each time rather than holding a pack is what makes a
     * message written after the switch come out in the new language.
     */
    private fun strings(): InkuStrings = stringsFor(localState.value.uiLanguage)

    private fun persistSetting(key: String, valueJson: String) {
        guardedScope.launch {
            repository.saveSetting(key, valueJson)
        }
    }

    private fun modelStatusText(asset: ModelAssetEntity): String {
        val progress = if (asset.bytesTotal != null && asset.bytesTotal > 0L) {
            val percent = (asset.bytesDownloaded * 100.0 / asset.bytesTotal).coerceIn(0.0, 100.0)
            " ${"%.1f".format(percent)}% (${formatBytes(asset.bytesDownloaded)} / ${formatBytes(asset.bytesTotal)})"
        } else if (asset.bytesDownloaded > 0L) {
            " ${formatBytes(asset.bytesDownloaded)}"
        } else {
            ""
        }
        return "${asset.displayName}: ${asset.downloadState}$progress"
    }

    private fun formatBytes(bytes: Long): String {
        val gb = 1024.0 * 1024.0 * 1024.0
        val mb = 1024.0 * 1024.0
        return if (bytes >= gb) {
            "%.2f GB".format(bytes / gb)
        } else {
            "%.1f MB".format(bytes / mb)
        }
    }
}

internal fun modelDownloadInFlight(job: Job?): Boolean = job != null && !job.isCompleted
