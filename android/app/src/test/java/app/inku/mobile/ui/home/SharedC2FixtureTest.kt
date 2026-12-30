package app.inku.mobile.ui.home

import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.LibrarySearchPlan
import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.data.db.LineageNodeEntity
import app.inku.mobile.data.lineage.LineageGraph
import app.inku.mobile.data.lineage.generationEdgesForWindow
import app.inku.mobile.llm.SharedProviderWire
import app.inku.mobile.pipeline.classifyProviderFailure
import app.inku.mobile.pipeline.providerFailureEvent
import app.inku.mobile.ui.HistorySortOrder
import java.io.File
import java.io.IOException
import java.net.SocketTimeoutException
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class SharedC2FixtureTest {
    private fun fixture(name: String) = JSONObject(File(requireNotNull(System.getProperty("inku.workPackFixtures")), name).readText())
    private fun JSONArray.strings() = (0 until length()).map { getString(it) }

    @Test fun providerFailuresMatchSharedFixtureAndHostEvents() {
        val cases = fixture("provider-failure-cases.json").getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val event = row.getJSONObject("event")
            val expected = row.getJSONObject("expected")
            val answer = SharedProviderWire.call(JSONObject().put("action", "classify_attempt_failure").put("event", event))
            assertEquals(row.getString("name"), expected.getString("outcome"), answer.getString("outcome"))
            if (expected.has("failure")) assertEquals(row.getString("name"), expected.getString("failure"), classifyProviderFailure(event))
        }
        assertEquals("provider_rejected", classifyProviderFailure(providerFailureEvent(IllegalArgumentException())))
        assertEquals("transport_timeout", classifyProviderFailure(providerFailureEvent(SocketTimeoutException())))
        assertEquals("transport_unavailable", classifyProviderFailure(providerFailureEvent(IOException())))
        assertEquals("rate_limited", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderRateLimitWaitException())))
        assertEquals("rate_limited", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderBudgetRejectedException("budget"))))
        assertEquals("transport_unavailable", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderRateStateException())))
        assertEquals("malformed_payload", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ProviderOutputLimitException())))
        assertEquals("semantic_violation", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ChatGptException("test", "semantic_violation", "retry"))))
        assertEquals("rate_limited", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ModelProviderHttpException(429, "test"))))
        assertEquals("schema_violation", classifyProviderFailure(providerFailureEvent(app.inku.mobile.llm.ModelProviderHttpException(400, "test", failure = "schema_violation"))))
    }

    @Test fun librarySearchMatchesSharedFixtureThroughScreenFilter() {
        val data = fixture("library-search-cases.json")
        val rows = data.getJSONArray("items")
        val items = (0 until rows.length()).map { i ->
            val row = rows.getJSONObject(i)
            val history = row.getJSONObject("history")
            val annotation = row.optJSONObject("annotation")
            fun JSONObject.nullable(key: String): String? = if (isNull(key)) null else getString(key)
            HistoryListItem(id = history.getString("id"), createdAt = 0, updatedAt = 0,
                originalInput = history.getString("input"), normalizedDdl = history.nullable("ddl"),
                stage1Model = history.nullable("stage1_model"), stage2Model = history.nullable("stage2_model"),
                renderHash = history.nullable("render_hash"), renderHashShort = "unused-in-fixture",
                colorCatalogId = history.nullable("catalog_id"), canvasAspect = history.nullable("render_canvas_aspect"),
                starred = false, trashed = false, thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null,
                annotationNote = annotation?.nullable("note"))
        }
        val plan = LibrarySearchPlan.forQuery("")
        val fields = plan.fields.map { listOf(it.name, it.record, it.keys.joinToString(","), it.transform.orEmpty()) }
        assertEquals(listOf(
            listOf("id", "history", "id", ""), listOf("description", "history", "input", ""),
            listOf("ddl", "history", "ddl", ""), listOf("render_hash", "history", "render_hash", ""),
            listOf("render_hash_short", "history", "render_hash", "last_4_uppercase"),
            listOf("stage1_model", "history", "stage1_model", ""), listOf("stage2_model", "history", "stage2_model", ""),
            listOf("color_catalog_id", "history", "catalog_id", ""),
            listOf("canvas_aspect", "history", "render_canvas_aspect", ""), listOf("annotation_note", "annotation", "note", ""),
            listOf("title", "history", "title", ""),
        ), fields)
        assertEquals("abc12345\n朝の海\n線\naabbccdd\nccdd\nclaude\ngemini\nsora\n16:9\n青い空\n", items[0].searchText)
        val unknown = plan.fields.last().copy(keys = listOf("unknown"))
        val error = runCatching { items.first().searchText(listOf(unknown)) }.exceptionOrNull()
        assertEquals("Unknown library search record/key: history/unknown", error?.message)
        val cases = data.getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val query = row.getString("query")
            val shared = row.getJSONArray("ids").strings().sorted()
            // Android has no titles. Only abc12345 matches these queries by title alone.
            // The percent and underscore also occur in def45678's note, which must still match.
            val expected = when (query) {
                "夕凪", "bLuE%_bAy", "%", "_" -> shared - "abc12345"
                else -> shared
            }
            assertEquals(query, expected, items.filter { LibrarySearchPlan.forQuery(query).matches(it) }.map { it.id }.sorted())
            assertEquals(query, expected, filterAndSortLibraryItems(items, query, false, HistorySortOrder.NewestFirst).map { it.id }.sorted())
        }
    }

    @Test fun lineageWindowMatchesSharedFixtureThroughGraph() {
        val data = fixture("lineage-window-cases.json")
        val rows = data.getJSONArray("edges")
        val edges = (0 until rows.length()).map { i ->
            val row = rows.getJSONObject(i)
            LineageEdgeEntity(row.getString("id"), row.getString("parent"), row.getString("child"), "test", at = i.toLong())
        }
        val nodes = (listOf("Z") + edges.flatMap { listOf(it.parentNodeId, it.childNodeId) }).distinct()
            .map { LineageNodeEntity(it, at = 0) }
        val cases = data.getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val row = cases.getJSONObject(i)
            val graph = requireNotNull(LineageGraph.build(row.getString("focus"), nodes, edges,
                descendantDepth = row.getInt("descendant_depth"), nodeLimit = row.getInt("node_limit"), pathOnly = row.getBoolean("path_only")))
            val actualNodes = graph.nodes.map { it.id }
            assertEquals(row.getString("name"), row.getJSONArray("nodes").strings(),
                if (row.getBoolean("path_only")) actualNodes else actualNodes.sorted())
            assertEquals(row.getString("name"), row.getJSONArray("edge_ids").strings().sorted(), graph.edges.map { it.id }.sorted())
            assertEquals(row.getString("name"), row.getBoolean("truncated"), graph.truncated)
        }
    }

    @Test fun aLimitedWindowKeepsTheOriginalGeneration() {
        val nodes = listOf("A", "B", "C").map { LineageNodeEntity(it, historyId = it, at = 0) }
        val edges = listOf(LineageEdgeEntity("e1", "A", "B", "test"), LineageEdgeEntity("e2", "B", "C", "test"))
        val item = HistoryItemEntity(id = "C", createdAt = 0, updatedAt = 0, originalInput = "雪",
            normalizedDdl = "", scoreJson = "{}", displaySvg = "", stage1Model = null, stage2Model = null,
            renderMetadataJson = "{}", renderHash = "", renderHashShort = "", colorCatalogId = "",
            canvasAspect = "", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        val graph = requireNotNull(LineageGraph.build("C", nodes, edges, histories = mapOf("C" to item), nodeLimit = 1))
        assertTrue(graph.truncated)
        assertEquals(3, (graph.nodes.single() as app.inku.mobile.data.lineage.LineageGraphNode.Work).history?.lineageGeneration)
        val missingNode = requireNotNull(LineageGraph.build("C", nodes.filter { it.id != "B" }, edges,
            histories = mapOf("C" to item), nodeLimit = 2))
        assertEquals(3, (missingNode.nodes.single() as app.inku.mobile.data.lineage.LineageGraphNode.Work).history?.lineageGeneration)
    }

    @Test fun generationInputIncludesOnlyWindowAndAncestorPath() {
        val edges = listOf(
            LineageEdgeEntity("ab", "A", "B", "test"),
            LineageEdgeEntity("bc", "B", "C", "test"),
            LineageEdgeEntity("cd", "C", "D", "test"),
            LineageEdgeEntity("bx", "B", "X", "test"),
        )
        val selected = generationEdgesForWindow(setOf("C", "D"), listOf(edges[2]), edges.associateBy { it.childNodeId })
        assertEquals(setOf("ab", "bc", "cd"), selected.map { it.id }.toSet())
        val cycle = listOf(LineageEdgeEntity("ab", "A", "B", "test"), LineageEdgeEntity("ba", "B", "A", "test"))
        assertEquals(setOf("ab", "ba"), generationEdgesForWindow(setOf("A", "B"), listOf(cycle[0]),
            cycle.associateBy { it.childNodeId }).map { it.id }.toSet())
    }
}
