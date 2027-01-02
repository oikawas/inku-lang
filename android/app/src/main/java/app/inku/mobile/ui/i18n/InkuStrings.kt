package app.inku.mobile.ui.i18n

import androidx.compose.runtime.compositionLocalOf

/**
 * Every word the interface says, in one language.
 *
 * This is the Kotlin shape of the web's `types.ts` `LangPack`, and the two
 * implementations below it are `ja.ts` and `en.ts`. Japanese is the source
 * language: write it first, then translate, and never "improve" the Japanese
 * while translating (`GLOSSARY.md` §0).
 *
 * ## Why an interface and not `res/values-en/`
 *
 * A resource folder follows the DEVICE locale. The reader's choice is a setting
 * here (ruling 2026-08-09), and following the locale is a behaviour the web does
 * not have, so a client that grew it would be inventing one. An interface also
 * makes a missing key a compile error rather than a silent fallback to the
 * Japanese string.
 *
 * ## What does NOT belong here
 *
 * - **Prompts sent to a model.** Their words are the model's input, and a
 *   translated prompt makes this client judge the same description differently
 *   from the server (conventions §2-4).
 * - **The DDL vocabulary.** It comes from `SaijikiGenerated.kt`.
 * - **The default description and batch text.** The web keeps one Japanese
 *   `DEFAULT_INPUT` in both languages (`+page.svelte:324`): it is content the
 *   author may overwrite, not wording the interface speaks.
 *
 * Parameterised entries are functions, as they are in `en.ts`
 * (`errorModelGone: (stage) => ...`).
 */
interface InkuStrings {
    val developerMode: String
    val appInfoOnpuEngine: String
    val appInfoHintOnpuEngine: String
    val developerModeRevealed: String
    val developerModeOn: String
    val developerModeOff: String
    val tooltipCanvasListenDrawing: String
    val onpuPreparing: String
    val onpuPlaying: String
    val onpuInterrupted: String
    val onpuLoadFailed: String
    val onpuUnavailable: String
    val onpuAudioUnavailable: String
    val conditionCatalog: String
    val conditionCanvas: String
    val conditionChange: String
    val drawRouteHeading: String
    val drawRouteWords: String
    val drawRoutePlan: String
    val drawRouteImage: String
    val drawSketch: String
    val drawCompositionSwitch: String
    /** The process words (P9, 2026-12-06), as Web `drawDefaultsKotei`. */
    val drawKoteiSwitch: String
    val positionNotation: String
    val positionWords: String
    val positionNumbers: String
    val positionHelp: String
    val imageProviderRejected: String
    val compositionThesis: String
    val compositionForm: String
    val compositionMainLaw: String
    val code: String
    val label: String
    val modelRecommendation: String
    val modelDrawingQuality: String
    val modelInstructionsStage: String
    val modelCompletionStage: String
    val modelAverageSeconds: String
    val modelEstimatedCost: String
    /** A cost the catalog does not give, as Web shows it (2026-12-08). */
    val modelCostNotAvailable: String
    /** The 0 the core gives a free or local provider's model (the author, 2026-12-08). */
    val modelCostFree: String

    // Personal ChatGPT-plan connection; never provider API-key settings.
    val chatGptPlan: String
    val chatGptConnectionSubtitle: String
    val chatGptPlanDescription: String
    val chatGptContinue: String
    val chatGptEnablePlan: String
    val chatGptSignOut: String
    val chatGptManageUsage: String
    val chatGptPending: String
    val chatGptConnected: String
    val chatGptNotConnected: String
    val chatGptOpenModels: String
    /** The status `chatgpt_account_changed`: another account signed in with the saved registration. */
    val chatGptAccountChanged: String
    /** The notice `chatgpt_disconnect_in_settings` beside sign-out. */
    val chatGptDisconnectInSettings: String
    /** The action `new_sign_in`. */
    val chatGptNewSignIn: String
    /** Web `chatgptRetry`. */
    val chatGptRetry: String
    /** Web `chatgptModelSettingsGuide`: shown with 「モデル設定を開く」. */
    val chatGptModelSettingsGuide: String
    /** Web `chatgptStatus(chatgpt_exported)`. */
    val chatGptExported: String
    /** Web `chatgptStatus(chatgpt_scope_required)`, as a registration's state. */
    val chatGptScopeRequiredStatus: String
    val chatGptRevocationUnconfirmed: String
    val chatGptError: (String) -> String

