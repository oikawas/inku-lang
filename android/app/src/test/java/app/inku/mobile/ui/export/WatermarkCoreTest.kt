package app.inku.mobile.ui.export

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.time.ZoneOffset
import java.util.zip.CRC32
import java.util.zip.Deflater
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WatermarkCoreTest {
    private val sampleSvg =
        """<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200"><rect width="200" height="200" fill="#fbfaf7"/></svg>"""

    private fun minimalPng(): ByteArray {
        fun chunk(type: String, data: ByteArray): ByteArray {
            val out = ByteArrayOutputStream()
            out.write(ByteBuffer.allocate(4).putInt(data.size).array())
            val typeBytes = type.toByteArray(Charsets.US_ASCII)
            out.write(typeBytes)
            out.write(data)
            val crc = CRC32().apply {
                update(typeBytes)
                update(data)
            }.value.toInt()
            out.write(ByteBuffer.allocate(4).putInt(crc).array())
            return out.toByteArray()
        }
        val ihdr = ByteBuffer.allocate(13)
            .putInt(1).putInt(1)
            .put(8).put(6).put(0).put(0).put(0)
            .array()
        val raw = byteArrayOf(0, -1, -1, -1, -1)
        val deflater = Deflater()
        deflater.setInput(raw)
        deflater.finish()
        val idatBuf = ByteArray(64)
        val idatLen = deflater.deflate(idatBuf)
        deflater.end()
        return ByteArrayOutputStream().apply {
            write(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A))
            write(chunk("IHDR", ihdr))
            write(chunk("IDAT", idatBuf.copyOf(idatLen)))
            write(chunk("IEND", ByteArray(0)))
        }.toByteArray()
    }

    @Test
    fun defaultsExcludeInstanceIdentifiersAndRoundtripThroughCore() {
        val defaults = WatermarkSettings()
        assertTrue(defaults.enabled)
        assertTrue(defaults.includeRenderHash)
        assertFalse(defaults.includeWorkId)
        assertFalse(defaults.includeCreatedAt)
        assertFalse(defaults.includeExportKind)
        assertFalse(defaults.visible)

        val ctx = WatermarkContext(
            renderHash = "rh3:androidtest",
            workId = "work-android-1",
            createdAtMs = 1_733_659_200_000L,
            exportKind = "svg",
        )
        val stampedSvg = WatermarkCore.applySvg(sampleSvg, defaults, ctx)
        val readSvg = WatermarkCore.readSvg(stampedSvg)
        assertTrue(readSvg.getBoolean("found"))
        assertTrue(readSvg.getBoolean("valid"))
        val payload = readSvg.getJSONObject("payload")
        assertEquals("rh3:androidtest", payload.getString("render_hash"))
        assertFalse(payload.has("work_id"))
        assertFalse(payload.has("created_at"))
        assertFalse(payload.has("export_kind"))
    }

    @Test
    fun pngWatermarkCoexistsWithCaptureDateAndRespectsDisabled() {
        val dated = PngCaptureDate.stamp(minimalPng(), 1_733_659_200_000L, ZoneOffset.UTC)
        val custom = WatermarkSettings(
            enabled = true,
            includeRenderHash = true,
            includeWorkId = true,
            includeCreatedAt = true,
            includeExportKind = true,
            author = "Android Author",
            visible = false,
        )
        val ctx = WatermarkContext(
            renderHash = "rh3:androidpng",
            workId = "work-png-9",
            createdAtMs = 1_733_659_200_000L,
            exportKind = "png",
        )
        val stamped = WatermarkCore.applyPng(dated, custom, ctx)
        val read = WatermarkCore.readPng(stamped)
        assertTrue(read.getBoolean("found"))
        assertTrue(read.getBoolean("valid"))
        val payload = read.getJSONObject("payload")
        assertEquals("work-png-9", payload.getString("work_id"))
        assertEquals("Android Author", payload.getString("author"))
        assertEquals("png", payload.getString("export_kind"))

        val off = WatermarkSettings(enabled = false)
        val unchanged = WatermarkCore.applyPng(dated, off, ctx)
        assertTrue(dated.contentEquals(unchanged))
    }
}
