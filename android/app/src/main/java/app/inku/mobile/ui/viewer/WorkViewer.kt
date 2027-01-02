package app.inku.mobile.ui.viewer

import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import app.inku.mobile.data.model.CanvasAspects

internal fun workViewerCanvasRatio(aspect: String?): Float? = try {
    CanvasAspects.ratioFor(aspect).toFloat()
} catch (error: IllegalArgumentException) {
    if (error.message != "unknown_canvas_format") throw error
    null
}
