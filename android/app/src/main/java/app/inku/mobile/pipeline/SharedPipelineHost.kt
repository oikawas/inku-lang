package app.inku.mobile.pipeline

import java.math.BigInteger
import java.util.Base64
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import app.inku.mobile.render.SvgOutputLimit

/** Serialized Android host for the shared Rust authoring state machine. */
class SharedPipelineHost(
    private val binding: SharedPipelineBinding,
    private val providerEffect: PipelineProviderEffect,
    private val commitStore: PipelineCommitStore,
    private val executionStore: PipelineExecutionStore,
    private val maxEffectSteps: Int = 32,
    private val newId: () -> String = { UUID.randomUUID().toString().replace("-", "") },
    /**
     * Told which model call a run waits on, and told `null` when that call is
     * over. Only the drive that made the call clears it: a second drive of the
     * same execution finds the call taken and must not blank it.
     */
    private val onProviderAttempt: (executionId: String, attempt: ProviderAttempt?) -> Unit = { _, _ -> },
    private val onRunProgress: (executionId: String, progress: RunProgress?) -> Unit = { _, _ -> },
    /** Draws and saves a Score before its holes are completed, as the server does; null draws nothing early. */
    private val safePerformance: SafePerformancePort? = null,
    /** Why a model attempt failed beyond its class (`credentials_unavailable`), by action id. */
    private val failureDetail: (actionId: String) -> String? = { null },
    private val readSvgLimitBytes: suspend () -> Long = { SvgOutputLimit.DEFAULT_BYTES },
    /** The images the runs written from an image send; null for a host without them. */
    private val images: PipelineImageStore? = null,
    /** Draws a written DDL beside its image (`draw_image_review`); null answers undrawn. */
    private val imageReview: ImageReviewPort? = null,
) {
    private val sessions = mutableMapOf<String, Session>()
    private val progressTrackers = java.util.concurrent.ConcurrentHashMap<String, ProgressTracker>()
    private val sessionsMutex = Mutex()

    init {
        require(maxEffectSteps > 0) { "positive effect limit required" }
    }

    suspend fun start(request: PipelineStartRequest): PipelineView {
        val session = sessionsMutex.withLock { startSession(request) }
        return useSession(session) { driveWithCancellation(it) }
    }

    private suspend fun startSession(request: PipelineStartRequest): Session {
        require(request.ownerId.isNotBlank()) { "owner id required" }
        val config = JSONObject(request.configJson)
        val limits = limitsFrom(config)
        val variationId = newId()
        val payload = JSONObject()
            .put("tag", "start")
            .put("variation_id", variationId)
            .put("authoring_nonce", newId())
            .put("config", config)
            .put(
                "authority",
                JSONObject()
                    .put("protocol_version", "inku.variation-authority.v1")
                    .put("revision", "0")
                    .put(
                        "origin",
                        if (request.authoring !is PipelineAuthoring.Description) {
                            "user_authored_ddl"
                        } else {
                            "stage1_generated"
                        },
                    )
                    .put(
                        "authority",
                        if (request.authoring !is PipelineAuthoring.Description) {
                            "ddl_authoritative"
                        } else {
                            "description_authoritative"
                        },
                    ),
            )
            .put(
                "authoring",
                when (val authoring = request.authoring) {
                    is PipelineAuthoring.Description -> JSONObject()
                        .put("tag", "description")
                        .put("description", authoring.text)
                        .put("auto_catalog", authoring.autoCatalog)
                        .put("sketch", authoring.sketch.toJson())
                        .also { value -> putDescriptionRoute(value, authoring.route, authoring.sourceLabelsJson, authoring.compositionJson) }
                    is PipelineAuthoring.DirectDdl -> JSONObject()
                        .put("tag", "direct_ddl")
                        .put("source", authoring.source)
                        .put("declare_canvas", authoring.declareCanvas)
                        .also { value -> authoring.completionRangesJson?.let { value.put("completion_ranges", JSONObject(it)) } }
                        // The server's direct-DDL start (`pipeline_api.py`): the parent's laws records go on.
                        .also { value -> putLawsRecords(value, authoring.lawsRecordsJson) }
                    is PipelineAuthoring.Image -> JSONObject()
                        .put("tag", "image")
                        .put("image", JSONObject(authoring.imageJson))
                        .put("auto_catalog", authoring.autoCatalog)
                },
            )
        val messageId = newId()
        val envelope = envelope("new", "0", messageId, payload)
        val inputBytes = envelope.toString().encodeToByteArray()
        requireWithin(inputBytes, limits.maxInputBytes)
        val maxSvgBytes = readSvgLimitBytes()
        val native = binding.stepSvgLimited(ByteArray(0), inputBytes, maxSvgBytes)
        val output = parseOutput(native.jsonBytes, messageId, limits, native.svg, maxSvgBytes)
        val session = Session(
            ownerId = request.ownerId,
            snapshotBytes = output.snapshotBytes,
            stepResult = output,
            models = request.models,
            context = request.context,
            hostContextJson = JSONObject(request.hostContextJson)
                .put("system_prompts", JSONObject())
                .put("system_prompt_stages", JSONArray(SYSTEM_PROMPT_STAGES))
                .toString(),
            fresh = true,
            renderedJson = output.renderedJson,
            eventsJson = output.eventsJson,
            svgOutputFailure = output.svgOutputFailure,
            svgOutputFailureLimitBytes = output.svgOutputFailureLimitBytes,
        )
        val snapshot = session.snapshot()
        progressTrackers[snapshot.requiredString("execution_id")] = ProgressTracker(snapshot.requiredString("execution_id"))
        publishProgress(session)
        executionStore.create(
            ownerId = request.ownerId,
            executionId = snapshot.requiredString("execution_id"),
            variationId = snapshot.requiredString("variation_id"),
            sequence = snapshot.requiredString("sequence"),
            stateBytes = persistedState(session),
        )
        val key = key(request.ownerId, snapshot.requiredString("execution_id"))
        if (sessions.putIfAbsent(key, session) != null) {
            throw PipelineHostException("execution_already_started")
        }
        session.users = 1
        return session
    }

    /** Serializes the idle check and deletion against session acquisition and starts. */
    suspend fun <T> withIdleVariation(ownerId: String, variationId: String, busy: (String) -> T, block: suspend () -> T): T =
        sessionsMutex.withLock {
            // A start holds this same mutex until its session is registered.
            val active = sessions.values.filter { it.ownerId == ownerId && it.users > 0 }
            if (active.any { it.snapshot().requiredString("variation_id") == variationId }) return@withLock busy("busy")
            if (active.any { it.context.parentVariationId == variationId }) return@withLock busy("parent_of_running")
            block()
        }

    suspend fun command(
        ownerId: String,
        executionId: String,
        command: PipelineCommand,
        hostContextJson: String? = null,
    ): PipelineView {
        val updatedHostContextJson = hostContextJson?.let { JSONObject(it).toString() }
        return withSession(ownerId, executionId) { session ->
            session.mutex.withLock {
                if (command is PipelineCommand.Render) {
                    progressTracker(session).render()
                    publishProgress(session, refresh = false)
                }
                val previousContext = session.context
                val previousHostContextJson = session.hostContextJson
                if (command is PipelineCommand.GenerateFromDescription) {
                    session.context = session.context.copy(description = command.description)
                }
                if (updatedHostContextJson != null) {
                    val previous = JSONObject(session.hostContextJson)
                    val updated = JSONObject(updatedHostContextJson)
                    previous.optJSONObject("system_prompts")?.let { updated.put("system_prompts", it) }
                    previous.optJSONArray("system_prompt_stages")?.let { updated.put("system_prompt_stages", it) }
                    session.hostContextJson = updated.toString()
                }
                try {
                    advanceLocked(session, commandPayload(command))
                } catch (error: Throwable) {
                    session.context = previousContext
                    session.hostContextJson = previousHostContextJson
                    throw error
                }
            }
            if (command is PipelineCommand.Cancel) view(session) else driveWithCancellation(session, allowRefusedDrive = true)
        }
    }

    suspend fun cancel(ownerId: String, executionId: String): PipelineView = withSession(ownerId, executionId) { session ->
        session.mutex.withLock {
            if (session.snapshot().requiredObject("phase").requiredString("tag") !in TERMINAL_PHASES) {
                advanceLocked(session, JSONObject().put("tag", "cancel"))
            }
        }
        view(session)
    }

    /**
     * Resumes an execution the app was stopped in the middle of.
     *
     * One this process is already driving -- a drawing started before the
     * start-up restore read the latest execution -- is only viewed. A second
     * drive would race the first for its next effect, and the drive that lost
     * would hand its caller a view from the middle of the run, which the
     * drawing then took for a run waiting on the author.
     */
    suspend fun restore(ownerId: String, executionId: String): PipelineView =
        withSession(ownerId, executionId) { session -> driveWithCancellation(session, onlyIfIdle = true) }

    private suspend fun loadSession(ownerId: String, executionId: String): Session {
        val stateBytes = executionStore.load(ownerId, executionId)
            ?: throw PipelineHostException("execution_not_found")
        val state = JSONObject(stateBytes.toString(Charsets.UTF_8))
        if (state.optString("schema") != STORED_STATE_SCHEMA || state.requiredString("owner_id") != ownerId) {
            throw PipelineHostException("stored_execution_invalid")
        }
        val models = state.requiredObject("models")
        val context = state.requiredObject("context")
        val session = Session(
            ownerId = ownerId,
            snapshotBytes = runCatching {
                Base64.getDecoder().decode(state.requiredString("snapshot_base64"))
            }.getOrElse { throw PipelineHostException("stored_execution_invalid", it) },
            models = PipelineModelSelection(
                stage1ModelId = models.requiredString("stage1_model_id"),
                stage2ModelId = models.requiredString("stage2_model_id"),
                stage1MaxTokens = models.getInt("stage1_max_tokens"),
                holeMaxTokens = models.getInt("hole_max_tokens"),
                // A run saved before 2026-11-27 also kept `image_max_tokens`; the
                // core's budget replaces it on resume (author, 2026-11-27).
                chatGptSession = models.optJSONObject("chatgpt_session")?.let {
                    app.inku.mobile.llm.ChatGptSessionRef(it.requiredString("profile_id"), it.getLong("generation"))
                },
            ),
            context = AuthoringContext(
                description = context.optString("description"),
                derivationKind = context.optString("derivation_kind", "new"),
                parentLegacyHistoryId = context.optionalString("parent_legacy_history_id"),
                parentVariationId = context.optionalString("parent_variation_id"),
            ),
            hostContextJson = state.requiredObject("host_context").toString(),
            fresh = state.getBoolean("fresh"),
            renderedJson = when (val rendered = state.opt("rendered_json")) {
                is JSONObject -> rendered.toString()
                is String -> rendered.takeIf(String::isNotEmpty)
                else -> null
            },
            eventsJson = state.optString("events_json", "[]"),
            svgOutputFailure = state.optBoolean("svg_output_failure", false),
            svgOutputFailureLimitBytes = state.optLong("svg_output_failure_limit_bytes", SvgOutputLimit.DEFAULT_BYTES),
            metrics = state.optJSONObject("metrics")?.let { metrics ->
                metrics.keys().asSequence().associateWith { metrics.getLong(it) }
            } ?: emptyMap(),
            providerFailure = state.optJSONObject("provider_failure")?.let { failure ->
                PipelineProviderFailure(
                    failure = failure.requiredString("failure"),
                    stage = failure.requiredString("stage"),
                    attempt = failure.getInt("attempt"),
                    elapsedMs = failure.getLong("elapsed_ms"),
                    detail = failure.optionalString("detail"),
                )
            },
        )
        val snapshot = session.snapshot()
        if (snapshot.requiredString("execution_id") != executionId) {
            throw PipelineHostException("stored_execution_invalid")
        }
        return session
    }

    suspend fun view(ownerId: String, executionId: String): PipelineView =
        withSession(ownerId, executionId) { view(it) }

    suspend fun snapshotJson(ownerId: String, executionId: String): String =
        withSession(ownerId, executionId) { session -> session.mutex.withLock { session.snapshot().toString() } }

    suspend fun executionContext(ownerId: String, executionId: String): PipelineExecutionContext = withSession(ownerId, executionId) { session ->
        session.mutex.withLock {
            val snapshot = session.snapshot()
            PipelineExecutionContext(
                snapshotJson = snapshot.toString(),
                configJson = snapshot.requiredObject("config").toString(),
                models = session.models,
                authoringContext = session.context,
                hostContextJson = session.hostContextJson,
                renderedJson = session.renderedJson,
                metrics = session.metrics,
            )
        }
    }

    /** A drive whose caller is cancelled cancels the execution too, so it is not left busy. */
    private suspend fun driveWithCancellation(
        session: Session,
        allowRefusedDrive: Boolean = false,
        onlyIfIdle: Boolean = false,
    ): PipelineView {
        if (!allowRefusedDrive && session.mutex.withLock { session.svgOutputFailure }) return view(session)
        // Checked and counted under one lock, so two restores cannot both
        // find the execution idle and drive it at once.
        val began = session.mutex.withLock {
            if (onlyIfIdle && session.drivers > 0) false else { session.drivers += 1; true }
        }
        if (!began) return view(session)
        publishProgress(session)
        return try {
            drive(session, allowRefusedDrive).let { view -> if (view.phaseTag in STOPPED_PHASES) performSafely(session) ?: view else view }
        } catch (cancelled: CancellationException) {
            withContext(NonCancellable) {
                runCatching { cancel(session.ownerId, session.snapshot().requiredString("execution_id")) }
            }
            throw cancelled
        } finally {
            withContext(NonCancellable) {
                session.mutex.withLock {
                    session.drivers -= 1
                    val snapshot = session.snapshot()
                    val action = snapshot.optJSONObject("action")?.optString("tag")
                    if (session.drivers == 0) {
                        val id = snapshot.requiredString("execution_id")
                        runCatching { onRunProgress(id, null) }
                        if (snapshot.requiredObject("phase").requiredString("tag") in TERMINAL_PHASES) progressTrackers.remove(id)
                    }
                    if (session.drivers == 0 && action !in setOf("draw_image_review", "review_description_ddl")) {
                        images?.release(snapshot.optJSONObject("description_ddl"))
                    }
                }
            }
        }
    }

    /**
     * Performs the effects the core asks for -- a commit to Room or a model
     * call -- until it asks for none, at most [maxEffectSteps] of them. A
     * model call another drive has already taken ends this drive with a view.
     */
    private suspend fun drive(session: Session, allowRefusedDrive: Boolean = false): PipelineView {
        repeat(maxEffectSteps) {
            if (!allowRefusedDrive && session.mutex.withLock { session.svgOutputFailure }) return view(session)
            val action = session.mutex.withLock {
                session.snapshot().optJSONObject("action")?.let { JSONObject(it.toString()) }
            } ?: return view(session)
            when (action.requiredString("tag")) {
                "commit_visible_normalized_ddl" -> runCommitEffect(session, action)
                "complete_visible_ddl_holes" -> {
                    performSafely(session, action)
                    if (session.mutex.withLock { session.svgOutputFailure }) return view(session)
                    if (!runProviderEffect(session, action)) return view(session)
                }
                "select_description_catalog",
                "generate_sketch",
                "generate_normalized_ddl",
                "read_composition",
                "choose_laws",
                "choose_colors",
                "read_description",
                "compose_description",
                "write_description_ddl",
                -> if (!runProviderEffect(session, action)) return view(session)
                "select_image_catalog",
                "write_image_ddl",
                "review_image_ddl",
                "review_description_ddl",
                -> {
                    stopWithoutImages(session, action)
                    if (!runProviderEffect(session, action)) return view(session)
                }
                "draw_image_review" -> runImageReviewEffect(session, action)
                else -> throw PipelineHostException("unsupported_pipeline_effect")
            }
        }
        if (session.mutex.withLock { session.snapshot().optJSONObject("action") != null }) {
            throw PipelineHostException("pipeline_effect_limit")
        }
        return view(session)
    }

    private suspend fun runCommitEffect(session: Session, action: JSONObject) {
        session.mutex.withLock {
            if (!sameAction(session.snapshot().optJSONObject("action"), action)) return
            val result = JSONObject(
                commitStore.commit(
                    ownerId = session.ownerId,
                    actionJson = action.toString(),
                    createIfMissing = session.fresh,
                    context = session.context,
                ),
            )
            if (result.optString("tag") == "visible_normalized_ddl_committed") {
                session.fresh = false
            }
            advanceLocked(
                session,
                JSONObject().put("tag", "effect_result").put("result", result),
            )
        }
    }

    /**
     * A request naming an image this process no longer holds -- the app was
     * stopped mid-run -- is not sent: the run is cancelled, as the server
     * cancels one whose worker lost the image (`image_missing`).
     */
    private suspend fun stopWithoutImages(session: Session, action: JSONObject) {
        val references = action.optJSONObject("payload")?.optJSONObject("prompt")?.optJSONArray("images") ?: return
        val missing = (0 until references.length()).any { index ->
            images?.has(references.getJSONObject(index).requiredString("sha256")) != true
        }
        if (!missing) return
        session.mutex.withLock {
            if (sameAction(session.snapshot().optJSONObject("action"), action)) {
                advanceLocked(session, JSONObject().put("tag", "cancel"))
            }
        }
        throw PipelineHostException("image_missing")
    }

    /**
     * Draws the written DDL to show beside the image (server `_image_review`).
     * A drawing that cannot be made answers undrawn, and the core commits the
     * DDL as written.
     */
    private suspend fun runImageReviewEffect(session: Session, action: JSONObject) {
        val (snapshotBytes, hostContext) = session.mutex.withLock {
            if (!sameAction(session.snapshot().optJSONObject("action"), action)) return
            session.snapshotBytes to session.hostContextJson
        }
        val identity = JSONObject(action.requiredObject("identity").toString())
        val drawing = imageReview?.let { port ->
            try {
                port.draw(snapshotBytes, hostContext, readSvgLimitBytes())
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Throwable) {
                // Neither the SVG nor an image enters this diagnostic.
                android.util.Log.w("InkuPipeline", "pipeline_image_review_undrawn execution_id=${session.snapshot().optString("execution_id")}")
                null
            }
        }
        val result = if (drawing != null) {
            JSONObject().put("tag", "image_review_drawn").put("identity", identity).put("drawing", drawing)
        } else {
            JSONObject().put("tag", "image_review_undrawn").put("identity", identity)
        }
        session.mutex.withLock {
            if (!sameAction(session.snapshot().optJSONObject("action"), action)) return
            advanceLocked(session, JSONObject().put("tag", "effect_result").put("result", result))
        }
    }

    private suspend fun runProviderEffect(session: Session, action: JSONObject): Boolean {
        val actionKey = action.toString()
        var attempt: ProviderAttempt? = null
        val claimed = session.mutex.withLock {
            if (!sameAction(session.snapshot().optJSONObject("action"), action)) return@withLock false
            if (session.providerActionInFlight != null) return@withLock false
            session.providerActionInFlight = actionKey
            attempt = providerAttemptOf(session)
            true
        }
        if (!claimed) return false
        // Told before the retry delay, so the wait before a second attempt
        // already reads as a retry.
        attempt?.let { onProviderAttempt(it.executionId, it) }
        return try {
            val delayMs = action.requiredCanonicalUnsigned("delay_ms")
            if (delayMs > 0L) delay(delayMs)
            // Read once: the streamed callbacks below run per received KB, and
            // each used to parse the whole snapshot twice to find the id.
            val executionId = session.snapshot().requiredString("execution_id")
            val tracker = progressTracker(session)
            val actionTag = action.requiredString("tag")
            fun publishTracked() { runCatching { onRunProgress(executionId, tracker.value()) } }
            var lastKb = -1L
            val resultJson = providerEffect.performObserved(actionKey, session.models,
                onUsage = { input, output ->
                    tracker.usage(actionTag, input, output)
                    publishTracked()
                },
                onReceived = { bytes ->
                    val kb = bytes?.div(1024)
                    if (kb == null || kb != lastKb) {
                        lastKb = kb ?: -1L
                        tracker.received(bytes)
                        publishTracked()
                    }
                })
            session.mutex.withLock {
                if (!sameAction(session.snapshot().optJSONObject("action"), action)) {
                    return@withLock false
                }
                val priorContext = session.hostContextJson
                try {
                    recordSentPrompt(session, action)
                    recordProviderResult(session, action, JSONObject(resultJson))
                    advanceLocked(
                        session,
                        JSONObject().put("tag", "effect_result").put("result", JSONObject(resultJson)),
                    )
                } catch (error: Throwable) {
                    session.hostContextJson = priorContext
                    throw error
                }
                true
            }
        } finally {
            // Not skipped by a cancelled caller waiting on the lock: a claim
            // left set keeps the run busy and refuses the next call.
            withContext(NonCancellable) {
                session.mutex.withLock {
                    if (session.providerActionInFlight == actionKey) session.providerActionInFlight = null
                }
            }
            // The call is over; until the next one starts nothing is waited on,
            // as web shows no attempt while no model call is pending.
            attempt?.let { onProviderAttempt(it.executionId, null) }
        }
    }

    /** Keep the last attempted prompt of each sent stage in this execution's sidecar. */
    private fun recordSentPrompt(session: Session, action: JSONObject) {
        val tag = action.requiredString("tag")
        val prompt = action.optJSONObject("payload")?.optJSONObject("prompt") ?: return
        val stage = if (tag == "select_description_catalog" &&
            prompt.optString("prompt_id") == "inku.description-color-reading-prompt.v1") "catalog_reading"
        else DESCRIPTION_PROMPT_STAGES[tag] ?: ACTION_STAGES[tag] ?: return
        if (stage !in SYSTEM_PROMPT_STAGES) return
        // A malformed or older action must not turn a completed model call into
        // a pipeline failure merely because its observational record is absent.
        val required = listOf("system", "prompt_id", "prompt_digest", "instruction_language")
        if (required.any { prompt.optString(it).isEmpty() }) return
        val attempt = action.optJSONObject("identity")?.optInt("attempt", -1)?.takeIf { it >= 0 } ?: return
        val record = JSONObject()
            .put("system", prompt.requiredString("system"))
            .put("prompt_id", prompt.requiredString("prompt_id"))
            .put("prompt_digest", prompt.requiredString("prompt_digest"))
            .put("instruction_language", prompt.requiredString("instruction_language"))
            .put("attempt", attempt)
        if (stage in MESSAGE_STAGES) {
            prompt.optString("message").takeIf(String::isNotEmpty)?.let { record.put("message", it) }
        }
        val context = JSONObject(session.hostContextJson)
        val prompts = context.optJSONObject("system_prompts") ?: JSONObject()
        if (context.optJSONArray("system_prompt_stages") == null) {
            context.put("system_prompt_stages", JSONArray(listOf("sketch", "stage1", "composition", "stage2")))
        }
        session.hostContextJson = context.put("system_prompts", prompts.put(stage, record)).toString()
    }

    /**
     * The server's per-stage model time and last failed attempt
     * (`pipeline_product.py` `perform`): a success clears the failure.
     */
    private fun recordProviderResult(session: Session, action: JSONObject, result: JSONObject) {
        val stage = ACTION_STAGES[action.requiredString("tag")] ?: return
        val elapsed = result.optString("elapsed_ms").toLongOrNull() ?: 0L
        session.metrics = session.metrics + (stage to (session.metrics[stage] ?: 0L) + elapsed)
        recordOutputLimit(session, stage, cut = result.has("read"), reduced = action.optString("thinking") == "reduced")
        session.providerFailure = if (result.optString("tag") == "provider_failed") {
            val identity = action.requiredObject("identity")
            val failure = result.requiredString("failure")
            PipelineProviderFailure(
                failure = failure,
                stage = stage,
                attempt = identity.optInt("attempt", 1),
                elapsedMs = elapsed,
                detail = failureDetail(identity.requiredString("action_id"))
                    ?.takeIf { failure == "provider_rejected" && it == "credentials_unavailable" },
            )
        } else {
            null
        }
    }

    /**
     * Counts, under the run's host context `output_limits`, the sends of a
     * stage whose answer the core read as cut at the output limit and the
     * sends the core marked for reduced thinking, with the keys of the
     * server's `provider_usage` (2026-11-27). A stage without either is not written.
     */
    private fun recordOutputLimit(session: Session, stage: String, cut: Boolean, reduced: Boolean) {
        if (!cut && !reduced) return
        val context = JSONObject(session.hostContextJson)
        val limits = context.optJSONObject("output_limits") ?: JSONObject()
        val entry = limits.optJSONObject(stage) ?: JSONObject()
        if (cut) entry.put("output_limit_cuts", entry.optInt("output_limit_cuts", 0) + 1)
        if (reduced) entry.put("reduced_sends", entry.optInt("reduced_sends", 0) + 1)
        session.hostContextJson = context.put("output_limits", limits.put(stage, entry)).toString()
    }

    /**
     * Draws the delivered Score while [action] still waits (the hole effect),
     * or while the run has stopped without a drawing, and saves it. Returns
     * the view after drawing, or null when nothing was drawn.
     */
    private suspend fun performSafely(session: Session, action: JSONObject? = null): PipelineView? {
        val port = safePerformance ?: return null
        val pending = view(session)
        if (pending.phaseReason == "svg_output_too_large") return null
        if (pending.scoreJson == null) return null
        if (pending.renderedJson == null) {
            val render = port.renderCommand(pending) ?: return null
            val drawn = session.mutex.withLock {
                val current = session.snapshot()
                val stillWaiting = if (action == null) {
                    current.optJSONObject("action") == null &&
                        current.requiredObject("phase").requiredString("tag") in STOPPED_PHASES
                } else {
                    sameAction(current.optJSONObject("action"), action)
                }
                if (!stillWaiting || session.renderedJson != null) return@withLock false
                advanceLocked(session, commandPayload(render))
                true
            }
            if (!drawn) return null
        }
        val rendered = view(session)
        if (rendered.renderedJson == null) return null
        port.save(rendered)
        return rendered
    }

    /**
     * What the core says about the call about to be made. Only a display: a
     * binding without the call, or an answer that cannot be read, shows nothing
     * and never stops the run.
     */
    private fun providerAttemptOf(session: Session): ProviderAttempt? = runCatching {
        ProviderAttempt.fromReport(
            executionId = session.snapshot().requiredString("execution_id"),
            report = session.currentStepResult()?.providerAttemptReport
                ?: binding.providerAttempt(session.snapshotBytes),
        )
    }.getOrNull()

    private fun progressTracker(session: Session): ProgressTracker {
        val id = session.snapshot().requiredString("execution_id")
        return progressTrackers.computeIfAbsent(id) { ProgressTracker(it) }
    }

    private fun publishProgress(session: Session, refresh: Boolean = true) {
        val id = runCatching { session.snapshot().requiredString("execution_id") }.getOrNull() ?: return
        val tracker = progressTracker(session)
        if (refresh) runCatching {
            tracker.update(session.currentStepResult()?.runProgressReport ?: binding.runProgress(session.snapshotBytes))
        }
            .onFailure { tracker.unavailable() }
        runCatching { onRunProgress(id, tracker.value()) }
    }

    private suspend fun advanceLocked(session: Session, payload: JSONObject) {
        val previous = session.snapshot()
        val limits = limitsFrom(previous.requiredObject("config"))
        val previousSequence = previous.requiredString("sequence")
        val messageId = newId()
        val input = envelope(
            executionId = previous.requiredString("execution_id"),
            sequence = nextDecimal(previousSequence),
            messageId = messageId,
            payload = payload,
        ).toString().encodeToByteArray()
        requireWithin(session.snapshotBytes, limits.maxSnapshotBytes)
        requireWithin(input, limits.maxInputBytes)
        val maxSvgBytes = readSvgLimitBytes()
        val native = binding.stepSvgLimited(session.snapshotBytes, input, maxSvgBytes)
        val output = parseOutput(native.jsonBytes, messageId, limits, native.svg, maxSvgBytes)
        val next = JSONObject(output.snapshotBytes.toString(Charsets.UTF_8))
        if (next.requiredString("execution_id") != previous.requiredString("execution_id")) {
            throw PipelineHostException("pipeline_execution_identity_changed")
        }
        // A step that draws nothing keeps the last drawing only while the
        // document it drew is unchanged and still delivered.
        val oldDocument = previous.optJSONObject("document")?.toString()
        val nextDocument = next.optJSONObject("document")?.toString()
        val svgOutputFailure = output.svgOutputFailure || (session.svgOutputFailure && output.renderedJson == null)
        val rendered = if (svgOutputFailure) null else output.renderedJson ?: session.renderedJson
            ?.takeIf { oldDocument == nextDocument && next.optJSONObject("delivery") != null &&
                next.requiredObject("phase").requiredString("tag") != "failed" }
        val priorSnapshot = session.snapshotBytes
        val priorRendered = session.renderedJson
        val priorEvents = session.eventsJson
        val priorSvgOutputFailure = session.svgOutputFailure
        val priorSvgOutputFailureLimitBytes = session.svgOutputFailureLimitBytes
        session.snapshotBytes = output.snapshotBytes
        session.stepResult = output
        session.renderedJson = rendered
        session.eventsJson = output.eventsJson
        session.svgOutputFailure = svgOutputFailure
        if (output.svgOutputFailure) session.svgOutputFailureLimitBytes = output.svgOutputFailureLimitBytes
        fun rollBack() {
            session.snapshotBytes = priorSnapshot
            session.renderedJson = priorRendered
            session.eventsJson = priorEvents
            session.svgOutputFailure = priorSvgOutputFailure
            session.svgOutputFailureLimitBytes = priorSvgOutputFailureLimitBytes
        }
        // The write finishes even when the caller is cancelled, so memory and
        // the stored row never disagree on the sequence. A write that throws
        // (an I/O error) rolls back too: kept one step ahead of the row, every
        // later step would be refused as a conflict.
        val saved = try {
            withContext(NonCancellable) {
                executionStore.compareAndSet(
                    ownerId = session.ownerId,
                    executionId = next.requiredString("execution_id"),
                    expectedSequence = previousSequence,
                    nextSequence = next.requiredString("sequence"),
                    stateBytes = persistedState(session),
                )
            }
        } catch (error: Throwable) {
            rollBack()
            throw error
        }
        if (!saved) {
            rollBack()
            throw PipelineHostException("execution_snapshot_conflict")
        }
        publishProgress(session)
    }

    private fun parseOutput(bytes: ByteArray, messageId: String, limits: Limits, detachedSvg: String?, maxSvgBytes: Long): StepResult {
        requireWithin(bytes, limits.maxOutputBytes)
        val output = runCatching { JSONObject(bytes.toString(Charsets.UTF_8)) }
            .getOrElse { throw PipelineHostException("pipeline_malformed_output", it) }
        if (output.optString("protocol") != PROTOCOL || output.optString("version") != VERSION) {
            throw PipelineHostException("pipeline_protocol_mismatch")
        }
        if (output.optString("kind") == "error") {
            val code = output.optJSONObject("payload")?.optString("code").orEmpty()
            throw PipelineHostException(code.ifEmpty { "pipeline_error" })
        }
        if (output.optString("kind") != "output" || output.optString("message_id") != messageId) {
            throw PipelineHostException("pipeline_schema_violation")
        }
        val payload = output.requiredObject("payload")
        if (payload.optString("tag") != "step_result" || payload.optInt("version") != 1) {
            throw PipelineHostException("pipeline_protocol_mismatch")
        }
        val result = payload.requiredObject("result")
        var svgOutputFailure = false
        result.optJSONObject("rendered")?.let { rendered ->
            val svg = detachedSvg ?: rendered.requiredString("svg")
            try {
                SvgOutputLimit.requireSvg(svg, maxSvgBytes)
                rendered.put("svg", svg)
            } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
                if (failure.detail != "svg_output_too_large") throw failure
                svgOutputFailure = true
                result.remove("rendered")
            }
        }
        val snapshot = result.requiredObject("snapshot")
        val snapshotBytes = snapshot.toString().encodeToByteArray()
        requireWithin(snapshotBytes, limits.maxSnapshotBytes)
        return StepResult(
            snapshotBytes = snapshotBytes,
            renderedJson = result.optJSONObject("rendered")?.toString(),
            eventsJson = result.optJSONArray("events")?.toString()
                ?: throw PipelineHostException("pipeline_schema_violation"),
            runProgressReport = stepReport(payload, "run_progress"),
            providerAttemptReport = stepReport(payload, "provider_attempt"),
            svgOutputFailure = svgOutputFailure,
            svgOutputFailureLimitBytes = maxSvgBytes,
        )
    }

    /** Missing fields use the legacy query; explicit null remains a step answer. */
    private fun stepReport(payload: JSONObject, name: String): ByteArray? =
        if (payload.has(name)) JSONObject().put(name, payload.get(name)).toString().encodeToByteArray() else null

    private suspend fun view(session: Session): PipelineView = session.mutex.withLock {
        val snapshot = session.snapshot()
        val authority = snapshot.requiredObject("authority")
        val phase = snapshot.requiredObject("phase")
        val phaseTag = if (session.svgOutputFailure) "failed" else phase.requiredString("tag")
        val document = snapshot.optJSONObject("document")
        val delivery = snapshot.optJSONObject("delivery")
        val patch = if (phaseTag == "awaiting_patch_approval") {
            PipelinePatchProposal(
                proposalDigest = phase.requiredString("proposal_digest"),
                baseRevision = phase.requiredString("base_revision"),
                patchJson = phase.requiredObject("patch").toString(),
                candidateDdl = phase.requiredObject("candidate").requiredString("source"),
                unreadWordsNotKept = phase.optJSONArray("unread_words_not_kept")?.let { edits ->
                    (0 until edits.length()).flatMap { index ->
                        val words = edits.optJSONObject(index)?.optJSONArray("words")
                        (0 until (words?.length() ?: 0)).mapNotNull { words?.opt(it) as? String }
                    }
                }.orEmpty(),
            )
        } else {
            null
        }
        PipelineView(
            executionId = snapshot.requiredString("execution_id"),
            variationId = snapshot.requiredString("variation_id"),
            sequence = snapshot.requiredString("sequence"),
            revision = authority.requiredString("revision"),
            origin = authority.requiredString("origin"),
            authority = authority.requiredString("authority"),
            phaseTag = phaseTag,
            visibleDdl = document?.optString("source")?.takeIf(String::isNotEmpty),
            scoreJson = delivery?.optJSONObject("score")?.toString(),
            deliveryJson = delivery?.toString(),
            renderedJson = session.renderedJson,
            patchProposal = patch,
            busy = !session.svgOutputFailure && (snapshot.optJSONObject("action") != null || session.providerActionInFlight != null),
            terminal = phaseTag in TERMINAL_PHASES,
            eventsJson = session.eventsJson,
            description = session.context.description.takeIf(String::isNotEmpty),
            hostContextJson = session.hostContextJson,
            models = session.models,
            sketch = PipelineSketchResult.from(snapshot.optJSONObject("sketch")),
            phaseReason = if (session.svgOutputFailure) "svg_output_too_large" else phase.optionalString("reason")?.takeIf { phaseTag in STOPPED_PHASES },
            svgOutputLimitMiB = if (session.svgOutputFailure) (session.svgOutputFailureLimitBytes / SvgOutputLimit.BYTES_PER_MIB).toInt() else null,
            providerFailure = session.providerFailure,
            holeCompletionResults = HoleCompletionResult.fromCheck(snapshot.optJSONObject("hole_completion_check")),
            completionRangesJson = snapshot.optJSONObject("completion_ranges")?.toString(),
            lawsRecordsJson = lawsRecordsOf(snapshot),
        )
    }

    private fun persistedState(session: Session): ByteArray = JSONObject()
        .put("schema", STORED_STATE_SCHEMA)
        .put("owner_id", session.ownerId)
        .put("snapshot_base64", Base64.getEncoder().encodeToString(session.snapshotBytes))
        .put(
            "models",
            JSONObject()
                .put("stage1_model_id", session.models.stage1ModelId)
                .put("stage2_model_id", session.models.stage2ModelId)
                .put("stage1_max_tokens", session.models.stage1MaxTokens)
                .put("hole_max_tokens", session.models.holeMaxTokens)
                .apply { session.models.chatGptSession?.let {
                    put("chatgpt_session", JSONObject().put("profile_id", it.profileId).put("generation", it.generation))
                } },
        )
        .put(
            "context",
            JSONObject()
                .put("description", session.context.description)
                .put("derivation_kind", session.context.derivationKind)
                .put("parent_legacy_history_id", session.context.parentLegacyHistoryId)
                .put("parent_variation_id", session.context.parentVariationId),
        )
        .put("host_context", JSONObject(session.hostContextJson))
        .put("fresh", session.fresh)
        .put("rendered_json", session.renderedJson?.let(::JSONObject))
        .put("events_json", session.eventsJson)
        .put("svg_output_failure", session.svgOutputFailure)
        .put("svg_output_failure_limit_bytes", session.svgOutputFailureLimitBytes)
        .put("metrics", JSONObject(session.metrics))
        .put(
            "provider_failure",
            session.providerFailure?.let { failure ->
                JSONObject()
                    .put("failure", failure.failure)
                    .put("stage", failure.stage)
                    .put("attempt", failure.attempt)
                    .put("elapsed_ms", failure.elapsedMs)
                    .put("detail", failure.detail)
            },
        )
        .toString()
        .encodeToByteArray()

    private fun putDescriptionRoute(value: JSONObject, route: String?, labels: String?, composition: String?) {
        if (route == null) return
        value.put("route", route)
        labels?.let { value.put("source_labels", JSONArray(it)) }
        composition?.let { value.put("composition", JSONObject(it)) }
    }

    private fun commandPayload(command: PipelineCommand): JSONObject = when (command) {
        is PipelineCommand.CommitUserDdl -> JSONObject()
            .put("tag", "commit_user_ddl")
            .put("expected_revision", command.expectedRevision)
            .put("source", command.source)
        is PipelineCommand.GenerateFromDescription -> JSONObject()
            .put("tag", "generate_from_description")
            .put("expected_revision", command.expectedRevision)
            .put("description", command.description)
            .put("auto_catalog", command.autoCatalog)
            .put("sketch", command.sketch.toJson())
            .also { value -> putDescriptionRoute(value, command.route, command.sourceLabelsJson, command.compositionJson) }
        is PipelineCommand.ApprovePatch -> JSONObject()
            .put("tag", "approve_patch")
            .put("expected_revision", command.expectedRevision)
            .put("proposal_digest", command.proposalDigest)
        is PipelineCommand.DeclinePatch -> JSONObject()
            .put("tag", "decline_patch")
            .put("proposal_digest", command.proposalDigest)
        is PipelineCommand.Render -> JSONObject()
            .put("tag", "render")
            .put("options", JSONObject(command.optionsJson))
            .put("clip", JSONObject(command.clipJson))
        PipelineCommand.Cancel -> JSONObject().put("tag", "cancel")
    }

    private fun envelope(
        executionId: String,
        sequence: String,
        messageId: String,
        payload: JSONObject,
    ): JSONObject = JSONObject()
        .put("protocol", PROTOCOL)
        .put("version", VERSION)
        .put("kind", "input")
        .put("execution_id", executionId)
        .put("message_id", messageId)
        .put("sequence", sequence)
        .put("payload", JSONObject(payload.toString()).put("version", 1))

    private fun limitsFrom(config: JSONObject): Limits {
        val limits = config.requiredObject("envelope_limits")
        return Limits(
            maxInputBytes = limits.getInt("max_input_bytes"),
            maxSnapshotBytes = limits.getInt("max_snapshot_bytes"),
            maxOutputBytes = limits.getInt("max_output_bytes"),
        ).also {
            if (it.maxInputBytes <= 0 || it.maxSnapshotBytes <= 0 || it.maxOutputBytes <= 0) {
                throw PipelineHostException("invalid_pipeline_limits")
            }
        }
    }

    private fun requireWithin(bytes: ByteArray, maximum: Int) {
        if (bytes.size > maximum) throw PipelineHostException("transport_size_limit")
    }

    private fun nextDecimal(value: String): String = runCatching {
        BigInteger(value).add(BigInteger.ONE).toString()
    }.getOrElse { throw PipelineHostException("pipeline_schema_violation", it) }

    private fun sameAction(current: JSONObject?, expected: JSONObject): Boolean =
        current?.toString() == expected.toString()

    private suspend fun <T> withSession(ownerId: String, executionId: String, block: suspend (Session) -> T): T {
        val session = sessionsMutex.withLock {
            // Loading under the cache lock prevents an older durable snapshot
            // from being inserted after the last active user releases a newer one.
            sessions.getOrPut(key(ownerId, executionId)) { loadSession(ownerId, executionId) }
                .also { it.users += 1 }
        }
        return useSession(session, block)
    }

    private suspend fun <T> useSession(session: Session, block: suspend (Session) -> T): T = try {
        block(session)
    } finally {
        withContext(NonCancellable) {
            sessionsMutex.withLock {
                session.users -= 1
                if (session.users == 0) {
                    sessions.remove(key(session.ownerId, session.snapshot().requiredString("execution_id")), session)
                }
            }
        }
    }

    private fun key(ownerId: String, executionId: String) = "$ownerId\u0000$executionId"

    private fun JSONObject.optionalString(name: String): String? =
        if (isNull(name)) null else optString(name).takeIf(String::isNotEmpty)

    private fun JSONObject.requiredArray(name: String): JSONArray =
        optJSONArray(name) ?: throw PipelineHostException("pipeline_schema_violation")

    private fun JSONObject.requiredCanonicalUnsigned(name: String): Long {
        val value = requiredString(name)
        if (!value.all { it in '0'..'9' } || (value.length > 1 && value.startsWith('0'))) {
            throw PipelineHostException("pipeline_schema_violation")
        }
        return value.toLongOrNull() ?: throw PipelineHostException("pipeline_schema_violation")
    }

    private data class Session(
        val ownerId: String,
        var snapshotBytes: ByteArray,
        var stepResult: StepResult? = null,
        val models: PipelineModelSelection,
        var context: AuthoringContext,
        var hostContextJson: String,
        /** True until the first commit, the one allowed to create the variation. */
        var fresh: Boolean,
        var renderedJson: String?,
        /** Callers holding this cached session; at 0 it leaves the cache. */
        var users: Int = 0,
        var eventsJson: String,
        var providerActionInFlight: String? = null,
        /** Model time per stage, as the server's `metrics`. */
        var metrics: Map<String, Long> = emptyMap(),
        var providerFailure: PipelineProviderFailure? = null,
        var svgOutputFailure: Boolean = false,
        var svgOutputFailureLimitBytes: Long = SvgOutputLimit.DEFAULT_BYTES,
        /** Drives running on this session; guarded by [mutex]. */
        var drivers: Int = 0,
        val mutex: Mutex = Mutex(),
    ) {
        // Restored or rolled-back snapshots cannot reuse a different step's reports.
        fun currentStepResult(): StepResult? = stepResult?.takeIf { it.snapshotBytes === snapshotBytes }

        fun snapshot(): JSONObject = try {
            JSONObject(snapshotBytes.toString(Charsets.UTF_8))
        } catch (error: Exception) {
            throw PipelineHostException("stored_execution_invalid", error)
        }
    }

    private data class Limits(
        val maxInputBytes: Int,
        val maxSnapshotBytes: Int,
        val maxOutputBytes: Int,
    )

    private data class StepResult(
        val snapshotBytes: ByteArray,
        val renderedJson: String?,
        val eventsJson: String,
        val runProgressReport: ByteArray?,
        val providerAttemptReport: ByteArray?,
        val svgOutputFailure: Boolean = false,
        val svgOutputFailureLimitBytes: Long = SvgOutputLimit.DEFAULT_BYTES,
    )

    internal companion object {
        const val PROTOCOL = "inku.pipeline"
        const val VERSION = "1.0.0"
        const val STORED_STATE_SCHEMA = "inku.android-pipeline-execution.v1"

        /**
         * The phase a stored execution stopped in, read from its stored state
         * without loading a session; null when the state cannot be read.
         */
        fun storedPhaseTag(stateBytes: ByteArray): String? = runCatching {
            val state = JSONObject(stateBytes.toString(Charsets.UTF_8))
            if (state.optString("schema") != STORED_STATE_SCHEMA) return@runCatching null
            val snapshot = JSONObject(Base64.getDecoder().decode(state.getString("snapshot_base64")).toString(Charsets.UTF_8))
            snapshot.getJSONObject("phase").getString("tag")
        }.getOrNull()
        val TERMINAL_PHASES = setOf("completed", "needs_user_edit", "failed", "cancelled")
        /** The phases web reads as a stop with a reason (`attention.ts`). */
        val STOPPED_PHASES = setOf("needs_user_edit", "failed")
        /** The server's `_ACTION_STAGES` (`pipeline_candidate.py`). */
        val ACTION_STAGES = mapOf(
            "generate_sketch" to "sketch",
            "select_description_catalog" to "catalog",
            "generate_normalized_ddl" to "stage1",
            "read_composition" to "composition",
            "choose_laws" to "laws",
            "choose_colors" to "colors",
            "complete_visible_ddl_holes" to "stage2",
            // The image stages are timed apart from Stage 1 (server `provider_stage_record`).
            "select_image_catalog" to "image",
            "write_image_ddl" to "image",
            "review_image_ddl" to "image",
            "read_description" to "read_and_draw",
            "compose_description" to "read_and_draw",
            "write_description_ddl" to "read_and_draw",
            "review_description_ddl" to "read_and_draw",
        )
        val DESCRIPTION_PROMPT_STAGES = mapOf(
            "read_description" to "reading",
            "compose_description" to "description_composition",
            "write_description_ddl" to "description_ddl",
            "review_description_ddl" to "description_review",
        )
        /** The server's `_SYSTEM_PROMPT_STAGES` (`pipeline_product.py`), in the order a work calls them. */
        val SYSTEM_PROMPT_STAGES = listOf("catalog_reading", "catalog", "sketch", "stage1", "composition", "laws", "colors", "stage2", "reading", "description_composition", "description_ddl", "description_review")
        /** The server's `_MESSAGE_STAGES`: the stages whose sent message is kept too. */
        val MESSAGE_STAGES = setOf("catalog_reading", "catalog", "sketch", "composition", "laws", "colors", "reading", "description_composition", "description_ddl", "description_review")
    }
}
