package app.inku.mobile.data.db

import androidx.room.ColumnInfo

/**
 * What the library's composition columns read of one work in a single query,
 * the facts `InkuRepository.compositionRecordOf` reads one work at a time:
 * the lineage node it starts from, whether it is in the trash, its DDL (the
 * core's `walk` compares it on a `replay` edge), and the
 * `description_ddl.composition` object of the saved context its owner keeps
 * (`pipeline_history_links.fork_context_bytes`, text JSON; null when there is
 * no such object). The context's definitions are the only part stored apart,
 * so the record is read in place, as [DescriptionGroupFacts] reads `image_ddl`.
 */
data class CompositionHistoryFacts(
    val id: String,
    @ColumnInfo(name = "lineage_node_id") val lineageNodeId: String?,
    val trashed: Boolean,
    @ColumnInfo(name = "normalized_ddl") val normalizedDdl: String?,
    @ColumnInfo(name = "composition_json") val compositionJson: String?,
)
