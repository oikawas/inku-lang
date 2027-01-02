package app.inku.mobile.pipeline

/** The author's choice for a new drawing. The layer runs only when asked. */
enum class SketchMode(val wire: String) {
    Off("off"),
    On("on"),
}

/** Transport for a new request or for replaying saved text without a provider call. */
data class SketchInput(
    val requested: Boolean = false,
    val text: String? = null,
    val grain: String? = null,
    val claimedState: String? = null,
)
