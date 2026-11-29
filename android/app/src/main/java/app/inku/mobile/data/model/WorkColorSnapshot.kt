package app.inku.mobile.data.model

import org.json.JSONObject

data class WorkColorSnapshot(
    val catalogId: String,
    val colorMap: Map<String, String>,
    val catalogName: String? = null,
    val catalogSub: String? = null,
)

fun workDrawnCatalogId(renderMetadataJson: String, fallbackCatalogId: String? = null): String {
    val metadata = runCatching { JSONObject(renderMetadataJson) }.getOrNull()
    return (metadata?.opt("render_color_catalog_id") as? String)?.takeIf { it.isNotBlank() }
        ?: (metadata?.opt("catalog_id") as? String)?.takeIf { it.isNotBlank() }
        ?: fallbackCatalogId?.takeIf { it.isNotBlank() }
        ?: "default"
}

fun workColorSnapshot(renderMetadataJson: String): WorkColorSnapshot? = runCatching {
    val metadata = JSONObject(renderMetadataJson)
    val colorMap = metadata.optJSONObject("render_color_map")
    if (colorMap == null || colorMap.length() == 0) {
        return null
    }
    WorkColorSnapshot(
        catalogId = workDrawnCatalogId(renderMetadataJson),
        colorMap = colorMap.keys().asSequence().associateWith { colorMap.get(it).toString() },
        catalogName = metadata.optString("render_color_catalog_name"),
        catalogSub = metadata.optString("render_color_catalog_sub"),
    )
}.getOrNull()
