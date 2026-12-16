package app.inku.mobile.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.PlacementEditor
import app.inku.mobile.pipeline.PlacementMark
import app.inku.mobile.pipeline.PlacementSubmission
import org.json.JSONObject

internal fun InkuUiState.usesPlacementDraft(item: HistoryItemEntity) =
    selectedHistory?.id == item.id && !lineageDetached

internal fun placementText(key: String, ja: Boolean) = when (key) {
    "words_changed" -> if (ja) "言葉を直した" else "words edited"
    "numbers_changed" -> if (ja) "言葉から離れた" else "moved from the words"
    "unplaced" -> if (ja) "まだ置いていない" else "not placed yet"
    "law_fitted" -> if (ja) "法則が合わせた" else "fitted by a law"
    "off_law" -> if (ja) "法則から外れた" else "off the law"
    "reference_moved" -> if (ja) "参照先が動いた" else "reference moved"
    "bind" -> if (ja) "結び直す" else "Bind again"
    "refit" -> if (ja) "法則に合わせ直す" else "Refit to the law"
    "again" -> if (ja) "置き直す" else "Reposition"
    "all" -> if (ja) "すべての句" else "All phrases"
    "placement" -> if (ja) "置き" else "Placement"
    "show" -> if (ja) "置きを見せる" else "Show placements"
    "llm" -> if (ja) "LLM を呼びます" else "Uses an LLM"
    else -> if (ja) "置きを更新できませんでした。" else "Could not update the placement."
}

internal fun PlacementEditor.tags(ja: Boolean) = marks.mapNotNull { mark ->
    mark.badges.takeIf { it.isNotEmpty() }?.let { badges ->
        DdlEditorPlacementTag(mark.end, badges.joinToString("") { " ［${placementText(it, ja)}］" }, mark.index, mark.start, mark.label)
    }
}

/** A changed source, work or model invalidates the pending consent. Explicit reposition has its own dialog. */
@Composable
internal fun rememberPlacementDraw(
    editor: PlacementEditor?, model: String, ja: Boolean, enabled: Boolean,
    draw: (PlacementSubmission) -> Unit,
): (PlacementSubmission) -> Unit {
    var waiting by remember(editor, model, enabled) { mutableStateOf<PlacementSubmission?>(null) }
    waiting?.let { request ->
        AlertDialog(
            onDismissRequest = { waiting = null },
            title = { Text(placementText("llm", ja), Modifier.testTag("placement-consent")) },
            text = { PlacementNotice(request.pending, ja, model) },
            dismissButton = { TextButton({ waiting = null }, Modifier.testTag("placement-cancel")) { Text(if (ja) "キャンセル" else "Cancel") } },
            confirmButton = { TextButton({ waiting = null; draw(request) }, enabled = enabled) {
                Text(if (ja) "描く" else "Draw")
            } },
        )
    }
    return { request ->
        if (enabled && editor?.source == request.source) {
            if (request.indices == null && request.pending > 0) waiting = request else draw(request)
        }
    }
}

