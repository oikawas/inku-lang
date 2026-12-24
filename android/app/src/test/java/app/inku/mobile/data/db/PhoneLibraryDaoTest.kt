package app.inku.mobile.data.db

import android.database.Cursor
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The phone library's production SQL on the production schema, in a host SQLite. */
internal class PhoneLibraryRows(private val host: HostSqlite) : PhoneLibraryDao {
    init {
        host.createSchema(InkuDatabase.SCHEMA_VERSION)
    }

    /** [root] is the first work's id for a child; its node hangs from the root's (Swift `LibrarySeriesTests`). */
    fun save(id: String, at: Long, root: String? = null, starred: Boolean = false, trashed: Boolean = false, hidden: Boolean = false,
        source: String? = null, input: String = "Work $id", ddl: String? = null) {
        host.db.execSQL("INSERT INTO history_items (id,created_at,updated_at,original_input,source_text,normalized_ddl,render_hash_short,starred,trashed,lineage_node_id) " +
            "VALUES (?,?,?,?,?,?,?,?,?,?)", arrayOf<Any?>(id, at, at, input, source, ddl, "short", if (starred) 1 else 0, if (trashed) 1 else 0, "node-$id"))
        host.db.execSQL("INSERT INTO lineage_nodes (id,history_id,state,at,root_node_id) VALUES (?,?,?,?,?)",
            arrayOf<Any?>("node-$id", id, if (hidden) "lineage_only" else "active", at, "node-" + (root ?: id)))
        if (root != null) host.db.execSQL("INSERT INTO lineage_edges (id,parent_node_id,child_node_id,derivation_kind,metadata_json,at) VALUES (?,?,?,?,?,?)",
            arrayOf<Any?>("edge-$id", "node-$root", "node-$id", "tool_change", "{\"mode\":\"$id\"}", at))
    }

    /** a: a1 (1), a2 (5, starred), a3 (9); b: b1 (7); c: c1 (3), c2 (4, in the trash); d: d1 (8, in the trash). */
    fun fixture() = apply {
        save("a1", 1)
        save("c1", 3)
        save("c2", 4, root = "c1", trashed = true)
        save("a2", 5, root = "a1", starred = true)
        save("b1", 7)
        save("d1", 8, trashed = true)
        save("a3", 9, root = "a1")
    }

    fun execute(sql: String) = host.db.execSQL(sql)

    /** Room's named parameters, a list among them, as SQLite's positional ones. */
    private fun bound(sql: String, values: Map<String, Any?>): Pair<String, Array<Any?>> {
        val args = mutableListOf<Any?>()
        val text = Regex(":(\\w+)").replace(sql) { name ->
            val value = values.getValue(name.groupValues[1])
            val all = if (value is List<*>) value else listOf(value)
            args.addAll(all.map { if (it is Boolean) (if (it) 1 else 0) else it })
            all.joinToString(",") { "?" }
        }
        return text to args.toTypedArray()
    }

    private fun <T> read(sql: String, vararg values: Pair<String, Any?>, row: (Cursor) -> T): List<T> {
        val (text, args) = bound(sql, values.toMap())
        val cursor = host.db.query(text, args)
        return buildList { while (cursor.moveToNext()) add(row(cursor)) }
    }

    private fun write(sql: String, vararg values: Pair<String, Any?>): Int {
        val (text, args) = bound(sql, values.toMap())
        host.db.execSQL(text, args)
        return read("SELECT changes()") { it.getInt(0) }.single()
    }