    // --- Settings: language -------------------------------------------------
    val settingsLanguageTitle: String
    val settingsDisplayTitle: String
    val settingsLimitsTitle: String
    val settingsLimitsSubtitle: String
    fun svgOutputTooLarge(limitMiB: Int): String
    val settingsTextSizeTitle: String
    val settingsTextSizeSubtitle: String
    val settingsTextSizeSample: String
    val settingsThemeTitle: String
    val settingsThemeSystem: String
    val settingsThemeLight: String
    val settingsThemeDark: String
    val libraryStarred: String
    fun quickDrawMeter(characters: Int, lines: Int): String
    val quickDrawNotificationTitle: String
    val quickDrawNotificationBody: String
    val textSizeStandard: String
    val textSizeLarge: String
    val textSizeLargest: String
    val worksTitle: String
    val historyWorkPackInvalidCanvas: String
    val renderInvalidCanvas: String
    val exportInvalidCanvas: String
    val back: String
    val refinementNoneToGenerate: String
    val nextDrawingConditions: String

    val statusStage2: String
    val statusStopped: String
    val restoreDrawingFailed: String
    /** An unexpected failure (a database or file error) in an action that names none of its own. */
    val operationFailed: String
    val candidateNotFound: String
    val licenseUpdateFailed: String
    val pipelineProposal: String
    val pipelineOriginalDdl: String
    val pipelineProposedDdl: String
    val pipelineUnreadNotKeptTitle: String
    val pipelineUnreadNotKeptHint: String
    val pipelineApprove: String
    val pipelineDecline: String
    val pipelineResume: String
    val pipelineDdlAuthority: String
    /** Web's `pipelineNeedsAttention`, `pipelineAttentionReason` and `pipelineFailureCause` (`attention.ts`). */
    val pipelineInterruptedSend: String
    val pipelineNeedsAttention: String
    fun pipelineAttentionReason(reason: String): String
    fun pipelineFailureCause(failure: String, attempts: Int, detail: String?): String
    /** An edit sent while a completion proposal still waits; the core refuses it. */
    val pipelineAnswerProposalFirst: String
    fun pipelineRenderNotice(kind: String): String?
    /**
     * A saved work the render core would not draw again, by the core's refusal
     * code: the web's `errorScoreNotRenderable` with its `renderRefusalReason`.
     */
    /** The web's `errorDescriptionOnlyLabels`: nothing but numbering and bracketed notes. */
    val descriptionOnlyLabels: String
    /** An input past the server's 100,000-character request limit; [kind] is `description`, `ddl` or `sketch`. */
    fun inputTooLong(kind: String, length: Int, limit: Int): String
    fun savedRenderRefused(code: String): String

    val demoPromptGenerationEmpty: String

    val refinementFailed: String
    /** The web's `refineNeedsDescription`, pointing at a work: Android refines a saved work's description. */
    val refinementNeedsDescription: String
    /** The web's `refineNeedsDdl`: layout needs the work's DDL. */
    val refinementNeedsDdl: String
    val refinementNoOtherCatalog: String

    // --- Lineage ------------------------------------------------------------
    val derivationOrigin: String
    val derivationUnknown: String
    val derivationLabel: (String) -> String

    // --- Models and providers ----------------------------------------------
    val modelCatalogRefreshed: String
    val modelListFetchFailed: String
    val modelListAccessDenied: (Int) -> String
    val modelListFetching: (String) -> String
    val modelListFetched: (Int, String) -> String
    val modelListNvidiaSuffix: String
    val modelSettingsSaved: String
    val modelSettingsSaveFailed: String
    val apiKeyDeleted: String
    val apiKeyDeleteFailed: String
    val serviceDeleted: String
    val serviceDeleteFailed: String
    val modelLicenseFirst: (String) -> String
    val modelDownloadAlreadyRunning: String
    val modelDownloadStarting: String
    val modelRedownloadStarting: String
    val modelDownloadFinished: String
    val modelRedownloadFinished: String
    val modelDownloadCancelled: String
    val modelDownloadFailed: String

