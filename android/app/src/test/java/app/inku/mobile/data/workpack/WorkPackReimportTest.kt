package app.inku.mobile.data.workpack

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.HostSqlite
import app.inku.mobile.data.db.InkuDatabase
import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.data.db.LineageNodeEntity
import app.inku.mobile.data.db.PipelineHistoryLinkEntity
import app.inku.mobile.data.db.SavedContextStorage
import app.inku.mobile.data.db.VariationAuthorityEntity
import app.inku.mobile.data.db.DescriptionLockRows
import app.inku.mobile.data.db.deleteWorkInTransaction
import app.inku.mobile.data.lineage.DescriptionLock
import java.io.File
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

/**
 * Importing a pack again after its works were trashed or permanently deleted
 * (2026-12-11), on the production schema in a host SQLite. The deletion, the
 * stored lookup, the stale-link cleanup and the edge metadata restore are the production SQL;
 * the rows are written as Room writes them (REPLACE for nodes, ABORT for links).
 */
class WorkPackReimportTest {
    private val fixtures = File(requireNotNull(System.getProperty("inku.workPackFixtures")))

    /** The refinement fixture with edge metadata a permanent deletion empties. */
    private fun pack(cache: File): WorkPack = fixtures.resolve("workpack-refinement.inkupack").readText()
        .replace("\"metadata_json\":\"{}\"", "\"metadata_json\":\"{\\\"note\\\":\\\"kept\\\"}\"")
        .byteInputStream().use { WorkPackReader.read(it, cache) }

    private class Store(val host: HostSqlite) : WorkPackSink {
        val db = host.db
        override suspend fun discardStaleLinks(historyIds: List<String>) =
            SavedContextStorage.deleteHistoryLinks(db, historyIds)
        override suspend fun history(item: HistoryItemEntity) {
            db.execSQL("INSERT INTO history_items (id,created_at,updated_at,original_input,render_hash_short,starred,trashed,lineage_node_id) VALUES (?,?,?,?,?,?,?,?)",
                arrayOf<Any?>(item.id, item.createdAt, item.updatedAt, item.originalInput, item.renderHashShort, if (item.starred) 1 else 0,
                    if (item.trashed) 1 else 0, item.lineageNodeId))
            db.execSQL("INSERT INTO history_payloads (id,score_json,display_svg,render_metadata_json) VALUES (?,?,?,?)",
                arrayOf<Any?>(item.id, item.scoreJson, item.displaySvg, item.renderMetadataJson))
        }
        override suspend fun authority(item: VariationAuthorityEntity) = Unit
        override suspend fun link(item: PipelineHistoryLinkEntity) {
            val answer = SavedContextStorage.compact(item.forkContextBytes.decodeToString())
            val stored = SavedContextStorage.storageLink(item, answer)
            db.execSQL("INSERT INTO pipeline_history_links VALUES (?,?,?,?,?,?,?)", arrayOf<Any?>(stored.ownerId, stored.historyId,
                stored.variationId, stored.revision, stored.ddlDigest, stored.forkContextBytes, stored.forkContextDigest))
            SavedContextStorage.writeBodies(db, stored.ownerId, stored.historyId, answer.getJSONArray("bodies"))
        }
        override suspend fun node(item: LineageNodeEntity) {
            db.execSQL("INSERT OR REPLACE INTO lineage_nodes (id,history_id,state,description_hash,render_hash,at,deleted_at,root_node_id) VALUES (?,?,?,?,?,?,?,?)",
                arrayOf<Any?>(item.id, item.historyId, item.state, item.descriptionHash, item.renderHash, item.at, item.deletedAt, item.rootNodeId))
        }
        override suspend fun edge(item: LineageEdgeEntity) {
            db.execSQL("INSERT INTO lineage_edges (id,parent_node_id,child_node_id,derivation_kind,metadata_json,at) VALUES (?,?,?,?,?,?)",
                arrayOf<Any?>(item.id, item.parentNodeId, item.childNodeId, item.derivationKind, item.metadataJson, item.at))
        }
        override suspend fun edgeMetadata(parentNodeId: String, childNodeId: String, metadataJson: String) =
            restoreEdgeMetadata(db, parentNodeId, childNodeId, metadataJson)

