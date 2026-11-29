package app.inku.mobile.data.model

import app.inku.mobile.pipeline.SavedWorkCore
import org.json.JSONObject

data class ColorCatalog(
    val id: String,
    val name: String,
    val sub: String,
    val subJa: String,
    val paletteNamesJa: List<String>,
    val map: Map<String, String>,
    val swatches: List<String> = ColorCatalogs.SWATCH_KEY_ORDER.mapNotNull { map[it] },
    val renderMap: Map<String, String> = map,
    internal val palette: Map<String, String> = emptyMap(),
)

/** The shared catalog table is loaded once and kept for the process. */
object ColorCatalogs {
    private val table by lazy { SavedWorkCore.call(JSONObject().put("action", "color_catalogs")) }
    private fun JSONObject.stringMap(): Map<String, String> = keys().asSequence().associateWith { getString(it) }
    val SWATCH_KEY_ORDER: List<String> by lazy {
        val order = table.getJSONArray("swatch_key_order")
        (0 until order.length()).map { order.getString(it) }
    }
    private val aliases: Map<String, String> by lazy { table.getJSONObject("renamed_catalog_ids").stringMap() }
    private val defaultId: String by lazy { table.getString("default_catalog_id") }
    val all: List<ColorCatalog> by lazy {
        val rows = table.getJSONArray("catalogs")
        (0 until rows.length()).map { index ->
            val row = rows.getJSONObject(index)
            val palette = row.getJSONArray("palette")
            val swatches = row.getJSONArray("swatches")
            val paints = (0 until palette.length()).map { palette.getJSONObject(it) }
            ColorCatalog(
                id = row.getString("id"), name = row.getString("name"), sub = row.getString("sub"),
                subJa = row.getString("sub_ja"), paletteNamesJa = paints.map { it.getString("name_ja") },
                map = row.getJSONObject("map").stringMap(),
                swatches = (0 until swatches.length()).map { swatches.getString(it) },
                renderMap = row.getJSONObject("render_color_map").stringMap(),
                palette = paints.associate { it.getString("name") to it.getString("code") },
            )
        }
    }
    private val byId: Map<String, ColorCatalog> by lazy { all.associateBy { it.id } }

    fun find(id: String?): ColorCatalog? = byId[id]
    fun get(id: String?): ColorCatalog = byId[id] ?: byId.getValue(defaultId)

    // Resolve historical IDs only for display; work snapshots keep their drawn-with ID and colors.
    fun currentDisplayCatalog(id: String?): ColorCatalog? = find(id?.let { aliases[it] ?: it } ?: defaultId)

}
