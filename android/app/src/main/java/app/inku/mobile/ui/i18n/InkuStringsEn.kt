package app.inku.mobile.ui.i18n

/**
 * English -- a translation of [InkuStringsJa], not a second original.
 *
 * The words come from `web/src/lib/i18n/GLOSSARY.md`, which is the source of
 * truth for every English word inku says. In particular: `color catalog` (never
 * palette), `work` (never artwork), `sway` (never fluctuation or jitter),
 * `instructions` always plural, `reading` and `interpretation` are two different
 * things, `Saijiki` / `renga` / `hacho` keep their romaji, and none of
 * generate / prompt / create / image / AI-powered appears (§5).
 *
 * Style is `GLOSSARY.md` §4: sentence case, the single character `…` for an
 * ellipsis, no exclamation marks.
 */
object InkuStringsEn : InkuStrings {
    override val developerMode = "Developer mode"
    override val appInfoOnpuEngine = "Onpu engine ver."
    override val appInfoHintOnpuEngine = "The version of the sound engine that makes and plays Onpu, as it runs now. When it rises, the same work may sound different."
    override val developerModeRevealed = "Developer mode settings are now visible."
    override val developerModeOn = "Developer mode is on."
    override val developerModeOff = "Developer mode is off."
    override val tooltipCanvasListenDrawing = "Not while painting."
    override val onpuPreparing = "Preparing the Onpu…"
    override val onpuPlaying = "Playing the Onpu."
    override val onpuInterrupted = "The Onpu was interrupted. Press Listen again."
    override val onpuLoadFailed = "Could not load the Onpu. Press again."
    override val onpuUnavailable = "This work cannot make an Onpu."
    override val onpuAudioUnavailable = "Audio cannot be played."
    override val conditionCatalog = "Color catalog"
    override val conditionCanvas = "Canvas"
    override val conditionChange = "Change"
    override val drawRouteHeading = "Drawing"
    override val drawRouteWords = "In words"
    override val drawRoutePlan = "With a plan"
    override val drawRouteImage = "Written from a picture"
    override val drawSketch = "Sketch from life"
    override val drawCompositionSwitch = "Composition, laws, colors"
    override val drawKoteiSwitch = "Process words"
    override val positionNotation = "Position notation"
    override val positionWords = "Words and coordinates"
    override val positionNumbers = "Coordinates only"
    override val positionHelp = "For “In words”, choose whether the instructions give positions in words and coordinates or coordinates alone. This setting has no effect on “With a plan”."
    override val imageProviderRejected = "The model provider refused the request. The model may not read images."
    override val compositionThesis = "Thesis"
    override val compositionForm = "Form"
    override val compositionMainLaw = "Main law"
    override val refinementNoneToGenerate = "Check the refinement elements, instructions, and Vision model."
    override val modelRecommendation = "Fast & cheap"
    override val modelDrawingQuality = "Drawing quality"
    override val modelInstructionsStage = "Writing the instructions"
    override val modelCompletionStage = "Completion"
    override val modelAverageSeconds = "Average seconds"
    override val modelEstimatedCost = "Estimated cost"
    override val modelCostNotAvailable = "N/A"
    override val modelCostFree = "Free"
    override val chatGptPlan: String get() = app.inku.mobile.data.SignInServices.label("chatgpt", "en")
    override val chatGptConnectionSubtitle = "Connect your ChatGPT account to this device"
    override val chatGptPlanDescription = "Eligible drawing requests use your ChatGPT plan allowance or configured credits. Manage usage and limits in ChatGPT settings."
    override val chatGptContinue = "Continue with ChatGPT"
    override val chatGptEnablePlan = "Allow plan usage"
    override val chatGptSignOut = "Sign out"
    override val chatGptManageUsage = "Manage usage"
    override val chatGptPending = "Complete authorization in Chrome, then return to inku."
    override val chatGptConnected = "Connected"
    override val chatGptNotConnected = "Not connected"
    override val chatGptOpenModels = "Open model settings"
    override val chatGptAccountChanged = "This is a different account. Sign in with a new registration."
    override val chatGptDisconnectInSettings = "You can remove inku's connection in ChatGPT's settings. Signing in after that makes a new registration."
    override val chatGptNewSignIn = "Sign in with a new registration"
    override val chatGptRetry = "Check usage and retry"
    override val chatGptModelSettingsGuide = "Connected. Choose the models to publish in model settings and save them to use them for drawing and reading images."
    override val chatGptExported = "The receiving host renews this account."
    override val chatGptScopeRequiredStatus = "Connected. Plan usage needs your permission."
    override val chatGptRevocationUnconfirmed = "Credentials were removed from this device. Remote revocation was not confirmed; also check the connection in ChatGPT settings."
    override val chatGptError: (String) -> String = { code -> when (code) {
        "chatgpt_not_connected", "chatgpt_session_required" -> "Sign in with ChatGPT."
        "chatgpt_scope_required", "chatpass_v2_scope_not_authorized" -> "Authorize ChatGPT plan usage."
        "chatgpt_signed_out", "chatgpt_reauthentication_required", "chatgpt_admission_rejected", "subscription_sharing_invalid_user", "chatpass_v2_invalid_authorization_context" -> "Reauthenticate your ChatGPT connection."
        "chatgpt_session_changed" -> "The ChatGPT registration changed. Check the current registration and start a new drawing."
        "chatgpt_quota", "subscription_sharing_usage_limit_exceeded" -> "ChatGPT usage limit reached. Check Manage usage."
        "subscription_sharing_user_not_eligible" -> "ChatGPT plan usage is unavailable for this account or workspace."
        "chatgpt_operation_not_supported", "subscription_sharing_unsupported_capability", "subscription_sharing_route_not_supported" -> "ChatGPT plan usage is unavailable for this operation. Select it for an eligible drawing."
        "chatgpt_unpublished", "chatgpt_model_not_offered", "chatgpt_model_unavailable", "chatgpt_catalog_required" -> "Fetch your account's models, select the models to offer, and save."
        "chatgpt_browser_unavailable" -> "Chrome could not be opened. Make Chrome available, then reconnect."
        "chatgpt_consent_declined", "chatgpt_cancelled" -> "ChatGPT connection cancelled."
        "chatgpt_identity_invalid", "chatgpt_identity_mismatch", "chatgpt_callback_invalid", "chatgpt_registration_incomplete" -> "ChatGPT identity verification did not complete. Check the registration and reauthenticate."
        "chatgpt_storage_unavailable" -> "ChatGPT credentials could not be read or written on this device. Saved information was not deleted."
        "chatgpt_attempt_busy" -> "ChatGPT authorization is in progress. Complete or cancel it before starting again."
        "chatgpt_profile_limit" -> "This device has reached its ChatGPT registration limit. Select a saved registration."
        "chatgpt_reserved_provider" -> "Manage Sign in with ChatGPT in its dedicated settings."
        "chatgpt_unexpected_tool", "chatgpt_response_invalid", "chatgpt_response_too_large", "chatgpt_response_failed" -> "The ChatGPT response could not be used as drawing data. A protocol diagnosis is needed."
        "chatgpt_refused" -> "ChatGPT refused this request. Review the description."
        "chatgpt_transport_timeout" -> "ChatGPT did not answer within the time limit. Try again later."
        else -> "The ChatGPT request did not complete. Check the connection and usage, then try again."
    } }
    override val code = "en"
    override val label = "English"

