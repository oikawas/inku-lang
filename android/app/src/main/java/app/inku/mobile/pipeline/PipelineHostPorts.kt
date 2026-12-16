package app.inku.mobile.pipeline

/** Host provenance needed by the atomic visible-DDL commit. */
data class AuthoringContext(
    val description: String,
    val derivationKind: String = "new",
    val parentLegacyHistoryId: String? = null,
    val parentVariationId: String? = null,
)

/** Room-owned implementation of the core-requested authority transition. */
interface PipelineCommitStore {
    suspend fun commit(
        ownerId: String,
        actionJson: String,
        createIfMissing: Boolean,
        context: AuthoringContext,
    ): String
}

/** Opaque durable execution storage. Only the host decodes [stateBytes]. */
interface PipelineExecutionStore {
    suspend fun create(
        ownerId: String,
        executionId: String,
        variationId: String,
        sequence: String,
        stateBytes: ByteArray,
    )

    suspend fun compareAndSet(
        ownerId: String,
        executionId: String,
        expectedSequence: String,
        nextSequence: String,
        stateBytes: ByteArray,
    ): Boolean

    /** The first migration send owns the parent marker and the execution in one transaction. */
    suspend fun claimMigrationSend(ownerId: String, executionId: String, sequence: String,
        expectedState: ByteArray, nextState: ByteArray, parentId: String): Boolean =
        throw PipelineHostException("migration_claim_failed")

    /** Update host-only facts without advancing the core's sequence. */
    suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String,
        expectedState: ByteArray, nextState: ByteArray): Boolean {
        // An implementation without atomic same-sequence CAS must not send.
        return false
    }

    suspend fun load(ownerId: String, executionId: String): ByteArray?
}
