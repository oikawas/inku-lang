package app.inku.mobile.data.db

import java.nio.file.NoSuchFileException
import kotlin.io.NoSuchFileException as CopySourceMissing
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class DatabaseRestoreFilesTest {
    @get:Rule
    val folder = TemporaryFolder()

    @Test
    fun copyFailurePreservesTheLiveFileAndDoesNotStartReplacement() {
        val live = folder.newFile("live.sqlite").apply { writeText("current") }

        assertThrows(CopySourceMissing::class.java) {
            withStagedDatabaseForRestore(folder.root.resolve("missing.sqlite"), live) {
                fail("Restore must not begin if the candidate could not be copied")
            }
        }

        assertEquals("current", live.readText())
        assertEquals(setOf("live.sqlite"), folder.root.list()!!.toSet())
    }

    @Test
    fun failedAtomicMovePreservesTheLiveFileAndCleansTheStage() {
        val live = folder.newFile("live.sqlite").apply { writeText("current") }
        val backup = folder.newFile("backup.sqlite").apply { writeText("backup") }

        assertThrows(NoSuchFileException::class.java) {
            withStagedDatabaseForRestore(backup, live) { candidate ->
                replaceClosedDatabaseForRestore(candidate.resolveSibling("missing.sqlite"), live)
            }
        }

        assertEquals("current", live.readText())
        assertEquals(setOf("live.sqlite", "backup.sqlite"), folder.root.list()!!.toSet())
    }

    @Test
    fun remainingWalPreventsReplacementWithoutTouchingTheLiveDatabase() {
        val live = folder.newFile("live.sqlite").apply { writeText("current") }
        val wal = folder.newFile("live.sqlite-wal").apply { writeText("committed changes") }
        val backup = folder.newFile("backup.sqlite").apply { writeText("backup") }

        assertThrows(IllegalStateException::class.java) {
            withStagedDatabaseForRestore(backup, live) { candidate ->
                replaceClosedDatabaseForRestore(candidate, live)
            }
        }

        assertEquals("current", live.readText())
        assertEquals("committed changes", wal.readText())
    }

    @Test
    fun completedCandidateReplacesTheLiveFileDespiteAnEmptyRollbackJournal() {
        val live = folder.newFile("live.sqlite").apply { writeText("current") }
        val journal = folder.newFile("live.sqlite-journal")
        val backup = folder.newFile("backup.sqlite").apply { writeText("backup") }

        withStagedDatabaseForRestore(backup, live) { candidate ->
            assertEquals("current", live.readText())
            assertEquals("backup", candidate.readText())
            replaceClosedDatabaseForRestore(candidate, live)
        }

        assertEquals("backup", live.readText())
        assertEquals("backup", backup.readText())
        assertFalse(journal.exists())
    }
}
