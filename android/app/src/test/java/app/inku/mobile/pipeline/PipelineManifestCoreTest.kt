package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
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
                input.put("parent", JSONObject().put("config", parent).put("composition_seed", row.opt("parent_seed") ?: JSONObject.NULL))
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
            SharedPipelineConfigRequest("en", "square", "default", renderSeed = 42, bundledPluginsEnabled = false),
        )
        assertEquals(canonical(expected), canonical(JSONObject(actual.configJson)))
    }

    @Test fun parentFitAndBackgroundAndRecordedLimitsArePassedToCore() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val limits = JSONObject().put("max_expanded_primitives", 123).put("max_expanded_per_instruction", 45)
            .put("schema_count_max", 67).put("max_instructions", 8)
        val request = SharedPipelineConfigRequest("en", "square", "default", renderSeed = 42,
            bundledPluginsEnabled = false, limits = limits, kind = "ddl")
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
}
