package app.inku.mobile.pipeline

import app.inku.mobile.data.db.productFile
import app.inku.mobile.data.model.ColorCatalogs
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ColorCatalogCoreTest {
    private fun JSONObject.stringMap() = keys().asSequence().associateWith { getString(it) }

    @Test fun sharedFixtureAndCatalogFieldsMatchCore() {
        val fixture = JSONObject(productFile("core/crates/inku-pipeline/tests/fixtures/color-catalogs.json").readText())
        val cases = fixture.getJSONArray("cases")
        val allCase = (0 until cases.length()).map { cases.getJSONObject(it) }.single { it.getString("id") == "all" }
        val expected = allCase.getJSONObject("at")
        assertEquals(13, ColorCatalogs.all.size)
        ColorCatalogs.all.forEachIndexed { i, catalog -> assertEquals(expected.getString("/catalogs/$i/id"), catalog.id) }
        val expectedSwatches = expected.getJSONArray("/catalogs/0/swatches")
        assertEquals((0 until expectedSwatches.length()).map { expectedSwatches.getString(it) }, ColorCatalogs.all.first().swatches)
        assertEquals(expected.getString("/catalogs/0/render_color_map/palette:Deep Red"), ColorCatalogs.all.first().renderMap["palette:Deep Red"])
        val report = SavedWorkCore.call(JSONObject().put("action", "color_catalogs"))
        val rows = report.getJSONArray("catalogs")
        ColorCatalogs.all.forEachIndexed { i, catalog ->
            val row = rows.getJSONObject(i)
            val paints = row.getJSONArray("palette")
            val swatches = row.getJSONArray("swatches")
            assertEquals(row.getString("name"), catalog.name)
            assertEquals(row.getString("sub"), catalog.sub)
            assertEquals(row.getString("sub_ja"), catalog.subJa)
            assertEquals((0 until paints.length()).map { paints.getJSONObject(it).getString("name_ja") }, catalog.paletteNamesJa)
            assertEquals((0 until swatches.length()).map { swatches.getString(it) }, catalog.swatches)
            assertEquals(row.getJSONObject("map").stringMap(), catalog.map)
            assertEquals(row.getJSONObject("render_color_map").stringMap(), catalog.renderMap)
            assertEquals(19, catalog.renderMap.size)
            assertEquals((0 until paints.length()).map { paints.getJSONObject(it).getString("name") }, catalog.palette.keys.toList())
        }
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val id = row.getJSONObject("request").optString("id")
            if (id.isEmpty()) continue
            val expectedId = row.optJSONObject("at")?.optString("/catalog_id")
            if (!expectedId.isNullOrEmpty()) assertEquals(row.getString("id"), expectedId, ColorCatalogs.currentDisplayCatalog(id)?.id)
            else assertNull(row.getString("id"), ColorCatalogs.currentDisplayCatalog(id))
        }
        assertEquals(ColorCatalogs.get("default"), ColorCatalogs.get("unknown"))
    }

    @Test fun configRejectsAliasesAndUnknownIds() {
        val builder = SharedPipelineConfigBuilder(NativePipelineBridge)
        assertEquals("ink_season", ColorCatalogs.currentDisplayCatalog("japanese")?.id)
        for (id in listOf("japanese", "unknown")) {
            try {
                builder.build(SharedPipelineConfigRequest("ja", "square", id, renderSeed = 7L, plugins = PluginInstallation.bundled(false)))
                fail("$id must be refused")
            } catch (error: PipelineHostException) {
                assertEquals("unknown_color_catalog", error.message)
            }
        }
    }
}
