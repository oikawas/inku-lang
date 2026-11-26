package app.inku.mobile.data.db

import org.junit.Assert.*
import org.junit.Test

class HistoryNullableIdentityMigrationTest {
    @Test fun migrationKeepsRowsAndIndexesAndAllowsNullIdentity() {
        HostSqlite().use { host ->
            val entities = host.createSchema(16)
            val fields = entities.single { it.getString("tableName") == "history_items" }.getJSONArray("fields")
            val row: Map<String, Any?> = (0 until fields.length()).associate { index ->
                val field = fields.getJSONObject(index)
                val name = field.getString("columnName")
                name to when (name) {
                    "id" -> "work"
                    "lineage_node_id" -> "node"
                    else -> if (field.getString("affinity") == "INTEGER") 12 else "value-$name"
                }
            }
            host.db.execSQL("INSERT INTO history_items (${row.keys.joinToString(",")}) VALUES (${row.keys.joinToString(",") { "?" }})", row.values.toTypedArray())
            val before = host.rows("SELECT * FROM history_items")
            val indexes = host.rows("SELECT name, sql FROM sqlite_master WHERE type = 'index' AND tbl_name = 'history_items' AND sql IS NOT NULL ORDER BY name")
            host.db.beginTransaction()
            try {
                HistoryNullableIdentityMigration.migrate(host.db)
                host.db.setTransactionSuccessful()
            } finally { host.db.endTransaction() }
            assertEquals(before, host.rows("SELECT * FROM history_items"))
            assertEquals(indexes, host.rows("SELECT name, sql FROM sqlite_master WHERE type = 'index' AND tbl_name = 'history_items' AND sql IS NOT NULL ORDER BY name"))
            host.db.execSQL("UPDATE history_items SET render_hash = NULL, color_catalog_id = NULL, canvas_aspect = NULL")
            assertEquals("[[null,null,null]]", host.rows("SELECT render_hash,color_catalog_id,canvas_aspect FROM history_items"))
            assertEquals("[[\"ok\"]]", host.rows("PRAGMA integrity_check"))
        }
    }
}
