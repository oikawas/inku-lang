package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class PluginWorkFixtureTest {
    private fun file(name: String) = JSONObject(productFile("persistence/fixtures/$name").readText())
    private fun ask(request: JSONObject) = JSONObject(NativePipelineBridge.savedWork(request.toString().encodeToByteArray()).decodeToString())
    private fun tree(value: Any?): Any? = when (value) {
        is JSONObject -> value.keys().asSequence().associateWith { tree(value.get(it)) }.toSortedMap()
        is JSONArray -> (0 until value.length()).map { tree(value.get(it)) }
        else -> value
    }
    private fun pointer(root: Any, path: String): Any = path.split('/').drop(1).fold(root) { node, key ->
        when (node) { is JSONObject -> node.get(key); is JSONArray -> node.get(key.toInt()); else -> error(path) }
    }
    @Test fun sharedActionCases() {
        val cases = file("plugin-work-cases.json").getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i); val result = ask(row.getJSONObject("request")); val checks = row.getJSONObject("at")
            checks.keys().forEach { path -> assertEquals("${row.getString("id")} $path", tree(checks.get(path)), tree(pointer(result, path))) }
        }
    }
    @Test fun sharedExportCases() {
        val cases = file("plugin-work-host-export.json").getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i); val input = row.getJSONObject("request")
            val result = app.inku.mobile.data.DdlExport.build(input.optString("ddl"), input.getString("language"),
                input.optJSONArray("definitions"), input.optJSONArray("summaries"), input.optJSONObject("exported_from") ?: JSONObject(),
                locks = input.optJSONArray("locks"))
            assertEquals(row.getString("id"), tree(row.getJSONObject("expected_file")), tree(result))
        }
    }
    @Test fun sharedContextCases() {
        val fixture = file("plugin-work-host-context.json"); val base = fixture.getJSONObject("base"); val cases = fixture.getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i); val kind = row.getString("work_kind")
            val context = JSONObject(base.getJSONObject("context").toString())
            if (row.has("lock_digest")) context.getJSONObject("document").getJSONArray("macro_locks").getJSONObject(0).put("digest", row.getString("lock_digest"))
            val request = JSONObject().put("action", "work_plugin_context").put("work_kind", kind).put("language", "ja")
                .put("disabled_packages", row.getJSONArray("disabled_packages"))
            when(kind) { "saved" -> request.put("context_bytes", context.toString()); "execution" -> request.put("snapshot_bytes", context.toString()); "legacy" -> request.put("legacy_bytes", "{\"metadata\":{}}") }
            if (row.has("draw_kind")) request.put("draw_kind", row.getString("draw_kind"))
            if (kind == "legacy" || row.optString("draw_kind") == "description") request.put("manifest", base.getJSONObject("manifest"))
            val expected = JSONObject(base.getJSONObject("expected").toString()); val overrides = row.getJSONObject("expected_overrides")
            overrides.keys().forEach { expected.put(it, overrides.get(it)) }
            val result = ask(request); assertEquals(row.getString("id"), "ok", result.getString("outcome"))
            expected.keys().forEach { key -> assertEquals("${row.getString("id")} $key", tree(expected.get(key)), tree(result.get(key))) }
            if (kind == "saved" || kind == "execution") {
                val disabled = row.getJSONArray("disabled_packages")
                val enabled = (0 until disabled.length()).none { disabled.getString(it) == BUNDLED_PLUGIN_PACKAGE }
                val adapter = SharedPipelineConfigBuilder(NativePipelineBridge).workPluginContext(kind, "ja", PluginInstallation.bundled(enabled),
                    contextBytes = context.toString().takeIf { kind == "saved" },
                    snapshotBytes = context.toString().takeIf { kind == "execution" },
                    manifest = base.getJSONObject("manifest"), drawKind = row.optString("draw_kind").ifEmpty { null })
                expected.keys().forEach { key -> assertEquals("adapter ${row.getString("id")} $key", tree(expected.get(key)), tree(adapter.get(key))) }
            }
        }
    }
    @Test fun sharedImportedCatalogCases() {
        val bundle = JSONObject(NativePipelineBridge.pluginPackage(JSONObject().put("action", "bundled_nature").toString().encodeToByteArray()).decodeToString())
        val word = JSONObject(bundle.getString("text")).getJSONArray("words").getJSONObject(0).getJSONObject("definition")
        val cases = file("plugin-work-host-catalog.json").getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i); val input = row.getJSONObject("input"); val definition = JSONObject(word.toString()).put("version", input.getString("version"))
            input.optJSONObject("definition_changes")?.let { changes -> changes.keys().forEach { definition.put(it, changes.get(it)) } }
            val context = SharedPipelineConfigBuilder(NativePipelineBridge).workPluginContext("new", "en", PluginInstallation.DEFAULT,
                listOf(ImportedPluginDefinition(definition.toString(), input.getString("note"))))
            val expected = row.getJSONObject("expected")
            assertEquals(row.getString("id"), tree(expected.getJSONArray("diagnostics")), tree(context.getJSONArray("diagnostics")))
            assertEquals(expected.getString("summary"), context.getJSONArray("summaries").getString(0))
            assertEquals(expected.getString("qualified_name"), context.getJSONArray("locks").getJSONObject(0).getString("qualified_name"))
        }
    }
}