    override val settingsLanguageTitle = "Language"
    override val settingsDisplayTitle = "Display"
    override val settingsLimitsTitle = "Limits"
    override val settingsLimitsSubtitle = "SVG output size limit"
    override fun svgOutputTooLarge(limitMiB: Int) = "The SVG exceeds the $limitMiB MiB size limit. The work is not saved automatically."
    override val settingsTextSizeTitle = "Text size"
    override val settingsTextSizeSubtitle = "Adjusts text in addition to your device setting"
    override val settingsTextSizeSample = "From words to a work."
    override val settingsThemeTitle = "Theme"
    override val settingsThemeSystem = "System"
    override val settingsThemeLight = "Light"
    override val settingsThemeDark = "Dark"
    override val libraryStarred = "Starred"
    override fun quickDrawMeter(characters: Int, lines: Int) = "$characters chars · $lines lines"
    override val quickDrawNotificationTitle = "inku"
    override val quickDrawNotificationBody = "Your work has finished drawing"
    override val textSizeStandard = "Standard"
    override val textSizeLarge = "Larger"
    override val textSizeLargest = "Largest"
    override val worksTitle = "Works"
    override val historyWorkPackInvalidCanvas = "This work pack cannot be imported because a work has a missing or unknown canvas aspect ratio."
    override val renderInvalidCanvas = "This work cannot be drawn because its canvas aspect ratio is missing or unknown."
    override val exportInvalidCanvas = "Cannot export because a work has a missing or unknown canvas aspect ratio."
    override val back = "Back"
    override val nextDrawingConditions = "Settings for the next drawing"

