package app.inku.mobile.data.db

import app.inku.mobile.pipeline.NativePipelineBridge
import java.io.File
import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermissions
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

/** Opt-in migration of a separate device backup copy under a hard JVM heap cap. */
class SaijikiMigrationHeapTest {
    @Test fun deviceCopyFitsLimitedHeap() {
        val path = System.getenv("INKU_SAIJIKI_HEAP_DB") ?: return
        val source = File(path).canonicalFile
        require(source.name == "inku.sqlite" && source.parentFile.parentFile.parentFile.name == "apk-deploy")
        assertTrue("Run this rehearsal with at most -Xmx192m", Runtime.getRuntime().maxMemory() <= 192L * 1024 * 1024)
        val folder = File(requireNotNull(System.getenv("INKU_SAIJIKI_HEAP_REFERENCE"))).canonicalFile
        require(folder.path.contains("/local/evidence/android/") && folder.isDirectory)
        val runtime = Runtime.getRuntime()
        val running = AtomicBoolean(true)
        val peak = AtomicLong(runtime.totalMemory() - runtime.freeMemory())
        fun sample() {
            val used = runtime.totalMemory() - runtime.freeMemory()
            while (true) {
                val old = peak.get()
                if (used <= old || peak.compareAndSet(old, used)) return
            }
        }
        val sampler = Thread({ while (running.get()) { sample(); Thread.sleep(2) } }, "migration-heap-sampler").apply { isDaemon = true; start() }
        val started = System.nanoTime()
        var report: JSONObject? = null
        try {
            HostSqlite(source.toURI().toASCIIString() + "?mode=ro").use { host ->
                report = requireNotNull(SaijikiMigration(NativePipelineBridge::migrateSaijikiV1,
                    NativePipelineBridge::migrateSaijikiV2, true).runOnce(host.db))
                assertNull(SaijikiMigration(NativePipelineBridge::migrateSaijikiV1,
                    NativePipelineBridge::migrateSaijikiV2, true).runOnce(host.db))
            }
        } finally {
            sample(); running.set(false); sampler.join()
            val metrics = JSONObject().put("max_heap_bytes", Runtime.getRuntime().maxMemory())
                .put("sampled_peak_heap_used_bytes", peak.get()).put("sampling_interval_ms", 2)
                .put("elapsed_ms", (System.nanoTime() - started) / 1_000_000)
                .put("heap_committed_at_end_bytes", runtime.totalMemory())
            writePrivate(folder.resolve("heap-metrics.json"), metrics)
        }
        val completed = requireNotNull(report)
        writePrivate(folder.resolve("report.json"), completed)
        assertTrue(completed.has("classes"))
        assertTrue(completed.has("refused_records"))
    }

    private fun writePrivate(file: File, value: JSONObject) {
        file.createNewFile()
        Files.setPosixFilePermissions(file.toPath(), PosixFilePermissions.fromString("rw-------"))
        file.writeText(value.toString(2))
    }
}
