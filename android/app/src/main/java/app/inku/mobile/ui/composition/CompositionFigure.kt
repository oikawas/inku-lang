package app.inku.mobile.ui.composition

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.DrawStyle
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathNode
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.vector.toPath
import androidx.compose.ui.platform.LocalContext
import org.json.JSONObject

/** The asset the build copies from the Apple package (`syncCompositionFigures`). */
internal const val COMPOSITION_FIGURES_ASSET = "composition-figures/composition-figures.json"

/** The figures' coordinate box, Web `FIGURE_VIEW_BOX` "0 0 48 48". */
internal const val FIGURE_VIEW_SIZE = 48f

/** How an element is painted: SVG `fill`, `stroke` and their attributes, in `currentColor`. */
internal data class FigurePaint(
    val fill: Boolean,
    val fillOpacity: Float,
    val stroke: Boolean,
    val strokeOpacity: Float,
    val strokeWidth: Float,
    val roundCap: Boolean,
    val dash: List<Float>?,
)

/** One element of a figure, in the 48×48 box. */
internal sealed interface FigureShape {
    val paint: FigurePaint

    data class Rect(val x: Float, val y: Float, val width: Float, val height: Float, val rx: Float, override val paint: FigurePaint) : FigureShape
    data class Circle(val cx: Float, val cy: Float, val r: Float, override val paint: FigurePaint) : FigureShape
    data class Line(val x1: Float, val y1: Float, val x2: Float, val y2: Float, override val paint: FigurePaint) : FigureShape
    data class Ellipse(val cx: Float, val cy: Float, val rx: Float, val ry: Float, val rotation: Float, override val paint: FigurePaint) : FigureShape
    data class Path(val nodes: List<PathNode>, override val paint: FigurePaint) : FigureShape
}

/** A figure read: the elements it draws, and the elements it could not read and leaves out. */
internal data class Figure(val shapes: List<FigureShape>, val skipped: List<String>)

/**
 * The approved Web figures (`features/composition-record/figures.ts`, copied
 * into `composition-figures.json` by `export-web-reference.mjs`): each value is
 * the children of an `<svg viewBox="0 0 48 48">` drawn in `currentColor`. Only
 * what they use is read: `rect`, `circle`, `line`, `ellipse` (with a
 * `rotate(a cx cy)` transform) and `path`; an element or value outside that is
 * left out, never drawn wrong and never an error.
 */
