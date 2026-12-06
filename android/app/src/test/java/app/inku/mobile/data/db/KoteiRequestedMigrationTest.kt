package app.inku.mobile.data.db

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Schema 19 -> 20 (P9, 2026-12-06) adds the nullable `kotei_requested` and
 * changes nothing else: every row keeps its values, the new column is NULL
 * (no backfill), and the table is the one Room creates for schema 20.
 */
class KoteiRequestedMigrationTest {
    @Test
    fun theColumnIsAddedNullAndEveryOtherValueIsKept() {
        HostSqlite().use { host ->
            val entities = host.createSchema(19)
            val history = entities.single { it.getString("tableName") == "history_items" }
            val fields = history.getJSONArray("fields")
            val before = (0 until 2).map { work ->
                val row: Map<String, Any?> = (0 until fields.length()).associate { index ->
                    val field = fields.getJSONObject(index)
                    val name = field.getString("columnName")
                    val value: Any? = when (name) {
                        "id" -> "work-$work"
                        "lineage_node_id" -> "node-$work"
                        "starred", "trashed", "sketch_requested", "composition_requested", "render_wild" -> work % 2
                        else -> if (field.getString("affinity") == "INTEGER") 100 + index else "$work:$name"
                    }
                    name to value
                }
                host.db.execSQL(
                    "INSERT INTO history_items (${row.keys.joinToString(",")}) VALUES (${row.keys.joinToString(",") { "?" }})",
                    row.values.toTypedArray(),
                )
                row
            }

            host.db.beginTransaction()
            try {
                InkuDatabase.MIGRATION_19_20.migrate(host.db)
                host.db.setTransactionSuccessful()
            } finally { host.db.endTransaction() }

            for (old in before) {
                val actual = host.request("SELECT * FROM history_items WHERE id = ?", arrayOf<Any?>(old["id"]))
                val keys = actual.getJSONArray("columns")
                val values = actual.getJSONArray("rows").getJSONArray(0)
                val kept: Map<String, Any?> = (0 until keys.length()).associate { keys.getString(it) to values.get(it) }
                assertEquals(JSONObject.NULL, kept["kotei_requested"])
                assertEquals(old, kept - "kotei_requested")
            }

            HostSqlite().use { fresh ->
                fresh.createSchema(20)
                fun columns(sqlite: HostSqlite): String = sqlite.rows("PRAGMA table_info(history_items)")
                assertEquals(columns(fresh), columns(host))
                assertTrue(columns(fresh).contains("\"kotei_requested\",\"INTEGER\""))
            }
        }
    }
}