        fun import(pack: WorkPack): List<HistoryItemEntity> = runBlocking {
            db.beginTransaction()
            try {
                applyWorkPack(pack, pack.planFor(db), this@Store).also { db.setTransactionSuccessful() }
            } finally { db.endTransaction() }
        }

        fun deletePermanently(id: String) {
            db.beginTransaction()
            try {
                assertNotNull(deleteWorkInTransaction(db, id, requireTrashed = false, draftIdle = true, at = 1_800_000_000_000L))
                db.setTransactionSuccessful()
            } finally { db.endTransaction() }
        }

        /** What a build from before the links went with the work left behind. */
        fun deletePermanentlyKeepingLinks(id: String) {
            val link = db.query("SELECT owner_id,variation_id,revision,ddl_digest,fork_context_bytes,fork_context_digest FROM pipeline_history_links WHERE history_id = ?", arrayOf(id)).use {
                it.moveToFirst(); listOf(it.getString(0), it.getString(1), it.getString(2), it.getString(3), it.getBlob(4), it.getString(5))
            }
            val bodies = host.rows("SELECT b.sha256,b.text FROM saved_context_bodies b JOIN saved_context_body_refs r ON r.sha256 = b.sha256 WHERE r.history_id = '$id'")
            deletePermanently(id)
            db.execSQL("INSERT INTO pipeline_history_links (owner_id,variation_id,revision,ddl_digest,fork_context_bytes,fork_context_digest,history_id) VALUES (?,?,?,?,?,?,?)",
                (link + id).toTypedArray<Any?>())
            JSONArray(bodies).let { rows -> (0 until rows.length()).map { rows.getJSONArray(it) } }.forEach { body ->
                db.execSQL("INSERT OR IGNORE INTO saved_context_bodies(sha256,text) VALUES (?,?)", arrayOf<Any?>(body.getString(0), body.getString(1)))
                db.execSQL("INSERT INTO saved_context_body_refs(owner_id,history_id,sha256) VALUES (?,?,?)", arrayOf<Any?>(link[0], id, body.getString(0)))
            }
        }

        fun count(sql: String): Int = JSONArray(host.rows(sql)).getJSONArray(0).getInt(0)
    }

    private fun withStore(block: (Store, WorkPack) -> Unit) {
        val cache = java.nio.file.Files.createTempDirectory("inku-workpack-reimport").toFile()
        try {
            HostSqlite().use { host ->
                host.createSchema(InkuDatabase.SCHEMA_VERSION)
                // Room turns foreign keys on for this schema (the body refs').
                host.db.execSQL("PRAGMA foreign_keys = ON")
                pack(cache).use { block(Store(host), it) }
            }
        } finally { cache.deleteRecursively() }
    }

