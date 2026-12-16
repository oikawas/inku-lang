package app.inku.mobile.data.db

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class ExecutionBlobReadTest {
    @Test
    fun blobBeyondOldWindowReadsInDigestBoundChunksAndRefusesChangedSnapshot() = runBlocking {
        HostSqlite().use { host ->
            host.db.execSQL("CREATE TABLE pipeline_candidate_executions(owner_id TEXT, execution_id TEXT, state_digest TEXT, state_bytes BLOB)")
            val size = 41 * 1024 * 1024
            host.db.execSQL("INSERT INTO pipeline_candidate_executions VALUES ('owner', 'execution', 'digest', zeroblob(?))", arrayOf(size))
            var calls = 0
            suspend fun chunk(offset: Int, length: Int): ByteArray? {
                calls += 1
                val sql = EXECUTION_STATE_CHUNK_SQL.replace(Regex(":[A-Za-z]+"), "?")
                return host.db.query(sql, arrayOf<Any>(offset, length, "owner", "execution", "digest")).use {
                    if (it.moveToFirst()) it.getBlob(0) else null
                }
            }
            val bytes = readExecutionBlob(::chunk)
            assertEquals(size, bytes.size)
            assertTrue(bytes.all { it == 0.toByte() })
            assertEquals(42, calls)
            var changed = false
            try {
                readExecutionBlob { offset, length ->
                    if (!changed && offset > 1) {
                        host.db.execSQL("UPDATE pipeline_candidate_executions SET state_digest = 'new-digest'")
                        changed = true
                    }
                    chunk(offset, length)
                }
                fail("a changed digest must not mix execution snapshots")
            } catch (_: SharedPipelinePersistenceException) {
                assertTrue(changed)
            }
        }
    }

    @Test fun competingMigrationSendRollsBackOnlyTheLosingExecution() = runBlocking {
        HostSqlite().use { host ->
            val db = host.db
            db.execSQL("CREATE TABLE pipeline_candidate_executions(owner_id TEXT, execution_id TEXT, sequence TEXT, state_digest TEXT, state_bytes BLOB, updated_at INTEGER)")
            db.execSQL("INSERT INTO pipeline_candidate_executions VALUES ('o','a','4','old',X'00',0),('o','b','4','old',X'00',0)")
            db.execSQL("CREATE TABLE history_payloads(id TEXT PRIMARY KEY, render_metadata_json TEXT)")
            db.execSQL("INSERT INTO history_payloads VALUES ('p',?)", arrayOf("""{"migration_placement":{"consumed":false}}"""))
            val sql = EXECUTION_HOST_STATE_CAS_SQL.replace(Regex(":[A-Za-z]+"), "?")
            suspend fun submit(id: String, expected: String): Boolean {
                db.beginTransaction()
                try {
                    return RoomSharedPipelineStore.recordMigrationSend(db, "p") {
                        db.execSQL(sql, arrayOf<Any>(byteArrayOf(1), "sent", 1, "o", id, "4", expected))
                        db.query("SELECT changes()").use { it.moveToFirst() && it.getInt(0) == 1 }
                    }.also { db.setTransactionSuccessful() }
                } finally { db.endTransaction() }
            }
            fun marker() = host.rows("SELECT json_extract(render_metadata_json,'$.migration_placement.consumed') FROM history_payloads")
            assertTrue(!submit("a", "stale"))
            assertEquals("[[0]]", marker())
            assertTrue(submit("b", "old"))
            assertEquals("[[1]]", marker())
            val error = runCatching { submit("a", "old") }.exceptionOrNull()
            assertEquals("migration_claim_failed", (error as app.inku.mobile.pipeline.PipelineHostException).code)
            assertEquals("""[["a","old","00",0],["b","sent","01",1]]""",
                host.rows("SELECT execution_id,state_digest,hex(state_bytes),updated_at FROM pipeline_candidate_executions ORDER BY execution_id"))
            assertEquals("[[1]]", marker())
        }
    }

    @Test fun sendMarkCompareAndSetCannotOverwriteANewerClaim() {
        HostSqlite().use { host ->
            host.db.execSQL("CREATE TABLE pipeline_candidate_executions(owner_id TEXT, execution_id TEXT, sequence TEXT, state_digest TEXT, state_bytes BLOB, updated_at INTEGER)")
            host.db.execSQL("INSERT INTO pipeline_candidate_executions VALUES ('o','e','4','old',X'00',0)")
            val sql = EXECUTION_HOST_STATE_CAS_SQL.replace(Regex(":(?:stateBytes|stateDigest|updatedAt|ownerId|executionId|sequence|expectedDigest)"), "?")
            fun claim(expected: String, updated: String) {
                host.db.execSQL(sql, arrayOf<Any>(byteArrayOf(1), updated, 1, "o", "e", "4", expected))
            }
            claim("old", "first")
            claim("old", "stale")
            host.db.query("SELECT sequence,state_digest FROM pipeline_candidate_executions").use {
                assertTrue(it.moveToFirst()); assertEquals("4", it.getString(0)); assertEquals("first", it.getString(1))
            }
        }
    }
}