    override val statusStage2 = "Drawing…"
    override val statusStopped = "Stopped."
    override val restoreDrawingFailed = "Could not restore the last drawing."
    override val operationFailed = "The operation could not be completed."
    override val candidateNotFound = "The candidate was not found."
    override val licenseUpdateFailed = "Could not save the license acceptance."
    override val pipelineProposal = "Review the proposed DDL changes."
    override val pipelineOriginalDdl = "Current DDL"
    override val pipelineProposedDdl = "Proposed DDL"
    override val pipelineUnreadNotKeptTitle = "Words not kept as written"
    override val pipelineUnreadNotKeptHint = "Words the original DDL could not read that the proposal does not keep as written. They were dropped or rewritten. Compare them with the proposal before approving."
    override val pipelineApprove = "Approve changes and draw"
    override val pipelineDecline = "Keep current DDL"
    override val pipelineResume = "Continue drawing"
    override val pipelineDdlAuthority = "This work is drawn from its DDL."
    override val pipelineInterruptedSend = "A send was interrupted. Cancel this drawing before starting again."
    override val pipelineNeedsAttention = "Review the result of this operation."
    override fun pipelineAttentionReason(reason: String) = "Reason: " + when (reason) {
        "no_placement_targets" -> "No phrases can be repositioned."
        "placement_failed" -> "The model returned no usable positions. No child work was saved."
        "stage1_failed" -> "the description could not be interpreted"
        "hole_completion_failed" -> "a DDL completion proposal could not be prepared"
        "hole_completion_context_limit" -> "The context was too long to complete."
        "patch_declined" -> "the completion proposal was declined"
        "hole_request_unavailable" -> "the parts requiring completion could not be prepared"
        "compiler_diagnostics" -> "some parts need review or editing"
        "host_commit_failed" -> "the work could not be saved"
        "compiler_boundary_failed" -> "the DDL could not be converted into a score"
        "svg_output_too_large" -> "the SVG exceeds the size limit; the work is not saved automatically"
        "image_ddl_failed" -> "instructions could not be written from the photo"
        "image_ddl_undrawable" -> "the instructions written from the photo drew nothing"
        "description_ddl_problems", "description_ddl_failed" -> "instructions could not be written from the description"
        "description_ddl_undrawable" -> "the instructions written drew nothing; change the description or the model and draw again"
        else -> reason
    }
    override fun pipelineFailureCause(failure: String, attempts: Int, detail: String?): String {
        val cause = when (failure) {
            "transport_timeout" -> "the model did not answer within the time limit"
            "transport_unavailable" -> "the model could not be reached"
            "rate_limited" -> "the model provider rate-limited the request"
            "input_over_budget" -> "the input is too long for the send budget; paint again a little later or choose another model"
            "provider_rejected" -> if (detail == "credentials_unavailable") "the model has no API key" else "the model provider refused the request"
            "malformed_payload" -> "the model's answer could not be read"
            "schema_violation" -> "the model's answer was not in the expected form"
            "semantic_violation" -> "the model's answer could not be used for the drawing"
            else -> return ""
        }
        return " ($cause${if (attempts > 1) "; tried $attempts times" else ""})"
    }
    override val pipelineAnswerProposalFirst = "Answer the completion proposal before editing the DDL."
    override fun pipelineRenderNotice(kind: String) = when (kind) {
        "newer_score_version" -> "A newer version of this work than this app reads. Some parts were left out. Update the app."
        "unsupported_score_version" -> "A version of this work this app does not know. Only the readable parts were drawn."
        else -> null
    }
    override val descriptionOnlyLabels = "The description is only its numbering and bracketed notes, so nothing is left to draw. Write what you want drawn."
    override fun inputTooLong(kind: String, length: Int, limit: Int) =
        "The " + when (kind) { "ddl" -> "instructions are"; "sketch" -> "sketch text is"; else -> "description is" } +
            " too long ($length characters; the limit is $limit)."
    override fun savedRenderRefused(code: String) = "This Score cannot be drawn: " + when (code) {
        "resource_authority" -> "the work's resource policy could not be confirmed"
        "performance_stopped" -> "drawing stopped at a limit"
        "invalid_score" -> "the Score is not in a drawable form"
        "mark_too_large" -> "a mark is too large"
        "output_too_large" -> "the drawn SVG is too large"
        "svg_output_too_large" -> "the drawn SVG exceeded the configured limit, so this work was not saved"
        "non_finite_value" -> "a value is not a finite number"
        "invalid_saved_performance" -> "the saved content cannot be read"
        "internal_invariant" -> "something went wrong inside the drawing core"
        "invalid_svg_limit" -> "the SVG size limit setting is not valid"
        else -> code.replace('_', ' ')
    }

