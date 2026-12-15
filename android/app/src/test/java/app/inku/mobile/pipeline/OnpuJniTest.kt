package app.inku.mobile.pipeline

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.render.NativeRenderBridge
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class OnpuJniTest {
    @Test
    fun savedRowPreservesPerformanceInputs() {
        CanvasAspects.installRegistry(NativePipelineBridge.canvasRegistry())
        val fixture = JSONObject(File("../../core/crates/inku-onpu-compose/tests/fixtures/works/w12_english_arcs.json").readText())
        val options = fixture.getJSONObject("request").getJSONObject("options")
        val colors = options.getJSONObject("resolved_color_map")
        val work = HistoryItemEntity(
            id = "onpu-test", createdAt = 0, updatedAt = 0, originalInput = "",
            normalizedDdl = fixture.getString("ddl"), scoreJson = fixture.getJSONObject("request").getJSONObject("score").toString(),
            displaySvg = "", stage1Model = null, stage2Model = null,
            renderMetadataJson = JSONObject().put("render_color_map", colors).toString(),
            renderHash = null, renderHashShort = "", colorCatalogId = options.getString("catalog_id"),
            canvasAspect = options.getString("canvas_aspect_id"), starred = false, trashed = false,
            elapsedMs = null, tokenMetadataJson = null, instructionLangResolved = "en",
        )
        val actual = onpuInput(work, null)
        val actualOptions = actual.getJSONObject("request").getJSONObject("options")
        assertEquals(JSONObject.NULL, actualOptions.get("render_seed"))
        assertEquals(JSONObject.NULL, actualOptions.get("composition_seed"))
        assertEquals(options.getString("canvas_aspect_id"), actualOptions.getString("canvas_aspect_id"))
        assertEquals(colors.toString(), actualOptions.getJSONObject("resolved_color_map").toString())
        assertEquals(fixture.getString("ddl"), actual.getString("ddl"))
        assertEquals("en", actual.getString("language"))
        val seeded = onpuInput(work.copy(renderSeed = "18446744073709551615", compositionSeed = "42"), null)
        assertEquals("18446744073709551615", seeded.getJSONObject("request").getJSONObject("options").get("render_seed").toString())
        val unseededOutput = NativePipelineBridge.onpuFromWork(actual.toString().encodeToByteArray())
        assertArrayEquals(unseededOutput, NativePipelineBridge.onpuFromWork(onpuInput(work, null).toString().encodeToByteArray()))
        val reconstructed = onpuInput(work.copy(renderSeed = "12"), null)
        // This synthetic fixture uses 563 for 1000 * 9/16. The Server and
        // Apple use round-to-even and produce 562 for a saved vertical work.
        options.getJSONObject("canvas").put("width", 562)
        assertArrayEquals(NativePipelineBridge.onpuFromWork(fixture.toString().encodeToByteArray()),
            NativePipelineBridge.onpuFromWork(reconstructed.toString().encodeToByteArray()))
    }

    // inku-onpu-compose/src/digest.rs: domain, NUL, big-endian byte length, canonical JSON.
    private fun materialDigest(material: JSONObject): String {
        val bytes = CoreIdentityJson.canonical(material).encodeToByteArray()
        val hash = MessageDigest.getInstance("SHA-256")
        hash.update("inku.onpu.material.v1\u0000".encodeToByteArray())
        hash.update(ByteBuffer.allocate(8).putLong(bytes.size.toLong()).array())
        return hash.digest(bytes).joinToString("") { "%02x".format(it) }
    }

    private fun expectedOnpu(name: String, frozen: String, material: JSONObject): ByteArray {
        val score = JSONObject(frozen)
        val provenance = score.getJSONObject("provenance")
        assertEquals(name, 9, score.getInt("engine_version"))
        assertEquals(name, "108", provenance.getString("render_engine_version"))
        assertEquals(name, "108", material.getString("render_engine_version"))
        val oldDigest = materialDigest(material)
        assertEquals(name, oldDigest, provenance.getString("material_digest"))
        val newDigest = materialDigest(material.put("render_engine_version", "110"))
        // Preserve the frozen serialization and every musical byte, including field order.
        return frozen.replaceFirst("\"engine_version\":9", "\"engine_version\":10")
            .replaceFirst("\"render_engine_version\":\"108\"", "\"render_engine_version\":\"110\"")
            .replaceFirst("\"material_digest\":\"$oldDigest\"", "\"material_digest\":\"$newDigest\"")
            .encodeToByteArray()
    }

    @Test
    fun savedWorkFixturesMatchOnpuAndPcm() {
        val root = File("../../core/crates")
        val works = root.resolve("inku-onpu-compose/tests/fixtures/works")
        val materials = root.resolve("inku-onpu-compose/tests/fixtures/materials")
        val onpu = root.resolve("inku-onpu/tests/fixtures/onpu")
        assertEquals("10", NativeRenderBridge.onpuEngineVersion())
        assertEquals("110", NativeRenderBridge.renderEngineVersion())
        val goldens = JSONArray(onpu.resolve("pcm_sha256.json").readText())
        val cases = works.listFiles()!!.filter { it.extension == "json" }.sortedBy { it.name }
        assertEquals(12, cases.size)
        cases.forEach { file ->
            val name = file.name.take(3)
            val frozen = onpu.resolve("$name.json").readText().removeSuffix("\n")
            val expected = expectedOnpu(name, frozen, JSONObject(materials.resolve("$name.json").readText()))
            assertArrayEquals(name, expected, NativePipelineBridge.onpuFromWork(file.readBytes()))
            val golden = (0 until goldens.length()).map { goldens.getJSONObject(it) }
                .first { it.getString("name") == name }
            val frames = golden.getInt("frames")
            val whole = FloatArray(frames * 2)
            val handle = NativePipelineBridge.onpuSynthNew(expected)
            try {
                NativePipelineBridge.onpuSynthRender(handle, whole)
            } finally {
                NativePipelineBridge.onpuSynthFree(handle)
            }
            fun bytes(samples: FloatArray): ByteArray = ByteBuffer.allocate(samples.size * 4)
                .order(ByteOrder.LITTLE_ENDIAN).also { buffer -> samples.forEach { buffer.putFloat(it) } }.array()
            val pcm = bytes(whole)
            val hash = MessageDigest.getInstance("SHA-256").digest(pcm).joinToString("") { "%02x".format(it) }
            assertEquals(name, golden.getString("sha256"), hash)
            val chunked = FloatArray(whole.size)
            val second = NativePipelineBridge.onpuSynthNew(expected)
            try {
                var offset = 0
                while (offset < frames) {
                    val count = minOf(8192, frames - offset)
                    val part = FloatArray(count * 2)
                    NativePipelineBridge.onpuSynthRender(second, part)
                    part.copyInto(chunked, offset * 2)
                    offset += count
                }
            } finally {
                NativePipelineBridge.onpuSynthFree(second)
            }
            assertArrayEquals(name, pcm, bytes(chunked))
        }
    }
}
