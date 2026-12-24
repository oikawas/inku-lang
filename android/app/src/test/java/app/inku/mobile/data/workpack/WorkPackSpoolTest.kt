package app.inku.mobile.data.workpack

import app.inku.mobile.ui.phone.PhoneLibraryExport
import app.inku.mobile.ui.phone.PhoneLibraryExport.Outcome
import app.inku.mobile.ui.phone.PhoneLibraryExport.Step
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.OutputStream
import kotlin.io.path.createTempDirectory
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** The pack of every work: gathered in the cache, counted, written out, and gone from the cache. */
class WorkPackSpoolTest {
    private val fixture = File(requireNotNull(System.getProperty("inku.workPackFixtures"))).resolve("workpack-refinement.inkupack")
    private val lines = fixture.readLines().filter { it.isNotBlank() }.drop(1).map { JSONObject(it).getString("kind") to it.encodeToByteArray() }
        // This app holds no colophon.
        .filter { it.first != "colophon" }

    private fun cache(block: suspend CoroutineScope.(File) -> Unit) {
        val directory = createTempDirectory("inku-spool").toFile()
        try { runBlocking { withTimeout(30_000) { block(directory) } } } finally { directory.deleteRecursively() }
    }

    private suspend fun gather(cache: File, limit: Long = WORK_PACK_LIMIT) = spoolWorkPack(cache, limit) { emit ->
        lines.forEach { (kind, line) -> emit(kind, line) }
    }

    private val File.names get() = list().orEmpty().toList()

    @Test
    fun whatWasWrittenIsReadBackWithTheCountsOfItsFirstLine() = cache { cache ->
        val output = ByteArrayOutputStream()
        gather(cache)!!.use { spool ->
            assertEquals(lines.count { it.first == "history" }, spool.works)
            spool.writeTo(output)
        }
        assertEquals(emptyList<String>(), cache.names)
        val written = output.toByteArray().decodeToString().trimEnd('\n').split('\n').map(::JSONObject)
        val counts = written.first().getJSONObject("counts")
        assertEquals("inku.workpack", written.first().getString("format"))
        assertEquals(setOf("history", "lineage_node", "lineage_edge", "annotation", "colophon", "refinement"), counts.keys().asSequence().toSet())
        for (kind in counts.keys().asSequence().toSet()) assertEquals(kind, lines.count { it.first == kind }, counts.getInt(kind))
        assertEquals(lines.size, written.size - 1)
        fun keys(bytes: ByteArray) = WorkPackReader.read(bytes.inputStream(), cache).use { pack ->
            (0 until pack.entries.length()).map { pack.entries.getJSONObject(it).let { entry -> entry.getString("kind") to entry.getString("key") } }.filter { it.first != "colophon" }.toSet()
        }
        assertEquals(keys(fixture.readBytes()), keys(output.toByteArray()))
    }

    @Test
    fun theLimitCountsTheFirstLineToo() = cache { cache ->
        val whole = ByteArrayOutputStream()
        gather(cache)!!.use { it.writeTo(whole) }
        gather(cache, whole.size().toLong())!!.close()
        assertThrows(WorkPackTooLarge::class.java) { runBlocking { gather(cache, whole.size() - 1L) } }
        assertThrows(WorkPackTooLarge::class.java) { runBlocking { gather(cache, 10) } }
        assertEquals(emptyList<String>(), cache.names)
    }

    @Test
    fun aFailureAStopOrNoWorkLeavesNothingInTheCache() = cache { cache ->
        assertThrows(IOException::class.java) {
            runBlocking { spoolWorkPack(cache) { emit -> emit("history", ByteArray(8)); throw IOException("unreadable") } }
        }
        assertEquals(emptyList<String>(), cache.names)
        val begun = CompletableDeferred<Unit>()
        val stopped = launch { spoolWorkPack(cache) { emit -> emit("history", ByteArray(8)); begun.complete(Unit); awaitCancellation() } }
        begun.await()
        assertEquals(1, cache.names.size)
        stopped.cancelAndJoin()
        assertEquals(emptyList<String>(), cache.names)
        assertNull(spoolWorkPack(cache) { })
        // What an app that died left behind goes with the next export.
        cache.resolve("${WorkPackSpool.SPOOL_PREFIX}old").mkdirs()
        assertNull(spoolWorkPack(cache) { })
        assertEquals(emptyList<String>(), cache.names)
    }

    private suspend fun PhoneLibraryExport.until(step: Step?) { while (this.step != step) delay(5) }

    @Test
    fun theWholeExportAsksForAPlaceAndEndsWithACleanCache() = cache { cache ->
        val export = PhoneLibraryExport(this) { gather(cache) }
        val output = ByteArrayOutputStream()
        var asked = 0
        export.start { asked++ }
        export.until(Step.Choosing)
        assertEquals(1, asked)
        export.write { output }
        export.until(null)
        assertEquals(Outcome.Written(lines.count { it.first == "history" }), export.outcome)
        assertTrue(output.size() > 0)
        assertEquals(emptyList<String>(), cache.names)

        // No place was chosen.
        export.start { }
        export.until(Step.Choosing)
        export.write(null)
        assertNull(export.step)
        assertNull(export.outcome)
        assertEquals(emptyList<String>(), cache.names)

        // The place fails in the middle.
        export.start { }
        export.until(Step.Choosing)
        export.write { object : OutputStream() { override fun write(b: Int) = throw IOException("full") } }
        export.until(null)
        assertTrue(export.outcome is Outcome.Failed)
        assertEquals(emptyList<String>(), cache.names)
    }

    @Test
    fun tooManyWorksOrNoneNeverAskForAPlace() = cache { cache ->
        for ((export, expected) in listOf(
            PhoneLibraryExport(this) { gather(cache, 10) } to Outcome.TooLarge,
            PhoneLibraryExport(this) { spoolWorkPack(cache) { } } to Outcome.NoWorks,
        )) {
            export.start { error("asked for a place") }
            export.until(null)
            assertEquals(expected, export.outcome)
        }
        assertEquals(emptyList<String>(), cache.names)
    }

    @Test
    fun stoppingWhileItGathersOrWritesLeavesNothing() = cache { cache ->
        val begun = CompletableDeferred<Unit>()
        val gathering = PhoneLibraryExport(this) { spoolWorkPack(cache) { emit -> emit("history", ByteArray(8)); begun.complete(Unit); awaitCancellation() } }
        gathering.start { }
        begun.await()
        gathering.stop()
        gathering.until(null)
        assertNull(gathering.outcome)
        assertEquals(emptyList<String>(), cache.names)

        val writing = PhoneLibraryExport(this) { gather(cache) }
        writing.start { }
        writing.until(Step.Choosing)
        writing.write { object : OutputStream() { override fun write(b: Int) { writing.stop() } } }
        writing.until(null)
        assertNull(writing.outcome)
        assertEquals(emptyList<String>(), cache.names)
    }
}
