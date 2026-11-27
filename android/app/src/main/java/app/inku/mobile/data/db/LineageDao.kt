package app.inku.mobile.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import app.inku.mobile.data.lineage.DescriptionLock

@Dao
interface LineageDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertNode(node: LineageNodeEntity)

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertEdge(edge: LineageEdgeEntity)

    @Query("SELECT * FROM lineage_nodes WHERE id = :id")
    suspend fun getNodeById(id: String): LineageNodeEntity?

    @Query("SELECT * FROM lineage_nodes WHERE history_id = :historyId")
    suspend fun getNodeByHistoryId(historyId: String): LineageNodeEntity?

    @Query("SELECT id FROM lineage_nodes WHERE root_node_id = :rootId OR id = :rootId ORDER BY id")
    suspend fun getNodeIdsByRootId(rootId: String): List<String>

    @Query(
        "SELECT edge.* FROM lineage_edges AS edge JOIN lineage_nodes AS node ON node.id = edge.child_node_id " +
            "WHERE node.root_node_id = :rootId OR node.id = :rootId",
    )
    suspend fun getEdgesByRootId(rootId: String): List<LineageEdgeEntity>

    @Query("SELECT * FROM lineage_edges WHERE child_node_id = :childId")
    suspend fun getEdgeByChildId(childId: String): LineageEdgeEntity?

    @Query("SELECT * FROM lineage_edges WHERE parent_node_id = :parentId")
    suspend fun getEdgesByParentId(parentId: String): List<LineageEdgeEntity>

    /**
     * What a permanently deleted work's node becomes: it keeps its place and
     * its edges, and loses the work (`HistoryPermanentDeleteWriter`, server
     * `persistence/history.py`).
     */
    @Query(
        "UPDATE lineage_nodes SET state = 'tombstone', history_id = NULL, description_hash = NULL, " +
            "render_hash = NULL, deleted_at = :deletedAt WHERE id = :nodeId",
    )
    suspend fun tombstoneNode(nodeId: String, deletedAt: Long)

    /** The server empties the metadata of every edge touching a tombstoned node. */
    @Query("UPDATE lineage_edges SET metadata_json = '{}' WHERE parent_node_id = :nodeId OR child_node_id = :nodeId")
    suspend fun clearEdgeMetadataTouching(nodeId: String)

    // The three below gather the rows `LineageGraph.build` is handed. They only
    // fetch: which of the rows become the graph, and in which order, is decided
    // there, so that the same judgment answers for the device and for the baked
    // expectations.

    @Query("SELECT * FROM lineage_nodes WHERE id IN (:ids)")
    suspend fun getNodesByIds(ids: Collection<String>): List<LineageNodeEntity>

    @Query("SELECT * FROM lineage_edges WHERE child_node_id IN (:childIds)")
    suspend fun getEdgesByChildIds(childIds: Collection<String>): List<LineageEdgeEntity>

    @Query("SELECT * FROM lineage_edges WHERE parent_node_id IN (:parentIds)")
    suspend fun getEdgesByParentIds(parentIds: Collection<String>): List<LineageEdgeEntity>

    // What the description lock walks (`DescriptionLock`), without the rows' other columns.
    @Query("SELECT id, history_id AS historyId FROM lineage_nodes WHERE history_id IN (:historyIds)")
    suspend fun lockNodesOfHistories(historyIds: Collection<String>): List<DescriptionLock.Node>

    @Query("SELECT id, history_id AS historyId FROM lineage_nodes WHERE id IN (:nodeIds)")
    suspend fun lockNodesByIds(nodeIds: Collection<String>): List<DescriptionLock.Node>

    @Query(
        "SELECT parent_node_id AS parentNodeId, child_node_id AS childNodeId, derivation_kind AS derivationKind " +
            "FROM lineage_edges WHERE child_node_id IN (:childNodeIds)",
    )
    suspend fun lockEdgesOfChildren(childNodeIds: Collection<String>): List<DescriptionLock.Edge>

    @Query("SELECT history_id AS historyId, root_node_id AS rootNodeId FROM lineage_nodes WHERE history_id IS NOT NULL")
    suspend fun getHistoryRootPairs(): List<HistoryRootPair>
}

data class HistoryRootPair(
    val historyId: String,
    val rootNodeId: String,
)