    override val demoPromptGenerationEmpty = "The demo description came back empty."

    override val refinementFailed = "The candidates could not be made."
    override val refinementNeedsDescription = "This work has no description, so no refinement options can be made. Choose a work drawn from a description."
    override val refinementNeedsDdl = "This work has no instructions, so no refinement options can be made."
    override val refinementNoOtherCatalog = "No other color catalog is available."

    override val derivationOrigin = "Origin"
    override val derivationUnknown = "Unknown"
    override val derivationLabel: (String) -> String = { kind ->
        // Labels shared with web come from `web/src/lib/derivation.ts` verbatim.
        // The remaining entries are kinds the server knows and
        // web has no label for; `hacho` and `renga` keep their romaji, which
        // GLOSSARY.md §6 states is the correct English for both.
        when (kind) {
            "age_change" -> "Age"
            "canvas_aspect_change" -> "Canvas change"
            "canvas_fit" -> "Fit"
            "catalog_change" -> "Color catalog"
            "chunk_move" -> "Chunk move"
            "color_arrangement_change" -> "Color arrangement"
            "composition_form_change" -> "Composition and laws"
            "ddl_edit" -> "DDL edit"
            "description_edit" -> "Description edit"
            "external_seed_change" -> "External seed"
            "ground_change" -> "Ground"
            "hacho_change" -> "Hacho"
            "language_comparison" -> "Language"
            "placement_change" -> "Reposition"
            "layout_change" -> "Placement"
            "laws_change" -> "Laws"
            "model_comparison" -> "Model"
            "reinterpretation" -> "Reading"
            "render_engine_change" -> "Render engine"
            "renga_reply" -> "Renga reply"
            "replay" -> "Replay"
            "sketch_grain_change" -> "Sketch from life"
            "tool_change" -> "Touches"
            "touch_change" -> "Touch"
            "variation" -> "Variation (retired)"
            else -> derivationUnknown
        }
    }