internal object CompositionFigures {
    private val element = Regex("""<([A-Za-z]+)((?:\s+[A-Za-z][A-Za-z0-9-]*="[^"]*")*)\s*/>""")
    private val attribute = Regex("""([A-Za-z][A-Za-z0-9-]*)="([^"]*)"""")
    private val rotate = Regex("""^\s*rotate\(\s*(-?[\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)\s*\)\s*$""")

    @Volatile private var loaded: Map<String, Figure>? = null

    /** The figures by form id and law code, read once from the app's assets; none if the asset cannot be read. */
    fun from(context: Context): Map<String, Figure> = loaded ?: synchronized(this) {
        loaded ?: runCatching {
            context.assets.open(COMPOSITION_FIGURES_ASSET).use { parseAll(it.readBytes().decodeToString()) }
        }.getOrDefault(emptyMap()).also { loaded = it }
    }

    fun parseAll(json: String): Map<String, Figure> {
        val table = JSONObject(json)
        return table.keys().asSequence().associateWith { parse(table.optString(it)) }
    }

    fun parse(body: String): Figure {
        val shapes = mutableListOf<FigureShape>()
        val skipped = mutableListOf<String>()
        var at = 0
        for (match in element.findAll(body)) {
            body.substring(at, match.range.first).takeIf(String::isNotBlank)?.let { skipped += it.trim() }
            at = match.range.last + 1
            val attributes = attribute.findAll(match.groupValues[2]).associate { it.groupValues[1] to it.groupValues[2] }
            val shape = runCatching { shapeOf(match.groupValues[1], attributes) }.getOrNull()
            if (shape == null) skipped += match.value else shapes += shape
        }
        body.substring(at).takeIf(String::isNotBlank)?.let { skipped += it.trim() }
        return Figure(shapes, skipped)
    }

    private fun shapeOf(name: String, a: Map<String, String>): FigureShape? {
        fun number(key: String, default: Float? = null): Float = a[key]?.toFloat() ?: default ?: error("missing $key")
        val paint = paintOf(a) ?: return null
        if (name != "ellipse" && "transform" in a) return null
        return when (name) {
            "rect" -> FigureShape.Rect(number("x", 0f), number("y", 0f), number("width"), number("height"), number("rx", 0f), paint)
            "circle" -> FigureShape.Circle(number("cx", 0f), number("cy", 0f), number("r"), paint)
            // A line has no inside to fill, whatever its `fill`.
            "line" -> FigureShape.Line(number("x1", 0f), number("y1", 0f), number("x2", 0f), number("y2", 0f), paint.copy(fill = false))
            "ellipse" -> {
                val cx = number("cx", 0f)
                val cy = number("cy", 0f)
                val rotation = a["transform"]?.let { transform ->
                    val (angle, px, py) = rotate.find(transform)?.destructured ?: return null
                    // Only a turn about the ellipse's own centre is the rotation drawn here.
                    if (px.toFloat() != cx || py.toFloat() != cy) return null
                    angle.toFloat()
                } ?: 0f
                FigureShape.Ellipse(cx, cy, number("rx"), number("ry"), rotation, paint)
            }
            "path" -> FigureShape.Path(PathParser().parsePathString(a["d"] ?: return null).toNodes(), paint)
            else -> null
        }
    }

    /** SVG paint: `fill` defaults to the colour (here `currentColor`), `stroke` to none, width 1, cap butt. */
    private fun paintOf(a: Map<String, String>): FigurePaint? {
        fun painted(key: String, default: Boolean): Boolean? = when (a[key]) {
            null -> default
            "none" -> false
            "currentColor" -> true
            else -> null
        }
        val fill = painted("fill", true) ?: return null
        val stroke = painted("stroke", false) ?: return null
        val cap = when (a["stroke-linecap"]) {
            null, "butt" -> false
            "round" -> true
            else -> return null
        }
        return FigurePaint(
            fill = fill,
            fillOpacity = a["fill-opacity"]?.toFloat() ?: 1f,
            stroke = stroke,
            strokeOpacity = a["stroke-opacity"]?.toFloat() ?: 1f,
            strokeWidth = a["stroke-width"]?.toFloat() ?: 1f,
            roundCap = cap,
            dash = a["stroke-dasharray"]?.split(Regex("[\\s,]+"))?.filter(String::isNotEmpty)?.map(String::toFloat),
        )
    }
}

/**
 * Web `CompositionFigure` / Swift `CompositionFigure`: a form's or law's small
 * figure drawn in [color] (the text beside it). A key with no figure draws nothing.
 */
@Composable
internal fun CompositionFigure(id: String, color: Color, modifier: Modifier = Modifier) {
    val figure = CompositionFigures.from(LocalContext.current)[id] ?: return
    Canvas(modifier) {
        scale(size.width / FIGURE_VIEW_SIZE, size.height / FIGURE_VIEW_SIZE, pivot = Offset.Zero) {
            figure.shapes.forEach { drawFigureShape(it, color) }
        }
    }
}

private fun DrawScope.drawFigureShape(shape: FigureShape, color: Color) {
    val paint = shape.paint
    val styles = buildList<Pair<DrawStyle, Float>> {
        // SVG paints the fill, then the stroke over it.
        if (paint.fill) add(Fill to paint.fillOpacity)
        if (paint.stroke) {
            add(
                Stroke(
                    width = paint.strokeWidth,
                    cap = if (paint.roundCap) StrokeCap.Round else StrokeCap.Butt,
                    pathEffect = paint.dash?.takeIf { it.isNotEmpty() }?.let { PathEffect.dashPathEffect(it.toFloatArray()) },
                ) to paint.strokeOpacity,
            )
        }
    }
    styles.forEach { (style, opacity) ->
        val tint = color.copy(alpha = color.alpha * opacity.coerceIn(0f, 1f))
        when (shape) {
            is FigureShape.Rect -> drawRoundRect(tint, Offset(shape.x, shape.y), Size(shape.width, shape.height), CornerRadius(shape.rx), style = style)
            is FigureShape.Circle -> drawCircle(tint, shape.r, Offset(shape.cx, shape.cy), style = style)
            is FigureShape.Line -> if (style is Stroke) {
                drawLine(tint, Offset(shape.x1, shape.y1), Offset(shape.x2, shape.y2), style.width, style.cap, style.pathEffect)
            }
            is FigureShape.Ellipse -> rotate(shape.rotation, Offset(shape.cx, shape.cy)) {
                drawOval(tint, Offset(shape.cx - shape.rx, shape.cy - shape.ry), Size(shape.rx * 2, shape.ry * 2), style = style)
            }
            is FigureShape.Path -> drawPath(shape.nodes.toPath(), tint, style = style)
        }
    }
}
