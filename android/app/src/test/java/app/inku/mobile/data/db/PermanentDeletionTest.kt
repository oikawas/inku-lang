package app.inku.mobile.data.db

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

/** A permanent deletion and the start after it, on the production schema, SQL and order of calls. */
class PermanentDeletionTest {
    private class Store(val host: HostSqlite) {
        val db = host.db
        init { host.createSchema(InkuDatabase.SCHEMA_VERSION); db.execSQL("PRAGMA foreign_keys = ON") }

        fun <T> write(block: () -> T): T {
            db.beginTransaction()
            return try { block().also { db.setTransactionSuccessful() } } finally { db.endTransaction() }
        }
        fun draft(id: String, revision: String = "1", parent: String? = null, at: Long = OLD) = db.execSQL(
            "INSERT INTO variation_authority VALUES ('o',?,'p',?,'user_authored_ddl','ddl_authoritative','ddl','{\"source\":\"ddl\"}','d','a','words','new',NULL,?,?)",
            arrayOf<Any?>(id, revision, parent, at))
        fun action(id: String, revision: String) = db.execSQL(
            "INSERT INTO variation_authority_actions VALUES ('o',?,?,'r','f','c','d',?,'a',1)", arrayOf<Any?>("$id-$revision", id, revision))
        fun execution(id: String, variation: String, parent: String? = null, at: Long = OLD) = db.execSQL(
            "INSERT INTO pipeline_candidate_executions VALUES ('o',?,?,'3',?,'digest',1,?)", arrayOf<Any?>(id, variation,
                JSONObject().put("context", JSONObject().put("description", "words").put("parent_variation_id", parent)).toString().encodeToByteArray(), at))
        /** A work in the trash with a node, saved from [variation] at [revision]. */
        fun work(id: String, variation: String? = null, revision: String = "1", trashed: Int = 1, thumbnail: String? = null) {
            db.execSQL("INSERT INTO lineage_nodes (id,history_id,state,at,root_node_id) VALUES (?,?,'active',1,?)", arrayOf<Any?>("n-$id", id, "n-$id"))
            db.execSQL("INSERT INTO history_items (id,created_at,updated_at,original_input,render_hash_short,starred,trashed,lineage_node_id,thumbnail_path) VALUES (?,1,1,'words','h',0,?,?,?)",
                arrayOf<Any?>(id, trashed, "n-$id", thumbnail))
            db.execSQL("INSERT INTO history_payloads (id,score_json,display_svg,render_metadata_json) VALUES (?,'{}','<svg/>','{}')", arrayOf<Any?>(id))
            if (variation != null) link(id, variation, revision)
        }
        fun link(id: String, variation: String, revision: String) {
            db.execSQL("INSERT INTO pipeline_history_links VALUES ('o',?,?,?,'d',?,'digest')", arrayOf<Any?>(id, variation, revision, "{}".encodeToByteArray()))
            db.execSQL("INSERT OR IGNORE INTO saved_context_bodies VALUES (?,'the words')", arrayOf<Any?>("body-$id"))
            db.execSQL("INSERT INTO saved_context_body_refs VALUES ('o',?,?)", arrayOf<Any?>(id, "body-$id"))
        }
        fun edge(parent: String, child: String, metadata: String) = db.execSQL(
            "INSERT INTO lineage_edges (id,parent_node_id,child_node_id,derivation_kind,metadata_json,at) VALUES (?,?,?,'layout_change',?,1)",
            arrayOf<Any?>("$parent-$child", "n-$parent", "n-$child", metadata))

        fun delete(id: String, idle: Boolean = true, requireTrashed: Boolean = true) =
            write { deleteWorkInTransaction(db, id, requireTrashed, idle, 99) }
        /** What `restoreActivePipeline` asks of a completed run whose own work is not there. */
        fun offers(completedWorkId: String, variation: String, revision: String) =
            rows("SELECT id FROM history_items WHERE id = '$completedWorkId'") == "[]" &&
                rows("SELECT execution_id FROM pipeline_candidate_executions WHERE variation_id = '$variation'") != "[]" &&
                !completedRunWasSaved(db, completedWorkId, "o", variation, revision)
        /** `pruneSettledExecutions` up to the settled linked runs, in its order. */
        fun start(restored: String? = null) {
            write { dropUncommittedExecutions(db, "o", START, restored) }
            do {
                val drafts = db.query("SELECT variation_id FROM variation_authority").use { c -> buildList { while (c.moveToNext()) add(c.getString(0)) } }
                val gone = drafts.count { write { discardDraftInTransaction(db, "o", it, before = START, restoredExecutionId = restored) } == DraftDiscardResult.Discarded }
            } while (gone > 0)
            linksOfDeletedWorks(db).forEach { write { dropLinkOfDeletedWork(db, it, START, restored) } }
        }
        fun rows(sql: String) = host.rows(sql)
        fun executions() = rows("SELECT execution_id FROM pipeline_candidate_executions ORDER BY 1")
        fun drafts() = rows("SELECT variation_id, source, description FROM variation_authority ORDER BY 1")
        fun links() = rows("SELECT history_id FROM pipeline_history_links ORDER BY 1")
        fun nothingLeft() {
            for (table in listOf("variation_authority", "variation_authority_actions", "pipeline_candidate_executions",
                "pipeline_history_links", "saved_context_body_refs", "saved_context_bodies")) assertEquals(table, "[]", rows("SELECT * FROM $table"))
        }
    }
    private fun store(block: Store.() -> Unit) = HostSqlite().use { Store(it).block() }

