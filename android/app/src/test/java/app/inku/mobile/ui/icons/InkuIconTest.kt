package app.inku.mobile.ui.icons

import androidx.compose.ui.graphics.vector.PathParser
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class InkuIconTest {
    /** The JSON the build writes from Web `inkuIconShapes.ts` (`syncInkuIcons`). */
    private val copy: String by lazy {
        File(checkNotNull(System.getProperty("inku.icons")) { "inku.icons is not set" }).readText()
    }

    /** Web's table, read here from the .ts by the test itself, not by the build's task. */
    private val webTables: Map<String, LinkedHashMap<String, String>> by lazy {
        val ts = File(checkNotNull(System.getProperty("inku.iconShapesTs")) { "inku.iconShapesTs is not set" }).readLines()
        val entry = Regex("""^\s*"([^"]+)":\s*(".*"),\s*$""")
        fun table(name: String): LinkedHashMap<String, String> {
            val start = ts.indexOfFirst { it.startsWith("export const $name = {") }
            assertTrue(name, start >= 0)
            val rows = LinkedHashMap<String, String>()
            for (line in ts.drop(start + 1)) {
                if (line.startsWith("}")) break
                val match = checkNotNull(entry.matchEntire(line)) { "not an entry: $line" }
                rows[match.groupValues[1]] = JSONObject("{\"v\":${match.groupValues[2]}}").getString("v")
            }
            return rows
        }
        mapOf("icons16" to table("INKU_ICON_SHAPES"), "icons22" to table("INKU_HEADING_ICON_SHAPES"))
    }

    /** Names, not a count: a count fails on every icon the Web adds. */
    @Test fun everyWebIconIsRead() {
        val table = InkuIcons.parseAll(copy)
        assertEquals(webTables.getValue("icons16").keys, table.icons16.keys)
        assertEquals(webTables.getValue("icons22").keys, table.icons22.keys)
        assertTrue(table.icons16.keys.containsAll(listOf("btn-placement", "btn-caption-horizontal", "btn-caption-vertical")))
        table.icons16.values.forEach { assertEquals(INKU_ICON_VIEW, it.viewBox) }
        table.icons22.values.forEach { assertEquals(INKU_HEADING_ICON_VIEW, it.viewBox) }
    }

    /** Every element of every icon is one the drawing reads; nothing is left out. */
    @Test fun nothingIsSkipped() {
        val table = InkuIcons.parseAll(copy)
        val raw = JSONObject(copy)
        listOf("icons16" to table.icons16, "icons22" to table.icons22).forEach { (key, glyphs) ->
            val bodies = raw.getJSONObject(key)
            glyphs.forEach { (name, glyph) ->
                assertEquals("$key/$name", emptyList<String>(), glyph.skipped)
                assertEquals("$key/$name", Regex("<[A-Za-z]").findAll(bodies.getString(name)).count(), glyph.shapes.size)
            }
        }
    }

    @Test fun everyPathParses() {
        val raw = JSONObject(copy)
        var paths = 0
        listOf("icons16", "icons22").forEach { key ->
            val bodies = raw.getJSONObject(key)
            bodies.keys().forEach { name ->
                Regex("""<path\b[^>]*\sd="([^"]*)"""").findAll(bodies.getString(name)).forEach { match ->
                    val nodes = PathParser().parsePathString(match.groupValues[1]).toNodes()
                    assertTrue("$key/$name", nodes.isNotEmpty())
                    paths++
                }
            }
        }
        assertTrue(paths > 100)
    }

    /** The copy is the .ts, character for character and name for name. */
    @Test fun theCopyIsWebsTable() {
        val raw = JSONObject(copy)
        webTables.forEach { (key, web) ->
            val copied = raw.getJSONObject(key)
            assertEquals(key, web.keys, copied.keys().asSequence().toSet())
            web.forEach { (name, body) -> assertEquals("$key/$name", body, copied.getString(name)) }
        }
    }

    /** The defaults and each element's own paint, as the svg reads them. */
    @Test fun paintIsReadAsWritten() {
        val table = InkuIcons.parseAll(copy)
        val close = table.icons16.getValue("btn-close").shapes.single().paint
        assertEquals(IconPaint(IconInk.None, IconInk.Current, 1f, 1.4f, null), close)
        assertEquals(1.8f, table.icons16.getValue("nav-chevron-left").shapes.single().paint.strokeWidth)
        assertEquals(2f, table.icons22.getValue("set-display").shapes.first().paint.strokeWidth)
        val simple = table.icons16.getValue("rail-ui-mode-simple").shapes
        assertEquals(listOf(1.2f, 1.8f), simple[1].paint.dash)
        assertEquals(0.35f, simple[1].paint.opacity)
        val filled = table.icons16.getValue("btn-star-filled").shapes.single().paint
        assertEquals(IconInk.Current, filled.fill)
        assertEquals(IconInk.Current, filled.stroke)
        val dot = table.icons16.getValue("tab-image").shapes.last().paint
        assertEquals(IconInk.Current, dot.fill)
        assertEquals(IconInk.None, dot.stroke)
        val logo = table.icons22.getValue("rail-logo-inku").shapes
        assertTrue(logo.all { it is IconShape.Rect && it.paint.stroke == IconInk.None })
        assertTrue(logo.any { it.paint.fill == IconInk.Fixed(0xFFC44536) })
        assertTrue(table.icons16.getValue("set-db").shapes.first() is IconShape.Ellipse)
    }

    @Test fun anUnknownElementOrAttributeIsNamed() {
        val glyph = InkuIcons.parse(
            """<polygon points="0,0 1,1" /><circle cx="1" cy="1" r="1" fill="red" />""" +
                """<path d="M1 1h2" transform="rotate(4)" /><rect x="1" y="1" width="2" height="2" />""",
        )
        assertEquals(2, glyph.shapes.size)
        assertEquals(3, glyph.skipped.size)
        assertTrue(glyph.skipped.contains("<polygon>"))
        assertTrue(glyph.skipped.contains("path@transform"))
    }
}
