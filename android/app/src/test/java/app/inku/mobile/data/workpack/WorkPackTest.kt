package app.inku.mobile.data.workpack

import java.io.File
import app.inku.mobile.data.db.*
import app.inku.mobile.data.withRenderDevice
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class WorkPackTest {
    @Test fun workPackExportRejectsEntireSelectionWithAnInvalidCanvas() {
        app.inku.mobile.data.model.installCanvasRegistryForJvmTest()
        validateWorkPackExportCanvases(listOf("square", "pixel9_landscape_safe"))
        for (invalid in listOf(null, "", "unknown-format")) {
            try {
                validateWorkPackExportCanvases(listOf("square", invalid))
                fail("the entire selection must be refused")
            } catch (failure: app.inku.mobile.ui.i18n.InkuFailure) {
                assertEquals("unknown_canvas_format", failure.detail)
                assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.exportInvalidCanvas, failure.text(app.inku.mobile.ui.i18n.InkuStringsJa))
                assertEquals(app.inku.mobile.ui.i18n.InkuStringsEn.exportInvalidCanvas, failure.text(app.inku.mobile.ui.i18n.InkuStringsEn))
            }
        }
    }

    @Test fun importRejectsMissingAndUnknownCanvasBeforePlanning() {
        app.inku.mobile.data.model.installCanvasRegistryForJvmTest()
        val fixture = File(requireNotNull(System.getProperty("inku.workPackFixtures")), "workpack-minimal.inkupack")
        val cache = java.nio.file.Files.createTempDirectory("inku-workpack-canvas").toFile()
        try {
            fun packWith(canvas: Any?): WorkPack {
                val input = fixture.readLines().joinToString("\n") { line ->
                    val json = JSONObject(line)
                    if (json.optString("kind") == "history") {
                        if (canvas == null) json.remove("render_canvas_aspect")
                        else json.put("render_canvas_aspect", canvas)
                    }
                    json.toString()
                }
                return WorkPackReader.read(input.byteInputStream(), cache)
            }
            try {
                packWith(null).close()
                fail("a record missing the required field must be rejected")
            } catch (error: IllegalArgumentException) {
                assertTrue(error.message.orEmpty().startsWith("Invalid work pack line"))
            }
            for (invalid in listOf(JSONObject.NULL, "", "unknown-format")) {
                packWith(invalid).use { pack ->
                    val error = try { validateWorkPackCanvases(pack); null } catch (e: app.inku.mobile.ui.i18n.InkuFailure) { e }
                    assertEquals("unknown_canvas_format", error?.detail)
                    assertEquals(app.inku.mobile.ui.i18n.InkuStringsJa.historyWorkPackInvalidCanvas, error?.text?.invoke(app.inku.mobile.ui.i18n.InkuStringsJa))
                    assertEquals(app.inku.mobile.ui.i18n.InkuStringsEn.historyWorkPackInvalidCanvas, error?.text?.invoke(app.inku.mobile.ui.i18n.InkuStringsEn))
                }
            }
            for (valid in listOf("square", "pixel9_landscape_safe")) {
                packWith(valid).use(::validateWorkPackCanvases)
            }
        } finally { cache.deleteRecursively() }
    }

    @Test fun bothFixturesAreValidatedAndPlanned() {
        val directory = File(requireNotNull(System.getProperty("inku.workPackFixtures")))
        for (name in listOf("workpack-minimal.inkupack", "workpack-refinement.inkupack")) {
            val cache = java.nio.file.Files.createTempDirectory("inku-workpack-test").toFile()
            try {
                directory.resolve(name).inputStream().use { input ->
                    WorkPackReader.read(input, cache).use { pack ->
                        val result = pack.plan(JSONArray(), JSONObject(), JSONObject())
                        assertEquals(3, result.getJSONArray("works").length())
                        assertEquals(2, result.getJSONArray("edges").length())
                    }
                }
            } finally { cache.delete() }
        }
    }

    @Test fun fixtureImportsUseTheProductionMapping() = runBlocking {
        val directory = File(requireNotNull(System.getProperty("inku.workPackFixtures")))
        for (name in listOf("workpack-minimal.inkupack", "workpack-refinement.inkupack", "variation", "device", "no-model")) {
            val cache = java.nio.file.Files.createTempDirectory("inku-workpack-import").toFile()
            val works = mutableListOf<HistoryItemEntity>()
            val nodes = mutableListOf<LineageNodeEntity>()
            val edges = mutableListOf<LineageEdgeEntity>()
            val authorities = mutableListOf<VariationAuthorityEntity>()
            val links = mutableListOf<PipelineHistoryLinkEntity>()
            val sink = object : WorkPackSink {
                override suspend fun history(item: HistoryItemEntity) { works.add(item) }
                override suspend fun node(item: LineageNodeEntity) { nodes.add(item) }
                override suspend fun edge(item: LineageEdgeEntity) { edges.add(item) }
                override suspend fun authority(item: VariationAuthorityEntity) { authorities.add(item) }
                override suspend fun link(item: PipelineHistoryLinkEntity) { links.add(item) }
            }
            try {
                val input = if (name == "variation") directory.resolve("workpack-minimal.inkupack").readText()
                    .replace("\"derivation_kind\":\"replay\"", "\"derivation_kind\":\"variation\"").byteInputStream()
                // 2026-12-07: a work drawn on another device keeps that device and build.
                else if (name == "device") directory.resolve("workpack-minimal.inkupack").readText()
                    .replace("\"id\":\"work-0\",", "\"id\":\"work-0\",\"render_platform\":\"apple-ios\",\"render_build_number\":\"321\",").byteInputStream()
                else if (name == "no-model") directory.resolve("workpack-minimal.inkupack").readLines().joinToString("\n") { line ->
                    JSONObject(line).also { row ->
                        if (row.optString("kind") == "history") row.put("stage1_model", JSONObject.NULL).put("stage2_model", JSONObject.NULL)
                    }.toString()
                }.byteInputStream()
                else directory.resolve(name).inputStream()
                input.use { WorkPackReader.read(it, cache).use { pack ->
                    val plan = pack.plan(JSONArray(), JSONObject(), JSONObject())
                    assertEquals(3, applyWorkPack(pack, plan, sink).size)
                    assertEquals(3, works.size); assertEquals(3, nodes.size); assertEquals(2, edges.size)
                    if (name == "no-model") assertTrue(works.all { it.stage1Model == null && it.stage2Model == null })
                    if (name == "variation") assertTrue(edges.any { it.derivationKind == "variation" })
                    assertNull(works.first().renderHash); assertNull(works.first().colorCatalogId)
                    assertNull(works.first().canvasAspect)
                    val history = workPackHistory(works.first(), nodes.single { it.id == works.first().lineageNodeId })
                    val line = requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", history)))
                    val checked = JSONObject(app.inku.mobile.pipeline.NativePipelineBridge.workpackReadLine(line, 2).decodeToString())
                    assertEquals("record", checked.getString("outcome"))
                    val exported = JSONObject(line.decodeToString())
                    if (name == "no-model") {
                        assertTrue(exported.isNull("stage1_model")); assertTrue(exported.isNull("stage2_model"))
                    }
                    assertTrue(exported.isNull("render_hash")); assertTrue(exported.isNull("catalog_id"))
                    assertTrue(exported.isNull("render_canvas_aspect"))
                    // P9: a work without the process-words record exports without the key, as the Server does,
                    // and a recorded one round-trips through the core and back into the entity.
                    assertNull(works.first().koteiRequested)
                    assertFalse(exported.has("kotei_requested"))
                    val recorded = workPackHistory(works.first().copy(koteiRequested = true), nodes.single { it.id == works.first().lineageNodeId })
                    assertEquals(1, recorded.getInt("kotei_requested"))
                    val recordedLine = requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", recorded)))
                    val recordedChecked = JSONObject(app.inku.mobile.pipeline.NativePipelineBridge.workpackReadLine(recordedLine, 2).decodeToString())
                    assertEquals("record", recordedChecked.getString("outcome"))
                    assertEquals(true, JSONObject(recordedLine.decodeToString()).boolean("kotei_requested"))
                    // 2026-12-07: the device and build are kept from the pack, never filled with
                    // this device's own; a work without them exports without the keys, never "".
                    val work0 = works.single { it.id == "work-0" }
                    val work0Metadata = JSONObject(work0.renderMetadataJson)
                    val work0Line = JSONObject(requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history")
                        .put("record", workPackHistory(work0, nodes.single { it.id == work0.lineageNodeId })))).decodeToString())
                    if (name == "device") {
                        assertEquals("apple-ios", work0Metadata.getString("render_platform"))
                        assertEquals("321", work0Metadata.getString("render_build_number"))
                        assertEquals("apple-ios", work0Line.getString("render_platform"))
                        assertEquals("321", work0Line.getString("render_build_number"))
                    } else {
                        assertFalse(work0Metadata.has("render_platform")); assertFalse(work0Metadata.has("render_build_number"))
                        assertFalse(work0Line.has("render_platform")); assertFalse(work0Line.has("render_build_number"))
                    }
                    val blank = workPackHistory(work0.copy(renderMetadataJson = work0Metadata.put("render_platform", "")
                        .put("render_build_number", JSONObject.NULL).toString()), nodes.single { it.id == work0.lineageNodeId })
                    assertFalse(blank.has("render_platform")); assertFalse(blank.has("render_build_number"))
                    val drawn = workPackHistory(work0.copy(renderMetadataJson = withRenderDevice(work0Metadata, 148533).toString()),
                        nodes.single { it.id == work0.lineageNodeId })
                    val drawnLine = requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", drawn)))
                    assertEquals("record", JSONObject(app.inku.mobile.pipeline.NativePipelineBridge.workpackReadLine(drawnLine, 2).decodeToString()).getString("outcome"))
                    JSONObject(drawnLine.decodeToString()).let {
                        assertEquals("android", it.getString("render_platform")); assertEquals("148533", it.getString("render_build_number"))
                    }
                    assertEquals(authorities.size, links.size)
                    if (name.contains("refinement")) {
                        assertTrue(links.isNotEmpty())
                        assertEquals("en", JSONObject(works.single { it.id == "work-1" }.renderMetadataJson).getString("ui_lang"))
                    }
                    val repeated = pack.plan(JSONArray(works.map { it.id }), JSONObject(), JSONObject())
                    assertEquals(0, repeated.getJSONArray("works").length())
                } }
            } finally { cache.delete() }
        }
    }

    @Test fun encodedFixtureRecordsAreReadableByTheCore() {
        val file = File(requireNotNull(System.getProperty("inku.workPackFixtures")), "workpack-minimal.inkupack")
        val history = JSONObject(file.readLines()[1]).also { it.remove("kind") }
        val encoded = requireNotNull(WorkPackEncoder.encode(JSONObject().put("kind", "history").put("record", history)))
        val checked = JSONObject(app.inku.mobile.pipeline.NativePipelineBridge.workpackReadLine(encoded, 2).decodeToString())
        assertEquals("record", checked.getString("outcome"))
        val exported = JSONObject(encoded.decodeToString())
        assertTrue(exported.isNull("render_hash")); assertTrue(exported.isNull("catalog_id"))
        assertTrue(exported.isNull("render_canvas_aspect"))
    }

    @Test fun encodedHeaderIsReadableByTheCore() {
        val counts = JSONObject().put("history", 0).put("lineage_node", 0).put("lineage_edge", 0)
            .put("annotation", 0).put("colophon", 0)
        val producer = JSONObject().put("host", "android").put("app_version", "1").put("build", 1).put("schema_version", 17)
        val header = JSONObject().put("kind", "header").put("exported_at", 1).put("producer", producer).put("counts", counts)
        val line = requireNotNull(WorkPackEncoder.encode(header))
        val result = JSONObject(app.inku.mobile.pipeline.NativePipelineBridge.workpackReadLine(line, 1).decodeToString())
        assertEquals("header", result.getString("outcome"))
    }
}
