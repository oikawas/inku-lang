package app.inku.mobile.pipeline

/** A missing setting has a default. A missing work record has no display value. */
enum class PositionNotation(val wire: String) {
    Words("words"), Numbers("numbers");

    companion object {
        fun forWork(route: String?, context: org.json.JSONObject?): PositionNotation? {
            if (route != "read_and_draw" || context?.optJSONObject("image_ddl") != null) return null
            return recorded(context?.optJSONObject("config")?.optJSONObject("description_ddl")?.optString("placement"))
        }

        fun recorded(value: String?): PositionNotation? = entries.firstOrNull { it.wire == value }
    }
}