    @Test fun theRowsOfADeletedWorkGoAndItsChildKeepsItsMoves() = store {
        draft("v"); action("v", "1"); execution("e", "v"); draft("w", parent = "v")
        work("parent", "v", thumbnail = "shared.png"); work("child", "w", trashed = 0, thumbnail = "shared.png")
        work("other", trashed = 0, thumbnail = "own.png")
        db.execSQL("INSERT INTO work_annotations (history_id, note, for_revision, updated_at) VALUES ('parent','note','1',1)")
        edge("parent", "child", """{"moves":[{"dx":0.25,"dy":0.0,"lines":[2]}],"note":"words"}""")
        assertNull("the thumbnail another work shows stays", delete("parent")!!.thumbnailPath)
        assertEquals("""[["child"],["other"]]""", rows("SELECT id FROM history_items ORDER BY id"))
        assertEquals("""[["child"],["other"]]""", rows("SELECT id FROM history_payloads ORDER BY id"))
        assertEquals("[]", rows("SELECT * FROM work_annotations"))
        assertEquals("""[["tombstone",null,99]]""", rows("SELECT state, history_id, deleted_at FROM lineage_nodes WHERE id = 'n-parent'"))
        assertEquals("""[["{\"moves\":[{\"dx\":0.25,\"dy\":0.0,\"lines\":[2]}]}"]]""", rows("SELECT metadata_json FROM lineage_edges"))
        assertEquals("""[["child"]]""", links())
        assertEquals("""[["v","",""],["w","ddl","words"]]""", drafts())
        assertEquals("[]", executions())
        assertEquals("own.png", delete("other", requireTrashed = false)!!.thumbnailPath)
    }
    @Test fun aWorkOutOfTheTrashIsLeftAlone() = store {
        draft("v"); execution("e", "v"); work("a", "v", trashed = 0)
        assertNull(delete("a"))
        assertNull(delete("absent"))
        assertEquals("""[["a"]]""", rows("SELECT id FROM history_items"))
        assertEquals("""[["a"]]""", links())
    }
    @Test fun aDraftInUseWaitsForTheNextStart() = store {
        draft("v"); execution("e", "v"); work("a", "v")
        delete("a", idle = false)
        assertEquals("""[["v","ddl","words"]]""", drafts())
        assertEquals("[]", links())
        start()
        nothingLeft()
    }

    /** Drawn, a color change of it saved (the same draft and revision), the first one deleted, opened again. */
    @Test fun aDeletedWorkIsNotOfferedAgainWhileItsColorChildStays() = store {
        draft("v"); action("v", "1"); execution("e", "v")
        work("first", "v"); work("color", "v", trashed = 0)
        delete("first")
        assertFalse(offers("first", "v", "1"))
        start()
        assertFalse(offers("first", "v", "1"))
        assertEquals("the child's draft is whole", """[["v","ddl","words"]]""", drafts())
        delete("color", requireTrashed = false)
        nothingLeft()
    }
    /** One run saved a drawing on the way (revision 1) and the completed one (2); the trash is emptied newest first. */
    @Test fun twoWorksOfOneRunLeaveNothingInEitherOrder() {
        for (order in listOf(listOf("done", "way"), listOf("way", "done"))) store {
            draft("v", "2"); action("v", "1"); action("v", "2"); execution("e", "v")
            work("way", "v", "1"); work("done", "v", "2")
            delete(order[0])
            assertFalse("$order", offers("done", "v", "2"))
            assertEquals("$order", """[["v","ddl","words"]]""", drafts())
            delete(order[1])
            nothingLeft()
        }
    }
    @Test fun theCompletedWorksRunGoesWithItWhileTheOneOnTheWayStays() = store {
        draft("v", "2"); execution("e", "v")
        work("way", "v", "1", trashed = 0); work("done", "v", "2")
        delete("done")
        assertEquals("[]", executions())
        assertEquals("""[["way"]]""", links())
    }
    /** Cancelling a run moves its execution on, but not the draft: the draft is still what the work was saved from. */
    @Test fun aRunCancelledAfterTheSaveGoesWithItsWorksInEitherOrder() {
        for (order in listOf(listOf("work"), listOf("work", "way"), listOf("way", "work"))) store {
            draft("v", "2"); action("v", "1"); action("v", "2"); execution("e", "v")
            for (id in order) work(id, "v", if (id == "work") "2" else "1")
            db.execSQL("UPDATE pipeline_candidate_executions SET sequence = '9', state_bytes = ?, updated_at = ? WHERE execution_id = 'e'",
                arrayOf<Any?>("""{"snapshot":{"phase":{"tag":"cancelled"}}}""".encodeToByteArray(), OLD + 1))
            order.forEach(::delete)
            nothingLeft()
        }
    }
    /** The run was written on after the save; no deleted work holds that writing. */
    @Test fun aRunWrittenOnPastTheSaveStays() = store {
        draft("v", "3"); execution("e", "v")
        work("way", "v", "1"); work("done", "v", "2")
        delete("done"); delete("way")
        assertEquals("""[["v","ddl","words"]]""", drafts())
        assertEquals("""[["e"]]""", executions())
        assertTrue(offers("later", "v", "3"))
    }
    /** The author puts away a completed drawing that was not saved, while a work of its run stays. */
    @Test fun aRunPutAwayDoesNotComeBack() = store {
        draft("v", "2"); execution("e", "v"); work("way", "v", "1", trashed = 0)
        assertTrue(offers("done", "v", "2"))
        assertEquals(DraftDiscardResult.Kept("linked"), write { discardDraftInTransaction(db, "o", "v", revision = "2") })
        assertFalse(offers("done", "v", "2"))
        assertEquals("""[["v","ddl","words"]]""", drafts())
    }
    @Test fun aRunAnotherWorkHoldsAtTheSameRevisionStays() = store {
        draft("v"); execution("e", "v"); work("first", "v", trashed = 0); work("color", "v")
        delete("color")
        assertEquals("""[["e"]]""", executions())
    }