    fun summaries(trashed: Boolean = false): List<HistoryListItem> =
        read(if (trashed) TRASHED_SUMMARIES else ACTIVE_SUMMARIES, "limit" to Int.MAX_VALUE, "offset" to 0) { row ->
            fun text(name: String) = row.getColumnIndexOrThrow(name).let { if (row.isNull(it)) null else row.getString(it) }
            fun number(name: String) = row.getLong(row.getColumnIndexOrThrow(name))
            HistoryListItem(
                id = text("id")!!, createdAt = number("created_at"), updatedAt = number("updated_at"), originalInput = text("original_input")!!,
                normalizedDdl = text("normalized_ddl"), stage1Model = text("stage1_model"), stage2Model = text("stage2_model"),
                renderHash = text("render_hash"), renderHashShort = text("render_hash_short")!!, colorCatalogId = text("color_catalog_id"),
                canvasAspect = text("canvas_aspect"), starred = number("starred") == 1L, trashed = number("trashed") == 1L,
                thumbnailPath = text("thumbnail_path"), thumbnailWidth = null, thumbnailHeight = null,
                forRevision = number("for_revision") == 1L, seriesKey = text("series_key")!!, lineageNodeId = text("lineage_node_id"),
                sourceText = text("source_text"),
            )
        }

    override suspend fun hasListedWorks() = read(HAS_LISTED_WORKS) { it.getInt(0) == 1 }.single()
    override suspend fun activeSeriesKeyOf(id: String) = read(ACTIVE_SERIES_KEY_OF, "id" to id) { it.getString(0) }.singleOrNull()
    override suspend fun listedSeriesWorkIds(key: String) = read(LISTED_SERIES_WORK_IDS, "key" to key) { it.getString(0) }
    override suspend fun seriesEdges(nodeIds: List<String>) = read(SERIES_EDGES, "nodeIds" to nodeIds) {
        PhoneSeriesEdge(it.getString(0), if (it.isNull(1)) null else it.getString(1), it.getString(2), it.getString(3))
    }
    override suspend fun setAllTrashed(ids: List<String>, trashed: Boolean, at: Long) = write(SET_ALL_TRASHED, "ids" to ids, "trashed" to trashed, "at" to at)
    override suspend fun trashedWorkIds() = read(TRASHED_WORK_IDS) { it.getString(0) }
    override suspend fun listedWorkIds() = read(LISTED_WORK_IDS) { it.getString(0) }
    override suspend fun restoreAllTrashed(at: Long) = write(RESTORE_ALL_TRASHED, "at" to at)
}

/** The examples of Swift `LibrarySeriesTests`, on the DAO's own SQL. */
class PhoneLibraryDaoTest {
    private fun withRows(block: suspend (PhoneLibraryRows) -> Unit) = HostSqlite().use { host -> runBlocking { block(PhoneLibraryRows(host)) } }

    @Test
    fun aSummaryNamesItsSeriesAndLeavesOutTheTrashAndTheLineagesOwnWorks() = withRows { rows ->
        rows.fixture()
        rows.save("h1", 20, hidden = true)
        val all = rows.summaries()
        assertEquals(listOf("a3", "b1", "a2", "c1", "a1"), all.map { it.id })
        assertEquals(listOf("node-a1", "node-b1", "node-a1", "node-c1", "node-a1"), all.map { it.seriesKey })
        assertEquals("node-a3", all.first().lineageNodeId)
        assertEquals(listOf("d1" to "node-d1", "c2" to "node-c1"), rows.summaries(trashed = true).map { it.id to it.seriesKey })
    }

    @Test
    fun aWorkWithoutANodeOrARecordedRootIsASeriesOfItsOwn() = withRows { rows ->
        rows.fixture()
        rows.execute("UPDATE history_items SET lineage_node_id = NULL WHERE id = 'b1'")
        rows.execute("UPDATE lineage_nodes SET root_node_id = NULL WHERE id = 'node-c1'")
        assertEquals(mapOf("b1" to "b1", "c1" to "node-c1"), rows.summaries().associate { it.id to it.seriesKey }.filterKeys { it in setOf("b1", "c1") })
        assertEquals("b1", rows.activeSeriesKeyOf("b1"))
        assertEquals(listOf("b1"), rows.listedSeriesWorkIds("b1"))
        assertEquals(listOf("c1"), rows.listedSeriesWorkIds("node-c1"))
    }