    override val modelCatalogRefreshed = "The local model catalog is up to date."
    override val modelListFetchFailed = "The model list could not be fetched."
    override val modelListAccessDenied: (Int) -> String = { code -> "Could not fetch models (HTTP $code). Check the API key and access permissions." }
    override val modelListFetching: (String) -> String = { id -> "Fetching the model list for $id…" }
    override val modelListFetched: (Int, String) -> String = { count, suffix ->
        "Fetched $count model${if (count == 1) "" else "s"}.$suffix"
    }
    override val modelListNvidiaSuffix = " Gemma-4-31b can be selected."
    override val modelSettingsSaved = "Model settings saved."
    override val modelSettingsSaveFailed = "The model settings could not be saved."
    override val apiKeyDeleted = "API key deleted."
    override val apiKeyDeleteFailed = "The API key could not be deleted."
    override val serviceDeleted = "Service deleted."
    override val serviceDeleteFailed = "The service could not be deleted."
    override val modelLicenseFirst: (String) -> String = { name ->
        "Accept the $name license first."
    }
    override val modelDownloadAlreadyRunning = "A model download is already running."
    override val modelDownloadStarting = "Starting the model download…"
    override val modelRedownloadStarting = "Downloading the model again…"
    override val modelDownloadFinished = "The model download finished."
    override val modelRedownloadFinished = "The model was downloaded again."
    override val modelDownloadCancelled = "The model download was cancelled."
    override val modelDownloadFailed = "The model download failed."

    override val errorServiceIdFormat = "A Service ID may hold letters, digits, _ and - only."
    override val errorProviderDailyBudget = "The provider's daily request budget is exhausted."
    override val errorProviderInputBudget = "The input exceeds the provider's token budget."
    override val errorProviderInputCount = "The input token count is unavailable."
    override val errorDuplicateModelIds = "A model ID appears more than once."
    override val errorServiceNotFound: (String) -> String = { id -> "Service not found: $id" }
    override val errorProviderModelsUnsupported: (String) -> String = { name ->
        "Fetching the model list from $name is not supported on Android."
    }
    override val errorProviderNotFoundForModel: (String) -> String = { modelId ->
        "No service is configured for this model: $modelId"
    }
    override val errorModelNotAvailable: (String) -> String = { modelId ->
        "Choose an available published model before drawing: $modelId"
    }
    override val errorProviderBaseUrlMissing: (String) -> String = { name ->
        "$name has no Base URL set."
    }
    override val errorProviderApiKeyMissing: (String) -> String = { name ->
        "$name has no API key set."
    }
    override val errorModelInfoMissing: (String) -> String = { modelId ->
        "No model information: $modelId"
    }
    override val errorModelNotReady: (String) -> String = { name ->
        "$name has not been downloaded. Finish the download in Settings."
    }
    override val errorModelPathMissing: (String) -> String = { name ->
        "$name has no download location."
    }
    override val errorModelFileMissing: (String, String) -> String = { name, path ->
        "The model file for $name is missing: $path"
    }
    override val errorBaseUrlInvalid = "The Base URL is not a valid URL."
    override val errorBaseUrlInsecure =
        "That Base URL is not secure. Only HTTPS, or HTTP to localhost / 127.0.0.1 on the device, can be used."

