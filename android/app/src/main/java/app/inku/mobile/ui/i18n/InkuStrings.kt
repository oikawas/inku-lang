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
    val canvasListen: String
    val canvasListenStop: String
    val tooltipCanvasListen: String
    val tooltipCanvasListenStop: String
    val tooltipCanvasListenUnsaved: String
    val tooltipCanvasListenDrawing: String
    val tooltipCanvasListenTrashed: String
    val onpuPreparing: String
    val onpuPlaying: String
    val onpuStopped: String
    val onpuInterrupted: String
    val onpuLoadFailed: String
    val onpuUnavailable: String
    val onpuAudioUnavailable: String
    val nextDrawConditions: String
    val conditionModel: String
    val conditionCatalog: String
    val conditionCanvas: String
    val conditionChange: String
    val drawRouteHeading: String
    val drawRouteWords: String
    val drawRoutePlan: String
    val drawRouteImage: String
    val drawRouteLocalUnavailable: String
    val drawSteps: String
    val drawSketch: String
    val drawCompositionSwitch: String
    /** The process words (P9, 2026-12-06), as Web `drawDefaultsKotei`. */
    val drawKoteiSwitch: String
    val positionNotation: String
    val positionWords: String
    val positionNumbers: String
    val positionHelp: String
    val drawFlowLabel: String
    val drawOptions: String
    val descriptionHint: String
    val descriptionCommentHint: String
    val flowDescription: String
    val flowSketch: String
    val flowFillPlan: String
    val flowComposition: String
    val flowColors: String
    val flowWrite: String
    val flowReview: String
    val imageProviderRejected: String
    val reviewCorrected: String
    val reviewAbsent: String
    fun reviewStopped(reason: String): String
    val flowPicture: String
    val readingRead: String
    val readingSupplied: String
    val readingFallback: String
    val readingOff: String
    val readingLabel: String
    val readingText: String
    val readingDropped: String
    val roundReviewed: String
    val roundWritten: String
    val roundAskedAgain: String
    val roundLabel: String
    val roundInstructions: String
    val roundProblems: String
    val compositionThesis: String
    val compositionForm: String
    val compositionMainLaw: String
    val compositionReason: String
    val compositionThings: String
    val compositionMeasure: String
    val compositionChangedLines: String
    /** The colors' reason when the description states every layer's color (2026-12-07). */
    val colorsNothingToChoose: String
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
    val chatGptUsingPlan: String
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
    val settingsLanguageSubtitle: String
    val settingsDisplayTitle: String
    val settingsLimitsTitle: String
    val settingsLimitsSubtitle: String
    val svgOutputLimitTitle: String
    val svgOutputLimitDescription: String
    val svgOutputLimitInvalid: String
    fun svgOutputTooLarge(limitMiB: Int): String
    val settingsTextSizeTitle: String
    val settingsTextSizeSubtitle: String
    val settingsTextSizeSample: String
    val settingsThemeTitle: String
    val settingsThemeSubtitle: String
    val settingsThemeSystem: String
    val settingsThemeLight: String
    val settingsThemeDark: String
    val libraryAll: String
    val libraryStarred: String
    val librarySelect: String
    val libraryDone: String
    val libraryOrderNewest: String
    val libraryOrderOldest: String
    val libraryLayoutGrid: String
    val libraryLayoutList: String
    /** Web `historyDescriptionOrder` and its three choices (`historyOrder*`). */
    val libraryDescriptionOrder: String
    val libraryOrderComposition: String
    val libraryOrderModel: String
    val libraryOrderChronological: String
    /** Web `historyDescriptionNoRecord`, `historyDescriptionModelNoRecord`: the last column's head. */
    val libraryDescriptionNoRecord: String
    val libraryDescriptionModelNoRecord: String
    /**
     * Web `historyModelFilterLabel`, `historyModelFilterAll`,
     * `historyModelFilterChoice` and `tooltipHistoryModelFilter`: the library's
     * model filter (2026-12-08). "No record" is [libraryDescriptionModelNoRecord].
     */
    val libraryModelFilterLabel: String
    val libraryModelFilterAll: String
    fun libraryModelFilterChoice(model: String, count: String): String
    val tooltipLibraryModelFilter: String
    /** Web `historyDescriptionChildOf`: a work showing its ancestor's composition record, by the edge's wording. */
    fun libraryDescriptionChildOf(kind: String): String
    val libraryRefresh: String
    fun librarySelectedCount(count: Int): String
    val librarySelectAll: String
    val libraryClearSelection: String
    val libraryEmptyTrash: String
    fun libraryConfirmEmptyTrash(count: Int): String
    fun libraryConfirmBulkTrash(count: Int): String
    fun libraryConfirmBulkRestore(count: Int): String
    fun libraryConfirmBulkDelete(count: Int): String
    val homeDrawPlaceholder: String
    val libraryMenuDescription: String
    val libraryOpenWorkActions: String
    val viewerReturnTo2d: String
    val viewerShare: String
    val viewerOpenInStudio: String
    val viewerCopyImage: String
    val viewerImageCopied: String
    val viewerCopyWorkId: String
    val viewerOldest: String
    val viewerCaptionShow: String
    val viewerCaptionDirection: String
    val viewerCaptionHorizontal: String
    val viewerCaptionVertical: String
    val viewerCaptionPosition: String
    val viewerCaptionLeft: String
    val viewerCaptionRight: String
    val quickDrawDetails: String
    val quickDrawSubmit: String
    fun quickDrawMeter(characters: Int, lines: Int): String
    val quickDrawNeedsReviewGuide: String
    val quickDrawHasCandidatesGuide: String
    val quickDrawFailedGuide: String
    val quickDrawCompletedBanner: String
    val quickDrawOpenWork: String
    val quickDrawOpenReview: String
    val quickDrawRetry: String
    val waitStepDescription: String
    val waitStepInstructions: String
    val waitStepScore: String
    val waitStepPicture: String
    val quickDrawNotificationTitle: String
    val quickDrawNotificationBody: String
    val textSizeStandard: String
    val textSizeLarge: String
    val textSizeLargest: String
    val studioTitle: String
    val worksTitle: String
    val historyWorkPackImport: String
    val historyWorkPackInvalidCanvas: String
    val workInvalidCanvas: String
    val renderInvalidCanvas: String
    val exportInvalidCanvas: String
    val historyWorkPackPreview: String
    val historyWorkPackAccept: String
    val savedWorkExportWorkPack: String
    fun historyWorkPackCounts(works: Int, skipped: Int, refinements: Int, nodes: Int, edges: Int): String
    /** Web `historyWorkPackTrashed`: shown under the counts only when the pack has works in the trash. */
    fun historyWorkPackTrashed(count: Int): String
    val seriesTitle: String
    val studioSubtitle: String
    val productionTools: String
    val reviseWork: String
    val back: String
    val descriptionEditAction: String
    val instructionEditAction: String
    val layoutEditAction: String
    val colorCatalogEditAction: String
    val workActionTool: String
    val toolChangeHint: String
    val toolChangeUniform: String
    val toolChangePerSentence: String
    val toolChangePerSentenceCandidate: (Int) -> String
    val toolChangePlaceholder: String
    val toolChangeNone: String
    val toolChangeMakeFour: String
    val toolChangeDiscard: String
    val toolChangeDiscardAndClose: String
    val colorArrangementEditAction: String
    val modelFailed: String
    val refinementNoneToGenerate: String
    val modelEditAction: String
    val editingWorkLabel: (String) -> String
    val nextDrawingConditions: String
    val interpretationToggle: String
    val interpretationHide: String

    // --- Drawing status -----------------------------------------------------
    val statusStage1: String
    val statusStage2: String
    val statusComposingFromDdl: String
    val statusStopped: String
    val statusDrawFailed: String
    val statusComposeFailed: String
    val statusSaved: (String) -> String
    val statusSaveFailed: String
    val restoreDrawingFailed: String
    /** An unexpected failure (a database or file error) in an action that names none of its own. */
    val operationFailed: String
    val pipelineDeclineFailed: String
    val drawingContextUnreadable: String
    val drawingContextMissing: String
    val candidateNotFound: String
    val demoFailed: String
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
    val pipelineNewDescription: String
    val pipelineNewDescriptionNotice: String
    val pipelineCheckDdl: String
    /** Web's `pipelineNeedsAttention`, `pipelineAttentionReason` and `pipelineFailureCause` (`attention.ts`). */
    val pipelineInterruptedSend: String
    val pipelineNeedsAttention: String
    fun pipelineAttentionReason(reason: String): String
    fun pipelineFailureCause(failure: String, attempts: Int, detail: String?): String
    /** An edit sent while a completion proposal still waits; the core refuses it. */
    val pipelineAnswerProposalFirst: String
    val pipelineDiagnostics: String
    fun pipelineDiagnostic(reason: String): String
    /** Same wording as the web's `pipelinePluginDiagnostic`. */
    fun pipelinePluginDiagnostic(reason: String, name: String, suggestion: String?): String
    /** Same wording as the web's `pipelineRenderWarning`: what the render core drew around. */
    fun pipelineRenderWarning(kind: String, name: String?): String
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
    val pipelineOmissions: (Int) -> String
    val pipelinePartialExecution: (Int, Int) -> String

    // --- Batch --------------------------------------------------------------
    val batchTooManyItems: (Int, Int) -> String
    val batchRunning: (Int, Int) -> String
    val batchCompleted: (Int, Int, Int) -> String

    // --- Demo ---------------------------------------------------------------
    val demoRunning: String
    val demoGeneratingPrompt: String
    val demoDrawing: String
    val demoDrawn: (String) -> String
    val demoNextIn: (Int) -> String
    val demoStoppedAtLimit: (Int) -> String
    val demoPromptGenerationEmpty: String

    // --- Refinement ---------------------------------------------------------
    val refinementInProgress: String
    val refinementFailed: String
    /** The web's `refineNeedsDescription`, pointing at a work: Android refines a saved work's description. */
    val refinementNeedsDescription: String
    /** The web's `refineNeedsDdl`: layout needs the work's DDL. */
    val refinementNeedsDdl: String
    val refinementNoOtherCatalog: String
    val refinementElementLabel: (String) -> String
    val recomposeModeLabel: (String) -> String
    fun recomposeReason(reason: String): String
    val recomposeKeptRanges: String
    /** Formats only the amplitude recorded on a legacy history row. */
    val variationAmplitudeLabel: (String) -> String

    // --- Comparison ---------------------------------------------------------
    val comparisonModelSelectPrompt: String
    val comparisonModelChoiceBlocked: String
    val comparisonKindLabel: (String) -> String
    val comparisonKindDescription: (String) -> String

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
    val modelLocalInfoMissing: (String, String) -> String
    val modelNotDownloadedYet: (String, String, String) -> String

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

    // --- Screens (InkuApp.kt) ----------------------------------------------
    val refineOneKindOnly: String
    val providerAdd: String
    val apiKey: String
    val apiKeyDelete: String
    val apiKeySet: String
    val apiKeyUnset: String
    val apiKeySetAlready: String
    val baseUrlChange: String
    val drawFromDdl: String
    val ddlOverwriteTitle: String
    fun canvasFitMessage(declared: String, paper: String): String
    val canvasFitRun: String
    val canvasFitStretch: String
    val ddlOverwriteRedraw: String
    val discard: String
    // Web's seven `ddl3d*` labels (experimental 3D view).
    val ddl3dMode: String
    val ddl3dTitle: String
    val ddl3dPreparing: String
    val ddl3dFailed: String
    val ddl3dDetails: String
    val ddl3dRetry: String
    val ddl3dReturn: String
    val ddl3dNotices: String
    val ddl3dShareFailed: String
    val discardCandidatesTitle: String
    fun discardCandidatesBody(count: Int): String
    val discardInstructionsTitle: String
    val discardInstructionsBody: String
    /** The sign-out confirmation, as Web's `chatgptSignOutConfirmText`. */
    val chatGptSignOutBody: String
    /** The sign-out confirmation's button, as Web's `chatgptSignOutConfirm`. */
    val chatGptSignOutConfirm: String
    val pipelineProposalNotAnswered: String
    val ddlEdit: String
    val mascotSubtitle: String
    val mascotIncu: String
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
    val stagesShared: String
    val uiModeSubtitle: String
    val displaySafeMarginsSubtitle: String
    val displaySafeMarginsToggle: String
    val exportSubtitle: String
    val svgDisplayNote: String
    val mascotYuragi: String
    val exportHeightPx: String
    val drawFromDdlButton: String
    val demoStartButton: String
    val batchDrawButton: String
    val starredOnly: String
    val fullScreen: String
    val artworkDisplaying: String
    val artworkDisplayFailed: String
    val artworkDetailFailed: String
    val exportButton: String
    val settingsMisc: String
    val replaceSuffix: String
    val application: String
    val export: String
    val catalogDetail: String
    val cancel: String
    val canvas: String
    val serviceId: String
    val serviceDeleteAction: String
    val serviceDeleteTitle: String
    val serviceName: String
    val serviceNameChange: String
    val uiModeSimple: String
    val uiModeSimpleLong: String
    val seedPhrase: String
    val download: String
    val licenseBeforeDownload: String
    val templateEdit: String
    val templateAdd: String
    val restoreDefaults: String
    val demo: String
    val demoPromptWriting: String
    val demoView: String
    val batch: String
    val batchHistory: String
    val versionInfo: String
    val uiModeFull: String
    val uiModeFullLong: String
    val promptLabel: String
    val searchPlaceholderLong: String
    val noMatchingWorks: String
    val moveToTrash: String
    val trashedBadge: String
    val trashView: (Int) -> String
    val trashEmpty: String
    val restoreWork: String
    val deleteForGood: String
    val confirmTrash: (Int) -> String
    val confirmRestore: (Int) -> String
    val confirmDeleteForGood: (Int) -> String
    val confirmRun: String
    val workTrashed: String
    val workRestored: String
    val workDeleted: String
    val trashedWorkNote: String
    val mascotTitle: String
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
    val svgPortableNote: String
    val provenanceHash: String
    val workLineage: String
    val lineageVertical: String
    val lineageHorizontal: String
    val lineageDisplayed: String
    val lineageDeleted: String
    val lineageChildren: (Int) -> String
    val save: String
    val lineageEmpty: String
    val saving: String
    val saved: String
    val makeCandidates: String
    val candidateTapToReplace: String
    val stop: String
    val selectNone: String
    val selectAll: String
    val noPublishedModels: String
    val noPublishedModelsLong: String
    /** The mark on a model Android is verified to draw with ([app.inku.mobile.llm.SupportedModels]). */
    val supportedModel: String
    val downloadAgain: String
    val sketchFromLife: String
    val workActionSketchRedraw: String
    val workActionSketchWithMode: (String) -> String
    val sketchTextEditLabel: String
    val sketchTextRedraw: String
    val delete: String
    val downloading: String
    val downloadable: String
    val downloaded: String
    val downloadState: String
    val accepted: String
    val name: String
    val change: String
    val failedLines: String
    val demoSubtitle: String
    val demoRunAndSeed: String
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
    val runStatusStageTokens: (String, String) -> String; val runStatusTotalTokens: (String, String) -> String
    val runStatusPartialTokens: (String, String) -> String; val runStatusReceived: (String) -> String; val runStatusElapsed: (String) -> String
    val batchRowOfTotal: (Int, Int) -> String; val batchElapsed: (String) -> String
    val elapsedSeconds: (String) -> String; val elapsedMinutes: (String, String) -> String; val elapsedHours: (String, String, String) -> String
    /** The running row's first attempt at a model call (web `runStatusAwaitingReply`). */
    val runStatusAwaitingReply: (attempt: Int, maxAttempts: Int) -> String
    /** A later attempt: the one before failed or timed out (web `runStatusRetrying`). */
    val runStatusRetrying: (attempt: Int, maxAttempts: Int) -> String
    /** A proposal refused by the check is being asked again with feedback. */
    val runStatusAskingAgain: (attempt: Int, maxAttempts: Int) -> String
    val pipelineUncompletedHoles: String
    fun pipelineHoleCompletionReason(reason: String): String
    val renderExpression: String
    val refinementElements: String
    val newApiKey: String
    val makeNewOrigin: String
    val newWork: String
    val wildToggle: String
    val latest: String
    /** Web `tooltipCanvasNavNewer` / `tooltipCanvasNavOlder`: the full screen's ‹ › buttons, now icons. */
    val canvasNavNewer: String
    val canvasNavOlder: String
    val tapSaijikiWord: String
    val tapWordToSelect: String
    val search: String
    val saijiki: String
    val saijikiDescriptionFallback: String
    val svgGeneric: String
    val confirm: String
    val producedInstructions: String
    val producedInterpretation: String
    val working: String
    val lineage: String
    fun lineageGenerations(maximum: Int, current: Int): String
    val tooltipLineage: String
    fun tooltipLineageGenerations(maximum: Int, current: Int): String
    val lineageLoading: String
    val materials: String
    val materialsClose: String
    val edit: String
    val svgEditable: String
    val svgEditableNote: String
    val svgLive: String
    val svgLiveNote: String
    val renderExpressionSubtitle: String
    val colorCatalog: String
    val colorCatalogAuto: String
    val colorCatalogAutoDescription: String
    val uiModeTitle: String
    /** Web's settings `generationInfoTokens*` (I-762). */
    val generationInfoTokensLabel: String
    val generationInfoTokensDescription: String
    val generationInfoTokensTotal: String
    val generationInfoTokensDetail: String
    val displaySafeMarginsTitle: String
    val svgDisplay: String
    val demoInterval: String
    val autoRepair: String
    /**
     * The web's `ddlLabelIn` / `tooltipDdlLang`: the instructions' heading, named by
     * the language they are read in (`ja` or `en`), and why that matters.
     */
    val ddlLabelIn: (String) -> String
    val tooltipDdlLang: String
    val rangeNumbers: String
    val rangeEditNote: String
    val rangeInvalid: String
    val rangeClose: String
    val awaitingInterpretation: String
    val miscSubtitle: String
    val description: String
    val camera: String
    val cameraShutter: String
    val cameraCapturing: String
    /** Web `ddlImportButton`: the new-instructions window's file button. */
    val ddlImportFile: String
    val ddlImportInvalid: String
    val ddlImportRequiresV2: String
    /** Web `ddlImportedPlugins` / Swift `DDLImportController.visibleMessage`: how many, and their names. */
    fun ddlImportedPlugins(names: List<String>): String
    /** Web `ddlNewButton` / Swift `newDDLHeading`: the entry to the new-instructions window. */
    val ddlNewButton: String
    /** Web `ddlNewDialogTitle` / `ddlNewDialogSubtitle`. */
    val ddlNewDialogTitle: String
    val ddlNewDialogSubtitle: String
    /** Web `tooltipDdlNew`. */
    val tooltipDdlNew: String
    /** Web `ddlEditorNoArtwork`: where the edit window shows the work. */
    val ddlEditorNoArtwork: String
    /** Web `lineageNoDescription` (LineagePanel.svelte `workText`): a work that is there is never called deleted. */
    val lineageNoDescription: String
    fun ddlImportMigrated(count: Int): String
    /** The words and definition references the old Saijiki lacked, read as their closest words; a zero count leaves its phrase out. */
    fun ddlImportApproximated(words: Int, references: Int): String
    val ddlExportWithPlugins: String
    val ddlExportWithPluginsNote: String
    val bundledPluginScene: String
    val bundledPluginObject: String
    fun pluginEditorReason(reason: String, suggestion: String?, candidates: List<String>): String
    val pluginOffersTitle: String
    val pluginOffersNone: String
    val pluginOffersOmitted: String
    fun pluginOfferStage(stage: String): String
    fun pluginOfferReason(reason: String): String
    val cameraReadyToEdit: String
    val cameraModelNotReady: String
    val cameraCaptureUnavailable: String
    val cameraEmptyImage: String
    val cameraDecodeFailed: String
    val cameraAnalysisFailed: String
    val cameraEmptyResult: String
    val retry: String
    val menu: String
    val settings: String
    val saijikiTapNote: String
    val descriptionField: String
    val add: String
    val ddlOverwriteBody: String
    val selected: String
    val close: String
    val renderTabArtwork: String
    val generationInfoTitle: String
    val generationInfoInputSection: String
    val generationInfoSketchSection: String
    val generationInfoInterpretationSection: String
    val generationInfoPerformanceSection: String
    val generationInfoIdentitySection: String
    val generationInfoRunSection: String
    val generationInfoInputOrigin: String
    val generationInfoInputRoute: String
    val generationInfoVisionProvider: String
    val generationInfoVisionModel: String
    val generationInfoVisionPromptVersion: String
    val generationInfoVisionOutputMode: String
    val generationInfoNormalizedImageDimensions: String
    val generationInfoInputOriginCamera: String
    val generationInfoInputOriginPhotoPicker: String
    val generationInfoInputRouteLocalDescriptionToNim: String
    val generationInfoInputRouteLocalDdlToNimStage2: String
    val generationInfoInputRouteDescriptionToPipeline: String
    val generationInfoInputRouteDdlToPipelineStage2: String
    val generationInfoInputRouteImageDdlToPipeline: String
    val generationInfoVisionOutputModeDescription: String
    val generationInfoVisionOutputModeDdl: String
    val generationInfoSketchGrain: String
    val generationInfoSketchState: String
    val generationInfoStage1Model: String
    val generationInfoStage2Model: String
    val generationInfoLanguageRequested: String
    val generationInfoLanguageResolved: String
    val generationInfoInterpretationSeed: String
    val generationInfoVariationAmplitude: String
    val generationInfoVariationSeed: String
    val generationInfoCompositionSeed: String
    val generationInfoRenderSeed: String
    val generationInfoSeedText: String
    val generationInfoRenderWild: String
    val generationInfoColorCatalog: String
    val catalogReadingSelection: String
    val catalogReadingLabel: String
    val catalogReadingModel: String
    val catalogReadingSeed: String
    val catalogReadingFallback: String
    val catalogReadingDropped: (Int, Int) -> String
    val generationInfoColorMap: String
    val generationInfoCanvasAspect: String
    val generationInfoCanvasRatio: String
    val generationInfoRenderHash: String
    val generationInfoRenderEngineId: String
    val generationInfoRenderEngineVersion: String
    val generationInfoDdlVersion: String
    val generationInfoDdlEngineVersion: String
    val generationInfoCreated: String
    val generationInfoElapsed: String
    val generationInfoWildLifted: String
    val generationInfoWildNotLifted: String
    val parentSuffix: (String, String) -> String
    val downloadOf: (String) -> String
    val choiceSameAsTarget: (String) -> String
    val optionCount: (Int) -> String
    val batchFailureLine: (Int, String, String) -> String
    val filteredOfTotal: (Int, Int) -> String
    val groupAlternatives: (String) -> String
    val lineNumber: (Int) -> String
    val batchHistoryPill: (String, Int) -> String
    val ofOneHundred: (Int) -> String
    val apiKeyDeleteBody: (String) -> String
    val serviceDeleteBody: (String) -> String
    val seconds: (Int) -> String
    val llmSummary: (String) -> String
    val llmSummaryDot: (String) -> String
    val qualityTier: (String) -> String
    val batchTally: (Int, Int, Int) -> String
    val exportOf: (String) -> String
    val latestOf: (String) -> String
    val remainingSeconds: (Int) -> String
    val modelsToCompare: (Int) -> String
    val downloadStateOf: (String, String) -> String
    val generationOf: (Int) -> String

    // --- Export -------------------------------------------------------------
    val exportTemplateBuiltinDescription: (Int) -> String

    /** Accessibility state of the 制作ツール menu button. */
    val stateExpanded: String
    val stateCollapsed: String
    /** Accessibility name of the Works grid's scrollbar. */
    val worksScrollbarDescription: String
    /** Between the names of a list written into a sentence (「・」 / ", "). */
    val listSeparator: String
    /** After a drawing is saved; the argument is the short render hash. */
    val statusRendered: (String) -> String
    val statusComposed: (String) -> String
    val promptEmpty: String
    val batchEmpty: String
    val hashCopied: String
    /** Export progress and outcome; the first argument is the format (DDL, SVG, PNG). */
    val exportPreparing: (String) -> String
    val exportDone: (String, String) -> String
    val exportFailed: (String) -> String
    val copy: String
    val providerLabel: String

    // The iPhone-parity screens (2026-11-26..27): settings home, image tab,
    // viewer, lineage and display settings.
    val settingsQuickSwitches: String
    val uiModeCustom: String
    val settingsDisplayAndControls: String
    val settingsStudioAndDrawing: String
    val drawDefaultsTitle: String
    val drawDefaultsSubtitle: String
    val drawDefaultsPaneSubtitle: String
    val settingsConnectionsAndModels: String
    val settingsExportAndLimits: String
    val settingsVocabularyAndData: String
    val saijikiPaneTitle: String
    val saijikiPaneSubtitle: String
    val dataPaneTitle: String
    val dataPaneSubtitle: String
    val settingsAboutAndLogs: String
    val aboutInku: String
    val drawingLogTitle: String
    val drawingLogSubtitle: String
    val drawingLogPaneSubtitle: String
    val imageUploadNoticeTitle: String
    val imageUploadNoticeBody: String
    val continueAction: String
    val discardEdits: String
    val ddlRangeCursorHint: String
    val imageTab: String
    val workInfo: String
    val shareCardTitle: String
    val shareCardSubtitle: String
    val lineageOverview: String
    val lineageOverviewClose: String
    val lineageColophonButton: String
    val lineageReadColophon: String
    val selectionDone: String
    val expandAll: String
    val workPackExportShort: String
    fun lineageExpandChildren(hidden: Int): String
    fun lineageCollapseChildren(children: Int): String
    val lineageDetails: String
    val startMultiSelect: String
    val clipboardImageSize: String
    val clipboardImageSizeSubtitle: String
    val showCaptionInViewer: String
    val drawWaitMotionToggle: String
    val captionSettingsTitle: String
    val captionSettingsSubtitle: String
    val drawMotionTitle: String
    val drawMotionSubtitle: String
    val enableDrawMotion: String
    val generationInfoDetails: String
    val generationInfoPrompt: String
    /** Between the Japanese color names of a catalog in the selection sheet. */
    val paletteNameSeparator: String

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

    // The strip above the canvas (Web `CanvasPanel` `render-meta-strip`, the same words; I-730, 2026-12-07).
    /** Web `displayedWorkConditions`: the strip above the canvas (I-730, 2026-12-07). */
    val workConditionsLabel: String
    val workConditionCanvas: String
    val workConditionModel: String
    val workConditionVisionModel: String
    val workConditionCatalog: String
    val workConditionRoute: String
    val workConditionSketch: String
    val workConditionComposition: String
    val workConditionWild: String
    val workConditionSize: String
    val workConditionCreated: String
    val workConditionOn: String
    val workConditionOff: String
    val workConditionRead: String
    val workConditionStages: String
    val workConditionFixed: String
    val workConditionUnavailable: String
    val workConditionCatalogAuto: String
    /** Web `colorCatalogAutoFailed`: an automatic catalog choice that fell back to the default. */
    val workConditionCatalogAutoFailed: String
    /** Web `colorCatalogAutoFailedDescription` / `colorCatalogAutoFailedImage`: the record's note after the catalog. */
    val workConditionCatalogAutoFailedDescription: String
    val workConditionCatalogAutoFailedImage: String
    /** Web `drawOptionsStage1Short` / `drawOptionsStage2Short`: the strip's two model lines. */
    val workConditionStage1Short: String
    val workConditionStage2Short: String
    /** Web `colorCatalogRetired`, `colorCatalogNoRecord` and `colorCatalogNote`: the strip's catalog name. */
    val workConditionCatalogRetired: String
    val workConditionCatalogNoRecord: String
    fun workConditionCatalogNote(name: String, notes: List<String>): String
    /** Swift `ツールチップ` (SettingsView.swift:656) and Web `tooltipsShow`: the setting that turns every tooltip on or off. */
    val tooltipsSetting: String
    val tooltipsShow: String
    /** Web `settingsRenderLimitsReset` (Swift OperationalLimitsView.swift:65): put the defaults back in the fields. */
    val settingsRenderLimitsReset: String
    /** Swift OperationalLimitsView.swift:66: the reset's tooltip. */
    val tooltipRenderLimitsReset: String
    /** Web `settingsImageHint`: the image settings page's subtitle. */
    val settingsImageHint: String
    /** Web `imageProvenanceLabel`, `settingsImageProvenanceDescription`, `settingsImageProvenanceFileName`, `settingsImageProvenanceExif`, `settingsImageProvenanceExifNote` (ImageSettings.svelte). */
    val imageProvenanceLabel: String
    val settingsImageProvenanceDescription: String
    val settingsImageProvenanceFileName: String
    val settingsImageProvenanceExif: String
    val settingsImageProvenanceExifNote: String
    /** Web `imageProvenanceFileName` (Swift ImageProvenance.swift: `File name` / `ファイル名`): the label before a chosen file's name in the source note. */
    val imageProvenanceFileName: String
    /** Web `settingsTabPlugins`: the plugin page's name in the settings list and its heading. */
    val settingsPluginsTitle: String
    /** Swift PluginSettingsView.swift:16-18: the section's name and what it says. */
    val settingsPluginsSection: String
    val settingsPluginsDescription: String
    /** Web `settingsUserPluginsAddTitle`, `settingsUserPluginsAddDescription` (Swift :19-21). */
    val settingsPluginsAdd: String
    val settingsPluginsAddDescription: String
    /** Web `settingsPluginDrawn`; Swift's fallback for a package none of whose words is drawn. */
    val settingsPluginDrawn: String
    val settingsPluginNotDrawn: String
    /** Web `settingsPluginEnabled`, `settingsPluginDisabled`. */
    val settingsPluginEnabled: String
    val settingsPluginDisabled: String
    /** Swift :48: a package that cannot be read. */
    val settingsPluginUnreadable: String
    /** Web `settingsPluginDelete`, `settingsPluginDeleteConfirm`, `settingsPluginPackageDeleteHint`. */
    val settingsPluginDelete: String
    val settingsPluginDeleteConfirm: String
    val settingsPluginDeleteHint: String
    /** Web `settingsPluginDrawnHint` (the bundled package), `settingsPluginPackageHint` (one the author added), Swift's fallback when nothing is drawn. */
    val settingsPluginDrawnHint: String
    val settingsPluginPackageHint: String
    val settingsPluginNotDrawnHint: String
    /** Web `settingsPluginWords`: the words list's toggle, with the count. */
    fun settingsPluginWords(count: Int): String
    /** Web `settingsPluginPackageReplaceHint`, `settingsPluginPackageCheckPassed`, `settingsPluginPackageCheckFailed`. */
    val settingsPluginReplaceHint: String
    val settingsPluginCheckPassed: String
    val settingsPluginCheckFailed: String
    /** Web `settingsPluginPictureFromFile`, `settingsPluginPictureDrawn`: where a checked word's picture came from. */
    val settingsPluginPictureFromFile: String
    val settingsPluginPictureDrawn: String
    /** Web `settingsPluginPackageInstall`, `settingsPluginPackageReplace`, `settingsPluginPackageChooseAgain`. */
    val settingsPluginInstall: String
    val settingsPluginReplace: String
    val settingsPluginChooseAgain: String
    /** Status lines (Swift PluginSettingsModel.swift:72, 84, 103; Web `settingsPluginPackageInstalled`). */
    fun settingsPluginInstalled(id: String): String
    fun settingsPluginDeleted(id: String): String
    val settingsPluginSwitchedOn: String
    val settingsPluginSwitchedOff: String
    /** Swift PluginSettingsView.swift:94: no package at all. */
    val settingsPluginsEmpty: String
    /** Swift :97 (Web `settingsReload`): read the packages again. */
    val settingsPluginsReload: String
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
