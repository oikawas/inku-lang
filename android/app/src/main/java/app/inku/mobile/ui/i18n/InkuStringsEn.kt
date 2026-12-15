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
    override val canvasListen = "Listen"
    override val canvasListenStop = "Stop"
    override val tooltipCanvasListen = "Listen to this work's Onpu"
    override val tooltipCanvasListenStop = "Stop the Onpu"
    override val tooltipCanvasListenUnsaved = "Save the work first to listen to it."
    override val tooltipCanvasListenDrawing = "Not while painting."
    override val tooltipCanvasListenTrashed = "A work in the trash cannot be listened to."
    override val onpuPreparing = "Preparing the Onpu…"
    override val onpuPlaying = "Playing the Onpu."
    override val onpuStopped = "Stopped the Onpu."
    override val onpuInterrupted = "The Onpu was interrupted. Press Listen again."
    override val onpuLoadFailed = "Could not load the Onpu. Press again."
    override val onpuUnavailable = "This work cannot make an Onpu."
    override val onpuAudioUnavailable = "Audio cannot be played."
    override val nextDrawConditions = "Conditions for the next drawing"
    override val conditionModel = "Model"
    override val conditionCatalog = "Color catalog"
    override val conditionCanvas = "Canvas"
    override val conditionChange = "Change"
    override val drawRouteHeading = "Drawing"
    override val drawRouteWords = "In words"
    override val drawRoutePlan = "With a plan"
    override val drawRouteImage = "Written from a picture"
    override val drawRouteLocalUnavailable = "In words is unavailable for on-device models."
    override val drawSteps = "Steps"
    override val drawSketch = "Sketch from life"
    override val drawCompositionSwitch = "Composition, laws, colors"
    override val drawKoteiSwitch = "Process words"
    override val drawFlowLabel = "Flow"
    override val drawOptions = "Options"
    override val descriptionHint = "Enter a short description of what you want to express."
    override val descriptionCommentHint = "[Text in brackets is treated as a comment]"
    override val flowDescription = "Description"
    override val flowSketch = "Sketch from life"
    override val flowFillPlan = "Fill the plan"
    override val flowComposition = "Composition and laws"
    override val flowColors = "Colors"
    override val flowWrite = "Writing"
    override val flowReview = "Review"
    override val flowPicture = "Picture"
    override val readingRead = "Written from a reading of the description"
    override val readingSupplied = "Written from the author's edited reading"
    override val readingFallback = "Written from the description after the reading failed"
    override val readingOff = "Written from the description alone"
    override val readingLabel = "Reading"
    override val readingText = "Reading text"
    override val readingDropped = "Dropped reading"
    override val roundReviewed = "Reviewed"
    override val roundWritten = "Written"
    override val roundAskedAgain = " · asked again"
    override val roundLabel = "Round"
    override val roundInstructions = "instructions"
    override val roundProblems = "problems"
    override val compositionThesis = "Thesis"
    override val compositionForm = "Form"
    override val compositionMainLaw = "Main law"
    override val compositionReason = "Reason"
    override val compositionThings = "Things"
    override val compositionMeasure = "Last measure"
    override val compositionChangedLines = "Changed lines"
    override val colorsNothingToChoose = "the description names every color, so nothing is recolored"
    override val colorArrangementEditAction = "Change the color arrangement"
    override val modelFailed = "Drawing failed"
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
    override val chatGptUsingPlan = "Using ChatGPT plan"
    override val chatGptAccountChanged = "This is a different account. Sign in with a new registration."
    override val chatGptDisconnectInSettings = "You can remove inku's connection in ChatGPT's settings. Signing in after that makes a new registration."
    override val chatGptNewSignIn = "Sign in with a new registration"
    override val chatGptRetry = "Check usage and retry"
    override val chatGptModelSettingsGuide = "Connected. In model settings, choose uses and models to publish and save them to use them for drawing or Vision."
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
    override val settingsLanguageSubtitle = "Interface wording, Saijiki, and the language of a work"
    override val settingsDisplayTitle = "Display"
    override val settingsLimitsTitle = "Limits"
    override val settingsLimitsSubtitle = "SVG output size limit"
    override val svgOutputLimitTitle = "SVG size limit (MiB)"
    override val svgOutputLimitDescription = "An integer from 1 to 32. The default and recommended limit is 12 MiB. A drawing that exceeds the limit fails without saving the work automatically. Raising the limit may increase memory use."
    override val svgOutputLimitInvalid = "Enter an integer from 1 to 32."
    override fun svgOutputTooLarge(limitMiB: Int) = "The SVG exceeds the $limitMiB MiB size limit. Check Limits in Settings. The work is not saved automatically."
    override val settingsTextSizeTitle = "Text size"
    override val settingsTextSizeSubtitle = "Adjusts text in addition to your device setting"
    override val settingsTextSizeSample = "From words to a work."
    override val settingsThemeTitle = "Theme"
    override val settingsThemeSubtitle = "Choose light, dark, or system appearance"
    override val settingsThemeSystem = "System"
    override val settingsThemeLight = "Light"
    override val settingsThemeDark = "Dark"
    override val libraryAll = "All"
    override val libraryStarred = "Starred"
    override val librarySelect = "Select"
    override val libraryDone = "Done"
    override val libraryOrderNewest = "Newest first"
    override val libraryOrderOldest = "Oldest first"
    override val libraryLayoutGrid = "Grid"
    override val libraryLayoutList = "List"
    override val libraryDescriptionOrder = "Order"
    override val libraryOrderComposition = "Composition"
    override val libraryOrderModel = "Model"
    override val libraryOrderChronological = "Timeline"
    override val libraryDescriptionNoRecord = "No composition record"
    override val libraryDescriptionModelNoRecord = "No model record"
    override val libraryModelFilterLabel = "Model"
    override val libraryModelFilterAll = "All models"
    override fun libraryModelFilterChoice(model: String, count: String) = "$model ($count)"
    override val tooltipLibraryModelFilter = "Show only the works that used the chosen model for their instructions or for their drawing. \"No model record\" shows the works that recorded a model for neither. The numbers count the works you can see, without the trash. Combined with the other filters it shows the works that meet every one."
    override fun libraryDescriptionChildOf(kind: String) = "$kind child"
    override val libraryRefresh = "Refresh"
    override fun librarySelectedCount(count: Int) = "$count selected"
    override val librarySelectAll = "Select all"
    override val libraryClearSelection = "Clear"
    override val libraryEmptyTrash = "Empty trash"
    override fun libraryConfirmEmptyTrash(count: Int) = "Permanently delete all $count works in the trash? This cannot be undone."
    override fun libraryConfirmBulkTrash(count: Int) = "Move $count selected works to the trash?"
    override fun libraryConfirmBulkRestore(count: Int) = "Restore $count selected works from the trash?"
    override fun libraryConfirmBulkDelete(count: Int) = "Permanently delete $count selected works? This cannot be undone."
    override val homeDrawPlaceholder = "Describe what you want to draw."
    override val libraryMenuDescription = "Menu"
    override val libraryOpenWorkActions = "Refine work"
    override val viewerReturnTo2d = "Return to 2D"
    override val viewerShare = "Share"
    override val viewerOpenInStudio = "Open in Studio"
    override val viewerCopyImage = "Copy to clipboard"
    override val viewerImageCopied = "Copied to clipboard"
    override val viewerCopyWorkId = "Copy work ID"
    override val viewerOldest = "Oldest"
    override val viewerCaptionShow = "Show caption"
    override val viewerCaptionDirection = "Caption orientation"
    override val viewerCaptionHorizontal = "Horizontal"
    override val viewerCaptionVertical = "Vertical"
    override val viewerCaptionPosition = "Caption position"
    override val viewerCaptionLeft = "Left"
    override val viewerCaptionRight = "Right"
    override val quickDrawDetails = "Draw in detail"
    override val quickDrawSubmit = "Draw"
    override fun quickDrawMeter(characters: Int, lines: Int) = "$characters chars · $lines lines"
    override val quickDrawNeedsReviewGuide = "A completion proposal awaits review (tap to open)"
    override val quickDrawHasCandidatesGuide = "Unsaved refinement candidates exist (tap to open)"
    override val quickDrawFailedGuide = "Previous drawing failed (tap to retry)"
    override val quickDrawCompletedBanner = "Finished drawing"
    override val quickDrawOpenWork = "View"
    override val quickDrawOpenReview = "Open"
    override val quickDrawRetry = "Retry"
    override val waitStepDescription = "Words"
    override val waitStepInstructions = "DDL"
    override val waitStepScore = "Score"
    override val waitStepPicture = "Picture"
    override val quickDrawNotificationTitle = "inku"
    override val quickDrawNotificationBody = "Your work has finished drawing"
    override val textSizeStandard = "Standard"
    override val textSizeLarge = "Larger"
    override val textSizeLargest = "Largest"
    override val studioTitle = "Studio"
    override val worksTitle = "Works"
    override val historyWorkPackImport = "Import work pack"
    override val historyWorkPackPreview = "Review work pack import"
    override val historyWorkPackAccept = "Import"
    override val savedWorkExportWorkPack = "Export work pack"
    override fun historyWorkPackCounts(works: Int, skipped: Int, refinements: Int, nodes: Int, edges: Int) =
        "Works to import: $works, already present: $skipped, refinement records: $refinements\nLineage nodes: $nodes, edges: $edges"
    override fun historyWorkPackTrashed(count: Int) = "In the trash, not imported: $count (restore them from the trash)"
    override val seriesTitle = "Lineage"
    override val studioSubtitle = "Write, then draw"
    override val productionTools = "Studio tools"
    override val reviseWork = "Refine"
    override val back = "Back"
    override val descriptionEditAction = "Change the description"
    override val instructionEditAction = "Edit instructions"
    override val layoutEditAction = "Another composition"
    override val colorCatalogEditAction = "Another catalog"
    override val modelEditAction = "Change the model"
    override val editingWorkLabel: (String) -> String = { hash -> "Target work $hash" }
    override val nextDrawingConditions = "Settings for the next drawing"
    override val interpretationToggle = "View instructions"
    override val interpretationHide = "Hide instructions"

    // Drawing starts before the selected route's individual steps are known.
    override val statusStage1 = "Starting the drawing…"
    override val statusStage2 = "Drawing…"
    override val statusComposingFromDdl = "Composing the score from the instructions…"
    override val statusStopped = "Stopped."
    override val statusDrawFailed = "Drawing failed."
    override val statusComposeFailed = "Composing failed."
    override val statusSaved: (String) -> String = { hash -> "Saved $hash" }
    override val statusSaveFailed = "Saving failed."
    override val restoreDrawingFailed = "Could not restore the last drawing."
    override val operationFailed = "The operation could not be completed."
    override val pipelineDeclineFailed = "Could not decline the DDL changes."
    override val drawingContextUnreadable = "Could not read the drawing context."
    override val drawingContextMissing = "The drawing context is missing."
    override val candidateNotFound = "The candidate was not found."
    override val demoFailed = "The demo drawing failed."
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
    override val pipelineNewDescription = "Create a new work from the description"
    override val pipelineNewDescriptionNotice = "The next drawing will be saved as a new work."
    override val pipelineCheckDdl = "Check the DDL and drawing diagnostics."
    override val pipelineInterruptedSend = "A send was interrupted. Cancel this drawing before starting again."
    override val pipelineNeedsAttention = "Review the result of this operation."
    override fun pipelineAttentionReason(reason: String) = "Reason: " + when (reason) {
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
            "provider_rejected" -> if (detail == "credentials_unavailable") "the model has no API key" else "the model provider refused the request"
            "malformed_payload" -> "the model's answer could not be read"
            "schema_violation" -> "the model's answer was not in the expected form"
            "semantic_violation" -> "the model's answer could not be used for the drawing"
            else -> return ""
        }
        return " ($cause${if (attempts > 1) "; tried $attempts times" else ""})"
    }
    override val pipelineAnswerProposalFirst = "Answer the completion proposal before editing the DDL."
    override val pipelineDiagnostics = "Drawing diagnostics"
    override fun pipelineDiagnostic(reason: String): String = when (reason) {
        "geometry_extent_out_of_bounds" -> "The shape extended beyond the paper and was omitted when this work was drawn."
        "invalid_exact_decimal" -> "Use a positive number without a sign for each dimension. Use at most six decimal places. For fractions, use a numerator and denominator from 1 to 1,000,000."
        "invalid_numeric_position" -> "Write both coordinates from 0 to 1 without signs. Use at most six decimal places. For fractions, use a numerator from 0 to 1,000,000 and a denominator from 1 to 1,000,000."
        "unsupported_numeric_position" -> "This coordinate has too many digits to represent. Use fewer digits."
        else -> reason
    }
    override fun pipelinePluginDiagnostic(reason: String, name: String, suggestion: String?) = when (reason) {
        "plugin_disabled" -> "The plugin $name is disabled, so this sentence was not drawn. Enable it to draw it."
        "plugin_name_mismatch" -> "$name does not match an installed plugin, so this sentence was not drawn." +
            (suggestion?.let { " Did you mean $it?" } ?: "")
        "plugin_version_mismatch" -> "The plugin $name differs from the one this work was saved with, so this sentence was not drawn."
        "plugin_count_out_of_range" -> "The count written on the plugin $name is outside the range it takes, so this sentence was not drawn."
        else -> "The plugin $name is not installed here, so this sentence was not drawn."
    }
    override fun pipelineRenderWarning(kind: String, name: String?) = when (kind) {
        "invalid_color" -> "The color table's value for \"${name ?: "?"}\" is not #rrggbb, so it was not used. A named color was drawn in its default."
        "process_scrape_residue_small" -> "A scraped mark keeps so little paint that it reads as gone. It was drawn, and the performance went on drawing."
        "process_reserve_unused" -> "No mark lies over the shape of a reserve, so nothing is left bare. The performance went on drawing."
        "process_reserve_covers" -> "A reserve left most of another mark bare. The performance went on drawing."
        "process_dropped_on_arc_pair" -> "A shape made of two arcs cannot take a scraped mark, a reserve or a mark drawn again, so the word was left off and the shape was drawn without it."
        "process_reserve_too_complex" -> "The shape of the reserves was too complex, so those reserves were not drawn. The performance went on drawing."
        "process_scrape_kept" -> "The export was too heavy, so one scraped mark was drawn without being scraped."
        "process_reserve_kept" -> "The export was too heavy, so a mark was drawn without the hole of the reserve."
        else -> "The performance raised a warning ($kind) and went on drawing."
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
    override val pipelineOmissions: (Int) -> String = { count -> "Omitted placements or relations: $count. The other parts continue drawing." }
    override val pipelinePartialExecution: (Int, Int) -> String = { requested, executed ->
        "Drew $executed of the $requested requested."
    }

    override val batchTooManyItems: (Int, Int) -> String = { max, actual ->
        "A batch holds at most $max lines. There are $actual."
    }
    override val batchRunning: (Int, Int) -> String = { done, total -> "Batch running: $done/$total" }
    override val batchCompleted: (Int, Int, Int) -> String = { success, failures, total ->
        "Batch completed: $success drawn / $failures failed / $total in all"
    }

    override val demoRunning = "Demo running"
    override val demoGeneratingPrompt = "Writing a demo description"
    override val demoDrawing = "Demo drawing"
    override val demoDrawn: (String) -> String = { hash -> "Demo drawn $hash" }
    override val demoNextIn: (Int) -> String = { seconds -> "Next drawing in ${seconds}s" }
    override val demoStoppedAtLimit: (Int) -> String = { limit -> "Stopped at the demo limit of $limit." }
    override val demoPromptGenerationEmpty = "The demo description came back empty."

    override val refinementInProgress = "Making refinement candidates."
    override val refinementFailed = "The candidates could not be made."
    override val refinementNeedsDescription = "This work has no description, so no refinement options can be made. Choose a work drawn from a description."
    override val refinementNeedsDdl = "This work has no instructions, so no refinement options can be made."
    override val refinementNoOtherCatalog = "No other color catalog is available."
    override val refinementElementLabel: (String) -> String = { id ->
        // The nouns of the two refinement operations.
        when (id) {
            "layout" -> "Composition"
            "color" -> "Color catalog"
            else -> id
        }
    }
    override val recomposeModeLabel: (String) -> String = { id ->
        when (id) {
            "principled" -> "By principle"
            "chance" -> "By chance"
            else -> id
        }
    }
    override fun recomposeReason(reason: String): String = when (reason) {
        "missing_placement_record" -> "The placement record is missing. The layout cannot be changed."
        "no_eligible_placement" -> "No placement can be changed."
        "laws_placed" -> "Laws or the description fix every layer in place."
        "binding_unavailable" -> "The layout tool is unavailable."
        "invalid_request" -> "The layout request could not be read."
        "internal_invariant" -> "The layout constraints are inconsistent."
        "internal" -> "An internal error prevented a layout change."
        "invalid_response" -> "The layout result could not be read."
        "recompose_failed" -> "The layout change failed."
        "nothing_to_move" -> "This work has no numeric ranges."
        "not_canonical" -> "The instructions have unresolved parts, so the composition cannot move."
        "unsupported_sentence" -> "These instructions include a sentence that cannot change composition."
        "unplaced_sentence" -> "A sentence states no range or place, so the ranges in the instructions cannot be chosen again."
        "author_range" -> "The ranges the author specified keep the composition in place."
        "no_other_answer" -> "No other composition was found."
        "same_ranges" -> "Chance chose the same composition ranges."
        "unsolved" -> "There are too many combinations to find another composition."
        "not_canonical_after" -> "The changed instructions could not be checked, so the composition cannot move."
        else -> "Another composition is unavailable, so the composition ranges are kept."
    }
    override val recomposeKeptRanges = "Redrawn with a new composition seed; the instructions are unchanged."

    override val variationAmplitudeLabel: (String) -> String = { id ->
        // Keep the recorded legacy amplitudes readable; these are not controls.
        when (id) {
            "small" -> "Subtle"
            "medium" -> "Moderate"
            "large" -> "Sweeping"
            else -> id
        }
    }

    override val comparisonModelSelectPrompt = "Select one or more models to compare."
    override val comparisonModelChoiceBlocked =
        "A model the target work was drawn with cannot be chosen."
    override val comparisonKindLabel: (String) -> String = { id ->
        when (id) {
            "adjust" -> "Adjust"
            "model" -> "Model"
            else -> id
        }
    }
    override val comparisonKindDescription: (String) -> String = { id ->
        when (id) {
            "adjust" -> "Edit the drawing elements"
            "model" -> "Edit the models"
            else -> id
        }
    }

    // 起点 = origin (GLOSSARY :93). web answers "Root" here (`derivation.ts:50`),
    // which its own glossary contradicts; that file is outside what
    // `lint:i18n` reads, so the divergence has never been reported.
    override val workActionTool = "Change the touches"
    override val toolChangeHint = "Changes only the touches (the drawing tools). Placement, color and ground stay the same. A sentence that names no touch has the new word written in."
    override val toolChangeUniform = "Same tool for every sentence"
    override val toolChangePerSentence = "A different tool for each sentence"
    override val toolChangePerSentenceCandidate: (Int) -> String = { number -> "Per sentence $number" }
    override val toolChangePlaceholder = "Choose a way and press Make four options to see four options with other drawing tools. Pressing it again discards the options shown and draws four new ones."
    override val toolChangeNone = "This work has no sentence whose touch can change."
    override val toolChangeMakeFour = "Make four options"
    override val toolChangeDiscard = "Discard"
    override val toolChangeDiscardAndClose = "Discard all and close"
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
            "catalog_change" -> "Color"
            "chunk_move" -> "Chunk move"
            "color_arrangement_change" -> "Color arrangement"
            "composition_form_change" -> "Composition and laws"
            "ddl_edit" -> "DDL edit"
            "description_edit" -> "Description edit"
            "external_seed_change" -> "External seed"
            "ground_change" -> "Ground"
            "hacho_change" -> "Hacho"
            "language_comparison" -> "Language"
            "layout_change" -> "Layout"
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
    override val modelLocalInfoMissing: (String, String) -> String = { stage, modelId ->
        "No local model information for $stage: $modelId"
    }
    override val modelNotDownloadedYet: (String, String, String) -> String = { stage, name, state ->
        "$name for $stage has not been downloaded. Finish the download in model settings. Currently: $state"
    }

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

    // --- Screens (InkuApp.kt) ----------------------------------------------
    override val refineOneKindOnly = "Only one kind of change can be made per round of refinement."
    override val providerAdd = "Add a service"
    override val apiKey = "API key"
    override val apiKeyDelete = "Delete the API key"
    override val apiKeySet = "Set the API key"
    override val apiKeyUnset = "No API key"
    override val apiKeySetAlready = "API key set"
    override val baseUrlChange = "Change the Base URL"
    override val drawFromDdl = "Draw from instructions"
    override val ddlOverwriteTitle = "The edited instructions will be lost"
    override fun canvasFitMessage(declared: String, paper: String) = "This DDL was written for the aspect ratio $declared. How should it be drawn on this paper ($paper)? Fitted, the composition keeps its ratio in the middle of the paper, and the ground fills the margins."
    override val canvasFitRun = "Fit it in"
    override val canvasFitStretch = "Draw to this paper"
    override val ddlOverwriteRedraw = "Redraw from the description"
    override val chatGptSignOutBody = "This signs the registration out. Using it again needs another sign-in."
    override val chatGptSignOutConfirm = "Sign out"
    override val discard = "Discard"
    override val ddl3dMode = "2D / 3D view"
    override val ddl3dTitle = "3D view (experiment)"
    override val ddl3dPreparing = "Preparing 3D…"
    override val ddl3dFailed = "3D is unavailable for this work. You can continue in 2D."
    override val ddl3dDetails = "Details"
    override val ddl3dRetry = "Retry"
    override val ddl3dReturn = "Return to 2D"
    override val ddl3dNotices = "3D view (experiment) licenses"
    override val ddl3dShareFailed = "The 3D image or model could not be exported."
    override val discardCandidatesTitle = "Discard unsaved candidates?"
    override fun discardCandidatesBody(count: Int) = "$count unsaved candidate${if (count == 1) "" else "s"} will not be kept. Save the ones to keep first."
    override val discardInstructionsTitle = "Discard the edited instructions?"
    override val discardInstructionsBody = "Closing returns this work's instructions to the saved ones. To draw from the edited instructions, press Draw from instructions."
    override val pipelineProposalNotAnswered = "Stopped: a proposed DDL change needed approval."
    override val ddlEdit = "DDL edit"
    override val mascotSubtitle = "Incu (cube) or Yuragi (crab)"
    override val mascotIncu = "Incu (cube)"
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
    override val stagesShared = "Shared across drawing steps"
    override val uiModeSubtitle = "Interface density and layout"
    override val displaySafeMarginsSubtitle = "Avoids camera cutouts and screen edges in full screen without changing the paper ratio."
    override val displaySafeMarginsToggle = "Use horizontal safe areas"
    override val exportSubtitle = "The web export settings"
    override val svgDisplayNote = "Standard SVG for viewing on the web"
    override val mascotYuragi = "Yuragi (crab)"
    override val exportHeightPx = "Y axis px"
    override val drawFromDdlButton = "Draw from instructions"
    override val demoStartButton = "Start the demo"
    override val batchDrawButton = "Draw the batch"
    override val starredOnly = "Starred only"
    override val fullScreen = "Full screen"
    override val artworkDisplaying = "Showing the work…"
    override val artworkDisplayFailed = "The work could not be shown."
    override val artworkDetailFailed = "The zoomed view could not be updated."
    override val exportButton = "Export"
    override val settingsMisc = "Other"
    override val replaceSuffix = "to replace"
    override val application = "Application"
    override val export = "Export"
    override val catalogDetail = "Catalog detail"
    override val cancel = "Cancel"
    override val canvas = "Canvas"
    override val serviceId = "Service ID"
    override val serviceDeleteAction = "Delete the service"
    override val serviceDeleteTitle = "Delete service"
    override val serviceName = "Service name"
    override val serviceNameChange = "Change the service name"
    override val uiModeSimple = "Simple"
    override val uiModeSimpleLong = "Simple layout"
    override val seedPhrase = "Seed phrase"
    override val download = "Download"
    override val licenseBeforeDownload = "The Gemma license must be accepted before downloading."
    override val templateEdit = "Edit the template"
    override val templateAdd = "Add a template"
    override val restoreDefaults = "Restore the defaults"
    override val demo = "Demo"
    override val demoPromptWriting = "Writing a demo description"
    override val demoView = "Demo"
    override val batch = "Batch"
    override val batchHistory = "Batch description history"
    override val versionInfo = "Version"
    override val uiModeFull = "Full"
    override val uiModeFullLong = "Full layout"
    override val promptLabel = "Description"
    override val searchPlaceholderLong = "Search descriptions, hashes and models"
    override val noMatchingWorks = "No works match."
    override val moveToTrash = "Move to trash"
    override val trashedBadge = "In the trash"
    override val trashView: (Int) -> String = { count -> "Trash ($count)" }
    override val trashEmpty = "The trash is empty."
    override val restoreWork = "Restore"
    override val deleteForGood = "Permanently delete"
    override val confirmTrash: (Int) -> String = { count -> "Move $count item${if (count == 1) "" else "s"} to trash?" }
    override val confirmRestore: (Int) -> String = { count -> "Restore $count item${if (count == 1) "" else "s"}?" }
    override val confirmDeleteForGood: (Int) -> String = { count -> "Permanently delete $count item${if (count == 1) "" else "s"}? This cannot be undone." }
    override val confirmRun = "Run"
    override val workTrashed = "Moved to the trash."
    override val workRestored = "Brought back from the trash."
    override val workDeleted = "Deleted for good."
    override val trashedWorkNote = "This work is in the trash."
    override val mascotTitle = "Mascot"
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
    override val svgPortableNote = "Portable SVG that favours compatibility"
    override val provenanceHash = "The work's provenance hash"
    override val workLineage = "The work's lineage"
    override val lineageVertical = "Vertical"
    override val lineageHorizontal = "Horizontal"
    override val lineageDisplayed = "Displayed"
    override val lineageDeleted = "Deleted"
    override val lineageChildren: (Int) -> String = { count -> "$count children" }
    override val save = "Save"
    override val lineageEmpty = "Select a work to see its lineage here."
    override val saving = "Saving…"
    override val saved = "Saved"
    override val makeCandidates = "Make options"
    override val candidateTapToReplace = "Tap an option to replace"
    override val stop = "Stop"
    override val selectNone = "Clear all"
    override val selectAll = "Select all"
    override val noPublishedModels = "No models have been offered."
    override val noPublishedModelsLong = "No models have been offered. Select models in the service settings."
    override val supportedModel = "Supported"
    override val downloadAgain = "Download again"
    override val sketchFromLife = "Sketch from life"
    override val workActionSketchRedraw = "Redraw with or without sketch from life"
    override val workActionSketchWithMode: (String) -> String = { mode ->
        if (mode == "On") "Redraw with sketch from life" else "Redraw without sketch from life"
    }
    override val sketchTextEditLabel = "Sketch from life text"
    override val sketchTextRedraw = "Redraw with edited sketch from life"
    override val delete = "Delete"
    override val downloading = "Downloading"
    override val downloadable = "Ready to download"
    override val downloaded = "Downloaded"
    override val downloadState = "Download state"
    override val accepted = "Accepted"
    override val name = "Name"
    override val change = "Change"
    override val failedLines = "Lines that failed"
    override val demoSubtitle = "Run / seed phrase / interval"
    override val demoRunAndSeed = "Run and seed phrase"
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
    override val runStatusStageTokens: (String, String) -> String = { input, output -> "input $input · output $output" }
    override val runStatusTotalTokens: (String, String) -> String = { input, output -> "Total input $input · output $output" }
    override val runStatusPartialTokens: (String, String) -> String = { input, output -> "Total (partly unknown) input $input · output $output" }
    override val runStatusReceived: (String) -> String = { "Received $it KB" }; override val runStatusElapsed: (String) -> String = { "Elapsed ${it}s" }
    override val batchRowOfTotal: (Int, Int) -> String = { current, total -> "line $current of $total" }
    override val batchElapsed: (String) -> String = { "$it since the batch started" }
    override val elapsedSeconds: (String) -> String = { "$it s" }
    override val elapsedMinutes: (String, String) -> String = { m, s -> "$m min $s s" }
    override val elapsedHours: (String, String, String) -> String = { h, m, s -> "$h h $m min $s s" }
    override val runStatusAwaitingReply: (Int, Int) -> String = { attempt, maxAttempts -> "Awaiting reply (try $attempt/$maxAttempts)" }
    override val runStatusRetrying: (Int, Int) -> String = { attempt, maxAttempts -> "Retrying (try $attempt/$maxAttempts)" }
    override val runStatusAskingAgain: (Int, Int) -> String = { attempt, maxAttempts -> "Asking again with the reasons the proposal was refused ($attempt/$maxAttempts)" }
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
    override val makeNewOrigin = "Make this a new origin"
    override val newWork = "New"
    override val wildToggle = "Lift the stroke limit"
    override val latest = "Latest"
    override val canvasNavNewer = "To the newer work"
    override val canvasNavOlder = "To the older work"
    override val tapSaijikiWord = "Tap a Saijiki word in the text"
    override val tapWordToSelect = "Tap a word in the text to select it"
    override val search = "Search"
    override val saijiki = "Saijiki"
    override val saijikiDescriptionFallback = "A vocabulary word that shapes how the description is read."
    override val svgGeneric = "Generic SVG"
    override val confirm = "OK"
    override val producedInstructions = "Instructions (normalized DDL)"
    override val producedInterpretation = "Instructions for this run"
    override val working = "Working…"
    override val lineage = "Lineage"
    override fun lineageGenerations(maximum: Int, current: Int) = "Lineage $maximum-$current"
    override val tooltipLineage = "Shows how this work was derived."
    override fun tooltipLineageGenerations(maximum: Int, current: Int) =
        "Shows how this work was derived. $maximum-$current means the deepest generation in this lineage is $maximum and the displayed work is generation $current (the origin is 1)."
    override val lineageLoading = "Loading the lineage…"
    override val materials = "Materials"
    override val materialsClose = "Close materials"
    override val edit = "Edit"
    override val svgEditable = "Editable SVG"
    override val svgEditableNote = "Carries the editing metadata and ids"
    override val svgLive = "Live SVG"
    override val svgLiveNote = "Finished look with structure, for video software drawing per instruction"
    override val renderExpressionSubtitle = "Letting the stroke off its rules"
    override val colorCatalog = "Color catalog"
    override val colorCatalogAuto = "Choose from description"
    override val colorCatalogAutoDescription = "Reads each description and chooses a matching color catalog."
    override val uiModeTitle = "Layout"
    override val generationInfoTokensLabel = "Provenance tokens"
    override val generationInfoTokensDescription = "Choose whether tokens in / out shows only the total for the work or also rows for filling the plan, laws, colors and other steps."
    override val generationInfoTokensTotal = "Total only"
    override val generationInfoTokensDetail = "Details (show rows by step)"
    override val displaySafeMarginsTitle = "Device display margins"
    override val svgDisplay = "Display SVG"
    override val demoInterval = "Interval"
    override val autoRepair = "Auto-repair"
    override val ddlLabelIn: (String) -> String = { lang -> if (lang == "en") "Instructions (English DDL)" else "Instructions (Japanese DDL)" }
    override val tooltipDdlLang = "The instructions are read with this language's grammar, and numeric ranges are written differently in Japanese and English. A single hiragana, katakana, or kanji character makes it Japanese DDL, so one Japanese name in English instructions has them read as Japanese."
    override val rangeNumbers = "Range numbers"
    override val rangeEditNote = "The frame previews the range. Use Draw from instructions to redraw the work."
    override fun completionRangeState(state: String) = when (state) {
        "completed" -> "completion"
        "numbers_changed" -> "numbers edited"
        "words_changed" -> "words edited"
        else -> ""
    }
    override fun completionRangeWordsEdited(count: Int) = if (count == 1)
        "One range has edited words. Drawing asks the completion to rewrite its numbers and asks for your approval."
    else "$count ranges have edited words. Drawing asks the completion to rewrite their numbers and asks for your approval."
    override val rangeInvalid = "Example: (horizontal 1/3 to 2/3, vertical 2/3 to 1). Join numbers with to, - or –. Use numbers from 0 to 1, with each start below its end. The frame shows the last valid range."
    override val rangeClose = "Close range editing"
    override val awaitingInterpretation = "Waiting for instructions…"
    override val miscSubtitle = "Language, text size and display"
    override val description = "Description"
    override val camera = "Camera"
    override val cameraShutter = "Shutter"
    override val cameraCapturing = "Taking photo"
    override val ddlImportFile = "Load"
    override val ddlImportInvalid = "The DDL file could not be read"
    override fun ddlImportMigrated(count: Int) = "Migrated $count change${if (count == 1) "" else "s"} from the older Saijiki."
    override fun ddlImportApproximated(words: Int, references: Int): String {
        val parts = listOfNotNull(
            words.takeIf { it > 0 }?.let { "$it word${if (it == 1) "" else "s"}" },
            references.takeIf { it > 0 }?.let { "$it definition reference${if (it == 1) "" else "s"}" },
        )
        return if (parts.isEmpty()) "" else "Read ${parts.joinToString(" and ")} missing from the old saijiki as their closest words."
    }
    override val ddlImportRequiresV2 = "This export uses an old format. Export it again as v2."
    override fun ddlImportedPlugins(names: List<String>) =
        "Loaded ${names.size} plugin definition${if (names.size == 1) "" else "s"} (${names.joinToString(", ")}), used for this work only."
    override val ddlNewButton = "New instructions"
    override val ddlNewDialogTitle = "New from instructions"
    override val ddlNewDialogSubtitle = "Write the instructions directly and perform them as a standalone work."
    override val tooltipDdlNew = "Write the instructions directly and perform them as a standalone work, without a description."
    override val ddlEditorNoArtwork = "The work appears after drawing"
    override val lineageNoDescription = "Work without a description"
    override val ddlExportWithPlugins = "DDL (with plugin definitions)"
    override val ddlExportWithPluginsNote = "The DDL and the plugin definitions it uses; another setup that reads it draws the same composition"
    override val bundledPluginScene = "Scene word"
    override val bundledPluginObject = "Object word"
    override fun pluginEditorReason(reason: String, suggestion: String?, candidates: List<String>) = when (reason) {
        "plugin_disabled" -> "This word is disabled. Enable it to draw it."
        "plugin_name_mismatch" -> suggestion?.let { "Did you mean $it?" } ?: "This name is not installed."
        "plugin_name_ambiguous" -> "This name matches multiple words: ${candidates.joinToString(", ")}."
        "plugin_version_mismatch" -> "This version differs from the one saved with the work."
        "plugin_count_out_of_range" -> "The count is outside the range this word accepts."
        else -> "This name is not installed."
    }
    override val pluginOffersTitle = "Offered plugins"
    override val pluginOffersNone = "None offered"
    override val pluginOffersOmitted = "Omitted by the limit"
    override fun pluginOfferStage(stage: String) = when (stage) { "generate_normalized_ddl" -> "Underdrawing"; "write_description_ddl" -> "Writing"; "review_description_ddl" -> "Review"; "chunk_rewrite" -> "Chunk rewrite"; else -> stage }
    override fun pluginOfferReason(reason: String) = when (reason) { "brace" -> "written in braces"; "ddl" -> "in the DDL"; "name" -> "name appeared in the description"; else -> "" }
    override val cameraReadyToEdit = "Ready to edit"
    override val cameraModelNotReady = "The selected on-device model is not ready. Download it from Models in Settings, or choose another model."
    override val cameraCaptureUnavailable = "The camera could not be opened"
    override val cameraEmptyImage = "No captured image was received"
    override val cameraDecodeFailed = "The image could not be prepared"
    override val cameraAnalysisFailed = "Image analysis failed"
    override val cameraEmptyResult = "Image analysis returned no description"
    override val retry = "Retry"
    override val menu = "Menu"
    override val settings = "Settings"
    override val saijikiTapNote = "Tap a word to insert it into the instructions."
    // 説明 is a template's note, not the 記述 the author writes. Sharing
    // "Description" with it would put two concepts under one word.
    override val descriptionField = "Details"
    override val add = "Add"
    override val ddlOverwriteBody = "Painting normally replaces the current instructions (the normalized DDL) with instructions written from the description."
    override val selected = "Selected"
    override val close = "Close"
    override val renderTabArtwork = "Work"
    override val generationInfoTitle = "Provenance"
    override val generationInfoInputSection = "Input"
    override val generationInfoSketchSection = "Sketch from life"
    override val generationInfoInterpretationSection = "Interpretation"
    override val generationInfoPerformanceSection = "Performance"
    override val generationInfoIdentitySection = "Identity"
    override val generationInfoRunSection = "Run"
    override val generationInfoInputOrigin = "Origin"
    override val generationInfoInputRoute = "Route"
    override val generationInfoVisionProvider = "Vision provider"
    override val generationInfoVisionModel = "Vision model"
    override val generationInfoVisionPromptVersion = "Observation version"
    override val generationInfoVisionOutputMode = "Output mode"
    override val generationInfoNormalizedImageDimensions = "Normalized capture size"
    override val generationInfoInputOriginCamera = "Camera"
    override val generationInfoInputOriginPhotoPicker = "Existing photo"
    override val generationInfoInputRouteLocalDescriptionToNim = "Local description → NIM"
    override val generationInfoInputRouteLocalDdlToNimStage2 = "Local DDL → old NIM Stage 2"
    override val generationInfoInputRouteDescriptionToPipeline = "Photo description → drawing settings"
    override val generationInfoInputRouteDdlToPipelineStage2 = "Photo DDL → completion with old drawing settings"
    override val generationInfoInputRouteImageDdlToPipeline = "DDL written from the photo → reviewed beside it"
    override val generationInfoVisionOutputModeDescription = "Description"
    override val generationInfoVisionOutputModeDdl = "DDL"
    override val generationInfoSketchGrain = "Grain"
    override val generationInfoSketchState = "What the record says"
    override val generationInfoStage1Model = "Instructions model"
    override val generationInfoStage2Model = "Completion model"
    override val generationInfoLanguageRequested = "Language requested"
    override val generationInfoLanguageResolved = "Language used"
    override val generationInfoInterpretationSeed = "Interpretation seed"
    override val generationInfoVariationAmplitude = "Variation (retired)"
    override val generationInfoVariationSeed = "Variation (retired) seed"
    override val generationInfoCompositionSeed = "Composition seed"
    override val generationInfoRenderSeed = "Render seed"
    override val generationInfoSeedText = "Seed text"
    override val generationInfoRenderWild = "Lift the stroke limit"
    override val generationInfoColorCatalog = "Color catalog"
    override val catalogReadingSelection = "Selection"
    override val catalogReadingLabel = "Color reading"
    override val catalogReadingModel = "Chosen from the light and color reading"
    override val catalogReadingSeed = "Nothing could be read; chosen by the run's seed"
    override val catalogReadingFallback = "The choice failed; the default catalog"
    override val catalogReadingDropped: (Int, Int) -> String = { axes, colors -> "Dropped as not in the description: $axes axes, $colors colors" }
    override val generationInfoColorMap = "Color map"
    override val generationInfoCanvasAspect = "Canvas"
    override val generationInfoCanvasRatio = "Canvas ratio"
    override val generationInfoRenderHash = "Provenance hash"
    override val generationInfoRenderEngineId = "Render engine ID"
    override val generationInfoRenderEngineVersion = "Render engine version"
    override val generationInfoDdlVersion = "DDL version"
    override val generationInfoDdlEngineVersion = "DDL engine version"
    override val generationInfoCreated = "Created"
    override val generationInfoElapsed = "Elapsed"
    override val generationInfoWildLifted = "Lifted"
    override val generationInfoWildNotLifted = "Not lifted"
    override val parentSuffix: (String, String) -> String = { hash, catalog -> " parent: $hash / $catalog" }
    override val downloadOf: (String) -> String = { name -> "Download $name" }
    override val choiceSameAsTarget: (String) -> String = { label -> "$label (same as the target)" }
    override val optionCount: (Int) -> String = { count -> "$count option${if (count == 1) "" else "s"}" }
    override val batchFailureLine: (Int, String, String) -> String = { line, input, message -> "line $line  $input  $message" }
    override val filteredOfTotal: (Int, Int) -> String = { filtered, total -> "$filtered of $total" }
    override val groupAlternatives: (String) -> String = { group -> "$group / alternatives" }
    override val lineNumber: (Int) -> String = { line -> "line $line" }
    override val batchHistoryPill: (String, Int) -> String = { first, lines -> "$first ($lines line${if (lines == 1) "" else "s"})" }
    override val ofOneHundred: (Int) -> String = { count -> "$count of 100" }
    override val apiKeyDeleteBody: (String) -> String = { name -> "Deletes the stored API key for $name." }
    override val serviceDeleteBody: (String) -> String = { name -> "Removes $name from the model services." }
    override val seconds: (Int) -> String = { seconds -> "${seconds}s" }
    override val llmSummary: (String) -> String = { model -> "LLM $model · shared by demo and drawing steps" }
    override val llmSummaryDot: (String) -> String = { model -> "LLM · $model · shared by demo and drawing steps" }
    override val qualityTier: (String) -> String = { tier -> "Quality: $tier" }
    override val batchTally: (Int, Int, Int) -> String = { success, failures, total -> "$success drawn / $failures failed / $total in all" }
    override val exportOf: (String) -> String = { hash -> "Export  F$hash" }
    override val latestOf: (String) -> String = { hash -> "Latest F$hash" }
    override val remainingSeconds: (Int) -> String = { seconds -> "$seconds s left" }
    override val modelsToCompare: (Int) -> String = { max -> "Models to compare (at most $max)" }
    override val downloadStateOf: (String, String) -> String = { state, progress -> "State: $state$progress" }
    override val generationOf: (Int) -> String = { n -> "Gen. $n" }

    override val exportTemplateBuiltinDescription: (Int) -> String = { px -> "PNG / Y axis ${px}px" }

    override val stateExpanded = "Expanded"
    override val stateCollapsed = "Collapsed"
    override val worksScrollbarDescription = "Works scrollbar"
    override val listSeparator = ", "
    override val statusRendered: (String) -> String = { hash -> "Rendered F$hash" }
    override val statusComposed: (String) -> String = { hash -> "Composed F$hash" }
    override val promptEmpty = "The description is empty."
    override val batchEmpty = "The batch is empty."
    override val hashCopied = "Hash copied."
    override val exportPreparing: (String) -> String = { format -> "Preparing $format…" }
    override val exportDone: (String, String) -> String = { format, hash -> "$format exported F$hash" }
    override val exportFailed: (String) -> String = { format -> "$format export failed." }
    override val copy = "Copy"
    override val providerLabel = "Provider"

    override val settingsQuickSwitches = "Quick switches"
    override val uiModeCustom = "Custom"
    override val settingsDisplayAndControls = "Display & Controls"
    override val settingsStudioAndDrawing = "Studio & Drawing"
    override val drawDefaultsTitle = "Drawing defaults"
    override val drawDefaultsSubtitle = "Description / Image / Batch"
    override val drawDefaultsPaneSubtitle = "Description / Image / Batch"
    override val settingsConnectionsAndModels = "Connections & Models"
    override val settingsExportAndLimits = "Export & Limits"
    override val settingsVocabularyAndData = "Saijiki & Data"
    override val saijikiPaneTitle = "Saijiki & Unread words"
    override val saijikiPaneSubtitle = "Saijiki vocabulary · unread words ledger"
    override val dataPaneTitle = "Backup & Data"
    override val dataPaneSubtitle = "SQLite backup & restore"
    override val settingsAboutAndLogs = "About & Diagnostics"
    override val aboutInku = "About inku"
    override val drawingLogTitle = "Drawing log"
    override val drawingLogSubtitle = "Latest 100 runs and metrics"
    override val drawingLogPaneSubtitle = "Latest 100 runs"
    override val imageUploadNoticeTitle = "Send image to remote model?"
    override val imageUploadNoticeBody = "The resized image is sent to the selected remote Vision model to draw the work. Original photos are not stored in the app."
    override val continueAction = "Continue"
    override val discardEdits = "Discard edits"
    override val ddlRangeCursorHint = "Place the cursor on a numeric range to preview its frame on the work."
    override val imageTab = "Image"
    override val workInfo = "Work info"
    override val shareCardTitle = "Share card (PNG)"
    override val shareCardSubtitle = "Framed work with description and catalog"
    override val lineageOverview = "Overview"
    override val lineageOverviewClose = "Close map"
    override val lineageColophonButton = "Colophon"
    override val lineageReadColophon = "Read colophon"
    override val selectionDone = "Done"
    override val expandAll = "Expand all"
    override val workPackExportShort = "Work pack"
    override fun lineageExpandChildren(hidden: Int) = "▶ Expand (+$hidden)"
    override fun lineageCollapseChildren(children: Int) = "▼ Collapse children ($children)"
    override val lineageDetails = "Lineage details"
    override val startMultiSelect = "Select multiple"
    override val clipboardImageSize = "Clipboard image size"
    override val clipboardImageSizeSubtitle = "Long-edge height used when copying a work as PNG."
    override val showCaptionInViewer = "Show work caption in viewer"
    override val drawWaitMotionToggle = "Drawing wait motion"
    override val captionSettingsTitle = "Work caption"
    override val captionSettingsSubtitle = "Visibility, writing direction, and vertical placement"
    override val drawMotionTitle = "Drawing motion"
    override val drawMotionSubtitle = "Animate mascot and progress pulse while waiting"
    override val enableDrawMotion = "Enable drawing motion"
    override val generationInfoDetails = "Details"
    override val generationInfoPrompt = "Prompt"
    override val paletteNameSeparator = " · "

    override val drawDefaultsDrawingModel = "Drawing model"
    override val drawDefaultsVisionModel = "Model that reads the image"
    override val modelPickerVisionHint = "Choose the model used to read images (Vision)."
    override val modelPickerSingleHint = "The chosen model is used for this operation."
    override val modelPickerNoModels = "There are no models to choose. Choose the models to use in Settings → Model settings."
    override fun modelPickerSelected(name: String) = "Selected $name"
    override val modelPickerConfirm = "Confirm"
    override val modelUnset = "Not set"
    override val drawDefaultsChooseVisionModel = "Choose a model that reads images. You can choose it under Image in Settings → Drawing defaults."

    override val workConditionsLabel = "Conditions of the displayed work"
    override val workConditionCanvas = "Canvas"
    override val workConditionModel = "Drawing model"
    override val workConditionVisionModel = "Vision model"
    override val workConditionCatalog = "Color catalog"
    override val workConditionRoute = "Drawing"
    override val workConditionSketch = "Sketch from life"
    override val workConditionComposition = "Composition, laws and colors"
    override val workConditionWild = "Lift the stroke limit"
    override val workConditionSize = "Size"
    override val workConditionCreated = "Created"
    override val workConditionOn = "On"
    override val workConditionOff = "Off"
    override val workConditionRead = "In words"
    override val workConditionStages = "With a plan"
    override val workConditionFixed = "Fixed"
    override val workConditionUnavailable = "N/A"
    override val workConditionCatalogAuto = "From the description"
    override val workConditionCatalogAutoFailed = "auto failed, default"
    override val workConditionCatalogAutoFailedDescription = "automatic selection from the description failed, so the default was used"
    override val workConditionCatalogAutoFailedImage = "automatic selection from the image failed, so the default was used"
    override val workConditionStage1Short = "Interpretation"
    override val workConditionStage2Short = "Performance"
    override val workConditionCatalogRetired = "retired"
    override val workConditionCatalogNoRecord = "no record of its colors"
    override fun workConditionCatalogNote(name: String, notes: List<String>) = "$name (${notes.joinToString(", ")})"
    override val tooltipsSetting = "Tooltips"
    override val tooltipsShow = "Show tooltips"
    override val settingsRenderLimitsReset = "Restore defaults"
    override val tooltipRenderLimitsReset = "Restore the defaults in these fields. Apply them with Save."
    override val settingsImageHint = "Choose what goes into the source note when a picture is chosen to paint from."
    override val imageProvenanceLabel = "Source note"
    override val settingsImageProvenanceDescription = "Choosing a picture fills the source note with the following. You can edit the note before painting. A note you have typed yourself is kept."
    override val settingsImageProvenanceFileName = "Put the file name in the source note"
    override val settingsImageProvenanceExif = "Put the Exif in the source note (time taken, camera, lens, exposure)"
    override val settingsImageProvenanceExifNote = "The location (GPS) is never included. The source note is saved with the work and is visible to anyone the work is shared with."
    override val imageProvenanceFileName = "File name"
    override val settingsPluginsTitle = "Plugins"
    override val settingsPluginsSection = "Vocabulary plugins"
    override val settingsPluginsDescription = "Enabled plugins apply to new works. Saved works use their original definitions and versions."
    override val settingsPluginsAdd = "Add a plugin"
    override val settingsPluginsAddDescription = "Choose a plugin file (inku.plugin-package.v2 JSON, or a zip holding it with its pictures). It is checked at once, and you see the note, example and picture the Saijiki will show. PLUGIN.md says how to write one."
    override val settingsPluginDrawn = "Used for drawing"
    override val settingsPluginNotDrawn = "Not used for drawing"
    override val settingsPluginEnabled = "Enabled"
    override val settingsPluginDisabled = "Disabled"
    override val settingsPluginUnreadable = "Could not load this package"
    override val settingsPluginDelete = "Delete"
    override val settingsPluginDeleteConfirm = "Delete"
    override val settingsPluginDeleteHint = "Saved works still draw with the definitions they saved."
    override val settingsPluginDrawnHint = "A package with definitions the developers wrote in JSON. Its words are drawn with those definitions. It cannot be deleted; switch it off when it is not wanted."
    override val settingsPluginPackageHint = "A plugin an administrator added. Its words are drawn with these definitions. Switch it off or delete it when it is not wanted."
    override val settingsPluginNotDrawnHint = "Words of plugins that have definitions are used in new works."
    override fun settingsPluginWords(count: Int) = "Words ($count)"
    override val settingsPluginReplaceHint = "A plugin with the same name is installed. Replacing it makes new works draw with this file’s definitions. Pictures you replaced are kept."
    override val settingsPluginCheckPassed = "Passed the checks"
    override val settingsPluginCheckFailed = "Needs fixing"
    override val settingsPluginPictureFromFile = "Picture: from the file"
    override val settingsPluginPictureDrawn = "Picture: drawn from the example"
    override val settingsPluginInstall = "Add"
    override val settingsPluginReplace = "Replace"
    override val settingsPluginChooseAgain = "Choose another file"
    override fun settingsPluginInstalled(id: String) = "Added $id. New works can use it, and it is in the Saijiki."
    override fun settingsPluginDeleted(id: String) = "Deleted $id."
    override val settingsPluginSwitchedOn = "Enabled for new works."
    override val settingsPluginSwitchedOff = "Disabled for new works."
    override val settingsPluginsEmpty = "No bundled plugins."
    override val settingsPluginsReload = "Reload"
}