    override val providerAdd = "Add a service"
    override val apiKey = "API key"
    override val apiKeyDelete = "Delete the API key"
    override val apiKeySet = "Set the API key"
    override val apiKeyUnset = "No API key"
    override val apiKeySetAlready = "API key set"
    override val baseUrlChange = "Change the Base URL"
    override val chatGptSignOutBody = "This signs the registration out. Using it again needs another sign-in."
    override val chatGptSignOutConfirm = "Sign out"
    override val discard = "Discard"
    override val localModelNote = "Gemma models that run on the device through LiteRT-LM."
    override val exportPngTooLarge = "The PNG is too large to write. Lower the canvas ratio or the output size."
    override val exportPngHeightOutOfRange: (Int, Int) -> String = { min, max -> "A PNG height must be ${min} to ${max}px. Change the template's height." }
    // Web's wording (`settingsPngAlpha`); the earlier label read the opposite way.
    override val pngAlphaWhite = "Enable alpha channel on white background"
    // Web's `settingsWatermark*` and Swift's `ExportSettingsView`, where the Japanese says the same.
    override val watermarkTitle = "Electronic watermark"
    override val watermarkSubtitle = "Embeds invisible metadata via core. Instance-identifying fields default to off."
    override val watermarkStatusOn = "ON"
    override val watermarkStatusOff = "OFF"
    override val watermarkEnabled = "Embed electronic watermark"
    override val watermarkIncludeRenderHash = "Include work digest hash"
    override val watermarkIncludeWorkId = "Include work ID (instance UUID)"
    override val watermarkIncludeCreatedAt = "Include saved date and time (UTC)"
    override val watermarkIncludeExportKind = "Include export kind"
    override val watermarkVisible = "Show subtle corner signature"
    override val watermarkAuthorLabel = "Author name (optional)"
    override val starredOnly = "Starred only"
    override val artworkDisplaying = "Showing the work…"
    override val artworkDisplayFailed = "The work could not be shown."
    override val artworkDetailFailed = "The zoomed view could not be updated."
    override val settingsMisc = "Other"
    override val application = "Application"
    override val export = "Export"
    override val cancel = "Cancel"
    override val canvas = "Canvas"
    override val serviceId = "Service ID"
    override val serviceDeleteAction = "Delete the service"
    override val serviceDeleteTitle = "Delete service"
    override val serviceName = "Service name"
    override val serviceNameChange = "Change the service name"
    override val download = "Download"
    override val licenseBeforeDownload = "The Gemma license must be accepted before downloading."
    override val restoreDefaults = "Restore the defaults"
    override val demo = "Demo"
    override val versionInfo = "Version"
    override val promptLabel = "Description"
    override val confirmRestore: (Int) -> String = { count -> "Restore $count item${if (count == 1) "" else "s"}?" }
    override val workTrashed = "Moved to the trash."
    override val workDeleted = "Deleted for good."
    override val model = "Model"
    override val modelListFetch = "Fetch the model list"
    override val modelListFetchSaveFirst = "Save or cancel model selection changes before fetching."
    override val modelSearch = "Search models"
    override val modelSettings = "Model settings"
    override val modelSelection = "Model selection"
    override val modelPickerNotInList = "Not in the list"
    override val modelDetails = "Model details"
    override val connectionSettings = "Connection settings"
    override val modelPublishedCount: (Int) -> String = { count -> "$count models visible" }
    override val modelPickerCount: (Int, Int) -> String = { visible, total -> "Showing $visible of $total models" }
    override val modelDraftChanges = "Unsaved changes"
    override val publishedModels = "Models offered to the reader"
    override val licenseAndDownload = "License / download"
    override val licenseAndDownloaded = "License / downloaded"
    override val licenseAccepted = "The license has been accepted."
    override val licenseAccept = "Accept the license"
    override val licenseRequired = "The license must be accepted"
    override val apiKeyLocalNote = "A local model can often be used with no API key."
    override val localModels = "Local models"
    override val save = "Save"
    override val saving = "Saving…"
    override val saved = "Saved"
    override val stop = "Stop"
    override val selectNone = "Clear all"
    override val selectAll = "Select all"
    override val noPublishedModels = "No models have been offered."
    override val downloadAgain = "Download again"
    override val sketchFromLife = "Sketch from life"
    override val delete = "Delete"
    override val downloading = "Downloading"
    override val downloadable = "Ready to download"
    override val downloaded = "Downloaded"
    override val downloadState = "Download state"
    override val accepted = "Accepted"
    override val name = "Name"
    override val change = "Change"
    override val demoSubtitle = "Run / seed phrase / interval"
    override val history = "History"
    override val providerKind = "Connection type"
    override val paint = "Paint"
    override val drawingModel = "Drawing model"
    override val drawing = "Drawing"
    override val imageSelectingCatalog = "Choosing colors from the image…"
    override val imageWritingDdl = "Writing instructions from the image…"
    override val imageRevisingDdl = "Revising the instructions…"
    override val imageReviewingDdl = "Comparing the image with the drawing…"
    override val readDrawReading = "Reading the description…"
    override val readDrawComposing = "Deciding the composition and laws…"
    override val readDrawRecomposing = "Deciding the composition and laws again…"
    override val readDrawWriting = "Writing the instructions…"
    override val readDrawRevising = "Revising the instructions…"
    override val readDrawReviewing = "Correcting the instructions beside the drawing…"
    override val stageReadingComposition = "Reading the composition…"
    override val stageChoosingColors = "Choosing the colors…"
    override val stageChoosingLaws = "Choosing the laws…"
    override val runStageCatalog = "Color catalog"; override val runStageReading = "Reading"; override val runStageComposition = "Composition"; override val runStageWriting = "Writing"
    override val runStageReview = "Review"; override val runStageColors = "Colors"; override val runStageLaws = "Laws"; override val runStageInterpret = "Fill the plan"
    override val runStageSketch = "Sketch from life"; override val runStageCompositionReading = "Reading composition"; override val runStageCompletion = "Completion"
    override val runStageImageCatalog = "Image color catalog"; override val runStageImageWriting = "Writing from image"; override val runStageImageReview = "Picture review"
    override val runFinishedReading = "Read"; override val runFinishedReadingDropped: (String) -> String = { "Read ($it words omitted)" }
    override val runFinishedComposition: (String, String) -> String = { things, law -> "Composition: $things objects · main law $law" }
    override val runFinishedWriting = "Written"; override val runFinishedReview = "Reviewed and revised"
    override val runFinishedCatalog: (String, String) -> String = { stage, catalog -> "$stage: $catalog" }
    override val runFinishedLaw: (String, String) -> String = { stage, law -> "$stage: main law $law" }
    override val runFinishedReady: (String) -> String = { "$it: complete" }
    override val runFinishedFallback: (String) -> String = { "$it: continued with defaults" }
    override val runFinishedRetried: (String) -> String = { "$it: asked again" }
    override val runLocalReview = "Drawing for review…"; override val runLocalRender = "Drawing…"; override val runLocalSave = "Saving…"
    override val pipelineUncompletedHoles = "Gaps that could not be completed"
    override fun pipelineHoleCompletionReason(reason: String): String = when (reason) {
        "established_fact_changed" -> "The proposal lost a word read in the original sentence (a place, count, colour, shape, action, …)."
        "owner_association_changed" -> "The proposal changed which shape a word belongs to."
        "target_unresolved" -> "The proposal still had words that could not be read, so it could not be drawn."
        "new_diagnostic" -> "The proposal added a phrase that could not be read."
        "numeric_range_outside_words" -> "The numeric range fell outside the place word before the parenthesis."
        "range_words_not_kept" -> "The proposal changed the edited words before the parenthesis, or the form of the range."
        "dependency_rejected", "dependency_unresolved" -> "Another sentence that has to be fixed with it could not be completed."
        "outside_explicit_changed" -> "The proposal changed what is written outside the gap."
        "schema_violation" -> "The model's answer could not be read."
        "unsupported" -> "The model answered that the current grammar cannot write it."
        "ambiguous" -> "The model answered that the meaning cannot be decided."
        "context_limit" -> "The context was too long to complete."
        else -> if (reason.isEmpty()) "Refused by the check." else "Refused by the check ($reason)."
    }
    override val renderExpression = "Stroke"
    override val refinementElements = "Refinement elements"
    override val newApiKey = "New API key"
    override val wildToggle = "Lift the stroke limit"
    override val saijiki = "Saijiki"
    override val saijikiDescriptionFallback = "A vocabulary word that shapes how the description is read."
    override val lineage = "Lineage"
    override fun lineageGenerations(maximum: Int, current: Int) = "Lineage $maximum-$current"
    override val edit = "Edit"
    override val renderExpressionSubtitle = "Letting the stroke off its rules"
    override val colorCatalogAuto = "Choose from description"
    override val autoRepair = "Auto-repair"
    override val rangeNumbers = "Range numbers"
    override val rangeEditNote = "The frame previews the range. Use Draw from instructions to redraw the work."
    override val rangeInvalid = "Example: (horizontal 1/3 to 2/3, vertical 2/3 to 1). Join numbers with to, - or –. Use numbers from 0 to 1, with each start below its end. The frame shows the last valid range."
    override val rangeClose = "Close range editing"
    override val miscSubtitle = "Language, text size and display"
    override val description = "Description"
    override val camera = "Camera"
    override val cameraShutter = "Shutter"
    override val bundledPluginScene = "Scene word"
    override val bundledPluginObject = "Object word"
    override val cameraModelNotReady = "The selected on-device model is not ready. Download it from Models in Settings, or choose another model."
    override val cameraCaptureUnavailable = "The camera could not be opened"
    override val cameraEmptyImage = "No captured image was received"
    override val cameraDecodeFailed = "The image could not be prepared"
    override val cameraAnalysisFailed = "Image analysis failed"
    override val cameraEmptyResult = "Image analysis returned no description"
    override val retry = "Retry"
    override val menu = "Menu"
    override val settings = "Settings"
    override val add = "Add"
    override val selected = "Selected"
    override val close = "Close"
    override val downloadOf: (String) -> String = { name -> "Download $name" }
    override val lineNumber: (Int) -> String = { line -> "line $line" }
    override val apiKeyDeleteBody: (String) -> String = { name -> "Deletes the stored API key for $name." }
    override val serviceDeleteBody: (String) -> String = { name -> "Removes $name from the model services." }
    override val seconds: (Int) -> String = { seconds -> "${seconds}s" }
    override val llmSummary: (String) -> String = { model -> "LLM $model · shared by demo and drawing steps" }
    override val qualityTier: (String) -> String = { tier -> "Quality: $tier" }
    override val downloadStateOf: (String, String) -> String = { state, progress -> "State: $state$progress" }

