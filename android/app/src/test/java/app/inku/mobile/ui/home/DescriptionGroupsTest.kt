package app.inku.mobile.ui.home

import app.inku.mobile.data.db.DescriptionGroupFacts
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.NativePipelineBridge
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DescriptionGroupsTest {
    private val cases: JSONArray by lazy {
        JSONObject(productFile("server/tests/data/composition-rules-server-cases.json").readText()).getJSONArray("groups")
    }

    /** The table Server, Swift and core already read (`CompositionUpdateTests.swift`). */
    @Test fun sharedGroupsTableMatchesTheCore() {
        assertTrue(cases.length() > 0)
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val actual = JSONObject(NativePipelineBridge.descriptionGroups(case.getJSONObject("input").toString().toByteArray()).decodeToString())
            val expected = case.getJSONObject("expected")
            assertEquals("ok", actual.getString("outcome"))
            assertEquals("case $index", plain(expected.getJSONArray("groups")), plain(actual.getJSONArray("groups")))
            assertEquals(expected.getInt("total"), actual.getInt("total"))
        }
    }

    /** The table's `min_items` 1 case, built from Android works the way the library builds it. */
    @Test fun androidWorksReproduceTheSharedTable() {
        val case = (0 until cases.length()).map { cases.getJSONObject(it) }
            .single { it.getJSONObject("input").getInt("min_items") == 1 }
        val rows = case.getJSONObject("input").getJSONArray("items")
        val items = (0 until rows.length()).map { rows.getJSONObject(it) }.map { row ->
            item(row.getString("id"), row.getString("input"), createdAt = row.getLong("at"),
                starred = row.optBoolean("starred"), forRevision = row.optBoolean("for_revision"))
        }
        val facts = (0 until rows.length()).map { rows.getJSONObject(it) }.associate { row ->
            row.getString("id") to DescriptionGroupFacts(row.getString("id"), null, row.has("image_provenance"))
        }
        val groups = groupLibraryItemsByDescription(items, facts)
        val expected = case.getJSONObject("expected").getJSONArray("groups")
        assertEquals((0 until expected.length()).map { expected.getJSONObject(it).getString("key") }, groups.map { it.key })
        assertEquals((0 until expected.length()).map { index ->
            expected.getJSONObject(index).getJSONArray("member_ids").let { ids -> (0 until ids.length()).map(ids::getString) }
        }, groups.map { group -> group.items.map { it.id } })
        assertEquals(listOf("雪", "雨"), groups.map { it.title })
    }

    @Test fun requestPrefersSourceTextMarksImagesAndUsesTheSaveTime() {
        val longLine = "長".repeat(60)
        val items = listOf(
            item("batch", "秋の月", createdAt = 30L, updatedAt = 10L),
            item("typed", "春の海", createdAt = 20L, updatedAt = 99L),
            item("photo", "春の海", createdAt = 40L),
            item("long", "$longLine\n二行目", createdAt = 5L),
        )
        val facts = mapOf(
            "batch" to DescriptionGroupFacts("batch", "春の海", false),
            "typed" to DescriptionGroupFacts("typed", null, false),
            "photo" to DescriptionGroupFacts("photo", null, true),
            "long" to DescriptionGroupFacts("long", null, false),
        )
        val request = descriptionGroupsRequest(items, facts)
        assertEquals(1, request.getInt("min_items"))
        val rows = request.getJSONArray("items")
        assertEquals("春の海", rows.getJSONObject(0).getString("source_text"))
        assertTrue(rows.getJSONObject(1).isNull("source_text"))
        assertEquals(30L, rows.getJSONObject(0).getLong("at"))
        assertEquals("image", rows.getJSONObject(2).getString("image_provenance"))
        assertTrue(rows.getJSONObject(1).isNull("image_provenance"))

        val groups = groupLibraryItemsByDescription(items, facts)
        // The image work is left out; `source_text` joins the batch line to the typed words;
        // `created_at`, not the later `updated_at`, orders them.
        assertEquals(listOf(listOf("batch", "typed"), listOf("long")), groups.map { group -> group.items.map { it.id } })
        assertEquals("春の海", groups[0].title)
        assertEquals("長".repeat(48), groups[1].title)
    }

    // The compile-time org.json is Android's, which has no `similar`.
    private fun plain(value: Any?): Any? = when (value) {
        is JSONObject -> value.keys().asSequence().sorted().associateWith { plain(value.get(it)) }
        is JSONArray -> (0 until value.length()).map { plain(value.get(it)) }
        is Number -> value.toLong()
        else -> value
    }

    private fun item(
        id: String,
        input: String,
        createdAt: Long,
        updatedAt: Long = createdAt,
        starred: Boolean = false,
        forRevision: Boolean = false,
    ) = HistoryListItem(
        id = id,
        createdAt = createdAt,
        updatedAt = updatedAt,
        originalInput = input,
        normalizedDdl = null,
        stage1Model = null,
        stage2Model = null,
        renderHash = null,
        renderHashShort = id,
        colorCatalogId = null,
        canvasAspect = null,
        starred = starred,
        trashed = false,
        thumbnailPath = null,
        thumbnailWidth = null,
        thumbnailHeight = null,
        forRevision = forRevision,
    )
}
