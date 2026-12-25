package app.inku.mobile.data.db

import android.database.sqlite.SQLiteConstraintException
import androidx.room.withTransaction
import app.inku.mobile.data.lineage.LineageWrite
import app.inku.mobile.data.lineage.LineagePlanner
import app.inku.mobile.pipeline.AuthoringContext
import app.inku.mobile.pipeline.GrabFacts
import app.inku.mobile.pipeline.GrabMove
import app.inku.mobile.pipeline.GrabScene
import app.inku.mobile.pipeline.GrabTo
import app.inku.mobile.pipeline.PipelineCommitStore
import app.inku.mobile.pipeline.PipelineExecutionStore
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.pipeline.SavedWorkException
import java.math.BigInteger
import java.security.MessageDigest
import org.json.JSONArray
import org.json.JSONObject

class SharedPipelinePersistenceException(message: String) : IllegalArgumentException(message)
class VariationNotFoundException : IllegalStateException("variation_not_found")

sealed interface DraftDiscardResult {
    data object Discarded : DraftDiscardResult
    /** Its text and records are gone; the row stays for the drafts forked from it. */
    data object Emptied : DraftDiscardResult
    data object Absent : DraftDiscardResult
    data class Kept(val reason: String) : DraftDiscardResult
}

data class ManagedHistoryLinkInput(
    val ownerId: String,
    val variationId: String,
    val revision: String,
    val ddlDigest: String,
    val snapshotJson: String,
    val contextJson: String,
    val pipelineDiagnosticsJson: String,
    val inheritedImageDdlJson: String? = null,
)

data class ManagedHistoryReplayInput(
    val ownerId: String,
    val sourceHistoryId: String,
    val hostOptionsJson: String,
    val resolvedColorMapJson: String,
    val pipelineDiagnosticsJson: String,
)

/** Same DDL authority and saved Score, with only a core-verified fitted canvas. */
data class ManagedCanvasFitInput(val sourceHistoryId: String, val replay: ManagedHistoryReplayInput?)

/** A verified retouch, independently redrawn from its saved parent at save time. */
data class ManagedToolChangeInput(
    val replay: ManagedHistoryReplayInput,
    val parentSource: String,
    val tools: Map<Int, String>,
    val verifiedSource: String,
    val mode: app.inku.mobile.data.refinement.ToolChangeMode,
)

/** Things moved by hand, with what moves them again from the saved parent at save time. */
data class ManagedMoveInput internal constructor(
    val replay: ManagedHistoryReplayInput,
    internal val facts: GrabFacts,
    internal val moves: List<GrabMove>,
)

/** A support change keeps the parent's rendering policy while authorizing edited DDL. */
data class ManagedGroundVariantInput(
    val replay: ManagedHistoryReplayInput,
    val material: String,
)

data class ManagedHistoryRead(
    val history: HistoryItemEntity,
    val authority: String?,
    val variationId: String? = null,
    val revision: String? = null,
    val ddlDigest: String? = null,
    val forkContextJson: String? = null,
    val warning: String? = null,
)

/**
 * Room's side of the shared pipeline. It keeps each variation's DDL
 * authority (committed by revision, compare-and-set), the execution
 * snapshots the core resumes from (checked by SHA-256 when read), and the
 * fork context saved with each work, so a fork or a replay of it runs under
 * the policy it was made with.
 */
