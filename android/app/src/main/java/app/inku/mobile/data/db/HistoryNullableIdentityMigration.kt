package app.inku.mobile.data.db

import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase

object HistoryNullableIdentityMigration : Migration(16, 17) {
    val STATEMENTS: List<String> = listOf(
        "CREATE TABLE IF NOT EXISTS `history_items_v17` (`id` TEXT NOT NULL, `created_at` INTEGER NOT NULL, `updated_at` INTEGER NOT NULL, `original_input` TEXT NOT NULL, `normalized_ddl` TEXT, `stage1_model` TEXT, `stage2_model` TEXT, `render_hash` TEXT, `render_hash_short` TEXT NOT NULL, `color_catalog_id` TEXT, `catalog_mode` TEXT, `canvas_aspect` TEXT, `starred` INTEGER NOT NULL, `trashed` INTEGER NOT NULL, `elapsed_ms` INTEGER, `token_metadata_json` TEXT, `thumbnail_path` TEXT, `thumbnail_width` INTEGER, `thumbnail_height` INTEGER, `render_wild` INTEGER, `lineage_node_id` TEXT, `render_seed` TEXT, `composition_seed` TEXT, `interpretation_seed` TEXT, `variation_amplitude` TEXT, `variation_seed` TEXT, `seed_text` TEXT, `instruction_lang_requested` TEXT, `instruction_lang_resolved` TEXT, `source_text` TEXT, `sketch_text` TEXT, `sketch_grain` TEXT, `sketch_state` TEXT, `ddl_source_origin` TEXT, `draw_route` TEXT, `sketch_requested` INTEGER, `composition_requested` INTEGER, PRIMARY KEY(`id`))",
        "INSERT INTO `history_items_v17` (`id`, `created_at`, `updated_at`, `original_input`, `normalized_ddl`, `stage1_model`, `stage2_model`, `render_hash`, `render_hash_short`, `color_catalog_id`, `catalog_mode`, `canvas_aspect`, `starred`, `trashed`, `elapsed_ms`, `token_metadata_json`, `thumbnail_path`, `thumbnail_width`, `thumbnail_height`, `render_wild`, `lineage_node_id`, `render_seed`, `composition_seed`, `interpretation_seed`, `variation_amplitude`, `variation_seed`, `seed_text`, `instruction_lang_requested`, `instruction_lang_resolved`, `source_text`, `sketch_text`, `sketch_grain`, `sketch_state`, `ddl_source_origin`, `draw_route`, `sketch_requested`, `composition_requested`) SELECT `id`, `created_at`, `updated_at`, `original_input`, `normalized_ddl`, `stage1_model`, `stage2_model`, `render_hash`, `render_hash_short`, `color_catalog_id`, `catalog_mode`, `canvas_aspect`, `starred`, `trashed`, `elapsed_ms`, `token_metadata_json`, `thumbnail_path`, `thumbnail_width`, `thumbnail_height`, `render_wild`, `lineage_node_id`, `render_seed`, `composition_seed`, `interpretation_seed`, `variation_amplitude`, `variation_seed`, `seed_text`, `instruction_lang_requested`, `instruction_lang_resolved`, `source_text`, `sketch_text`, `sketch_grain`, `sketch_state`, `ddl_source_origin`, `draw_route`, `sketch_requested`, `composition_requested` FROM `history_items`",
        "DROP TABLE `history_items`",
        "ALTER TABLE `history_items_v17` RENAME TO `history_items`",
        "CREATE INDEX IF NOT EXISTS `index_history_items_created_at` ON `history_items` (`created_at`)",
        "CREATE INDEX IF NOT EXISTS `index_history_items_trashed_created_at` ON `history_items` (`trashed`, `created_at`)",
        "CREATE INDEX IF NOT EXISTS `index_history_items_starred_trashed_created_at` ON `history_items` (`starred`, `trashed`, `created_at`)",
        "CREATE UNIQUE INDEX IF NOT EXISTS `index_history_items_lineage_node_id` ON `history_items` (`lineage_node_id`)",
        "CREATE INDEX IF NOT EXISTS `index_history_items_thumbnail_path` ON `history_items` (`thumbnail_path`)",
    )

    override fun migrate(db: SupportSQLiteDatabase) {
        STATEMENTS.forEach(db::execSQL)
    }
}