    // --- Errors thrown below the screen -------------------------------------
    val errorServiceIdFormat: String
    val errorProviderDailyBudget: String
    val errorProviderInputBudget: String
    val errorProviderInputCount: String
    val errorDuplicateModelIds: String
    val errorServiceNotFound: (String) -> String
    val errorProviderModelsUnsupported: (String) -> String
    val errorProviderNotFoundForModel: (String) -> String
    val errorModelNotAvailable: (String) -> String
    val errorProviderBaseUrlMissing: (String) -> String
    val errorProviderApiKeyMissing: (String) -> String
    val errorModelInfoMissing: (String) -> String
    val errorModelNotReady: (String) -> String
    val errorModelPathMissing: (String) -> String
    val errorModelFileMissing: (String, String) -> String
    val errorBaseUrlInvalid: String
    val errorBaseUrlInsecure: String

    val providerAdd: String
    val apiKey: String
    val apiKeyDelete: String
    val apiKeySet: String
    val apiKeyUnset: String
    val apiKeySetAlready: String
    val baseUrlChange: String
    val discard: String
    /** The sign-out confirmation, as Web's `chatgptSignOutConfirmText`. */
    val chatGptSignOutBody: String
    /** The sign-out confirmation's button, as Web's `chatgptSignOutConfirm`. */
    val chatGptSignOutConfirm: String
    val localModelNote: String
    val exportPngTooLarge: String
    /** A PNG height outside the range the export draws, with the range. */
    val exportPngHeightOutOfRange: (Int, Int) -> String
    val pngAlphaWhite: String
    /** The export settings' electronic watermark card (Web `settingsWatermark*`, Swift `ExportSettingsView`). */
    val watermarkTitle: String
    val watermarkSubtitle: String
    val watermarkStatusOn: String
    val watermarkStatusOff: String
    val watermarkEnabled: String
    val watermarkIncludeRenderHash: String
    val watermarkIncludeWorkId: String
    val watermarkIncludeCreatedAt: String
    val watermarkIncludeExportKind: String
    val watermarkVisible: String
    val watermarkAuthorLabel: String
    val starredOnly: String
    val artworkDisplaying: String
    val artworkDisplayFailed: String
    val artworkDetailFailed: String
    val settingsMisc: String
    val application: String
    val export: String
    val cancel: String
    val canvas: String
    val serviceId: String
    val serviceDeleteAction: String
    val serviceDeleteTitle: String
    val serviceName: String
    val serviceNameChange: String
    val download: String
    val licenseBeforeDownload: String
    val restoreDefaults: String
    val demo: String
    val versionInfo: String
    val promptLabel: String
    val confirmRestore: (Int) -> String
    val workTrashed: String
    val workDeleted: String
    val model: String
    val modelListFetch: String
    val modelListFetchSaveFirst: String
    val modelSearch: String
    val modelSettings: String
    val modelSelection: String
    /** Web `modelPickerNotInList`: the chosen model is not among those offered. */
    val modelPickerNotInList: String
    /** Web `settingsModelMetadataDetails`: the fold of one model's figures in the picker. */
    val modelDetails: String
    /** Web `settingsModelConnectionDetails`: the fold of a connection's URL, key and deletion. */
    val connectionSettings: String
    /** Web `settingsModelPublishedCount`. */
    val modelPublishedCount: (Int) -> String
    /** Web `settingsModelPickerCount`. */
    val modelPickerCount: (Int, Int) -> String
    /** Web `settingsModelDraftChanges`. */
    val modelDraftChanges: String
    val publishedModels: String
    val licenseAndDownload: String
    val licenseAndDownloaded: String
    val licenseAccepted: String
    val licenseAccept: String
    val licenseRequired: String
    val apiKeyLocalNote: String
    val localModels: String
    val save: String
    val saving: String
    val saved: String
    val stop: String
    val selectNone: String
    val selectAll: String
    val noPublishedModels: String
    val downloadAgain: String
    val sketchFromLife: String
    val delete: String
    val downloading: String
    val downloadable: String
    val downloaded: String
    val downloadState: String
    val accepted: String
    val name: String
    val change: String
    val demoSubtitle: String
    val history: String
    val providerKind: String
    val paint: String
    val drawingModel: String
    val drawing: String
    val imageSelectingCatalog: String
    val imageWritingDdl: String
    val imageRevisingDdl: String
    val imageReviewingDdl: String
    val readDrawReading: String
    val readDrawComposing: String
    val readDrawRecomposing: String
    val readDrawWriting: String
    val readDrawRevising: String
    val readDrawReviewing: String
    val stageReadingComposition: String
    val stageChoosingColors: String
    val stageChoosingLaws: String
    val runStageCatalog: String; val runStageReading: String; val runStageComposition: String; val runStageWriting: String
    val runStageReview: String; val runStageColors: String; val runStageLaws: String; val runStageInterpret: String
    val runStageSketch: String; val runStageCompositionReading: String; val runStageCompletion: String
    val runStageImageCatalog: String; val runStageImageWriting: String; val runStageImageReview: String
    val runFinishedReading: String; val runFinishedReadingDropped: (String) -> String
    val runFinishedComposition: (String, String) -> String; val runFinishedWriting: String; val runFinishedReview: String
    val runFinishedCatalog: (String, String) -> String; val runFinishedLaw: (String, String) -> String
    val runFinishedReady: (String) -> String; val runFinishedFallback: (String) -> String; val runFinishedRetried: (String) -> String
    val runLocalReview: String; val runLocalRender: String; val runLocalSave: String
    val pipelineUncompletedHoles: String
    fun pipelineHoleCompletionReason(reason: String): String
    val renderExpression: String
    val refinementElements: String
    val newApiKey: String
    val wildToggle: String
    val saijiki: String
    val saijikiDescriptionFallback: String
    val lineage: String
    fun lineageGenerations(maximum: Int, current: Int): String
    val edit: String
    val renderExpressionSubtitle: String
    val colorCatalogAuto: String
    val autoRepair: String
    val rangeNumbers: String
    val rangeEditNote: String
    val rangeInvalid: String
    val rangeClose: String
    val miscSubtitle: String
    val description: String
    val camera: String
    val cameraShutter: String
    val bundledPluginScene: String
    val bundledPluginObject: String
    val cameraModelNotReady: String
    val cameraCaptureUnavailable: String
    val cameraEmptyImage: String
    val cameraDecodeFailed: String
    val cameraAnalysisFailed: String
    val cameraEmptyResult: String
    val retry: String
    val menu: String
    val settings: String
    val add: String
    val selected: String
    val close: String
    val downloadOf: (String) -> String
    val lineNumber: (Int) -> String
    val apiKeyDeleteBody: (String) -> String
    val serviceDeleteBody: (String) -> String
    val seconds: (Int) -> String
    val llmSummary: (String) -> String
    val qualityTier: (String) -> String
    val downloadStateOf: (String, String) -> String