    override val worksScrollbarDescription = "Works scrollbar"
    override val listSeparator = ", "
    override val promptEmpty = "The description is empty."
    override val exportFailed: (String) -> String = { format -> "$format export failed." }
    override val copy = "Copy"

    override val drawDefaultsTitle = "Drawing defaults"
    override val drawDefaultsPaneSubtitle = "Description / Image / Batch"
    override val saijikiPaneTitle = "Saijiki & Unread words"
    override val saijikiPaneSubtitle = "Saijiki vocabulary · unread words ledger"
    override val dataPaneTitle = "Backup & Data"
    override val dataPaneSubtitle = "SQLite backup & restore"
    override val drawingLogTitle = "Drawing log"
    override val drawingLogPaneSubtitle = "Latest 100 runs"
    override val imageUploadNoticeTitle = "Send image to remote model?"
    override val imageUploadNoticeBody = "The resized image is sent to the selected remote Vision model to draw the work. Original photos are not stored in the app."
    override val continueAction = "Continue"
    override val imageTab = "Image"

    override val drawDefaultsDrawingModel = "Drawing model"
    override val drawDefaultsVisionModel = "Model that reads the image"
    override val modelPickerVisionHint = "Choose the model used to read images (Vision)."
    override val modelPickerSingleHint = "The chosen model is used for this operation."
    override val modelPickerNoModels = "There are no models to choose. Choose the models to use in Settings → Model settings."
    override fun modelPickerSelected(name: String) = "Selected $name"
    override val modelPickerConfirm = "Confirm"
    override val modelUnset = "Not set"
    override val drawDefaultsChooseVisionModel = "Choose a model that reads images. You can choose it under Image in Settings → Drawing defaults."

    override val settingsImageHint = "Choose what goes into the source note when a picture is chosen to paint from."
    override val imageProvenanceFileName = "File name"
    override val settingsPluginsTitle = "Plugins"
    override val settingsPluginsDescription = "Enabled plugins apply to new works. Saved works use their original definitions and versions."
}