    /** Works deleted by a build that left the link: it kept their description and DDL. */
    private fun Store.deletedBefore(id: String) {
        db.execSQL("DELETE FROM history_payloads WHERE id = ?", arrayOf<Any>(id))
        db.execSQL("DELETE FROM history_items WHERE id = ?", arrayOf<Any>(id))
    }
    @Test fun theStartRemovesTheLinksOfWorksDeletedBefore() = store {
        draft("v"); execution("e", "v"); work("gone", "v"); deletedBefore("gone")
        draft("u"); execution("f", "u"); work("stays", "u", trashed = 0)
        assertFalse(offers("gone", "v", "1"))
        start()
        assertEquals("""[["stays"]]""", links())
        assertEquals("""[["body-stays"]]""", rows("SELECT sha256 FROM saved_context_bodies"))
        assertEquals("""[["u","ddl","words"]]""", drafts())
        assertEquals("""[["f"]]""", executions())
    }
    @Test fun aWorkDeletedBeforeIsNotOfferedOnceItsLinkIsGone() = store {
        draft("v", "2"); execution("e", "v"); work("way", "v", "1", trashed = 0); work("done", "v", "2"); deletedBefore("done")
        assertFalse(offers("done", "v", "2"))
        start()
        assertEquals("""[["way"]]""", links())
        assertFalse(offers("done", "v", "2"))
    }
    @Test fun aLinkOfARunInUseWaitsForTheNextStart() = store {
        draft("v", "2"); execution("e", "v", at = START); work("way", "v", "1", trashed = 0); work("done", "v", "2"); deletedBefore("done")
        start()
        assertEquals("""[["done"],["way"]]""", links())
        db.execSQL("UPDATE pipeline_candidate_executions SET updated_at = $OLD")
        start(restored = "e")
        assertEquals("""[["done"],["way"]]""", links())
        assertEquals("""[["e"]]""", executions())
    }

    /** A drawing forked from the work stopped before its first commit; only its execution names the parent. */
    @Test fun aRestoredForkFindsItsParentAfterTheParentIsDeleted() = store {
        draft("v"); execution("e", "v"); work("parent", "v"); execution("fork", "w", parent = "v")
        delete("parent")
        assertEquals("""[["v","",""]]""", drafts())
        start(restored = "fork")
        assertEquals("""[["v","",""]]""", drafts())
        assertEquals("""[["fork"]]""", executions())
        draft("w", parent = "v")
        start(restored = "fork")
        assertEquals("""[["v","",""],["w","ddl","words"]]""", drafts())
    }
    /** One that nothing brings back goes, and the parent it named with it. */
    @Test fun aRunThatNeverCommittedGoesAtTheNextStart() = store {
        draft("v"); execution("e", "v"); work("parent", "v"); execution("fork", "w", parent = "v")
        execution("now", "x", at = START)
        delete("parent")
        start()
        assertEquals("[]", drafts())
        assertEquals("""[["now"]]""", executions())
    }
    @Test fun theRestoredRunAndThoseOfThisProcessStay() = store {
        execution("restored", "a", at = 1); execution("first", "b", at = START); execution("second", "c", at = START + 1)
        start(restored = "restored")
        assertEquals("""[["first"],["restored"],["second"]]""", executions())
    }
    @Test fun theNewestRunStaysSoThatNoOlderOneIsRestored() = store {
        draft("v"); execution("e", "v", at = 3); work("a", "v", trashed = 0); execution("failed", "w", at = 4)
        start()
        assertEquals("""[["e"],["failed"]]""", executions())
    }

    private companion object { const val OLD = 5L; const val START = 10L }
}