@Composable
internal fun PlacementControls(
    editor: PlacementEditor, work: HistoryItemEntity?, ratio: Float, ja: Boolean, model: String,
    paper: PlacementPaperState, selected: Int?, enabled: Boolean, select: (PlacementMark) -> Unit,
    apply: (JSONObject?) -> Unit, reposition: (List<Int>) -> Unit, menu: Boolean = false,
) {
    var confirmation by remember(editor, work?.id, selected, model) { mutableStateOf<List<Int>?>(null) }
    var show by paper.visible
    var zoom by paper.zoom
    fun word(key: String) = placementText(key, ja)
    PlacementNotice(editor.pending, ja, model)
    if (editor.marks.isEmpty()) return
    if (menu) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        editor.marks.filter { it.kind != "angle" }.forEach { phrase ->
            FilterChip(selected == phrase.index, { select(phrase) }, { Text(phrase.label) })
        }
    }
    Row(Modifier.horizontalScroll(rememberScrollState()), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
        if (editor.marks.any { !it.row.isNull("overlay") }) {
            FilterChip(show, { show = !show }, { Text(word("show")) }, Modifier.testTag("show-placements"))
            if (show) {
                TextButton({ paper.pan.value = Offset.Zero; zoom = (zoom / 1.5f).coerceAtLeast(1f) }) { Text("−") }
                TextButton({ paper.pan.value = Offset.Zero; zoom = (zoom * 1.5f).coerceAtMost(6f) }) { Text("+") }
            }
        }
        val mark = editor.marks.find { it.index == selected && it.kind != "angle" }
        fun change(operation: String, index: Int?) {
            apply(runCatching { editor.rewrite(operation, index) }.getOrNull())
        }
        if (mark != null) {
            Text(mark.label, style = MaterialTheme.typography.labelMedium)
            if (mark.hasWords && (mark.state in setOf("numbers_changed", "unrecorded") || "reference_moved" in mark.flags)) {
                TextButton({ change("bind", mark.index) }, enabled = enabled) { Text(word("bind")) }
            }
            if ("off_law" in mark.flags) {
                TextButton({ change("refit", mark.index) }, enabled = enabled) { Text(word("refit")) }
            }
            if (work != null && mark.hasWords && (mark.state in setOf("placed", "unrecorded") || "reference_moved" in mark.flags)) {
                TextButton({ confirmation = listOf(mark.index) }, enabled = enabled) {
                    Text("${word("again")} · ${word("llm")} · $model")
                }
            }
        }
        if (editor.marks.any { "off_law" in it.flags }) {
            TextButton({ change("refit", null) }, enabled = enabled) { Text("${word("refit")} · ${word("all")}") }
        }
        if (work != null && editor.marks.any { it.hasWords }) {
            TextButton({ confirmation = emptyList() }, enabled = enabled) {
                Text("${word("again")} · ${word("all")} · ${word("llm")} · $model")
            }
        }
    }
    confirmation?.let { targets ->
        val label = targets.singleOrNull()?.let { i -> editor.marks.single { it.index == i }.label } ?: word("all")
        AlertDialog(
            onDismissRequest = { confirmation = null },
            title = { Text("${word("again")} · $label") },
            text = { Text("${word("llm")} · $model") },
            dismissButton = { TextButton({ confirmation = null }) { Text(if (ja) "キャンセル" else "Cancel") } },
            confirmButton = { TextButton({ confirmation = null; reposition(targets) }, enabled = enabled) { Text(word("again")) } },
        )
    }
    if (show) PlacementPaper(editor, work, ratio, zoom, selected, enabled, select, apply, paper)
}

@Composable
internal fun PlacementNotice(n: Int, ja: Boolean, model: String) {
    if (n <= 0) return
    val note = if (ja) "描くと、言葉を直した句とまだ置いていない句（計 ${n} 件）を LLM が置きます。"
        else "When you draw, the LLM places " + (if (n == 1) "this edited or unplaced phrase." else "these $n edited or unplaced phrases.")
    Text("${placementText("llm", ja)} · $model\n$note", style = MaterialTheme.typography.labelMedium)
}

internal class PlacementPaperState {
    val drags = app.inku.mobile.pipeline.PlacementDrags()
    var selected by mutableStateOf<Int?>(null)
    var error by mutableStateOf(false)
    val visible = mutableStateOf(false)
    val zoom = mutableFloatStateOf(1f)
    val pan = mutableStateOf(Offset.Zero)
}

private fun JSONObject.point(w: Float, h: Float, x: String = "cx", y: String = "cy") =
    Offset(getDouble(x).toFloat() * w, getDouble(y).toFloat() * h)

private fun JSONObject.path(w: Float, h: Float): List<Offset> {
    val a = point(w, h, "x", "y")
    val b = point(w, h, "x2", "y2")
    return when (getString("shape")) {
        "polyline" -> getJSONArray("points").let { points ->
            List(points.length()) { points.getJSONArray(it).let { p -> Offset(p.getDouble(0).toFloat() * w, p.getDouble(1).toFloat() * h) } }
        }
        "frame" -> listOf(a, Offset(b.x, a.y), b, Offset(a.x, b.y), a)
        else -> listOf(a, b)
    }
}

private fun JSONObject.distance(p: Offset, w: Float, h: Float): Float {
    if (getString("shape") == "turn") return (point(w, h) - p).getDistance()
    return path(w, h).zipWithNext().minOf { (a, b) ->
        val v = b - a
        val d = p - a
        val t = ((v.x * d.x + v.y * d.y) / v.getDistanceSquared().coerceAtLeast(0.001f)).coerceIn(0f, 1f)
        (d - v * t).getDistance()
    }
}

private fun DrawScope.drawMark(mark: JSONObject, color: Color, previous: Boolean = false, shift: Offset = Offset.Zero) {
    val effect = if (previous) PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 3.dp.toPx())) else null
    val w = size.width
    val h = size.height
    fun line(a: Offset, b: Offset) = drawLine(color, a + shift, b + shift, 2.dp.toPx(), pathEffect = effect)
    val path = mark.path(w, h)
    val radius = 9.dp.toPx()
    when (mark.getString("shape")) {
        "cross" -> {
            val p = path.first()
            for (v in listOf(Offset(radius, 0f), Offset(0f, radius))) line(p - v, p + v)
        }
        else -> {
            path.zipWithNext().forEach { (a, b) -> line(a, b) }
            if (mark.getString("shape") == "line") drawCircle(color, 4.dp.toPx(), path.first() + shift)
            if (mark.getString("shape") != "frame") drawCircle(color, 4.dp.toPx(), path.last() + shift)
        }
    }
}