    @Test fun migrationMarkerTravelsWithTheNewSourceAndSurvivesReimport() {
        for (edition in 1..4) for (place in listOf("corner", "bottom")) withStore { store, _ ->
            val cache = java.nio.file.Files.createTempDirectory("inku-migrated-pack").toFile()
            try {
                val fixture = fixtures.resolve("workpack-refinement.inkupack").readText()
                    .replace("inku.saijiki.v4", "inku.saijiki.v$edition")
                    .replace("place one small blue circle at center.", "Place one blue circle at the $place.")
                WorkPackReader.read(fixture.byteInputStream(), cache).use { pack ->
                    val work = store.import(pack).single { it.id == "work-1" }
                    val source = requireNotNull(work.normalizedDdl)
                    assertTrue(source.contains("\"$place\""))
                    val marker = JSONObject(work.renderMetadataJson).getJSONObject("migration_placement")
                    assertTrue(marker.getBoolean("legacy_redraw"))
                    assertFalse(marker.getBoolean("consumed"))
                    assertEquals(if (place == "corner") "[\"corner\"]" else "[]", marker.getJSONArray("words").toString())
                    store.deletePermanently(work.id)
                    val again = store.import(pack).single()
                    assertEquals(source, again.normalizedDdl)
                    assertEquals(marker.toString(), JSONObject(again.renderMetadataJson).getJSONObject("migration_placement").toString())
                    for (consumed in listOf(false, true)) {
                        val meta = JSONObject(work.renderMetadataJson).put("migration_placement", marker.put("consumed", consumed))
                        val history = workPackHistory(work.copy(renderMetadataJson = meta.toString()), null)
                        val encoded = WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", history))!!
                        val transported = fixture.lineSequence().map { line ->
                            if (line.contains("\"id\":\"work-1\"")) encoded.decodeToString()
                            else line.replace("inku.saijiki.v$edition", "inku.saijiki.v5")
                        }.joinToString("\n")
                        store.deletePermanently(work.id)
                        WorkPackReader.read(transported.byteInputStream(), cache).use { back ->
                            val restored = store.import(back).single()
                            assertEquals(source, restored.normalizedDdl)
                            assertEquals(marker.toString(), JSONObject(restored.renderMetadataJson).getJSONObject("migration_placement").toString())
                        }
                    }
                }
            } finally { cache.deleteRecursively() }
        }
    }

    @Test fun aTrashedWorkIsSkippedAndCountedApart() = withStore { store, pack ->
        assertEquals(3, store.import(pack).size)
        store.db.execSQL("UPDATE history_items SET trashed = 1 WHERE id = 'work-1'")
        val plan = pack.planFor(store.db)
        assertEquals(0, plan.getJSONArray("works").length())
        assertEquals(3, plan.getInt("skipped"))
        assertEquals(1, plan.getInt("skipped_trashed"))
    }

    @Test fun aPermanentlyDeletedWorkComesBackOnItsLiveNode() = withStore { store, pack ->
        assertEquals(3, store.import(pack).size)
        val edgesBefore = store.host.rows("SELECT id,parent_node_id,child_node_id,derivation_kind,at FROM lineage_edges ORDER BY id")
        fun held() = DescriptionLock.lockedHistoryIds(DescriptionLockRows(store.db), listOf("work-0", "work-2"))
        assertEquals("work-2 is drawn from work-1, which was written from an image", setOf("work-2"), held())
        store.deletePermanently("work-1")
        assertEquals("[[\"tombstone\",null]]", store.host.rows("SELECT state,history_id FROM lineage_nodes WHERE id = 'node-1'"))
        assertEquals("""[["edge-1","{}"],["edge-2","{\"description_locked\":true}"]]""", store.host.rows("SELECT id,metadata_json FROM lineage_edges ORDER BY id"))
        assertEquals(setOf("work-2"), held())

        val plan = pack.planFor(store.db)
        assertEquals(listOf("work-1"), plan.getJSONArray("works").strings())
        assertEquals(2, plan.getInt("skipped"))
        assertEquals(0, plan.getInt("skipped_trashed"))
        assertEquals("node-0", plan.getJSONObject("node_roots").getString("node-1"))
        assertEquals(0, plan.getJSONArray("edges").length())
        assertEquals(listOf("edge-1", "edge-2"), plan.getJSONArray("restored_edges").strings().sorted())

        assertEquals(listOf("work-1"), store.import(pack).map { it.id })
        assertEquals("[[\"active\",\"work-1\",null,null,null,1795000000001,\"node-0\"]]",
            store.host.rows("SELECT state,history_id,description_hash,render_hash,deleted_at,at,root_node_id FROM lineage_nodes WHERE id = 'node-1'"))
        assertEquals(1, store.count("SELECT COUNT(*) FROM history_items WHERE id = 'work-1' AND trashed = 0"))
        // The lineage stays as stored; only the metadata the deletion emptied comes back.
        assertEquals(edgesBefore, store.host.rows("SELECT id,parent_node_id,child_node_id,derivation_kind,at FROM lineage_edges ORDER BY id"))
        assertEquals(2, store.count("SELECT COUNT(*) FROM lineage_edges WHERE metadata_json = '{\"note\":\"kept\"}'"))
        assertEquals(setOf("work-2"), held())
        assertEquals(3, store.count("SELECT COUNT(*) FROM lineage_nodes WHERE state = 'active'"))
        assertEquals(3, pack.planFor(store.db).getInt("skipped"))
    }

