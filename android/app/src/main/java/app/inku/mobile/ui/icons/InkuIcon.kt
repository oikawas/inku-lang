package app.inku.mobile.ui.icons

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.DrawStyle
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathNode
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.vector.toPath
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import app.inku.mobile.ui.theme.Dimens
import app.inku.mobile.ui.theme.LocalUiTextScale
import org.json.JSONObject

/** The asset the build writes from Web `icons/inkuIconShapes.ts` (`syncInkuIcons`). */
internal const val INKU_ICONS_ASSET = "inku-icons/inku-icons.json"

/** The 16 x 16 grid of the ordinary icons (Web INKU_ICON_SHAPES), drawn with stroke-width 1.4. */
internal const val INKU_ICON_VIEW = 16f
internal const val INKU_ICON_STROKE = 1.4f

/** The 22 x 22 grid of the heading icons (Web INKU_HEADING_ICON_SHAPES), drawn with stroke-width 2. */
internal const val INKU_HEADING_ICON_VIEW = 22f
internal const val INKU_HEADING_ICON_STROKE = 2f

/** An SVG `fill` or `stroke`: none, the colour of the words beside it, or a colour of its own. */
internal sealed interface IconInk {
    data object None : IconInk
    data object Current : IconInk
    /** A fixed colour, `#rrggbb` (the inku logo's vermilion `#c44536`), as 0xAARRGGBB. */
    data class Fixed(val argb: Long) : IconInk
}

/** How one element is painted. `opacity` multiplies both the fill and the stroke. */
internal data class IconPaint(
    val fill: IconInk,
    val stroke: IconInk,
    val opacity: Float,
    val strokeWidth: Float,
    val dash: List<Float>?,
)

/** One element of a glyph, in its view box. */
internal sealed interface IconShape {
    val paint: IconPaint

    data class Rect(val x: Float, val y: Float, val width: Float, val height: Float, val rx: Float, override val paint: IconPaint) : IconShape
    data class Circle(val cx: Float, val cy: Float, val r: Float, override val paint: IconPaint) : IconShape
    data class Ellipse(val cx: Float, val cy: Float, val rx: Float, val ry: Float, override val paint: IconPaint) : IconShape
    data class Path(val nodes: List<PathNode>, override val paint: IconPaint) : IconShape {
        /** Built once, at the first draw (never in the JVM tests, which have no android Path). */
        val path by lazy { nodes.toPath() }
    }
}

/** A glyph read: its view box, what it draws, and what it could not read (empty for every shipped icon). */
internal data class InkuIconGlyph(val viewBox: Float, val shapes: List<IconShape>, val skipped: List<String>)

/** Both tables: [icons16] by name (Web INKU_ICON_SHAPES), [icons22] by name (Web INKU_HEADING_ICON_SHAPES). */
internal data class InkuIconTable(val icons16: Map<String, InkuIconGlyph>, val icons22: Map<String, InkuIconGlyph>) {
    companion object {
        val Empty = InkuIconTable(emptyMap(), emptyMap())
    }
}

/**
 * The Inku icons. Each value is the inside of an
 * `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"
 * stroke-linecap="round" stroke-linejoin="round">` (22 and 2 for the headings).
 * Read: `rect`, `circle`, `ellipse` and `path`, each with its own `fill`,
 * `stroke` (currentColor, none or `#rrggbb`), `opacity`, `stroke-width` and
 * `stroke-dasharray`. Anything else is named in [InkuIconGlyph.skipped] and not
 * drawn; the tests hold every shipped glyph to an empty list.
 *
 * The reader is apart from the drawing so that the JVM tests call it directly.
 */
