package app.inku.mobile.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import app.inku.mobile.data.lineage.DescriptionLock

@Dao
interface SharedPipelineDao {
    @Query("SELECT * FROM variation_authority WHERE owner_id = :ownerId")
    suspend fun authorities(ownerId: String): List<VariationAuthorityEntity>

    @Query("SELECT COUNT(*) FROM variation_authority WHERE owner_id = :ownerId AND parent_variation_id = :variationId")
    suspend fun countChildren(ownerId: String, variationId: String): Int

    @Query("SELECT COUNT(*) FROM pipeline_history_links l INNER JOIN history_items h ON h.id = l.history_id WHERE l.owner_id = :ownerId AND l.variation_id = :variationId AND (:excludedHistoryId IS NULL OR l.history_id != :excludedHistoryId)")
    suspend fun countLinksExcept(ownerId: String, variationId: String, excludedHistoryId: String?): Int

    @Query("SELECT COUNT(*) FROM pipeline_history_links l INNER JOIN history_items h ON h.id = l.history_id WHERE l.owner_id = :ownerId AND l.variation_id = :variationId AND l.history_id != :excludedHistoryId")
    suspend fun countLiveLinksExcept(ownerId: String, variationId: String, excludedHistoryId: String): Int

    @Query("SELECT COUNT(*) FROM pipeline_candidate_executions WHERE owner_id = :ownerId AND variation_id = :variationId AND updated_at >= :before")
    suspend fun countExecutionsAtOrAfter(ownerId: String, variationId: String, before: Long): Int

    @Query("SELECT COUNT(*) FROM pipeline_candidate_executions WHERE owner_id = :ownerId AND variation_id = :variationId AND execution_id = :executionId")
    suspend fun countExecution(ownerId: String, variationId: String, executionId: String): Int

    @Query("DELETE FROM variation_authority WHERE owner_id = :ownerId AND variation_id = :variationId")
    suspend fun deleteAuthority(ownerId: String, variationId: String): Int

    @Query("DELETE FROM variation_authority_actions WHERE owner_id = :ownerId AND variation_id = :variationId")
    suspend fun deleteActionsForVariation(ownerId: String, variationId: String)

    @Query("DELETE FROM pipeline_candidate_executions WHERE owner_id = :ownerId AND variation_id = :variationId")
    suspend fun deleteExecutionsForVariation(ownerId: String, variationId: String)
    @Query("SELECT * FROM variation_authority WHERE owner_id = :ownerId AND variation_id = :variationId")
    suspend fun getAuthority(ownerId: String, variationId: String): VariationAuthorityEntity?

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertAuthority(entity: VariationAuthorityEntity)

    @Query(
        """
        UPDATE variation_authority SET
            protocol_version = :protocolVersion,
            revision = :nextRevision,
            authority = :authority,
            source = :source,
            document_json = :documentJson,
            ddl_digest = :ddlDigest,
            authority_digest = :authorityDigest,
            description = :description,
            updated_at = :updatedAt
        WHERE owner_id = :ownerId
          AND variation_id = :variationId
          AND revision = :expectedRevision
        """,
    )
    suspend fun updateAuthorityCas(
        ownerId: String,
        variationId: String,
        expectedRevision: String,
        protocolVersion: String,
        nextRevision: String,
        authority: String,
        source: String,
        documentJson: String,
        ddlDigest: String,
        authorityDigest: String,
        description: String,
        updatedAt: Long,
    ): Int

    @Query("SELECT * FROM variation_authority_actions WHERE owner_id = :ownerId AND action_id = :actionId")
    suspend fun getAction(ownerId: String, actionId: String): VariationAuthorityActionEntity?

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertAction(entity: VariationAuthorityActionEntity)

    @Query(
        """
        SELECT action_id FROM variation_authority_actions
        WHERE owner_id = :ownerId
          AND variation_id = :variationId
          AND revision = :revision
          AND ddl_digest = :ddlDigest
        LIMIT 1
        """,
    )
    suspend fun findCommittedAction(
        ownerId: String,
        variationId: String,
        revision: String,
        ddlDigest: String,
    ): String?

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertExecution(entity: PipelineExecutionEntity)