    /** Accessibility name of the Works grid's scrollbar. */
    val worksScrollbarDescription: String
    /** Between the names of a list written into a sentence (「・」 / ", "). */
    val listSeparator: String
    val promptEmpty: String
    val exportFailed: (String) -> String
    val copy: String

    val drawDefaultsTitle: String
    val drawDefaultsPaneSubtitle: String
    val saijikiPaneTitle: String
    val saijikiPaneSubtitle: String
    val dataPaneTitle: String
    val dataPaneSubtitle: String
    val drawingLogTitle: String
    val drawingLogPaneSubtitle: String
    val imageUploadNoticeTitle: String
    val imageUploadNoticeBody: String
    val continueAction: String
    val imageTab: String

    // The drawing defaults' model row and its choice sheet (the iPhone's
    // `DrawDefaultsSettingsView` and `BatchModelPickerView`, 2026-11-27).
    val drawDefaultsDrawingModel: String
    val drawDefaultsVisionModel: String
    val modelPickerVisionHint: String
    val modelPickerSingleHint: String
    val modelPickerNoModels: String
    fun modelPickerSelected(name: String): String
    val modelPickerConfirm: String
    val modelUnset: String
    /** A drawing from an image stopped because no usable model reads it. */
    val drawDefaultsChooseVisionModel: String

    /** Web `settingsImageHint`: the image settings page's subtitle. */
    val settingsImageHint: String
    /** Web `imageProvenanceFileName` (Swift ImageProvenance.swift: `File name` / `ファイル名`): the label before a chosen file's name in the source note. */
    val imageProvenanceFileName: String
    /** Web `settingsTabPlugins`: the plugin page's name in the settings list and its heading. */
    val settingsPluginsTitle: String
    val settingsPluginsDescription: String
}

/**
 * The pack the composition is being drawn with.
 *
 * `compositionLocalOf`, not the static one: the static variant does not
 * recompose its readers, so switching would only take effect on the next launch.
 */
val LocalStrings = compositionLocalOf<InkuStrings> { InkuStringsJa }

/** The pack for [language]. The only place the two implementations are chosen between. */
fun stringsFor(language: UiLanguage): InkuStrings =
    when (language) {
        UiLanguage.Ja -> InkuStringsJa
        UiLanguage.En -> InkuStringsEn
    }