    /**
     * The fixture links only work-1, and its context compacts to no bodies. Two
     * bodies are added by hand: one work-1 shares with work-0 (given a link of
     * its own), and one that is work-1's alone.
     */
    private fun Store.addBodies(): String {
        val owner = JSONArray(host.rows("SELECT owner_id FROM pipeline_history_links WHERE history_id = 'work-1'")).getJSONArray(0).getString(0)
        db.execSQL("INSERT INTO pipeline_history_links VALUES (?,'work-0','variation-0','1','digest',?,'digest')", arrayOf<Any?>(owner, "{}".encodeToByteArray()))
        db.execSQL("INSERT INTO saved_context_bodies(sha256,text) VALUES ('shared','s'),('mine','m')")
        db.execSQL("INSERT INTO saved_context_body_refs(owner_id,history_id,sha256) VALUES (?,'work-1','shared'),(?,'work-1','mine'),(?,'work-0','shared')",
            arrayOf<Any?>(owner, owner, owner))
        return "work-0"
    }

    @Test fun aWorkWithItsRefinementRecordComesBackAfterAPermanentDeletion() = withStore { store, pack ->
        store.import(pack)
        assertEquals("the fixture links work-1 to its revision", 1,
            store.count("SELECT COUNT(*) FROM pipeline_history_links WHERE history_id = 'work-1'"))
        val other = store.addBodies()
        store.deletePermanently("work-1")
        // The deletion takes the link and its refs, as the server's does; a body goes only with its last ref.
        assertEquals(0, store.count("SELECT COUNT(*) FROM pipeline_history_links WHERE history_id = 'work-1'"))
        assertEquals(0, store.count("SELECT COUNT(*) FROM saved_context_body_refs WHERE history_id = 'work-1'"))
        assertEquals("[[\"$other\",\"shared\"]]", store.host.rows("SELECT history_id,sha256 FROM saved_context_body_refs"))
        assertEquals("[[\"shared\"]]", store.host.rows("SELECT sha256 FROM saved_context_bodies"))

        assertEquals(listOf("work-1"), store.import(pack).map { it.id })
        assertEquals(1, store.count("SELECT COUNT(*) FROM pipeline_history_links WHERE history_id = 'work-1'"))
        assertEquals(3, pack.planFor(store.db).getInt("skipped"))
    }

    @Test fun aLinkLeftByAnEarlierDeletionDoesNotFailTheImport() = withStore { store, pack ->
        store.import(pack)
        val other = store.addBodies()
        val stale = store.host.rows("SELECT * FROM pipeline_history_links WHERE history_id = 'work-1'")
        store.deletePermanentlyKeepingLinks("work-1")
        assertEquals(stale, store.host.rows("SELECT * FROM pipeline_history_links WHERE history_id = 'work-1'"))
        assertEquals(2, store.count("SELECT COUNT(*) FROM saved_context_body_refs WHERE history_id = 'work-1'"))

        assertEquals(listOf("work-1"), store.import(pack).map { it.id })
        assertEquals(1, store.count("SELECT COUNT(*) FROM pipeline_history_links WHERE history_id = 'work-1'"))
        // The leftover refs went with the leftover link; the other work's shared body stays.
        assertEquals("[[\"$other\",\"shared\"]]", store.host.rows("SELECT history_id,sha256 FROM saved_context_body_refs"))
        assertEquals("[[\"shared\"]]", store.host.rows("SELECT sha256 FROM saved_context_bodies"))
        assertEquals("[[\"active\"]]", store.host.rows("SELECT state FROM lineage_nodes WHERE id = 'node-1'"))
    }
}
