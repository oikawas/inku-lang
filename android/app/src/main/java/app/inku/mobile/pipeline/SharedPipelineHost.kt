package app.inku.mobile.pipeline

import java.math.BigInteger
import java.util.Base64
import java.util.UUID
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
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
    /** Told what the run has made after each step, with the core's sketch; null for a host that shows none of it. */
    private val onSnapshot: ((snapshot: JSONObject, sketch: String?, hostContextJson: String, drawn: Boolean) -> Unit)? = null,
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
                        .put("placement_record", authoring.placementRecordJson?.let(::JSONObject))
                        .put("migration_placement", authoring.migrationPlacementJson?.let(::JSONObject))
                        .put("allow_placement", authoring.allowPlacement)
                        // Only old input needs this fallback. The core resolves mixed legacy records.
                        .also { value ->
                            authoring.completionRangesJson?.let { value.put("completion_ranges", JSONObject(it)) }
                        }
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
        val native = binding.stepSvgLimitedV2(ByteArray(0), inputBytes, maxSvgBytes)
        val output = parseOutput(native.jsonBytes, messageId, limits, native.svg)
        val session = Session(
            ownerId = request.ownerId,
            snapshotBytes = output.snapshotBytes,
            stepResult = output,
            models = request.models,
            context = request.context,
            hostContextJson = JSONObject(request.hostContextJson)
                .also { if (!it.has("provider_usage")) it.put("provider_usage", JSONObject()) }
                .put("system_prompts", JSONObject())
                .put("system_prompt_stages", JSONArray(app.inku.mobile.llm.SharedProviderWire.promptStages()))
                .toString(),
            fresh = true,
            renderedJson = output.renderedJson,
            eventsJson = output.eventsJson,
            svgRefusal = output.svgRefusal,
        )
        val snapshot = session.snapshot()
        progressTrackers[snapshot.requiredString("execution_id")] = ProgressTracker(snapshot.requiredString("execution_id"))
        publishProgress(session)
        val initialState = persistedState(session)
        executionStore.create(
            ownerId = request.ownerId,
            executionId = snapshot.requiredString("execution_id"),
            variationId = snapshot.requiredString("variation_id"),
            sequence = snapshot.requiredString("sequence"),
            stateBytes = initialState,
        )
        session.durableState = initialState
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
            if (projection(session).first.getJSONObject("view").optBoolean("can_cancel")) {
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
            sendMark = if (!state.has("send_mark")) false else if (state.isNull("send_mark")) null else state.getBoolean("send_mark"),
            durableState = stateBytes.copyOf(),
            svgRefusal = state.optJSONObject("svg_refusal") ?: if (state.optBoolean("svg_output_failure", false))
                JSONObject().put("reason", "svg_too_large").put("limit_bytes", state.optLong("svg_output_failure_limit_bytes", SvgOutputLimit.DEFAULT_BYTES)) else null,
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

    /** Read the persisted snapshot without decoding its contents in the host. */
    suspend fun pluginSnapshotBytes(ownerId: String, executionId: String): String =
        withSession(ownerId, executionId) { session -> session.mutex.withLock { session.snapshotBytes.decodeToString() } }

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
                opaqueSnapshotBytes = session.snapshotBytes.copyOf(),
            )
        }
    }

    /** A drive whose caller is cancelled cancels the execution too, so it is not left busy. */
    private suspend fun driveWithCancellation(
        session: Session,
        allowRefusedDrive: Boolean = false,
        onlyIfIdle: Boolean = false,
    ): PipelineView {
        if (!allowRefusedDrive && session.mutex.withLock { session.svgRefusal != null }) return view(session)
        // Checked and counted under one lock, so two restores cannot both
        // find the execution idle and drive it at once.
        val began = session.mutex.withLock {
            if (onlyIfIdle && session.drivers > 0) false else { session.drivers += 1; true }
        }
        if (!began) return view(session)
        publishProgress(session)
        return try {
            drive(session, allowRefusedDrive).let { view ->
                if (view.coreNextKind == "render" && view.phaseReason != null) performSafely(session) ?: view else view
            }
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
            val (answer, action) = session.mutex.withLock {
                val core = projection(session).first
                core to session.snapshot().optJSONObject("action")?.let { JSONObject(it.toString()) }
            }
            val next = answer.getJSONObject("next")
            when (next.getString("kind")) {
                "host_facts_required" -> {
                    val needs = next.getJSONArray("needs")
                    if ((0 until needs.length()).any { needs.getString(it) == "send_mark" }) return view(session)
                    throw PipelineHostException("pipeline_host_facts_required")
                }
                "cancel_interrupted_send" -> return view(session)
                "send" -> {
                    val pending = action ?: throw PipelineHostException("pipeline_schema_violation")
                    stopWithoutImages(session, pending, next.getJSONArray("missing_image_sha256"))
                    if (!runProviderEffect(session, pending)) return view(session)
                }
                "commit" -> runCommitEffect(session, action ?: throw PipelineHostException("pipeline_schema_violation"))
                "draw_image_review" -> runImageReviewEffect(session, action ?: throw PipelineHostException("pipeline_schema_violation"))
                "render" -> {
                    if (action == null) return view(session)
                    if (performSafely(session, action) == null || session.mutex.withLock { session.svgRefusal != null }) return view(session)
                }
                "finished", "stopped", "wait_for_author" -> return view(session)
                else -> throw PipelineHostException("unsupported_pipeline_effect")
            }
        }
        throw PipelineHostException("pipeline_effect_limit")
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
                if (JSONObject(session.hostContextJson).optJSONObject("result_options")?.optBoolean("allow_placement") == true) {
                    result.put("supports_place_words", true)
                }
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
    private suspend fun stopWithoutImages(session: Session, action: JSONObject, missing: JSONArray) {
        if (missing.length() == 0) return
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

    /** Claim a send durably before any external request. */
    private suspend fun claimSendLocked(session: Session): Boolean {
        val prior = session.durableState ?: throw PipelineHostException("stored_execution_invalid")
        val snapshot = session.snapshot()
        if (session.sendMark != false) return false
        val before = session.hostContextJson
        val context = JSONObject(before)
        val parent = if (snapshot.optJSONObject("action")?.optString("tag") == "place_words" &&
            snapshot.optJSONObject("placing")?.optBoolean("migration") == true && !context.optBoolean("migration_claimed")) {
            context.getJSONObject("result_options").optionalString("parent_history_id")
                ?: throw PipelineHostException("migration_claim_failed")
        } else null
        if (parent != null) session.hostContextJson = context.put("migration_claimed", true).toString()
        session.sendMark = true
        var saved = false
        try {
            val next = persistedState(session)
            val id = snapshot.requiredString("execution_id")
            val sequence = snapshot.requiredString("sequence")
            saved = withContext(NonCancellable) {
                if (parent == null) executionStore.compareAndSetHostState(session.ownerId, id, sequence, prior, next)
                else executionStore.claimMigrationSend(session.ownerId, id, sequence, prior, next, parent)
            }
            if (!saved) return false
            session.durableState = next
        } finally {
            if (!saved) {
                session.hostContextJson = before
                session.sendMark = false
            }
        }
        return true
    }

    private suspend fun runProviderEffect(session: Session, action: JSONObject): Boolean {
        val actionKey = action.toString()
        val placing = action.optString("tag") == "place_words"
        var attempt: ProviderAttempt? = null
        val claimed = session.mutex.withLock {
            if (!sameAction(session.snapshot().optJSONObject("action"), action)) return@withLock false
            if (session.providerActionInFlight != null) return@withLock false
            if (!placing && !claimSendLocked(session)) return@withLock false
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
            var sent: app.inku.mobile.llm.ProviderSendRecord? = null
            if (placing) {
                session.mutex.withLock {
                    currentCoroutineContext().ensureActive()
                    if (!sameAction(session.snapshot().optJSONObject("action"), action) || !claimSendLocked(session)) return false
                }
            }
            val resultJson = providerEffect.performObserved(actionKey, session.models.copy(executionId = executionId),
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
                },
                onSent = { sent = it })
            session.mutex.withLock {
                if (!sameAction(session.snapshot().optJSONObject("action"), action)) {
                    return@withLock false
                }
                val priorContext = session.hostContextJson
                val priorFailure = session.providerFailure
                val priorMetrics = session.metrics
                try {
                    recordSentPrompt(session, action)
                    recordProviderResult(session, action, JSONObject(resultJson), sent)
                    advanceLocked(
                        session,
                        JSONObject().put("tag", "effect_result").put("result", JSONObject(resultJson)),
                    )
                } catch (error: Throwable) {
                    session.hostContextJson = priorContext
                    session.providerFailure = priorFailure
                    session.metrics = priorMetrics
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

    /**
     * Keep the last attempted prompt of each sent stage in this execution's
     * sidecar. The core's `system_prompt_record` decides the stage and which
     * stages keep their message too.
     */
    private fun recordSentPrompt(session: Session, action: JSONObject) {
        val context = JSONObject(session.hostContextJson)
        val request = JSONObject().put("action", "system_prompt_record")
            .put("system_prompts", context.optJSONObject("system_prompts") ?: JSONObject())
            .put("send", action)
        // A malformed or older action (`prompt_incomplete`) must not turn a
        // completed model call into a pipeline failure merely because its
        // observational record is absent.
        val answer = try {
            SavedWorkCore.call(request)
        } catch (_: SavedWorkException) {
            return
        }
        if (!answer.optBoolean("recorded", false)) return
        if (context.optJSONArray("system_prompt_stages") == null) {
            context.put("system_prompt_stages", JSONArray(listOf("sketch", "stage1", "composition", "stage2")))
        }
        session.hostContextJson = context.put("system_prompts", answer.getJSONObject("system_prompts")).toString()
    }

    /**
     * The server's per-stage model time and last failed attempt
     * (`pipeline_product.py` `perform`): a success clears the failure.
     */
    private fun recordProviderResult(
        session: Session,
        action: JSONObject,
        result: JSONObject,
        sent: app.inku.mobile.llm.ProviderSendRecord?,
    ) {
        val stage = app.inku.mobile.llm.SharedProviderWire.effectInfo(action.requiredString("tag")).optString("stage")
            .takeIf { it.isNotEmpty() && it != "null" } ?: return
        val elapsed = result.optString("elapsed_ms").toLongOrNull() ?: 0L
        session.metrics = session.metrics + (stage to (session.metrics[stage] ?: 0L) + elapsed)
        recordProviderUsage(session, action, stage, cut = result.has("read"), sent)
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
     * One send, answered or failed, as the server keeps it (`pipeline_product.py`
     * `perform`, I-762): added to its stage in the run's host context
     * `provider_usage` by the core's `usage_add`, with the tokens the answer
     * reported and the thinking the send carried, and under its action (the
     * send's tag) within the stage (2026-12-10), and kept as one entry of
     * `provider_sends`, the run's record of each send. Neither is drawn from
     * the progress tracker, which counts the same sends for the running screen.
     */
    private fun recordProviderUsage(
        session: Session,
        action: JSONObject,
        stage: String,
        cut: Boolean,
        sent: app.inku.mobile.llm.ProviderSendRecord?,
    ) {
        val context = JSONObject(session.hostContextJson)
        val used = sent?.usage
        val thinkingSent = sent?.thinkingSent
        val thinking = action.optString("thinking").takeIf { it.isNotEmpty() }
        val request = JSONObject().put("action", "usage_add")
            .put("provider_usage", context.optJSONObject("provider_usage") ?: JSONObject())
            .put("stage", stage)
            .put("used", used ?: JSONObject.NULL)
            .put("cut", cut)
            .put("reduced", thinking == "reduced")
            .put("thinking_sent", thinkingSent ?: JSONObject.NULL)
            .put("send_action", action.requiredString("tag"))
        val usage = SavedWorkCore.call(request).getJSONObject("provider_usage")
        val send = JSONObject()
            .put("action", action.requiredString("tag"))
            .put("attempt", action.requiredObject("identity").optInt("attempt", 1))
            .put("input_tokens", used?.opt("input_tokens") ?: JSONObject.NULL)
            .put("output_tokens", used?.opt("output_tokens") ?: JSONObject.NULL)
            .put("usage_reported", used != null)
        thinkingSent?.let { send.put("thinking_sent", it) }
        // A retry the core sent with reduced thinking after a cut answer.
        thinking?.let { send.put("thinking", it) }
        val sends = context.optJSONArray("provider_sends") ?: JSONArray()
        session.hostContextJson = context.put("provider_usage", usage).put("provider_sends", sends.put(send)).toString()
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
                val projected = projection(session).first
                val stillWaiting = projected.getJSONObject("next").optString("kind") == "render" &&
                    if (action == null) !projected.getJSONObject("view").isNull("reason")
                    else sameAction(current.optJSONObject("action"), action)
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
        if (refresh) onSnapshot?.let { told ->
            runCatching {
                val sketch = PipelineSketchResult.from(projection(session).first.getJSONObject("view").optJSONObject("sketch"))
                told(session.snapshot(), sketch.text, session.hostContextJson, session.renderedJson != null)
            }
        }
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
        val native = binding.stepSvgLimitedV2(session.snapshotBytes, input, maxSvgBytes)
        val output = parseOutput(native.jsonBytes, messageId, limits, native.svg)
        val next = JSONObject(output.snapshotBytes.toString(Charsets.UTF_8))
        if (next.requiredString("execution_id") != previous.requiredString("execution_id")) {
            throw PipelineHostException("pipeline_execution_identity_changed")
        }
        // A step that draws nothing keeps the last drawing only while the
        // document it drew is unchanged and still delivered.
        val svgRefusal = output.svgRefusal ?: session.svgRefusal?.takeIf { output.renderedJson == null && payload.optString("tag") != "cancel" }
        val rendered = if (svgRefusal != null) null else output.renderedJson ?: session.renderedJson
            ?.takeUnless { output.renderInvalidated }
        val priorSnapshot = session.snapshotBytes
        val priorSendMark = session.sendMark
        if (payload.optString("tag") in setOf("effect_result", "cancel")) session.sendMark = false
        val priorRendered = session.renderedJson
        val priorEvents = session.eventsJson
        val priorSvgRefusal = session.svgRefusal
        session.snapshotBytes = output.snapshotBytes
        session.stepResult = output
        session.renderedJson = rendered
        session.eventsJson = output.eventsJson
        session.svgRefusal = svgRefusal
        fun rollBack() {
            session.snapshotBytes = priorSnapshot
            session.sendMark = priorSendMark
            session.renderedJson = priorRendered
            session.eventsJson = priorEvents
            session.svgRefusal = priorSvgRefusal
        }
        // The write finishes even when the caller is cancelled, so memory and
        // the stored row never disagree on the sequence. A write that throws
        // (an I/O error) rolls back too: kept one step ahead of the row, every
        // later step would be refused as a conflict.
        val nextState = persistedState(session)
        val saved = try {
            withContext(NonCancellable) {
                executionStore.compareAndSet(
                    ownerId = session.ownerId,
                    executionId = next.requiredString("execution_id"),
                    expectedSequence = previousSequence,
                    nextSequence = next.requiredString("sequence"),
                    stateBytes = nextState,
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
        session.durableState = nextState
        publishProgress(session)
    }

    private fun parseOutput(bytes: ByteArray, messageId: String, limits: Limits, detachedSvg: String?): StepResult {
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
        result.optJSONObject("rendered")?.let { rendered ->
            val svg = detachedSvg ?: rendered.requiredString("svg")
            rendered.put("svg", svg)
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
            viewReport = payload.optJSONObject("view"),
            nextReport = payload.optJSONObject("next"),
            renderInvalidated = payload.optBoolean("render_invalidated", true),
            svgRefusal = payload.optJSONObject("svg_refusal"),
        )
    }

    /** Missing fields use the legacy query; explicit null remains a step answer. */
    private fun stepReport(payload: JSONObject, name: String): ByteArray? =
        if (payload.has(name)) JSONObject().put(name, payload.get(name)).toString().encodeToByteArray() else null

    /** Resolve only facts the core requests; images are owned by this process. */
    private fun projection(session: Session): Pair<JSONObject, JSONObject> {
        val facts = JSONObject().put("send_mark", session.sendMark ?: JSONObject.NULL)
            .put("svg_refusal", session.svgRefusal ?: false)
            .put("has_rendered", session.renderedJson != null)
            .put("provider_failure", session.providerFailure?.let { failure -> JSONObject()
                .put("stage", failure.stage).put("failure", failure.failure).put("attempt", failure.attempt)
                .put("detail", failure.detail ?: JSONObject.NULL) } ?: false)
        fun ask(): JSONObject {
            val request = JSONObject().put("action", "pipeline_view")
                .put("snapshot", session.snapshotBytes.decodeToString()).put("host_facts", facts)
            val answer = JSONObject(binding.pipelineView(request.toString().encodeToByteArray()).decodeToString())
            if (answer.optString("outcome") != "ok") throw PipelineHostException("pipeline_view_refused")
            return answer
        }
        val required = session.currentStepResult()?.nextReport?.optJSONArray("required_image_sha256")
            ?: ask().getJSONObject("next").getJSONArray("required_image_sha256")
        facts.put("image_sha256_present", JSONArray().also { present ->
            for (i in 0 until required.length()) required.getString(i).let { if (images?.has(it) == true) present.put(it) }
        })
        // A step is already the authoritative answer when it has no missing facts.
        val step = session.currentStepResult()
        val stepView = step?.viewReport
        val stepNext = step?.nextReport
        if (stepView != null && stepNext != null && stepView.getJSONArray("needs").length() == 0 &&
            stepNext.getJSONArray("needs").length() == 0 && session.sendMark == false &&
            (session.svgRefusal == null || step.svgRefusal != null)) {
            return JSONObject().put("view", stepView).put("next", stepNext) to facts
        }
        return ask() to facts
    }

    private suspend fun view(session: Session): PipelineView = session.mutex.withLock {
        val snapshot = session.snapshot()
        val authority = snapshot.requiredObject("authority")
        val (projected, hostFacts) = projection(session)
        val coreView = projected.getJSONObject("view")
        val coreNext = projected.getJSONObject("next")
        val phaseTag = coreView.getString("phase")
        val document = snapshot.optJSONObject("document")
        val delivery = snapshot.optJSONObject("delivery")
        val phase = coreView.optJSONObject("proposal")
        val patch = if (phase != null) {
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
        val issues = coreView.getJSONArray("hole_completion_issues").let { rows -> (0 until rows.length()).map { i ->
            rows.getJSONObject(i).let { HoleCompletionResult(it.requiredString("hole_id"), it.optString("source"), "", it.optionalString("reason")) }
        } }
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
            busy = coreView.optBoolean("running") || session.providerActionInFlight != null,
            terminal = !coreView.optBoolean("can_cancel") && !coreView.optBoolean("running"),
            eventsJson = session.eventsJson,
            description = session.context.description.takeIf(String::isNotEmpty),
            hostContextJson = session.hostContextJson,
            models = session.models,
            sketch = PipelineSketchResult.from(coreView.optJSONObject("sketch")),
            phaseReason = coreView.optionalString("reason"),
            svgOutputLimitMiB = session.svgRefusal?.let { (it.getLong("limit_bytes") / SvgOutputLimit.BYTES_PER_MIB).toInt() },
            providerFailure = session.providerFailure,
            holeCompletionResults = issues,
            coreCanResume = if (coreView.isNull("can_resume")) null else coreView.getBoolean("can_resume"),
            coreCanCancel = if (coreView.isNull("can_cancel")) null else coreView.getBoolean("can_cancel"),
            coreLogClosed = if (coreView.isNull("log_closed")) null else coreView.getBoolean("log_closed"),
            coreStage = coreView.optionalString("stage"),
            coreMessageKey = coreView.optionalString("message_key"),
            coreShowProviderCause = if (coreView.isNull("show_provider_cause")) null else coreView.getBoolean("show_provider_cause"),
            coreHoleIssues = issues,
            coreNextKind = coreNext.getString("kind"),
            coreSnapshotJson = session.snapshotBytes.decodeToString(),
            coreHostFactsJson = hostFacts.toString(),
            interruptedSend = (coreNext.getString("kind") == "cancel_interrupted_send" ||
                (coreNext.getString("kind") == "host_facts_required" && session.sendMark == null)) && session.providerActionInFlight == null,
            placementRecordJson = snapshot.optJSONObject("placement_record")?.toString(),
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
        .put("send_mark", session.sendMark ?: JSONObject.NULL)
        .put("svg_refusal", session.svgRefusal)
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
        var sendMark: Boolean? = false,
        var durableState: ByteArray? = null,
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
        var svgRefusal: JSONObject? = null,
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
        val viewReport: JSONObject? = null,
        val nextReport: JSONObject? = null,
        val renderInvalidated: Boolean = true,
        val svgRefusal: JSONObject? = null,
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
    }
}
