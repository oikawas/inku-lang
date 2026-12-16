package app.inku.mobile.pipeline

import org.json.JSONObject

sealed interface PipelineSketchRequest {
    data object Off : PipelineSketchRequest
    data object On : PipelineSketchRequest
    data class Supplied(val text: String) : PipelineSketchRequest

    fun toJson(): JSONObject = when (this) {
        Off -> JSONObject().put("mode", "off")
        On -> JSONObject().put("mode", "on")
        is Supplied -> JSONObject().put("mode", "supplied").put("text", text)
    }

    companion object {
        fun from(input: SketchInput): PipelineSketchRequest =
            input.text?.trim()?.takeIf(String::isNotEmpty)?.let(::Supplied)
                ?: if (input.requested) On else Off
    }
}

/** Sketch state projected from the shared snapshot, including an in-flight request. */
data class PipelineSketchResult(val text: String? = null, val state: String = "off") {
    companion object {
        fun from(record: JSONObject?): PipelineSketchResult {
            if (record == null) return PipelineSketchResult()
            val text = record.optString("text").takeUnless { record.isNull("text") || it.isBlank() }
            return PipelineSketchResult(text, record.requiredString("state"))
        }
    }
}

data class PipelineModelSelection(
    val stage1ModelId: String,
    val stage2ModelId: String,
    // Same bound as the server manifest's `stage1_max_tokens`.
    val stage1MaxTokens: Int = 2048,
    val holeMaxTokens: Int = 2048,
    val chatGptSession: app.inku.mobile.llm.ChatGptSessionRef? = null,
    /** The run these models belong to, set by the host for one effect (a failure is kept per run). */
    val executionId: String? = null,
    // The budget of reading a description or an image and writing its DDL is
    // the shared core's (`provider_wire` `answer_budget`), not kept here.
)

/**
 * Draws the DDL a run wrote from an image, for the model to see beside the
 * image (`draw_image_review`): keeps the PNG for the review request and
 * returns its reference, or null when it cannot be drawn.
 */
fun interface ImageReviewPort {
    suspend fun draw(snapshotBytes: ByteArray, hostContextJson: String, maxSvgBytes: Long): JSONObject?
}

sealed interface PipelineAuthoring {
    data class Description(
        val text: String,
        val autoCatalog: Boolean,
        val sketch: PipelineSketchRequest = PipelineSketchRequest.Off,
        val route: String? = null,
        val sourceLabelsJson: String? = null,
        val compositionJson: String? = null,
    ) : PipelineAuthoring
    data class DirectDdl(
        val source: String,
        val completionRangesJson: String? = null,
        val lawsRecordsJson: String? = null,
        val declareCanvas: Boolean = false,
        val placementRecordJson: String? = null,
        val allowPlacement: Boolean = false,
        val migrationPlacementJson: String? = null,
    ) : PipelineAuthoring
    /** A work written from an image (SPEC §12.6.6): the core's `ImageInput` and the catalog choice. */
    data class Image(
        val imageJson: String,
        val autoCatalog: Boolean,
    ) : PipelineAuthoring
}

data class PipelineStartRequest(
    val ownerId: String,
    val configJson: String,
    val authoring: PipelineAuthoring,
    val models: PipelineModelSelection,
    val context: AuthoringContext,
    /** Host-only saved options; Rust never receives or interprets these bytes. */
    val hostContextJson: String = "{}",
)

data class PipelineExecutionContext(
    val snapshotJson: String,
    val configJson: String,
    val models: PipelineModelSelection,
    val authoringContext: AuthoringContext,
    val hostContextJson: String,
    val renderedJson: String?,
    /** Model time per stage in ms, as the server's `metrics` (`sketch`, `catalog`, `stage1`, `composition`, `stage2`). */
    val metrics: Map<String, Long> = emptyMap(),
    val opaqueSnapshotBytes: ByteArray? = null,
)

/**
 * The last failed model attempt of a run, as the server's view keeps
 * `provider_failure`; a later success clears it. [detail] is
 * `credentials_unavailable` when the model has no API key.
 */
data class PipelineProviderFailure(
    val failure: String,
    val stage: String,
    val attempt: Int,
    val elapsedMs: Long,
    val detail: String? = null,
)

/**
 * The drawing the server saves before a known-hole completion is asked for
 * (`pipeline_api.py` `_drain`), and again when a run stops with a Score it
 * never drew: the host draws the Score as it stands and saves that work.
 */
interface SafePerformancePort {
    /** The render command for [view]'s delivered Score; null when it cannot be drawn. */
    fun renderCommand(view: PipelineView): PipelineCommand.Render?

    /** Saves the drawn [view]; saving the same drawing again finds the work saved first. */
    suspend fun save(view: PipelineView)
}

sealed interface PipelineCommand {
    data class CommitUserDdl(val expectedRevision: String, val source: String) : PipelineCommand
    data class GenerateFromDescription(
        val expectedRevision: String,
        val description: String,
        val autoCatalog: Boolean,
        val sketch: PipelineSketchRequest = PipelineSketchRequest.Off,
        val route: String? = null,
        val sourceLabelsJson: String? = null,
        val compositionJson: String? = null,
    ) : PipelineCommand
    data class ApprovePatch(val expectedRevision: String, val proposalDigest: String) : PipelineCommand
    data class DeclinePatch(val proposalDigest: String) : PipelineCommand
    data class Render(val optionsJson: String, val clipJson: String) : PipelineCommand
    data object Cancel : PipelineCommand
}

