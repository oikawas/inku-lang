package app.inku.mobile.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue

/** Retain only the last committed display for this work. Read-only surfaces and
 * the editor share this path. No synchronous JNI is needed before a frame. */
@Composable
internal fun rememberDdlPresentation(
    source: String, analysis: app.inku.mobile.pipeline.PlacementEditor?, context: Any?,
    ja: Boolean, composing: Boolean = false,
): DdlPresentation? {
    val table = LocalCompositionRangeTable.current
    var previous by remember(context, table, ja) { mutableStateOf<DdlPresentation?>(null) }
    val next = remember(source, analysis, previous, composing) {
        val retained = previous?.mapped(source)
        val current = analysis?.takeIf { it.source == source }
        when {
            composing && retained != null -> retained
            current != null -> DdlPresentation(source,
                ddlNamedRanges(source, table, allQuotes = true, analysis = current), current.tags(ja))
            else -> retained
        }
    }
    androidx.compose.runtime.SideEffect { previous = next }
    return next
}