internal object InkuIcons {
    private val element = Regex("""<([A-Za-z]+)((?:\s+[A-Za-z][A-Za-z0-9-]*="[^"]*")*)\s*/>""")
    private val attribute = Regex("""([A-Za-z][A-Za-z0-9-]*)="([^"]*)"""")
    private val hex = Regex("^#([0-9a-fA-F]{6})$")
    private val paintKeys = setOf("fill", "stroke", "opacity", "stroke-width", "stroke-dasharray")
    private val geometryKeys = mapOf(
        "rect" to setOf("x", "y", "width", "height", "rx"),
        "circle" to setOf("cx", "cy", "r"),
        "ellipse" to setOf("cx", "cy", "rx", "ry"),
        "path" to setOf("d"),
    )

    @Volatile private var loaded: InkuIconTable? = null

    /** Both tables, read once from the app's assets; empty if the asset cannot be read. */
    fun from(context: Context): InkuIconTable = loaded ?: synchronized(this) {
        loaded ?: runCatching {
            context.assets.open(INKU_ICONS_ASSET).use { parseAll(it.readBytes().decodeToString()) }
        }.getOrDefault(InkuIconTable.Empty).also { loaded = it }
    }

    fun parseAll(json: String): InkuIconTable {
        val root = JSONObject(json)
        fun table(key: String, view: Float, stroke: Float): Map<String, InkuIconGlyph> {
            val rows = root.getJSONObject(key)
            return rows.keys().asSequence().associateWith { parse(rows.getString(it), view, stroke) }
        }
        return InkuIconTable(
            icons16 = table("icons16", INKU_ICON_VIEW, INKU_ICON_STROKE),
            icons22 = table("icons22", INKU_HEADING_ICON_VIEW, INKU_HEADING_ICON_STROKE),
        )
    }

    fun parse(body: String, viewBox: Float = INKU_ICON_VIEW, strokeWidth: Float = INKU_ICON_STROKE): InkuIconGlyph {
        val shapes = mutableListOf<IconShape>()
        val skipped = mutableListOf<String>()
        var at = 0
        for (match in element.findAll(body)) {
            body.substring(at, match.range.first).takeIf(String::isNotBlank)?.let { skipped += it.trim() }
            at = match.range.last + 1
            val name = match.groupValues[1]
            val attributes = attribute.findAll(match.groupValues[2]).associate { it.groupValues[1] to it.groupValues[2] }
            val known = geometryKeys[name]
            if (known == null) {
                skipped += "<$name>"
                continue
            }
            attributes.keys.filterNot { it in known || it in paintKeys }.forEach { skipped += "$name@$it" }
            val shape = runCatching { shapeOf(name, attributes, strokeWidth) }.getOrNull()
            if (shape == null) skipped += match.value else shapes += shape
        }
        body.substring(at).takeIf(String::isNotBlank)?.let { skipped += it.trim() }
        return InkuIconGlyph(viewBox, shapes, skipped)
    }

    private fun shapeOf(name: String, a: Map<String, String>, strokeWidth: Float): IconShape? {
        fun number(key: String, default: Float? = null): Float = a[key]?.toFloat() ?: default ?: error("missing $key")
        val paint = paintOf(a, strokeWidth) ?: return null
        return when (name) {
            "rect" -> IconShape.Rect(number("x", 0f), number("y", 0f), number("width"), number("height"), number("rx", 0f), paint)
            "circle" -> IconShape.Circle(number("cx", 0f), number("cy", 0f), number("r"), paint)
            "ellipse" -> IconShape.Ellipse(number("cx", 0f), number("cy", 0f), number("rx"), number("ry"), paint)
            "path" -> IconShape.Path(PathParser().parsePathString(a["d"] ?: return null).toNodes(), paint)
            else -> null
        }
    }

    /** The svg's defaults: no fill, the stroke in currentColor at the grid's width, round caps and joins. */
    private fun paintOf(a: Map<String, String>, strokeWidth: Float): IconPaint? {
        fun ink(key: String, default: IconInk): IconInk? {
            val value = a[key] ?: return default
            return when {
                value == "none" -> IconInk.None
                value == "currentColor" -> IconInk.Current
                else -> hex.matchEntire(value)?.let { IconInk.Fixed(0xFF000000L or it.groupValues[1].toLong(16)) }
            }
        }
        return IconPaint(
            fill = ink("fill", IconInk.None) ?: return null,
            stroke = ink("stroke", IconInk.Current) ?: return null,
            opacity = a["opacity"]?.toFloat()?.coerceIn(0f, 1f) ?: 1f,
            strokeWidth = a["stroke-width"]?.toFloat() ?: strokeWidth,
            dash = a["stroke-dasharray"]?.split(Regex("[\\s,]+"))?.filter(String::isNotEmpty)?.map(String::toFloat),
        )
    }
}

/**
 * Web `InkuIcon.svelte`: an Inku icon drawn in [tint] (the words beside it).
 * 16dp, or 22dp for a [heading] (the settings page title), times the app's text
 * size setting and the system font scale, as Web's `calc(16px * --ui-text-scale)`.
 *
 * A decorative icon beside words passes no [contentDescription]: it carries no
 * semantics, so a screen reader does not read the words twice. An icon-only
 * button keeps its own name, on the button or here.
 *
 * A heading draws the 22 x 22 shape and nothing if there is none (a 16 shape is
 * never blown up to 22). `rail-logo-inku` has only a 22 shape; where it stands in
 * a 16 place it is drawn at 16dp.
 */
@Composable
internal fun InkuIcon(
    name: String,
    modifier: Modifier = Modifier,
    contentDescription: String? = null,
    heading: Boolean = false,
    tint: Color = LocalContentColor.current,
) {
    val table = InkuIcons.from(LocalContext.current)
    val glyph = if (heading) table.icons22[name] else table.icons16[name] ?: table.icons22[name]
    val side = (if (heading) Dimens.inkuHeadingIcon else Dimens.inkuIcon) *
        (LocalUiTextScale.current * LocalDensity.current.fontScale)
    val described = contentDescription?.let { label ->
        Modifier.semantics {
            this.contentDescription = label
            role = Role.Image
        }
    } ?: Modifier
    Canvas(modifier.then(described).size(side)) {
        glyph ?: return@Canvas
        scale(size.width / glyph.viewBox, size.height / glyph.viewBox, pivot = Offset.Zero) {
            glyph.shapes.forEach { drawIconShape(it, tint) }
        }
    }
}

private fun IconInk.colour(tint: Color, opacity: Float): Color? = when (this) {
    IconInk.None -> null
    IconInk.Current -> tint.copy(alpha = tint.alpha * opacity)
    is IconInk.Fixed -> Color(argb).copy(alpha = opacity)
}

private fun DrawScope.drawIconShape(shape: IconShape, tint: Color) {
    val paint = shape.paint
    // SVG paints the fill, then the stroke over it.
    val passes = buildList<Pair<DrawStyle, Color>> {
        paint.fill.colour(tint, paint.opacity)?.let { add(Fill to it) }
        paint.stroke.colour(tint, paint.opacity)?.let {
            add(
                Stroke(
                    width = paint.strokeWidth,
                    cap = StrokeCap.Round,
                    join = StrokeJoin.Round,
                    pathEffect = paint.dash?.takeIf { dash -> dash.isNotEmpty() }?.let { dash -> PathEffect.dashPathEffect(dash.toFloatArray()) },
                ) to it,
            )
        }
    }
    passes.forEach { (style, colour) ->
        when (shape) {
            is IconShape.Rect -> drawRoundRect(colour, Offset(shape.x, shape.y), Size(shape.width, shape.height), CornerRadius(shape.rx), style = style)
            is IconShape.Circle -> drawCircle(colour, shape.r, Offset(shape.cx, shape.cy), style = style)
            is IconShape.Ellipse -> drawOval(colour, Offset(shape.cx - shape.rx, shape.cy - shape.ry), Size(shape.rx * 2, shape.ry * 2), style = style)
            is IconShape.Path -> drawPath(shape.path, colour, style = style)
        }
    }
}

/**
 * A decorative icon on the left of words (Web's `<InkuIcon />` before a label):
 * the words stay, and the icon carries no semantics.
 */
@Composable
internal fun IconBeside(
    name: String,
    modifier: Modifier = Modifier,
    tint: Color = LocalContentColor.current,
    content: @Composable () -> Unit,
) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(Dimens.spaceXs)) {
        InkuIcon(name, tint = tint)
        content()
    }
}

/**
 * A menu's leading slot: the icon, or, for an item Web draws without one, the
 * same room left empty, so that the words of every item in the menu line up.
 */
@Composable
internal fun InkuIconSlot(name: String?) {
    if (name != null) {
        InkuIcon(name)
    } else {
        Spacer(Modifier.size(Dimens.inkuIcon * (LocalUiTextScale.current * LocalDensity.current.fontScale)))
    }
}
