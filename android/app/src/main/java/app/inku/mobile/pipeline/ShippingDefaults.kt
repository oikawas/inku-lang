package app.inku.mobile.pipeline

import org.json.JSONObject

/** Process-local shipping defaults supplied by the core. */
object ShippingDefaults {
    val values: JSONObject by lazy { SavedWorkCore.call(JSONObject().put("action", "pipeline_defaults")) }
    fun budget(): Map<String, Int> {
        val limits = values.getJSONObject("limits")
        val defaults = limits.getJSONObject("defaults")
        val structural = limits.getJSONObject("structural")
        val mapping = limits.getJSONObject("budget_mapping")
        val result = linkedMapOf<String, Int>()
        structural.keys().forEach { result[it] = structural.getInt(it) }
        mapping.keys().forEach { result[it] = defaults.getInt(mapping.getString(it)) }
        return result
    }
}
