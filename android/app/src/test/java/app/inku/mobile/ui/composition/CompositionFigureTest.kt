package app.inku.mobile.ui.composition

import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class CompositionFigureTest {
    /** The copy the build puts in the app's assets (`syncCompositionFigures`). */
    private val copy: String by lazy {
        File(checkNotNull(System.getProperty("inku.compositionFigures")) { "inku.compositionFigures is not set" }).readText()
    }

    /** Every figure is read whole: each element is one the drawing knows, and none is left out. */
    @Test fun everyFigureIsDrawnWithNothingLeftOut() {
        val figures = CompositionFigures.parseAll(copy)
        assertEquals(26, figures.size)
        figures.forEach { (id, figure) ->
            assertEquals(id, emptyList<String>(), figure.skipped)
            assertTrue(id, figure.shapes.isNotEmpty())
        }
        val raw = JSONObject(copy)
        val elements = raw.keys().asSequence().sumOf { Regex("<[A-Za-z]").findAll(raw.getString(it)).count() }
        assertEquals(elements, figures.values.sumOf { it.shapes.size })
        assertEquals(
            setOf("rect", "circle", "line", "path", "ellipse"),
            raw.keys().asSequence().flatMap { Regex("<([A-Za-z]+)").findAll(raw.getString(it)).map { m -> m.groupValues[1] } }.toSet(),
        )
    }

    /** The attributes are read as the SVG gives them: opacity, width, cap, dashes and the ellipse's turn. */
    @Test fun attributesAreReadAsWritten() {
        val figure = CompositionFigures.parse(
            """<line x1="4" y1="24.0" x2="44" y2="24.0" stroke="currentColor" stroke-width="1.0" stroke-opacity="0.55" stroke-linecap="round" stroke-dasharray="2 2"/>""" +
                """<ellipse cx="19.2" cy="28.8" rx="3.6" ry="1.73" transform="rotate(-28 19.2 28.8)" fill="none" stroke="currentColor" stroke-width="1.6"/>""" +
                """<circle cx="32.0" cy="32.0" r="5.4" fill="currentColor" fill-opacity="1.0"/>""",
        )
        assertEquals(emptyList<String>(), figure.skipped)
        val line = figure.shapes[0] as FigureShape.Line
        assertEquals(FigurePaint(false, 1f, true, 0.55f, 1f, true, listOf(2f, 2f)), line.paint)
        val ellipse = figure.shapes[1] as FigureShape.Ellipse
        assertEquals(-28f, ellipse.rotation)
        assertEquals(FigurePaint(false, 1f, true, 1f, 1.6f, false, null), ellipse.paint)
        assertEquals(FigurePaint(true, 1f, false, 1f, 1f, false, null), figure.shapes[2].paint)
    }

    /** An element or value it does not know is left out, and the rest still draws. */
    @Test fun anUnknownElementIsLeftOutWithoutAnError() {
        val figure = CompositionFigures.parse(
            """<polygon points="0,0 1,1" fill="currentColor"/><circle cx="1" cy="1" r="1" fill="red"/>""" +
                """<g><circle cx="2" cy="2" r="1" fill="currentColor"/></g>""",
        )
        assertEquals(1, figure.shapes.size)
        assertEquals(4, figure.skipped.size)
    }

    /**
     * Every form and law in the core's names table has a figure. The color laws
     * have none on Web or Swift either (Web `figures.ts` keys only these).
     */
    @Test fun everyNameInTheCoreTableHasAFigure() {
        val figures = CompositionFigures.parseAll(copy)
        val names = JSONObject(NativePipelineBridge.compositionNames())
        listOf("forms" to "id", "laws" to "code").forEach { (table, key) ->
            val rows = names.getJSONArray(table)
            val ids = (0 until rows.length()).map { rows.getJSONObject(it).getString(key) }
            assertTrue(table, ids.isNotEmpty())
            assertEquals(table, emptyList<String>(), ids.filterNot(figures::containsKey))
        }
    }

    /** The copy is Web `figures.ts` as `export-web-reference.mjs` exported it: same ids, same bodies. */
    @Test fun theCopyIsTheWebsTable() {
        val source = productFile("web/src/lib/features/composition-record/figures.ts").readText()
        val web = Regex("""^\s*"([^"]+)":\s*(".*")\s*,?\s*$""", RegexOption.MULTILINE).findAll(source)
            .associate { it.groupValues[1] to JSONObject("{\"v\":${it.groupValues[2]}}").getString("v") }
        val raw = JSONObject(copy)
        assertEquals(web, raw.keys().asSequence().associateWith(raw::getString))
    }
}