@Composable
private fun PlacementPaper(
    editor: PlacementEditor, work: HistoryItemEntity?, ratio: Float, zoom: Float, selected: Int?,
    enabled: Boolean, select: (PlacementMark) -> Unit, apply: (JSONObject?) -> Unit,
    paper: PlacementPaperState,
) {
    val pan by paper.pan
    Box(Modifier.fillMaxWidth().height(176.dp).clipToBounds(), contentAlignment = androidx.compose.ui.Alignment.Center) {
        Box(Modifier.aspectRatio(ratio).graphicsLayer {
            scaleX = zoom
            scaleY = zoom
            translationX = pan.x
            translationY = pan.y
        }.background(Color.White)) {
            if (work != null) ArtworkPreview(work, Modifier.fillMaxSize(), fitArtwork = true)
            PlacementOverlay(editor, paper, selected, enabled, select, apply, zoom)
        }
    }
}

@Composable
internal fun PlacementOverlay(
    editor: PlacementEditor, paper: PlacementPaperState, selected: Int?, enabled: Boolean,
    select: (PlacementMark) -> Unit, apply: (JSONObject?) -> Unit, zoom: Float = 1f,
) {
    var pan by paper.pan
    var moving by remember(editor) { mutableStateOf<Int?>(null) }
    var shift by remember(editor) { mutableStateOf(Offset.Zero) }
    var turn by remember(editor) { mutableStateOf<JSONObject?>(null) }
    val marks = remember(editor) { editor.marks.mapNotNull { mark -> mark.row.optJSONObject("overlay")?.let { mark to it } } }
    Canvas(Modifier.fillMaxSize().testTag("placement-overlay").pointerInput(editor, zoom, enabled) {
        if (!enabled) return@pointerInput
        awaitEachGesture {
            val down = awaitFirstDown()
            val w = size.width.toFloat()
            val h = size.height.toFloat()
            val hit = marks.map { (m, shape) -> m to shape.distance(down.position, w, h) }
                .minByOrNull { it.second }?.takeIf { it.second * zoom <= 15.dp.toPx() }?.first
            if (hit == null && zoom == 1f) return@awaitEachGesture
            if (hit != null) down.consume()
            moving = hit?.index
            val start = down.position
            fun moved(end: Offset) = hit?.let {
                runCatching { paper.drags.move(editor, it.index, listOf(start.x, start.y, end.x, end.y, w, h).map { v -> v * zoom }) }.getOrNull()
            }
            try {
                while (true) {
                    val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                    if (change.isConsumed) break
                    if (hit == null) {
                        val next = pan + (change.position - change.previousPosition) * zoom
                        val dx = w * (zoom - 1) / 2
                        val dy = h * (zoom - 1) / 2
                        pan = Offset(next.x.coerceIn(-dx, dx), next.y.coerceIn(-dy, dy))
                    } else if ((change.position - start).getDistance() * zoom > viewConfiguration.touchSlop || shift != Offset.Zero) {
                        shift = change.position - start
                        if (hit.kind == "angle") turn = moved(change.position)?.optJSONObject("overlay")
                    }
                    // Moving the caret can reopen the IME and resize the paper. Finish
                    // calculating the drag in the original coordinate space first.
                    if (!change.pressed && hit != null) {
                        val result = if (shift != Offset.Zero) moved(change.position) else null
                        select(hit)
                        if (shift != Offset.Zero) apply(result)
                    }
                    change.consume()
                    if (!change.pressed) break
                }
            } finally {
                moving = null
                shift = Offset.Zero
                turn = null
            }
        }
    }) {
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { textSize = 12.dp.toPx() }
        marks.forEach { (mark, shape) ->
            val color = if (mark.index == selected) Color(0xFFCE3C00) else Color(0xFF00669B)
            val pos = if (moving == mark.index && mark.kind != "angle") shift else Offset.Zero
            val current = if (moving == mark.index) turn ?: shape else shape
            val center = current.point(size.width, size.height) + pos
            mark.row.optJSONObject("previous")?.let { old ->
                drawMark(old, color, true)
                drawLine(color, old.point(size.width, size.height), center, 1.dp.toPx())
            }
            drawMark(current, color, shift = pos)
            paint.color = if (mark.index == selected) 0xFFCE3C00.toInt() else 0xFF00669B.toInt()
            drawContext.canvas.nativeCanvas.drawText(mark.label, center.x + 3.dp.toPx(), center.y - 5.dp.toPx(), paint)
        }
    }
}