    @Query("SELECT owner_id, execution_id, variation_id, sequence, X'' AS state_bytes, state_digest, created_at, updated_at FROM pipeline_candidate_executions WHERE owner_id = :ownerId AND execution_id = :executionId")
    suspend fun getExecution(ownerId: String, executionId: String): PipelineExecutionEntity?

    @Query(
        """
        SELECT owner_id, execution_id, variation_id, sequence, X'' AS state_bytes, state_digest, created_at, updated_at FROM pipeline_candidate_executions
        WHERE owner_id = :ownerId AND variation_id = :variationId
        ORDER BY updated_at DESC, execution_id DESC
        LIMIT 1
        """,
    )
    suspend fun getLatestExecution(ownerId: String, variationId: String): PipelineExecutionEntity?

    @Query(
        """
        SELECT owner_id, execution_id, variation_id, sequence, X'' AS state_bytes, state_digest, created_at, updated_at FROM pipeline_candidate_executions
        WHERE owner_id = :ownerId
        ORDER BY updated_at DESC, created_at DESC
        LIMIT 1
        """,
    )
    suspend fun latestExecution(ownerId: String): PipelineExecutionEntity?

    /** Every execution of the owner, newest first, and whether it was written before [before]. */
    @Query("SELECT execution_id AS executionId, updated_at < :before AS writtenBefore FROM pipeline_candidate_executions WHERE owner_id = :ownerId ORDER BY updated_at DESC, created_at DESC")
    suspend fun executionsNewestFirst(ownerId: String, before: Long): List<StoredExecutionAge>

    @Query("DELETE FROM pipeline_candidate_executions WHERE owner_id = :ownerId AND execution_id = :executionId")
    suspend fun deleteExecution(ownerId: String, executionId: String)

    @Query(EXECUTION_STATE_CHUNK_SQL)
    suspend fun executionStateChunk(offset: Int, length: Int, ownerId: String, executionId: String, digest: String): ByteArray?

    @Query(
        """
        UPDATE pipeline_candidate_executions SET
            sequence = :nextSequence,
            state_bytes = :stateBytes,
            state_digest = :stateDigest,
            updated_at = :updatedAt
        WHERE owner_id = :ownerId
          AND execution_id = :executionId
          AND sequence = :expectedSequence
        """,
    )
    suspend fun updateExecutionCas(
        ownerId: String,
        executionId: String,
        expectedSequence: String,
        nextSequence: String,
        stateBytes: ByteArray,
        stateDigest: String,
        updatedAt: Long,
    ): Int

    @Query(EXECUTION_HOST_STATE_CAS_SQL)
    suspend fun updateExecutionHostState(ownerId: String, executionId: String, sequence: String,
        expectedDigest: String, stateBytes: ByteArray, stateDigest: String, updatedAt: Long): Int

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertHistoryLink(entity: PipelineHistoryLinkEntity)

    @Query("SELECT * FROM pipeline_history_links WHERE owner_id = :ownerId AND history_id = :historyId")
    suspend fun getHistoryLink(ownerId: String, historyId: String): PipelineHistoryLinkEntity?

    @Query("SELECT * FROM pipeline_history_links WHERE history_id = :historyId LIMIT 1")
    suspend fun getAnyHistoryLink(historyId: String): PipelineHistoryLinkEntity?

    // The authority each saved work's variation holds now, for the description lock.
    @Query(
        "SELECT owner_id AS ownerId, history_id AS historyId, variation_id AS variationId, fork_context_bytes AS context " +
            "FROM pipeline_history_links WHERE history_id IN (:historyIds)",
    )
    suspend fun lockHistoryLinks(historyIds: Collection<String>): List<DescriptionLock.HistoryLink>

    @Query(
        "SELECT owner_id AS ownerId, variation_id AS variationId, authority " +
            "FROM variation_authority WHERE variation_id IN (:variationIds)",
    )
    suspend fun lockAuthorities(variationIds: Collection<String>): List<DescriptionLock.Authority>
}
