package app.inku.mobile.data.refinement

import app.inku.mobile.data.model.WorkColorSnapshot
import java.io.File
import java.math.BigInteger
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** The colors and touches of the phone's series, on the examples the iPhone reads too (`fixtures/phone-series-choices.json`). */
class SeriesOptionsTest {
    private val fixture = JSONObject(File(System.getProperty("inku.phoneSeriesChoices")!!).readText())

    private fun cases(name: String) = fixture.getJSONArray(name).also { assertTrue(it.length() > 0) }.objects()
    private fun JSONArray.objects() = (0 until length()).map(::getJSONObject)
    private fun JSONArray.strings() = (0 until length()).map { get(it).toString() }
    private fun JSONObject.colors() = getJSONObject("color_map").let { map -> map.keys().asSequence().associateWith(map::getString) }

    @Test
    fun theColorsAreTheSharedOnes() {
        for (case in cases("color_choice")) {
            val input = case.getJSONObject("input")
            val rows = input.getJSONArray("options").objects()
            val options = rows.map {
                if (it.getString("group") == "catalog_change") SeriesColorOption.Catalog(it.getString("catalog_id"), it.colors())
                else SeriesColorOption.Arrangement(BigInteger.ZERO, it.getString("catalog_id"), it.colors())
            }
            val chosen = SeriesColors.choose(
                input.getJSONObject("score").toString(), input.getString("svg"),
                WorkColorSnapshot(input.getString("catalog_id"), input.colors()),
                if (input.isNull("render_seed")) null else input.getString("render_seed"), options,
                input.getJSONArray("taken").objects().map { SeriesLook(it.opt("catalog_id") as? String, it.optJSONObject("color_map")) },
                input.getInt("count"),
            )
            val ids = chosen.map { option -> rows[options.indexOfFirst { it === option }].getString("id") }
            assertEquals(case.getString("name"), case.getJSONObject("expected").getJSONArray("ids").strings(), ids)
        }
    }

    @Test
    fun theToolsAreTheSharedOnes() {
        for (case in cases("uniform_tool_choice")) {
            val name = case.getString("name")
            val input = case.getJSONObject("input")
            val expected = case.getJSONObject("expected").getJSONArray("entries").objects()
            val source = ToolChangePlanner.source(input.getString("source"), input.getJSONObject("score").toString(), fixture.getJSONObject("config").toString())
            val options = ToolChangePlanner.uniformChoice(source, input.getJSONArray("excluded_tools").strings().toSet(), input.getInt("count"))
            assertEquals(name, expected.map { it.getString("ddl") }, options.map { it.ddl })
            assertEquals(name, expected.map { entry -> entry.getJSONObject("tools").let { tools -> tools.keys().asSequence().associate { it.toInt() to tools.getString(it) } } },
                options.map { it.tools })
            assertTrue(name, options.all { it.mode == ToolChangeMode.Uniform && it.source.tools.size == fixture.getJSONArray("tool_labels").length() })
        }
    }

    @Test
    fun whatTheSeriesUsedIsLeftOut() = runBlocking {
        for (case in cases("host_collection")) {
            val input = case.getJSONObject("input")
            val expected = case.getJSONObject("expected")
            val history = SeriesHistory(
                input.getJSONArray("works").objects().map { SeriesLook.of(it.toString()) },
                input.getJSONArray("edges").objects().map { SeriesEdge(it.getString("kind"), it.getString("parent"), it.getJSONObject("metadata").toString()) },
                "parent",
            )
            fun expected(key: String) = expected.getJSONArray(key).strings()
            assertEquals(expected("used_catalogs").toSet(), history.catalogs)
            assertEquals(expected("used_arrangements").toSet(), history.arrangements)
            assertEquals(expected("excluded_tools").toSet(), history.tools)
            val pages = input.getJSONArray("pages").let { all -> (0 until all.length()).map { all.getJSONArray(it).strings().map(::BigInteger) } }
            val asked = mutableListOf<BigInteger>()
            val found = SeriesColors.unusedArrangements(history.arrangements) { cursor ->
                asked += cursor
                val at = pages.indexOfFirst { cursor in it }
                ColorArrangementPage(pages[at], pages.getOrNull(at + 1)?.first(), BigInteger.TEN)
            }
            assertEquals(expected("arrangements"), found.map(BigInteger::toString))
            assertEquals("no page more than it takes", pages.map { it.first() }, asked)
        }
    }

    @Test
    fun recordsThatCannotBeReadCountForNothing() {
        val history = SeriesHistory(listOf(SeriesLook.of(null), SeriesLook.of("not json"), SeriesLook.of("""{"catalog_id":"a"}""")),
            listOf(SeriesEdge("tool_change", "parent", "{}"), SeriesEdge("color_arrangement_change", "parent", ""), SeriesEdge("catalog_change", "parent", "[]")), "parent")
        assertEquals(setOf("a"), history.catalogs)
        assertTrue(history.arrangements.isEmpty() && history.tools.isEmpty())
    }

    @Test
    fun aRefusalIsToldFromABrokenCall() {
        val refusing = RecordingVariantsBinding { """{"schema":"inku.saved-variants.v1","outcome":"refused","reason":"no_palette","detail":"no colors"}""" }
        val broken = RecordingVariantsBinding { """{"error":"invalid_request"}""" }
        fun plan(binding: RecordingVariantsBinding) = SavedColorArrangements.fromSaved("<svg/>", emptyMap(), "work", binding).page()
        assertThrows(SavedVariantRefused::class.java) { plan(refusing) }
        assertTrue(runCatching { plan(broken) }.exceptionOrNull() !is SavedVariantRefused)
    }
}