data class PipelinePatchProposal(
    val proposalDigest: String,
    val baseRevision: String,
    val patchJson: String,
    val candidateDdl: String,
    val unreadWordsNotKept: List<String> = emptyList(),
)

/** A hole's check, with the author's source text; never a model replacement. */
data class HoleCompletionResult(
    val holeId: String,
    val source: String,
    val status: String,
    val reason: String?,
) {
    companion object {
        fun fromCheck(check: JSONObject?): List<HoleCompletionResult> {
            val results = check?.optJSONArray("results") ?: return emptyList()
            return (0 until results.length()).mapNotNull { index ->
                val result = results.optJSONObject(index) ?: return@mapNotNull null
                val holeId = result.opt("hole_id") as? String ?: return@mapNotNull null
                val status = result.opt("status") as? String ?: return@mapNotNull null
                HoleCompletionResult(
                    holeId = holeId,
                    source = result.opt("source") as? String ?: "",
                    status = status,
                    reason = result.opt("reason") as? String,
                )
            }
        }
    }
}

/** UI projection only. The durable resume token remains the opaque stored state. */
data class PipelineView(
    val executionId: String,
    val variationId: String,
    val sequence: String,
    val revision: String,
    val origin: String,
    val authority: String,
    val phaseTag: String,
    val visibleDdl: String?,
    val scoreJson: String?,
    val deliveryJson: String?,
    val renderedJson: String?,
    val patchProposal: PipelinePatchProposal?,
    val busy: Boolean,
    val terminal: Boolean,
    val eventsJson: String,
    val description: String? = null,
    val hostContextJson: String = "{}",
    val models: PipelineModelSelection? = null,
    val sketch: PipelineSketchResult = PipelineSketchResult(),
    /** Why a stopped run stopped (`needs_user_edit` / `failed` only), as web's `pipelineAttentionReason`. */
    val phaseReason: String? = null,
    val svgOutputLimitMiB: Int? = null,
    val providerFailure: PipelineProviderFailure? = null,
    val holeCompletionResults: List<HoleCompletionResult> = emptyList(),
    /** Opaque core record; a host never invents records for an older work. */
    val completionRangesJson: String? = null,
    val placementRecordJson: String? = null,
    /** The run's laws records ([lawsRecordsOf]), kept with the work it saves. */
    val lawsRecordsJson: String? = null,
    val coreCanResume: Boolean? = null,
    val coreCanCancel: Boolean? = null,
    val coreLogClosed: Boolean? = null,
    val coreStage: String? = null,
    val coreNextKind: String? = null,
    val coreMessageKey: String? = null,
    val coreShowProviderCause: Boolean? = null,
    val coreHoleIssues: List<HoleCompletionResult>? = null,
    val coreSnapshotJson: String? = null,
    val coreHostFactsJson: String? = null,
    val interruptedSend: Boolean = false,
)

/**
 * The server's `LAWS_RECORD_KEYS` (`persistence/variation_authority.py`): the
 * layers a work's laws placed and the basis they were applied by. A work keeps
 * them, and a child drawn from it carries them on (2026-10-20).
 */
internal val LAWS_RECORD_KEYS = listOf("laws_layers", "laws_basis")

/** The laws records [source] keeps, as one object, or null when it keeps none. */
internal fun lawsRecordsOf(source: JSONObject?): String? {
    val records = JSONObject()
    LAWS_RECORD_KEYS.forEach { key -> source?.optJSONObject(key)?.let { records.put(key, it) } }
    return records.takeIf { it.length() > 0 }?.toString()
}

/** Puts each of [lawsRecordsJson]'s records into [target]. */
internal fun putLawsRecords(target: JSONObject, lawsRecordsJson: String?) {
    val records = lawsRecordsJson?.let { JSONObject(it) } ?: return
    LAWS_RECORD_KEYS.forEach { key -> records.optJSONObject(key)?.let { target.put(key, it) } }
}

class PipelineHostException(
    val code: String,
    cause: Throwable? = null,
) : IllegalStateException(code, cause)

/**
 * The model call a run waits on: this attempt of at most so many.
 *
 * Read from the shared core (`providerAttempt`), which keeps each stage's retry
 * policy, so a first attempt that timed out reads as a retry rather than a slow
 * answer (the Server review's W4, web `providerAttemptText`).
 */
data class ProviderAttempt(
    val executionId: String,
    val action: String,
    val attempt: Int,
    val maxAttempts: Int,
    val askedAgain: Boolean = false,
) {
    val isRetry: Boolean get() = attempt > 1 && !askedAgain

    companion object {
        /** The core's report, or null for none, a broken snapshot, or an answer that cannot be read. */
        fun fromReport(executionId: String, report: ByteArray): ProviderAttempt? = runCatching {
            val value = JSONObject(report.toString(Charsets.UTF_8)).optJSONObject("provider_attempt")
                ?: return null
            val attempt = value.getInt("attempt")
            val maxAttempts = value.getInt("max_attempts")
            if (attempt < 1 || maxAttempts < attempt) return null
            ProviderAttempt(executionId, value.getString("action"), attempt, maxAttempts, value.optBoolean("asked_again"))
        }.getOrNull()
    }
}
