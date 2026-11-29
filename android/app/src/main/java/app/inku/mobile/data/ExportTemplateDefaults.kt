package app.inku.mobile.data

import app.inku.mobile.data.db.ExportTemplateEntity
import app.inku.mobile.pipeline.SavedWorkCore
import app.inku.mobile.ui.export.PngExportSize
import org.json.JSONArray
import org.json.JSONObject

/** Android keeps only the shared defaults supported by its raster size limit. */
internal data class ExportTemplateDefaults(
    val templates: List<ExportTemplateEntity>,
    val excludedIds: List<String>,
) {
    companion object {
        fun load(now: Long): ExportTemplateDefaults = from(
            SavedWorkCore.call(JSONObject().put("action", "settings_defaults")).getJSONArray("export_templates"), now,
        )

        fun from(rows: JSONArray, now: Long): ExportTemplateDefaults {
            val templates = mutableListOf<ExportTemplateEntity>()
            val excludedIds = mutableListOf<String>()
            for (i in 0 until rows.length()) {
                val row = rows.getJSONObject(i)
                val id = row.getString("id")
                val height = row.getInt("y_px")
                if (height > PngExportSize.MAX_HEIGHT_PX) {
                    excludedIds += id
                } else {
                    // The UI composes the description in the reader's language.
                    templates += ExportTemplateEntity(id, row.getString("name"), "", height, templates.size, true, now)
                }
            }
            return ExportTemplateDefaults(templates, excludedIds)
        }
    }
}
