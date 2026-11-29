package app.inku.mobile.data

import app.inku.mobile.data.db.ExportTemplateEntity
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.export.PngExportSize
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ExportTemplateDefaultsTest {
    @Test fun coreDefaultsKeepTheCurrentTwoRows() {
        val raw = SavedWorkCore.call(JSONObject().put("action", "settings_defaults")).getJSONArray("export_templates")
        val defaults = ExportTemplateDefaults.from(raw, 123L)
        assertEquals(listOf(
            ExportTemplateEntity("png-1080", "PNG 1080px", "", 1080, 0, true, 123L),
            ExportTemplateEntity("png-2160", "PNG 2160px", "", 2160, 1, true, 123L),
        ), defaults.templates)
        val excluded = (0 until raw.length()).map { raw.getJSONObject(it) }
            .filter { it.getInt("y_px") > PngExportSize.MAX_HEIGHT_PX }.map { it.getString("id") }
        assertTrue(excluded.isNotEmpty())
        assertEquals(excluded, defaults.excludedIds)
        assertEquals(defaults, ExportTemplateDefaults.load(123L))
    }

    @Test fun heightLimitFiltersAnyIdAndKeepsCoreOrder() {
        val rows = JSONArray()
            .put(JSONObject().put("id", "too-tall").put("name", "Tall").put("y_px", PngExportSize.MAX_HEIGHT_PX + 1))
            .put(JSONObject().put("id", "fits").put("name", "Fits").put("description", "not used").put("y_px", PngExportSize.MAX_HEIGHT_PX))
            .put(JSONObject().put("id", "small").put("name", "Small").put("y_px", 100))
        val defaults = ExportTemplateDefaults.from(rows, 42L)
        assertEquals(listOf("too-tall"), defaults.excludedIds)
        assertEquals(listOf(
            ExportTemplateEntity("fits", "Fits", "", PngExportSize.MAX_HEIGHT_PX, 0, true, 42L),
            ExportTemplateEntity("small", "Small", "", 100, 1, true, 42L),
        ), defaults.templates)
    }
}