class RoomSharedPipelineStore(
    private val database: InkuDatabase,
    private val now: () -> Long = System::currentTimeMillis,
) : PipelineCommitStore, PipelineExecutionStore {
    private val dao: SharedPipelineDao
        get() = database.sharedPipelineDao()

    /** The caller holds the host's idle gate; all reachability checks are made in the write transaction. */
    suspend fun discardUnlinkedDraft(
        ownerId: String,
        variationId: String,
        revision: String? = null,
        before: Long? = null,
        restoredExecutionId: String? = null,
        excludedHistoryId: String? = null,
    ): DraftDiscardResult = database.withTransaction {
        discardUnlinkedDraftInTransaction(ownerId, variationId, revision, before, restoredExecutionId, excludedHistoryId)
    }

    internal suspend fun discardUnlinkedDraftInTransaction(
        ownerId: String,
        variationId: String,
        revision: String? = null,
        before: Long? = null,
        restoredExecutionId: String? = null,
        excludedHistoryId: String? = null,
    ): DraftDiscardResult = discardDraftInTransaction(database.openHelper.writableDatabase, ownerId, variationId,
        revision, before, restoredExecutionId, excludedHistoryId)

    /**
     * Applies the core's commit action. An action id seen before answers with
     * its first acknowledgment (a retry after a lost reply) and refuses other
     * bytes under the same id. A stale expected revision answers
     * `host_commit_failed` with the current one.
     */
    override suspend fun commit(
        ownerId: String,
        actionJson: String,
        createIfMissing: Boolean,
        context: AuthoringContext,
    ): String {
        val commit = parseCommit(ownerId, actionJson)
        return try {
            database.withTransaction {
                dao.getAction(ownerId, commit.actionId)?.let { acknowledged ->
                    return@withTransaction replayAcknowledgment(commit, acknowledged, context)
                }

                val current = dao.getAuthority(ownerId, commit.variationId)
                val resolvedContext = if (current == null) {
                    if (!createIfMissing) return@withTransaction failedResult(commit, null)
                    requireInitialTransition(commit)
                    validateInitialContext(ownerId, commit, context)
                    dao.insertAuthority(commit.toEntity(context, now()))
                    context
                } else {
                    if (current.revision != commit.expectedRevision) {
                        return@withTransaction failedResult(commit, current.revision)
                    }
                    validateTransition(current, commit)
                    val nextContext = resolveContext(current, commit, context)
                    val changed = dao.updateAuthorityCas(
                        ownerId = ownerId,
                        variationId = commit.variationId,
                        expectedRevision = commit.expectedRevision,
                        protocolVersion = AUTHORITY_PROTOCOL,
                        nextRevision = commit.nextRevision,
                        authority = commit.authority,
                        source = commit.source,
                        documentJson = commit.documentJson,
                        ddlDigest = commit.ddlDigest,
                        authorityDigest = commit.authorityDigest,
                        description = nextContext.description,
                        updatedAt = now(),
                    )
                    if (changed != 1) {
                        return@withTransaction failedResult(
                            commit,
                            dao.getAuthority(ownerId, commit.variationId)?.revision,
                        )
                    }
                    nextContext
                }

                dao.insertAction(commit.toActionEntity(resolvedContext, now()))
                committedResult(commit)
            }
        } catch (_: SQLiteConstraintException) {
            recoverAfterConstraintConflict(commit, context)
        }
    }

    override suspend fun create(
        ownerId: String,
        executionId: String,
        variationId: String,
        sequence: String,
        stateBytes: ByteArray,
    ) {
        require(ownerId.isNotEmpty() && executionId.isNotEmpty() && variationId.isNotEmpty()) {
            "execution owner and identities must not be empty"
        }
        canonicalU64(sequence, "execution sequence")
        val digest = sha256(stateBytes)
        val timestamp = now()
        try {
            dao.insertExecution(
                PipelineExecutionEntity(
                    ownerId = ownerId,
                    executionId = executionId,
                    variationId = variationId,
                    sequence = sequence,
                    stateBytes = stateBytes.copyOf(),
                    stateDigest = digest,
                    createdAt = timestamp,
                    updatedAt = timestamp,
                ),
            )
        } catch (_: SQLiteConstraintException) {
            // The same snapshot written again is a retry; anything else under
            // this execution id is a conflict.
            val existing = dao.getExecution(ownerId, executionId)
            if (
                existing == null ||
                existing.variationId != variationId ||
                existing.sequence != sequence ||
                existing.stateDigest != digest
            ) {
                throw SharedPipelinePersistenceException("execution snapshot sequence conflict")
            }
        }
    }

    override suspend fun compareAndSet(
        ownerId: String,
        executionId: String,
        expectedSequence: String,
        nextSequence: String,
        stateBytes: ByteArray,
    ): Boolean {
        requireNextRevision(expectedSequence, nextSequence, "execution sequence")
        return dao.updateExecutionCas(
            ownerId = ownerId,
            executionId = executionId,
            expectedSequence = expectedSequence,
            nextSequence = nextSequence,
            stateBytes = stateBytes.copyOf(),
            stateDigest = sha256(stateBytes),
            updatedAt = now(),
        ) == 1
    }

    override suspend fun claimMigrationSend(ownerId: String, executionId: String, sequence: String,
        expectedState: ByteArray, nextState: ByteArray, parentId: String): Boolean = database.withTransaction {
        recordMigrationSend(database.openHelper.writableDatabase, parentId) {
            compareAndSetHostState(ownerId, executionId, sequence, expectedState, nextState)
        }
    }

    override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String,
        expectedState: ByteArray, nextState: ByteArray): Boolean = dao.updateExecutionHostState(
        ownerId = ownerId, executionId = executionId, sequence = sequence, expectedDigest = sha256(expectedState),
        stateBytes = nextState.copyOf(), stateDigest = sha256(nextState), updatedAt = now(),
    ) == 1

    override suspend fun load(ownerId: String, executionId: String): ByteArray? {
        val stored = dao.getExecution(ownerId, executionId) ?: return null
        return loadExecutionBlob(stored)
    }

    suspend fun loadLatestExecution(ownerId: String, variationId: String): ByteArray? {
        val stored = dao.getLatestExecution(ownerId, variationId) ?: return null
        return loadExecutionBlob(stored)
    }

    private suspend fun loadExecutionBlob(stored: PipelineExecutionEntity): ByteArray {
        val bytes = readExecutionBlob { offset, length ->
            dao.executionStateChunk(offset, length, stored.ownerId, stored.executionId, stored.stateDigest)
        }
        if (sha256(bytes) != stored.stateDigest) {
            throw SharedPipelinePersistenceException("stored execution state bytes failed integrity validation")
        }
        return bytes
    }

    suspend fun readAuthority(ownerId: String, variationId: String): VariationAuthorityEntity? =
        dao.getAuthority(ownerId, variationId)

    internal suspend fun buildHistoryLink(
        history: HistoryItemEntity,
        input: ManagedHistoryLinkInput,
    ): PipelineHistoryLinkEntity {
        require(history.normalizedDdl.orEmpty().sha256() == input.ddlDigest) {
            "history source does not match its committed revision"
        }
        requireCommittedVariation(database.openHelper.writableDatabase, input.ownerId, input.variationId, input.revision, input.ddlDigest)
        return buildSavedHistoryLink(history, input)
    }


    suspend fun saveManagedHistory(
        history: HistoryItemEntity,
        lineage: LineageWrite,
        input: ManagedHistoryLinkInput,
    ) {
        database.withTransaction {
            val link = buildHistoryLink(history, input)
            database.historyDao().insert(history)
            database.lineageDao().insertNode(lineage.node)
            lineage.edge?.let { database.lineageDao().insertEdge(it) }
            insertCompactedHistoryLink(link)
        }
    }

    suspend fun saveManagedReplayHistory(
        history: HistoryItemEntity,
        lineage: LineageWrite,
        input: ManagedHistoryReplayInput,
    ) = saveReplayHistory(history, lineage, input, canvasFit = false)

    private suspend fun saveReplayHistory(
        history: HistoryItemEntity,
        lineage: LineageWrite,
        input: ManagedHistoryReplayInput,
        canvasFit: Boolean,
    ) {
        database.withTransaction {
            val sourceHistory = database.historyDao().getById(input.sourceHistoryId)
                ?.takeUnless { it.trashed }
                ?: throw SharedPipelinePersistenceException("replay source history was not found")
            val sourceLink = dao.getHistoryLink(input.ownerId, input.sourceHistoryId)
                ?: throw SharedPipelinePersistenceException("replay source is not managed history")
            if (dao.getAuthority(input.ownerId, sourceLink.variationId) == null) throw VariationNotFoundException()
            val sourceRead = readSavedContext(sourceHistory, sourceLink)
            val sourceContext = sourceRead.context
            require(history.normalizedDdl == sourceHistory.normalizedDdl) {
                "replay source DDL changed"
            }
            require(history.ddlSourceOrigin == sourceHistory.ddlSourceOrigin) {
                "replay source DDL origin changed"
            }
            require(history.normalizedDdl.orEmpty().sha256() == sourceLink.ddlDigest) {
                "replay source does not match its committed revision"
            }
            require(canvasFit ||
                LineagePlanner.canonicalJson(JSONObject(history.scoreJson)) ==
                    LineagePlanner.canonicalJson(JSONObject(sourceHistory.scoreJson)),
            ) { "replay Score changed" }

            val hostOptions = JSONObject(input.hostOptionsJson)
            val sourceHost = sourceContext.objectField("host")
            val colorMaps = JSONObject((sourceHost.optJSONObject("color_maps") ?: JSONObject()).toString())
                .put(hostOptions.stringField("catalog_id"), JSONObject(input.resolvedColorMapJson))
            val host = JSONObject(sourceHost.toString()).put("host_options", hostOptions).put("color_maps", colorMaps)
            val changes = JSONObject().put("host", host).put("render", savedRender(history))
                .put("diagnostics", JSONObject(input.pipelineDiagnosticsJson))
            if (canvasFit) changes.put("canvas_format_id", history.canvasAspect).put("canvas_fit", "contain")
            val answer = SavedWorkCore.call(JSONObject().put("action", "derive")
                .put("parent", sourceRead.bytes).put("changes", changes))
            val bytes = answer.getString("bytes").toByteArray(Charsets.UTF_8)
            val link = PipelineHistoryLinkEntity(
                ownerId = input.ownerId,
                historyId = history.id,
                variationId = answer.getString("variation_id"),
                revision = answer.getString("revision"),
                ddlDigest = answer.getString("ddl_digest"),
                forkContextBytes = bytes,
                forkContextDigest = answer.getString("digest"),
            )
            database.historyDao().insert(history)
            database.lineageDao().insertNode(lineage.node)
            lineage.edge?.let { database.lineageDao().insertEdge(it) }
            insertCompactedHistoryLink(link)
        }
    }

    suspend fun saveCanvasFitHistory(history: HistoryItemEntity, lineage: LineageWrite, input: ManagedCanvasFitInput) {
        database.withTransaction {
            val parent = database.historyDao().getById(input.sourceHistoryId)?.takeUnless { it.trashed }
                ?: throw SharedPipelinePersistenceException("canvas fit parent was not found")
            val edge = requireNotNull(lineage.edge)
            require(edge.parentNodeId == parent.lineageNodeId && edge.derivationKind == "canvas_fit")
            app.inku.mobile.data.refinement.CanvasFit.verify(parent, history, edge.metadataJson)
            require(history.originalInput == parent.originalInput && history.sourceText == parent.sourceText) {
                "canvas fit changed the description"
            }
            val priorSeeds = app.inku.mobile.data.refinement.PaintSeeds.of(parent)
            val childSeeds = app.inku.mobile.data.refinement.PaintSeeds.of(history)
            require((priorSeeds.renderSeed == null || childSeeds.renderSeed == priorSeeds.renderSeed) &&
                childSeeds.compositionSeed == priorSeeds.compositionSeed) { "canvas fit changed the saved seeds" }
            require(history.colorCatalogId == parent.colorCatalogId && history.drawnWild == parent.drawnWild) {
                "canvas fit changed the saved rendering options"
            }
            input.replay?.let { replay ->
                require(replay.sourceHistoryId == parent.id)
                saveReplayHistory(history, lineage, replay, canvasFit = true)
            } ?: run {
                database.historyDao().insert(history)
                database.lineageDao().insertNode(lineage.node)
                database.lineageDao().insertEdge(edge)
            }
        }
    }

    /**
     * Retouch is a core-verified DDL operation, not a replay of identical source.
     * Keep the replay guard above strict and give this child its own DDL authority.
     * The repository redraws the parent/tools again before calling this port.
     */
    suspend fun saveManagedToolHistory(
        history: HistoryItemEntity,
        lineage: LineageWrite,
        input: ManagedToolChangeInput,
    ) {
        database.withTransaction {
            val replay = input.replay
            val parent = database.historyDao().getById(replay.sourceHistoryId)?.takeUnless { it.trashed }
                ?: throw SharedPipelinePersistenceException("tool parent was not found")
            val parentLink = dao.getHistoryLink(replay.ownerId, parent.id)
                ?: throw SharedPipelinePersistenceException("tool parent is not managed")
            val parentRead = readSavedContext(parent, parentLink)
            val context = parentRead.context
            require(parent.normalizedDdl == input.parentSource && history.normalizedDdl == input.verifiedSource)
            val verified = app.inku.mobile.data.refinement.ToolChangePlanner.render(
                app.inku.mobile.data.refinement.ToolChangePlanner.source(
                    input.parentSource, parent.scoreJson, context.objectField("config").toString(),
                ), input.mode, input.tools,
            )
            require(history.normalizedDdl == verified.ddl) { "tool DDL differs from the core result" }
            val edge = requireNotNull(lineage.edge)
            require(edge.parentNodeId == parent.lineageNodeId && edge.derivationKind == "tool_change")
            require(edge.metadataJson == LineagePlanner.canonicalJson(verified.derivationMetadata)) {
                "tool derivation differs from the core result"
            }
            require(
                LineagePlanner.canonicalJson(JSONObject(history.scoreJson)) ==
                    LineagePlanner.canonicalJson(JSONObject(verified.scoreJson)),
            ) { "tool Score must differ only in the requested source owners' weights" }
            val variationId = java.util.UUID.randomUUID().toString()
            val revision = "1"
            val source = input.verifiedSource
            val digest = source.sha256()
            val frozen = JSONObject().put("protocol_version", AUTHORITY_PROTOCOL).put("revision", revision)
                .put("origin", "user_authored_ddl").put("authority", "ddl_authoritative")
            val parentAuthority = dao.getAuthority(replay.ownerId, parentLink.variationId)
                ?: throw VariationNotFoundException()
            val document = JSONObject(parentAuthority.documentJson).put("source", source)
                .put("language", context.objectField("config").stringField("language"))
                .put("macro_locks", context.objectField("document").getJSONArray("macro_locks"))
            // No core commit action is invented: the native retouch result is this
            // operation's source authority. Ordinary pipeline acknowledgments stay unchanged.
            dao.insertAuthority(VariationAuthorityEntity(
                ownerId = replay.ownerId, variationId = variationId, protocolVersion = AUTHORITY_PROTOCOL,
                revision = revision, origin = "user_authored_ddl", authority = "ddl_authoritative",
                source = source, documentJson = document.toString(), ddlDigest = digest,
                authorityDigest = LineagePlanner.canonicalJson(frozen).sha256(),
                description = history.sourceText ?: history.originalInput, derivationKind = "variation_ddl_fork",
                parentLegacyHistoryId = null, parentVariationId = parentLink.variationId, updatedAt = now(),
            ))
            val options = JSONObject(replay.hostOptionsJson)
            val parentHost = context.objectField("host")
            val maps = JSONObject((parentHost.optJSONObject("color_maps") ?: JSONObject()).toString())
                .put(options.stringField("catalog_id"), JSONObject(replay.resolvedColorMapJson))
            val diagnostics = JSONObject(replay.pipelineDiagnosticsJson)
            validateDiagnostics(diagnostics)
            val host = JSONObject(parentHost.toString()).put("host_options", options).put("color_maps", maps)
            val changes = JSONObject().put("variation_id", variationId).put("source", source).put("authority", frozen)
                .put("host", host).put("render", savedRender(history)).put("diagnostics", diagnostics)
            val answer = SavedWorkCore.call(JSONObject().put("action", "derive")
                .put("parent", parentRead.bytes).put("changes", changes))
            val bytes = answer.getString("bytes").toByteArray(Charsets.UTF_8)
            database.historyDao().insert(history)
            database.lineageDao().insertNode(lineage.node)
            insertCompactedHistoryLink(PipelineHistoryLinkEntity(
                ownerId = replay.ownerId, historyId = history.id, variationId = answer.getString("variation_id"),
                revision = answer.getString("revision"), ddlDigest = answer.getString("ddl_digest"),
                forkContextBytes = bytes, forkContextDigest = answer.getString("digest"),
            ))
            database.lineageDao().insertEdge(edge)
        }
    }

    /**
     * A work whose things were moved by hand. The moves are made again from the
     * parent as it is saved now, and the child is saved only when it is what they make.
     */
    suspend fun saveManagedMoveHistory(
        history: HistoryItemEntity,
        lineage: LineageWrite,
        input: ManagedMoveInput,
    ) {
        database.withTransaction {
            val replay = input.replay
            val parent = database.historyDao().getById(replay.sourceHistoryId)?.takeUnless { it.trashed }
                ?: throw SharedPipelinePersistenceException("move parent was not found")
            val parentLink = dao.getHistoryLink(replay.ownerId, parent.id)
                ?: throw SharedPipelinePersistenceException("move parent is not managed")
            val parentRead = readSavedContext(parent, parentLink)
            val context = parentRead.context
            val verified = movedAgain(parent, context, input)
            val source = requireNotNull(history.normalizedDdl)
            require(source == verified.ddl) { "moved DDL differs from the core result" }
            require(LineagePlanner.canonicalJson(JSONObject(history.scoreJson)) ==
                LineagePlanner.canonicalJson(JSONObject(verified.scoreJson))) { "moved Score differs from the core result" }
            val edge = requireNotNull(lineage.edge)
            require(edge.parentNodeId == parent.lineageNodeId && edge.derivationKind == "layout_change")
            require(edge.metadataJson == LineagePlanner.canonicalJson(GrabScene.derivationMetadata(verified.moves))) {
                "move derivation differs from the core result"
            }
            val variationId = java.util.UUID.randomUUID().toString()
            val authority = movedAuthority(context)
            val parentAuthority = dao.getAuthority(replay.ownerId, parentLink.variationId)
                ?: throw VariationNotFoundException()
            val document = JSONObject(parentAuthority.documentJson).put("source", source)
                .put("language", context.objectField("config").stringField("language"))
                .put("macro_locks", context.objectField("document").getJSONArray("macro_locks"))
            dao.insertAuthority(VariationAuthorityEntity(
                ownerId = replay.ownerId, variationId = variationId, protocolVersion = AUTHORITY_PROTOCOL,
                revision = authority.stringField("revision"), origin = authority.stringField("origin"),
                authority = authority.stringField("authority"),
                source = source, documentJson = document.toString(), ddlDigest = source.sha256(),
                authorityDigest = LineagePlanner.canonicalJson(authority).sha256(),
                description = history.sourceText ?: history.originalInput, derivationKind = "variation_ddl_fork",
                parentLegacyHistoryId = null, parentVariationId = parentLink.variationId, updatedAt = now(),
            ))
            validateDiagnostics(JSONObject(replay.pipelineDiagnosticsJson))
            val answer = SavedWorkCore.call(JSONObject().put("action", "derive").put("parent", parentRead.bytes)
                .put("changes", movedContextChanges(context, history, variationId, authority, replay)))
            database.historyDao().insert(history)
            database.lineageDao().insertNode(lineage.node)
            insertCompactedHistoryLink(PipelineHistoryLinkEntity(
                ownerId = replay.ownerId, historyId = history.id, variationId = answer.getString("variation_id"),
                revision = answer.getString("revision"), ddlDigest = answer.getString("ddl_digest"),
                forkContextBytes = answer.getString("bytes").toByteArray(Charsets.UTF_8),
                forkContextDigest = answer.getString("digest"),
            ))
            database.lineageDao().insertEdge(edge)
        }
    }

    suspend fun saveManagedGroundVariantHistory(
        history: HistoryItemEntity,
        lineage: LineageWrite,
        input: ManagedGroundVariantInput,
    ) {
        database.withTransaction {
            val replay = input.replay
            val parent = database.historyDao().getById(replay.sourceHistoryId)?.takeUnless { it.trashed }
                ?: throw SharedPipelinePersistenceException("ground parent was not found")
            val parentLink = dao.getHistoryLink(replay.ownerId, parent.id)
                ?: throw SharedPipelinePersistenceException("ground parent is not managed")
            val parentRead = readSavedContext(parent, parentLink)
            val context = parentRead.context
            val verified = app.inku.mobile.data.refinement.GroundVariants.render(
                parent.scoreJson, parent.normalizedDdl.orEmpty(), input.material, parent.instructionLangResolved,
            )
            require(LineagePlanner.canonicalJson(JSONObject(history.scoreJson)) ==
                LineagePlanner.canonicalJson(JSONObject(verified.scoreJson))) { "ground Score changed beyond its material" }
            val expectedDdl = verified.ddl
            require(history.normalizedDdl == expectedDdl) { "ground DDL changed beyond its material" }
            val edge = requireNotNull(lineage.edge)
            require(edge.parentNodeId == parent.lineageNodeId && edge.derivationKind == "ground_change")
            require(edge.metadataJson == LineagePlanner.canonicalJson(verified.derivationMetadata)) {
                "ground derivation does not match the core result"
            }
            val parentColors = JSONObject(parent.renderMetadataJson).optJSONObject("render_color_map")
                ?: context.objectField("host").optJSONObject("color_maps")?.optJSONObject(parent.colorCatalogId)
            require(parentColors != null && LineagePlanner.canonicalJson(parentColors) ==
                LineagePlanner.canonicalJson(JSONObject(replay.resolvedColorMapJson))) { "ground colors changed" }
            val variationId = java.util.UUID.randomUUID().toString()
            val revision = "1"
            val digest = expectedDdl.sha256()
            val frozen = JSONObject().put("protocol_version", AUTHORITY_PROTOCOL).put("revision", revision)
                .put("origin", "user_authored_ddl").put("authority", "ddl_authoritative")
            val parentAuthority = dao.getAuthority(replay.ownerId, parentLink.variationId)
                ?: throw VariationNotFoundException()
            val document = JSONObject(parentAuthority.documentJson).put("source", expectedDdl)
                .put("language", context.objectField("config").stringField("language"))
                .put("macro_locks", context.objectField("document").getJSONArray("macro_locks"))
            dao.insertAuthority(VariationAuthorityEntity(
                ownerId = replay.ownerId, variationId = variationId, protocolVersion = AUTHORITY_PROTOCOL,
                revision = revision, origin = "user_authored_ddl", authority = "ddl_authoritative",
                source = expectedDdl, documentJson = document.toString(), ddlDigest = digest,
                authorityDigest = LineagePlanner.canonicalJson(frozen).sha256(),
                description = history.sourceText ?: history.originalInput, derivationKind = "variation_ddl_fork",
                parentLegacyHistoryId = null, parentVariationId = parentLink.variationId, updatedAt = now(),
            ))
            val options = JSONObject(replay.hostOptionsJson)
            require(options.stringField("catalog_id") == parent.colorCatalogId) { "ground catalog changed" }
            require(options.optString("canvas_aspect") == parent.canvasAspect &&
                options.optString("render_seed") == parent.renderSeed &&
                (if (parent.compositionSeed == null) options.isNull("composition_seed")
                else options.optString("composition_seed") == parent.compositionSeed)) {
                "ground canvas or seeds changed"
            }
            val parentHost = context.objectField("host")
            val maps = JSONObject((parentHost.optJSONObject("color_maps") ?: JSONObject()).toString())
                .put(options.stringField("catalog_id"), JSONObject(replay.resolvedColorMapJson))
            val diagnostics = JSONObject(replay.pipelineDiagnosticsJson)
            validateDiagnostics(diagnostics)
            val host = JSONObject(parentHost.toString()).put("host_options", options).put("color_maps", maps)
            val changes = JSONObject().put("variation_id", variationId).put("source", expectedDdl).put("authority", frozen)
                .put("host", host).put("render", savedRender(history)).put("diagnostics", diagnostics)
            val answer = SavedWorkCore.call(JSONObject().put("action", "derive")
                .put("parent", parentRead.bytes).put("changes", changes))
            val bytes = answer.getString("bytes").toByteArray(Charsets.UTF_8)
            database.historyDao().insert(history)
            database.lineageDao().insertNode(lineage.node)
            insertCompactedHistoryLink(PipelineHistoryLinkEntity(
                ownerId = replay.ownerId, historyId = history.id, variationId = answer.getString("variation_id"),
                revision = answer.getString("revision"), ddlDigest = answer.getString("ddl_digest"),
                forkContextBytes = bytes, forkContextDigest = answer.getString("digest"),
            ))
            database.lineageDao().insertEdge(edge)
        }
    }

    /**
     * A saved work with its fork context. A work without a link was saved
     * before the shared pipeline and reads as `legacy_unknown`; one linked
     * under another owner reads as null. A context that fails its checks comes
     * back with a [ManagedHistoryRead.warning] instead of the context.
     */
    suspend fun readHistory(ownerId: String, historyId: String): ManagedHistoryRead? {
        val history = database.historyDao().getById(historyId)?.takeUnless { it.trashed } ?: return null
        val link = dao.getHistoryLink(ownerId, historyId) ?: run {
            if (dao.getAnyHistoryLink(historyId) != null) return null
            return ManagedHistoryRead(history = history, authority = "legacy_unknown")
        }
        return try {
            val context = readSavedContext(history, link).context
            ManagedHistoryRead(
                history = history,
                authority = context.objectField("authority").stringField("authority"),
                variationId = link.variationId,
                revision = link.revision,
                ddlDigest = link.ddlDigest,
                forkContextJson = context.toString(),
            )
        } catch (error: SharedPipelinePersistenceException) {
            ManagedHistoryRead(
                history = history,
                authority = null,
                variationId = link.variationId,
                revision = link.revision,
                ddlDigest = link.ddlDigest,
                warning = error.message ?: "saved authoring context is unavailable",
            )
        }
    }

    private suspend fun recoverAfterConstraintConflict(
        commit: Commit,
        context: AuthoringContext,
    ): String {
        dao.getAction(commit.ownerId, commit.actionId)?.let {
            return replayAcknowledgment(commit, it, context)
        }
        return failedResult(
            commit,
            dao.getAuthority(commit.ownerId, commit.variationId)?.revision,
        )
    }

    private suspend fun validateInitialContext(
        ownerId: String,
        commit: Commit,
        context: AuthoringContext,
    ) {
        validateContextShape(context)
        val required = when (context.derivationKind) {
            "legacy_ddl_fork" -> "user_authored_ddl" to "ddl_authoritative"
            "legacy_description_fork", "description_fork" ->
                "stage1_generated" to "description_authoritative"
            else -> null
        }
        require(required == null || required == (commit.origin to commit.authority)) {
            "fork kind does not match its initial origin and authority"
        }
        context.parentLegacyHistoryId?.let { historyId ->
            val parent = database.historyDao().getById(historyId)
            require(parent != null && !parent.trashed) { "legacy parent was not found" }
        }
        context.parentVariationId?.let { parentId ->
            require(dao.getAuthority(ownerId, parentId) != null) { "candidate parent was not found" }
        }
    }

    private fun resolveContext(
        current: VariationAuthorityEntity,
        commit: Commit,
        proposed: AuthoringContext,
    ): AuthoringContext {
        val stored = current.context()
        validateContextShape(proposed)
        require(
            proposed.derivationKind == stored.derivationKind &&
                proposed.parentLegacyHistoryId == stored.parentLegacyHistoryId &&
                proposed.parentVariationId == stored.parentVariationId,
        ) { "variation derivation and parent are immutable" }
        if (proposed.description == stored.description) return stored
        require(
            commit.reason in setOf("stage1_generated", "stage1_residual_execution") &&
                current.authority == "description_authoritative" &&
                commit.authority == "description_authoritative",
        ) { "description can change only when committing authoritative instructions" }
        return proposed
    }

    private fun replayAcknowledgment(
        commit: Commit,
        action: VariationAuthorityActionEntity,
        context: AuthoringContext,
    ): String {
        require(
            action.variationId == commit.variationId &&
                action.requestDigest == commit.requestDigest &&
                action.actionFingerprint == commit.actionFingerprint &&
                action.ddlDigest == commit.ddlDigest &&
                action.revision == commit.nextRevision &&
                action.authorityDigest == commit.authorityDigest &&
                action.contextFingerprint == context.fingerprint(),
        ) { "action_id was already acknowledged for different commit bytes" }
        return committedResult(commit)
    }


    private suspend fun insertCompactedHistoryLink(link: PipelineHistoryLinkEntity) {
        val answer = SavedContextStorage.compact(link.forkContextBytes.decodeToString())
        dao.insertHistoryLink(SavedContextStorage.storageLink(link, answer))
        SavedContextStorage.writeBodies(database.openHelper.writableDatabase, link.ownerId, link.historyId, answer.getJSONArray("bodies"))
    }

    private data class ReadSavedContext(val context: JSONObject, val bytes: String)

    private fun readSavedContext(history: HistoryItemEntity, link: PipelineHistoryLinkEntity): ReadSavedContext {
        val expected = JSONObject().put("digest", link.forkContextDigest).put("variation_id", link.variationId)
            .put("revision", link.revision).put("ddl_digest", link.ddlDigest).put("ddl", history.normalizedDdl)
        return try {
            val diagnostics = runCatching { JSONObject(history.renderMetadataJson).optJSONObject("pipeline_diagnostics") }.getOrNull()
            val answer = SavedContextStorage.read(database.openHelper.readableDatabase, link, expected, diagnostics)
            val context = answer.getJSONObject("context").also { context ->
                answer.optJSONObject("diagnostics")?.let { context.put("diagnostics", it) }
            }
            ReadSavedContext(context, SavedContextStorage.usableBytes(answer, link))
        } catch (error: SavedWorkException) {
            throw SharedPipelinePersistenceException(error.code)
        }
    }
    private fun validateDiagnostics(value: JSONObject) {
        // The required channels exactly, plus optional ones such as
        // `plugin_diagnostics` (draw-system04) and `render_warnings`. Works
        // saved before an optional channel existed lack it and must still read.
        val keys = value.keys().asSequence().toSet()
        require(keys.containsAll(DIAGNOSTIC_KEYS) && (keys - DIAGNOSTIC_KEYS).all { it in OPTIONAL_DIAGNOSTIC_KEYS }) {
            "pipeline diagnostics have an unexpected shape"
        }
        OPTIONAL_DIAGNOSTIC_KEYS.filter { it in keys }.forEach { key ->
            require(value.opt(key) is JSONArray) { "optional pipeline diagnostic channels must be arrays" }
        }
        listOf(
            "upstream_diagnostics",
            "downstream_diagnostics",
            "resource_omissions",
            "relation_omissions",
        ).forEach { require(value.opt(it) is JSONArray) { "pipeline diagnostic channels must be arrays" } }
        listOf("render_diagnostics", "resource_execution").forEach { key ->
            require(value.isNull(key) || value.opt(key) is JSONObject) {
                "render diagnostic records must be objects or null"
            }
        }
    }

    private data class Commit(
        val ownerId: String,
        val variationId: String,
        val actionId: String,
        val attempt: Long,
        val requestDigest: String,
        val expectedRevision: String,
        val nextRevision: String,
        val origin: String,
        val authority: String,
        val source: String,
        val documentJson: String,
        val ddlDigest: String,
        val authorityDigest: String,
        val actionFingerprint: String,
        val reason: String,
    ) {
        fun toEntity(context: AuthoringContext, timestamp: Long) = VariationAuthorityEntity(
            ownerId = ownerId,
            variationId = variationId,
            protocolVersion = AUTHORITY_PROTOCOL,
            revision = nextRevision,
            origin = origin,
            authority = authority,
            source = source,
            documentJson = documentJson,
            ddlDigest = ddlDigest,
            authorityDigest = authorityDigest,
            description = context.description,
            derivationKind = context.derivationKind,
            parentLegacyHistoryId = context.parentLegacyHistoryId,
            parentVariationId = context.parentVariationId,
            updatedAt = timestamp,
        )

        fun toActionEntity(context: AuthoringContext, timestamp: Long) = VariationAuthorityActionEntity(
            ownerId = ownerId,
            actionId = actionId,
            variationId = variationId,
            requestDigest = requestDigest,
            actionFingerprint = actionFingerprint,
            contextFingerprint = context.fingerprint(),
            ddlDigest = ddlDigest,
            revision = nextRevision,
            authorityDigest = authorityDigest,
            committedAt = timestamp,
        )
    }

    companion object {
        internal fun movedAgain(parent: HistoryItemEntity, context: JSONObject, input: ManagedMoveInput): GrabScene {
            val start = GrabScene(input.facts.copy(configJson = context.objectField("config").toString()),
                parent.normalizedDdl.orEmpty(), parent.scoreJson)
            return input.moves.fold(start) { scene, move -> scene.shifted(move.lines, GrabTo.By(move.dx, move.dy)) }
        }

        /**
         * A moved work stands on its DDL, so that nothing reads the words again.
         * A work from a photo, and one that already stands on its DDL, keep their
         * parent's origin and authority.
         */
        internal fun movedAuthority(context: JSONObject): JSONObject {
            val parent = context.objectField("authority")
            val kept = context.optJSONObject("image_ddl") != null || parent.stringField("authority") == "ddl_authoritative"
            return JSONObject().put("protocol_version", AUTHORITY_PROTOCOL).put("revision", "1")
                .put("origin", if (kept) parent.stringField("origin") else "user_authored_ddl")
                .put("authority", if (kept) parent.stringField("authority") else "ddl_authoritative")
        }

        /** What the child's saved context changes in its parent's; the parent's composition is not the child's. */
        internal fun movedContextChanges(context: JSONObject, history: HistoryItemEntity, variationId: String,
            authority: JSONObject, replay: ManagedHistoryReplayInput): JSONObject {
            val options = JSONObject(replay.hostOptionsJson)
            val parentHost = context.objectField("host")
            val maps = JSONObject((parentHost.optJSONObject("color_maps") ?: JSONObject()).toString())
                .put(options.stringField("catalog_id"), JSONObject(replay.resolvedColorMapJson))
            return JSONObject().put("variation_id", variationId).put("source", history.normalizedDdl).put("authority", authority)
                .put("records", JSONObject().put("description_ddl", JSONObject.NULL))
                .put("host", JSONObject(parentHost.toString()).put("host_options", options).put("color_maps", maps))
                .put("render", savedRender(history)).put("diagnostics", JSONObject(replay.pipelineDiagnosticsJson))
        }

        /** The caller owns the transaction. A lost marker must roll back the execution CAS. */
        internal suspend fun recordMigrationSend(db: androidx.sqlite.db.SupportSQLiteDatabase,
            parentId: String, claim: suspend () -> Boolean): Boolean {
            if (!claim()) return false
            consumeMigration(db, parentId)
            return true
        }

        internal fun consumeMigration(db: androidx.sqlite.db.SupportSQLiteDatabase, parentId: String) {
            val old = db.query("SELECT render_metadata_json FROM history_payloads WHERE id=?", arrayOf(parentId)).use {
                if (!it.moveToFirst()) throw app.inku.mobile.pipeline.PipelineHostException("migration_claim_failed")
                it.getString(0)
            }
            val metadata = JSONObject(old)
            val marker = metadata.optJSONObject("migration_placement")
            if (marker == null || marker.opt("consumed") != false) {
                throw app.inku.mobile.pipeline.PipelineHostException("migration_claim_failed")
            }
            marker.put("consumed", true)
            db.execSQL("UPDATE history_payloads SET render_metadata_json=? WHERE id=? AND render_metadata_json=?",
                arrayOf(metadata.toString(), parentId, old))
            db.query("SELECT changes()").use {
                if (!it.moveToFirst() || it.getInt(0) != 1) throw app.inku.mobile.pipeline.PipelineHostException("migration_claim_failed")
            }
        }

        internal fun buildSavedHistoryLink(
            history: HistoryItemEntity,
            input: ManagedHistoryLinkInput,
        ): PipelineHistoryLinkEntity {
            val snapshot = JSONObject(input.snapshotJson)
            val sourceContext = JSONObject(input.contextJson)
            val macro = JSONObject(sourceContext.objectField("macro_catalog").toString()).apply { remove("definition_locks") }
            val host = JSONObject().put("host_options", sourceContext.objectField("host_options"))
                .put("color_maps", sourceContext.objectField("color_maps")).put("macro_catalog", macro)
            val build = JSONObject().put("action", "build").put("snapshot", snapshot)
                .put("render", savedRender(history)).put("host", host)
                .put("diagnostics", JSONObject(input.pipelineDiagnosticsJson))
            if (snapshot.optJSONObject("image_ddl") != null || input.inheritedImageDdlJson != null) {
                build.put("image_provenance", history.originalInput)
            }
            var answer = SavedWorkCore.call(build)
            if (snapshot.optJSONObject("image_ddl") == null && input.inheritedImageDdlJson != null) {
                answer = SavedWorkCore.call(JSONObject().put("action", "derive").put("parent", answer.getString("bytes"))
                    .put("changes", JSONObject().put("records", JSONObject().put("image_ddl", JSONObject(input.inheritedImageDdlJson)))))
            }
            require(answer.getString("variation_id") == input.variationId && answer.getString("revision") == input.revision &&
                answer.getString("ddl_digest") == input.ddlDigest) { "saved context does not match its committed revision" }
            val bytes = answer.getString("bytes").toByteArray(Charsets.UTF_8)
            return PipelineHistoryLinkEntity(
                ownerId = input.ownerId,
                historyId = history.id,
                variationId = input.variationId,
                revision = input.revision,
                ddlDigest = input.ddlDigest,
                forkContextBytes = bytes,
                forkContextDigest = answer.getString("digest"),
            )
        }

        private fun savedRender(history: HistoryItemEntity): JSONObject {
            val metadata = JSONObject(history.renderMetadataJson)
            val ratio = metadata.getDouble("render_canvas_aspect_ratio")
            return JSONObject().put("canvas", JSONObject().put("width", Math.rint(1000.0 * ratio)).put("height", 1000))
                .put("clip", JSONObject().put("tolerance_pixels", 0.1).put("max_nodes", "50000")
                    .put("max_path_elements", "200000").put("max_flattened_points", "200000")
                    .put("max_work", "10000000").put("max_output_vertices", "200000"))
        }

        const val AUTHORITY_PROTOCOL = "inku.variation-authority.v1"
        private val U64_MAX = BigInteger("18446744073709551615")
        private val ORIGINS = setOf("stage1_generated", "user_authored_ddl")
        private val AUTHORITIES = setOf("description_authoritative", "ddl_authoritative", "legacy_unknown")
        private val DERIVATION_KINDS = setOf(
            "new",
            "legacy_ddl_fork",
            "legacy_description_fork",
            "description_fork",
            "variation_ddl_fork",
        )
        private val DIAGNOSTIC_KEYS = setOf(
            "upstream_diagnostics",
            "downstream_diagnostics",
            "resource_omissions",
            "relation_omissions",
            "render_diagnostics",
            "resource_execution",
        )
        private val OPTIONAL_DIAGNOSTIC_KEYS = setOf("plugin_diagnostics", "render_warnings")

        private fun parseCommit(ownerId: String, actionJson: String): Commit {
            require(ownerId.isNotEmpty()) { "owner_id must not be empty" }
            val action = JSONObject(actionJson)
            require(action.keySet() == setOf("tag", "version", "identity", "timeout_ms", "delay_ms", "payload")) {
                "action has an unexpected shape"
            }
            require(action.stringField("tag") == "commit_visible_normalized_ddl" && action.opt("version") == 1) {
                "expected commit action version 1"
            }
            val identity = action.objectField("identity")
            require(identity.keySet() == setOf("action_id", "attempt", "request_digest")) {
                "identity has an unexpected shape"
            }
            val actionId = identity.stringField("action_id").also(::requireDigest)
            val requestDigest = identity.stringField("request_digest").also(::requireDigest)
            val attemptValue = identity.opt("attempt")
            val attempt = (attemptValue as? Number)?.toLong()
                ?: throw SharedPipelinePersistenceException("action attempt must be a positive integer")
            require(attempt > 0 && attemptValue is Number && attemptValue.toString() == attempt.toString()) {
                "action attempt must be a positive integer"
            }
            val payload = action.objectField("payload")
            require(payload.keySet() == setOf("variation_id", "document", "ddl_digest", "authority", "authority_digest", "reason")) {
                "payload has an unexpected shape"
            }
            val variationId = payload.stringField("variation_id")
            require(variationId.isNotEmpty()) { "variation_id must not be empty" }
            val reason = payload.stringField("reason")
            require(reason.isNotEmpty()) { "commit reason must not be empty" }
            val document = payload.objectField("document")
            // A document written with the current Saijiki names its edition; a saved one without
            // the field was written with v1 (SPEC §3.3), and the core refuses it until migrated.
            require(document.keySet() - "saijiki" == setOf("source", "language", "macro_locks")) {
                "document has an unexpected shape"
            }
            if (document.has("saijiki")) {
                require(document.stringField("saijiki").isNotEmpty()) { "document saijiki edition must be a name" }
            }
            val source = document.stringField("source")
            document.stringField("language")
            require(document.opt("macro_locks") is JSONArray) { "document metadata has an unexpected shape" }
            val ddlDigest = payload.stringField("ddl_digest").also(::requireDigest)
            require(source.sha256() == ddlDigest) { "ddl_digest does not identify exact source bytes" }
            val proposal = payload.objectField("authority")
            require(proposal.keySet() == setOf("expected_revision", "next_state")) {
                "authority proposal has an unexpected shape"
            }
            val expectedRevision = proposal.stringField("expected_revision")
            val nextState = proposal.objectField("next_state")
            require(nextState.keySet() == setOf("protocol_version", "revision", "origin", "authority")) {
                "next authority state has an unexpected shape"
            }
            require(nextState.stringField("protocol_version") == AUTHORITY_PROTOCOL) { "authority protocol mismatch" }
            val nextRevision = nextState.stringField("revision")
            requireNextRevision(expectedRevision, nextRevision, "revision")
            val origin = nextState.stringField("origin")
            val authority = nextState.stringField("authority")
            require(origin in ORIGINS && authority in AUTHORITIES) { "unknown origin or authority" }
            val authorityDigest = payload.stringField("authority_digest").also(::requireDigest)
            val logicalAction = linkedMapOf<String, Any?>(
                "tag" to action.stringField("tag"),
                "version" to 1,
                "action_id" to actionId,
                "request_digest" to requestDigest,
                "payload" to payload,
            )
            return Commit(
                ownerId = ownerId,
                variationId = variationId,
                actionId = actionId,
                attempt = attempt,
                requestDigest = requestDigest,
                expectedRevision = expectedRevision,
                nextRevision = nextRevision,
                origin = origin,
                authority = authority,
                source = source,
                documentJson = LineagePlanner.canonicalJson(document),
                ddlDigest = ddlDigest,
                authorityDigest = authorityDigest,
                actionFingerprint = LineagePlanner.canonicalJson(logicalAction).sha256(),
                reason = reason,
            )
        }

        // The transition rule lives in the core (`authority_commit_check`); the
        // refusal wording stays here. The revision compare stays with the host.
        private fun requireInitialTransition(commit: Commit) = checkAuthorityCommit(null, commit)

        private fun validateTransition(current: VariationAuthorityEntity, commit: Commit) =
            checkAuthorityCommit(current, commit)

        private fun checkAuthorityCommit(current: VariationAuthorityEntity?, commit: Commit) {
            val request = JSONObject()
                .put("action", "authority_commit_check")
                .put(
                    "current",
                    current?.let {
                        JSONObject()
                            .put("protocol_version", it.protocolVersion)
                            .put("origin", it.origin)
                            .put("authority", it.authority)
                    } ?: JSONObject.NULL,
                )
                .put(
                    "commit",
                    JSONObject()
                        .put("origin", commit.origin)
                        .put("authority", commit.authority)
                        .put("expected_revision", commit.expectedRevision),
                )
                .put("create_if_missing", true)
            // The refusal is read as a value (it carries a code only), so the
            // bridge is called directly rather than through `SavedWorkCore`.
            val reply = JSONObject(NativePipelineBridge.savedWork(request.toString().encodeToByteArray()).decodeToString())
            if (reply.getString("outcome") != "refused") return
            throw when (val code = reply.getString("code")) {
                "initial_transition_invalid" ->
                    IllegalArgumentException("new variation has an invalid initial transition")
                "protocol_mismatch" -> IllegalArgumentException("stored authority protocol mismatch")
                "origin_immutable" -> IllegalArgumentException("variation origin is immutable")
                "description_authority_transition_invalid" ->
                    IllegalArgumentException("invalid description authority transition")
                "ddl_authority_locked" -> IllegalArgumentException("DDL authority cannot be unlocked")
                "legacy_unknown_needs_decision" -> SharedPipelinePersistenceException(
                    "legacy_unknown requires an explicit compatibility decision",
                )
                "stored_authority_unknown" -> SharedPipelinePersistenceException("stored authority is unknown")
                else -> IllegalStateException("authority commit check refused: $code")
            }
        }

        private fun validateContextShape(context: AuthoringContext) {
            require(context.derivationKind in DERIVATION_KINDS) { "unknown derivation kind" }
            val legacy = !context.parentLegacyHistoryId.isNullOrEmpty()
            val variation = !context.parentVariationId.isNullOrEmpty()
            val valid = when (context.derivationKind) {
                "new" -> !legacy && !variation
                "legacy_ddl_fork", "legacy_description_fork" -> legacy && !variation
                "description_fork", "variation_ddl_fork" -> !legacy && variation
                else -> false
            }
            require(valid) { "derivation kind does not match its parent" }
        }

        private fun canonicalU64(value: String, field: String): BigInteger {
            require(value.isNotEmpty() && value.all { it in '0'..'9' } && (value == "0" || !value.startsWith('0'))) {
                "$field must be a canonical unsigned decimal string"
            }
            val parsed = value.toBigInteger()
            require(parsed <= U64_MAX) { "$field exceeds u64" }
            return parsed
        }

        private fun requireNextRevision(expected: String, next: String, field: String) {
            val before = canonicalU64(expected, "expected $field")
            val after = canonicalU64(next, "next $field")
            require(before < U64_MAX && after == before + BigInteger.ONE) {
                "next $field must increment expected $field"
            }
        }

        private fun requireDigest(value: String) {
            require(value.length == 64 && value.all { it in '0'..'9' || it in 'a'..'f' }) {
                "digest must be lowercase sha256"
            }
        }

        private fun committedResult(commit: Commit): String = LineagePlanner.canonicalJson(
            linkedMapOf(
                "tag" to "visible_normalized_ddl_committed",
                "identity" to linkedMapOf(
                    "action_id" to commit.actionId,
                    "attempt" to commit.attempt,
                    "request_digest" to commit.requestDigest,
                ),
                "ddl_digest" to commit.ddlDigest,
                "revision" to commit.nextRevision,
                "authority_digest" to commit.authorityDigest,
            ),
        )

        private fun failedResult(commit: Commit, actualRevision: String?): String = LineagePlanner.canonicalJson(
            linkedMapOf(
                "tag" to "host_commit_failed",
                "identity" to linkedMapOf(
                    "action_id" to commit.actionId,
                    "attempt" to commit.attempt,
                    "request_digest" to commit.requestDigest,
                ),
                "actual_revision" to actualRevision,
            ),
        )

        private fun AuthoringContext.fingerprint(): String = LineagePlanner.canonicalJson(
            linkedMapOf(
                "description" to description,
                "derivation_kind" to derivationKind,
                "parent_legacy_history_id" to parentLegacyHistoryId,
                "parent_variation_id" to parentVariationId,
            ),
        ).sha256()

        private fun VariationAuthorityEntity.context() = AuthoringContext(
            description = description,
            derivationKind = derivationKind,
            parentLegacyHistoryId = parentLegacyHistoryId,
            parentVariationId = parentVariationId,
        )

        private fun JSONObject.keySet(): Set<String> = keys().asSequence().toSet()

        private fun JSONObject.objectField(name: String): JSONObject = opt(name) as? JSONObject
            ?: throw SharedPipelinePersistenceException("$name must be an object")

        private fun JSONObject.stringField(name: String): String = opt(name) as? String
            ?: throw SharedPipelinePersistenceException("$name must be text")

        private fun String.sha256(): String = sha256(toByteArray(Charsets.UTF_8))

        private fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256")
            .digest(bytes)
            .joinToString("") { "%02x".format(it) }

    }
}
