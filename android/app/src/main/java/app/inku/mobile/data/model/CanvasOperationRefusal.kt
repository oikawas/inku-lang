package app.inku.mobile.data.model

import app.inku.mobile.ui.i18n.InkuFailure

/** Keep the recorded identity exact; a missing or unknown one cannot be exported. */
internal fun canvasAspectForExport(id: String?): String = try {
    CanvasAspects.normalize(id)
} catch (error: IllegalArgumentException) {
    if (error.message != "unknown_canvas_format") throw error
    throw InkuFailure("unknown_canvas_format") { it.exportInvalidCanvas }
}

internal fun canvasRatioForExport(id: String?): Double =
    CanvasAspects.ratioFor(canvasAspectForExport(id))

internal fun canvasAspectForRender(id: String?): String = try {
    CanvasAspects.normalize(id)
} catch (error: IllegalArgumentException) {
    if (error.message != "unknown_canvas_format") throw error
    throw InkuFailure("unknown_canvas_format") { it.renderInvalidCanvas }
}
