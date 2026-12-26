package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import app.inku.mobile.data.db.HistoryItemEntity
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class PipelineManifestCoreTest {
    private fun pointer(root: Any?, path: String): Any? {
        var value = root
        for (part in path.split('/').drop(1)) {
            val key = part.replace("~1", "/").replace("~0", "~")
            value = when (value) {
                is JSONObject -> value.opt(key)
                is JSONArray -> value.opt(key.toInt())
                else -> null
            }
        }
        return value
    }
    private fun canonical(value: Any?) = CoreIdentityJson.canonical(JSONObject().put("value", value ?: JSONObject.NULL))

    @Test fun sharedFixtureThroughAndroidJni() {
        val fixture = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/pipeline-manifest.json").readText())
        val cases = fixture.getJSONArray("cases")
        val results = mutableMapOf<String, JSONObject>()
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val id = row.getString("id")
            val input = JSONObject(row.getJSONObject("request").toString())
            if (row.has("parent_from")) {
                val parent = JSONObject(results.getValue(row.getString("parent_from")).getJSONObject("config").toString())
                row.optJSONObject("parent_edits")?.let { edits -> edits.keys().forEach { path ->
                    val parts = path.substring(1).split('/')
                    var target = parent
                    parts.dropLast(1).forEach { target = target.getJSONObject(it) }
                    target.put(parts.last(), edits.get(path))
                } }
                input.put("parent", JSONObject().put("config", parent).put("composition_seed", row.opt("parent_seed") ?: JSONObject.NULL)
                    .put("catalog_id", row.opt("parent_catalog_id") ?: JSONObject.NULL)
                    .put("color_map", row.opt("parent_color_map") ?: JSONObject.NULL))
            }
            if (row.has("manifest_from")) {
                val manifest = results.getValue(row.getString("manifest_from"))
                val compiler = JSONObject(manifest.getJSONObject("config").getJSONObject("compiler").toString())
                val resolved = manifest.getJSONObject("config").getJSONArray("catalogs")
                    .getJSONObject(row.getInt("delivery_catalog_index")).getJSONObject("resolved")
                compiler.put("host", JSONObject(resolved.toString()))
                if (row.optBoolean("invalid_canvas")) compiler.getJSONObject("host").put("canvas_format_id", "unknown")
                input.put("compiler_options", compiler).put("color_maps", if (row.optBoolean("empty_color_maps")) JSONObject() else manifest.getJSONObject("color_maps"))
            }
            val result = JSONObject(NativePipelineBridge.savedWork(input.toString().encodeToByteArray()).decodeToString())
            assertEquals(id, row.optString("outcome", "ok"), result.getString("outcome"))
            if (row.optString("outcome") == "refused") assertEquals(id, row.getString("code"), result.getString("code"))
            row.optJSONObject("at")?.let { checks -> checks.keys().forEach { path -> assertEquals("$id $path", canonical(checks.get(path)), canonical(pointer(result, path))) } }
            row.optJSONArray("missing")?.let { checks -> for (j in 0 until checks.length()) assertNull("$id ${checks.getString(j)}", pointer(result, checks.getString(j))) }
            for (key in listOf("array_lengths", "map_lengths")) row.optJSONObject(key)?.let { checks -> checks.keys().forEach { path ->
                val value = pointer(result, path)
                val length = if (value is JSONArray) value.length() else (value as JSONObject).length()
                assertEquals("$id $path", checks.getInt(path), length)
            } }
            results[id] = result
        }
    }

    @Test fun androidBuilderMatchesFixedFixture() {
        val request = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/pipeline-manifest.json").readText())
            .getJSONArray("cases").getJSONObject(0).getJSONObject("request")
        val expected = SavedWorkCore.call(request).getJSONObject("config")
        val actual = SharedPipelineConfigBuilder(NativePipelineBridge).build(
            SharedPipelineConfigRequest("en", "square", "default", renderSeed = 42, plugins = PluginInstallation.bundled(false)),
        )
        assertEquals(canonical(expected), canonical(JSONObject(actual.configJson)))
    }

    @Test fun parentFitAndBackgroundAndRecordedLimitsArePassedToCore() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val limits = JSONObject().put("max_expanded_primitives", 123).put("max_expanded_per_instruction", 45)
            .put("schema_count_max", 67).put("max_instructions", 8)
        val request = SharedPipelineConfigRequest("en", "square", "default", renderSeed = 42,
            plugins = PluginInstallation.bundled(false), limits = limits, kind = "ddl")
        val original = builder.build(request)
        val originalConfig = JSONObject(original.configJson)
        val maximum = originalConfig.getJSONObject("compiler").getJSONObject("operational_resource_budget").getJSONObject("maximum")
        assertEquals(123, maximum.getInt("primitive_marks"))
        assertEquals(45, maximum.getInt("maximum_per_template_primitive_marks"))
        assertEquals(67, maximum.getInt("maximum_resolved_count"))
        assertEquals(8, maximum.getInt("object_templates"))
        originalConfig.getJSONObject("compiler").getJSONObject("host").put("canvas_fit", "contain").put("background", "black")
        val parent = original.copy(configJson = originalConfig.toString())
        val child = builder.build(request.copy(parent = parent, parentCompositionSeed = 9, limits = null))
        val compiler = JSONObject(child.configJson).getJSONObject("compiler")
        assertEquals("contain", compiler.getJSONObject("host").getString("canvas_fit"))
        assertEquals("black", compiler.getJSONObject("host").getString("background"))
        assertEquals("9", compiler.getString("composition_seed"))
        assertEquals(123, compiler.getJSONObject("operational_resource_budget").getJSONObject("maximum").getInt("primitive_marks"))
        val local = builder.build(request.copy(kind = "description", drawingModelId = "local-litert-lm:gemma-4-e2b"))
        val localConfig = JSONObject(local.configJson)
        assertFalse(localConfig.getJSONObject("composition").getBoolean("read"))
        assertFalse(localConfig.has("laws"))
        assertFalse(localConfig.has("colors"))
    }

    /** The seed alone picks this catalog's bright vermilion; 「真っ赤」 fixes the red, and a child of the work keeps it. */
    @Test fun outrightWordsFixThePaintAndAnEditedChildKeepsIt() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val catalog = "ink_porcelain"
        val request = SharedPipelineConfigRequest("ja", "square", catalog, renderSeed = 2,
            plugins = PluginInstallation.bundled(false), kind = "description")
        fun red(config: PreparedPipelineConfig): String {
            val paints = JSONObject(config.configJson).getJSONObject("compiler").getJSONObject("host")
                .getJSONObject("palette").getJSONArray("observations")
            val rgb = (0 until paints.length()).map(paints::getJSONObject)
                .single { it.getString("abstract_color") == "red" }.getJSONArray("concrete_rgb")
            return "#" + (0 until 3).joinToString("") { "%02x".format(rgb.getInt(it)) }
        }
        val plain = builder.build(request)
        assertEquals("#ff4d00", red(plain))
        for (description in listOf("", "赤い丸")) {
            assertEquals(canonical(JSONObject(plain.configJson)),
                canonical(JSONObject(builder.build(request.copy(description = description)).configJson)))
        }
        val named = builder.build(request.copy(description = "真っ赤な丸"))
        assertEquals("#c91f24", red(named))
        val map = named.renderColorMaps.getValue(catalog)
        assertEquals("#c91f24", map["recolor:#ff4d00"])
        val child = builder.build(request.copy(kind = "ddl", description = "真っ赤な丸", parent = named,
            parentColorRecord = ParentColorRecord(catalog, map, catalog)))
        assertEquals("#c91f24", red(child))
        assertEquals(map, child.renderColorMaps.getValue(catalog))
        // A changed color arrangement lives in the same entries.
        val arranged = map + mapOf("recolor:#c91f24" to "#0057a8", "recolor:#ff4d00" to "#0057a8")
        val rearranged = builder.build(request.copy(kind = "ddl", description = "真っ赤な丸", parent = named,
            parentColorRecord = ParentColorRecord(catalog, arranged, catalog)))
        assertEquals("#0057a8", red(rearranged))
        // Another catalog takes none of the parent's.
        val moved = builder.build(request.copy(kind = "ddl", catalogSelectionId = "default", parent = named,
            parentColorRecord = ParentColorRecord(catalog, arranged, catalog)))
        assertFalse(moved.renderColorMaps.getValue("default").keys.any { it.startsWith("recolor:") })
    }

    /** P9 (2026-12-06): off leaves the configuration as it was; on adds one key for read and draw only. */
    @Test fun processWordsReachTheWriterOnlyWhenOnAndReadAndDraw() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val request = SharedPipelineConfigRequest("en", "square", "default", renderSeed = 42,
            plugins = PluginInstallation.bundled(false), kind = "description", route = "read_and_draw")
        val off = JSONObject(builder.build(request).configJson)
        assertFalse(off.getJSONObject("description_ddl").has("kotei"))
        val on = JSONObject(builder.build(request.copy(kotei = true)).configJson)
        assertTrue(on.getJSONObject("description_ddl").getBoolean("kotei"))
        on.getJSONObject("description_ddl").remove("kotei")
        assertEquals(canonical(off), canonical(on))
        val stages = JSONObject(builder.build(request.copy(route = "stages", kotei = true)).configJson)
        assertFalse(stages.has("description_ddl"))
    }

    @Test fun notationReplacesTheParentOnlyForNewDescriptionWriters() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        for (language in listOf("en", "ja")) {
            val request = SharedPipelineConfigRequest(language, "square", "default", renderSeed = 42,
                plugins = PluginInstallation.bundled(false), route = "read_and_draw")
            val words = builder.build(request)
            fun notation(config: PreparedPipelineConfig) =
                JSONObject(config.configJson).optJSONObject("description_ddl")?.optString("placement")
            assertEquals("words", notation(words))
            val numbers = builder.build(request.copy(parent = words, placement = PositionNotation.Numbers))
            assertEquals("numbers", notation(numbers))
            assertEquals("words", notation(builder.build(request.copy(parent = numbers))))
            for (kind in listOf("description", "ddl", "image")) {
                assertEquals(null, notation(builder.build(request.copy(kind = kind, route = "stages"))))
            }
        }
    }

    @Test fun explicitNoneClearsParentCanvasFit() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val request = SharedPipelineConfigRequest("en", "square", "default", renderSeed = 42,
            plugins = PluginInstallation.bundled(false), kind = "ddl", canvasFit = "contain")
        val parent = builder.build(request)
        val parentHost = JSONObject(parent.configJson).getJSONObject("compiler").getJSONObject("host")
        assertEquals("contain", parentHost.getString("canvas_fit"))
        val child = builder.build(request.copy(parent = parent, canvasFit = "none"))
        val host = JSONObject(child.configJson).getJSONObject("compiler").getJSONObject("host")
        assertFalse(host.has("canvas_fit"))
    }

    @Test fun retiredCatalogUsesParentRecordOrFallsBack() {
        val fixture = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/pipeline-manifest.json").readText()).getJSONArray("cases")
        val row = (0 until fixture.length()).map(fixture::getJSONObject).first { it.getString("id") == "retired-snapshot" }
        val colors = row.getJSONObject("request").getJSONObject("parent").getJSONObject("color_map")
        val map = colors.keys().asSequence().associateWith { colors.getString(it) }
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val request = SharedPipelineConfigRequest("ja", "square", "desert_mineral", renderSeed = 123,
            plugins = PluginInstallation.bundled(false), parentColorRecord = ParentColorRecord("desert_mineral", map, "desert_mineral"))
        val withRecord = builder.build(request)
        assertEquals("desert_mineral", withRecord.catalogId)
        assertEquals(map, withRecord.renderColorMaps["desert_mineral"])
        val withoutRecord = builder.build(request.copy(parentColorRecord = request.parentColorRecord!!.copy(colorMap = null)))
        assertEquals("default", withoutRecord.catalogId)
        val renamed = builder.build(request.copy(parentColorRecord = ParentColorRecord("egyptian", map, "desert_mineral")))
        assertEquals("egyptian", renamed.catalogId)
        val retiredDrawn = builder.build(request.copy(catalogSelectionId = "egyptian",
            parentColorRecord = ParentColorRecord("desert_mineral", map, "egyptian")))
        assertEquals("desert_mineral", retiredDrawn.catalogId)
        assertEquals(map, retiredDrawn.renderColorMaps["desert_mineral"])
        val bothCurrent = builder.build(request.copy(catalogSelectionId = "default",
            parentColorRecord = ParentColorRecord("ink_season", map, "default")))
        assertEquals("default", bothCurrent.catalogId)
        assertThrows(PipelineHostException::class.java) {
            builder.build(request.copy(parentColorRecord = ParentColorRecord("other", map, "different-label")))
        }
    }

    @Test fun parentColorRecordUsesDrawnIdAndOnlyRecordedColors() {
        val item = HistoryItemEntity(id = "x", createdAt = 0, updatedAt = 0, originalInput = "", normalizedDdl = null,
            scoreJson = "{}", displaySvg = "", stage1Model = null, stage2Model = null,
            renderMetadataJson = """{"render_color_catalog_id":"desert_mineral","catalog_id":"other","render_color_map":{"red":"#ae321f"}}""",
            renderHash = null, renderHashShort = "", colorCatalogId = "label", canvasAspect = null,
            starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        assertEquals(ParentColorRecord("desert_mineral", mapOf("red" to "#ae321f"), "label"), parentColorRecord(item))
        assertEquals(ParentColorRecord("other", null, "label"), parentColorRecord(item.copy(renderMetadataJson = """{"catalog_id":"other","render_color_map":{}}""")))
        assertEquals(ParentColorRecord("label", null, "label"), parentColorRecord(item.copy(renderMetadataJson = "{}")))
        assertEquals(ParentColorRecord("default", null, "default"), parentColorRecord(item.copy(renderMetadataJson = "{}", colorCatalogId = null)))
    }
}
