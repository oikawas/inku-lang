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

internal fun formatVerticalCaption(text: String): String {
    val trimmed = text.trim()
    if (trimmed.isEmpty()) return ""
    return buildString(trimmed.length * 2) {
        trimmed.forEachIndexed { index, ch ->
            if (index > 0 && ch != '\n' && trimmed[index - 1] != '\n') append('\n')
            val mapped = when (ch) {
                'ー' -> '｜'
                '―', '—', '-' -> '｜'
                '（', '(' -> '︵'
                '）', ')' -> '︶'
                '「' -> '﹁'
                '」' -> '﹂'
                '『' -> '﹃'
                '』' -> '﹄'
                '【' -> '︻'
                '】' -> '︼'
                '［', '[' -> '﹇'
                '］', ']' -> '﹈'
                '〜', '~' -> '⌇'
                else -> ch
            }
            append(mapped)
        }
    }
}