    @Test
    fun aSeriesListsItsFirstWorkThenTheOldestFirst() = withRows { rows ->
        rows.fixture()
        assertEquals(listOf("a1", "a2", "a3"), rows.listedSeriesWorkIds("node-a1"))
        assertNull("in the trash", rows.activeSeriesKeyOf("c2"))
        assertNull(rows.activeSeriesKeyOf("missing"))
        rows.save("p", 50)
        rows.save("q", 40, root = "p")
        assertEquals("an imported first work still leads", listOf("p", "q"), rows.listedSeriesWorkIds("node-p"))
    }

    @Test
    fun anEdgeNamesTheParentsWorkUntilItIsDeletedForGood() = withRows { rows ->
        rows.fixture()
        rows.execute("UPDATE history_items SET trashed = 1 WHERE id = 'a1'")
        assertEquals(listOf(PhoneSeriesEdge("node-a2", "a1", "tool_change", "{\"mode\":\"a2\"}")), rows.seriesEdges(listOf("node-a1", "node-a2")))
        rows.execute("UPDATE lineage_nodes SET history_id = NULL, state = 'tombstone' WHERE id = 'node-a1'")
        assertNull(rows.seriesEdges(listOf("node-a2")).single().parentId)
    }

    @Test
    fun trashingASeriesNamesOnlyWhatItMoved() = withRows { rows ->
        rows.fixture()
        rows.save("a4", 10, root = "a1", hidden = true)
        rows.setAllTrashed(listOf("a2"), true, 100)
        assertEquals(listOf("a1", "a3"), rows.trashSeries("node-a1", 200))
        assertEquals(emptyList<String>(), rows.trashSeries("node-a1", 300))
        rows.restoreTrashed(listOf("a1", "a3"), 400)
        assertEquals(setOf("a2", "c2", "d1"), rows.summaries(trashed = true).map { it.id }.toSet())
        assertEquals(400L, rows.summaries().single { it.id == "a1" }.updatedAt)
    }

    @Test
    fun trashingAWorkNamesTheNewestLeftInItsSeries() = withRows { rows ->
        rows.fixture()
        assertEquals(PhoneTrashedWork("node-a1", "a2"), rows.trashWork("a3", 1))
        assertNull("it is there already", rows.trashWork("a3", 1))
        assertEquals(PhoneTrashedWork("node-b1", null), rows.trashWork("b1", 1))
    }

    @Test
    fun restoringAllEmptiesTheTrashAndTheLibraryKnowsWhetherItHasWorks() = withRows { rows ->
        assertFalse(rows.hasListedWorks())
        rows.save("d1", 8, trashed = true)
        rows.save("h1", 9, hidden = true)
        assertFalse(rows.hasListedWorks())
        assertEquals(1, rows.restoreAllTrashed(10))
        assertTrue(rows.hasListedWorks())
        assertEquals(emptyList<String>(), rows.summaries(trashed = true).map { it.id })
    }

    /** Swift `history_visibility = 'normal'`: the trash neither counts nor moves a work only the lineage keeps. */
    @Test
    fun theTrashLeavesTheLineagesOwnWorksAlone() = withRows { rows ->
        rows.fixture()
        rows.save("h1", 10, trashed = true, hidden = true)
        assertEquals(setOf("c2", "d1", "h1"), rows.summaries(trashed = true).map { it.id }.toSet())
        assertEquals(listOf("d1", "c2"), rows.trashedWorkIds())
        assertEquals(2, rows.restoreAllTrashed(20))
        assertEquals(emptyList<String>(), rows.trashedWorkIds())
        assertEquals(listOf("h1"), rows.summaries(trashed = true).map { it.id })
    }

    @Test
    fun aPackOfEverythingHoldsTheListedWorksTheOldestFirst() = withRows { rows ->
        rows.fixture()
        rows.save("h1", 2, hidden = true)
        rows.save("b0", 7)
        assertEquals(listOf("a1", "c1", "a2", "b0", "b1", "a3"), rows.listedWorkIds())
    }
}
