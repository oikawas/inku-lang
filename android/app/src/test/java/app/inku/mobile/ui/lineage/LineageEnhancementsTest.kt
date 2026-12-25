package app.inku.mobile.ui.lineage

import app.inku.mobile.data.lineage.LineageGraphEdge
import app.inku.mobile.data.lineage.LineageGraphNode
import app.inku.mobile.data.lineage.LineageGraphResult
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LineageEnhancementsTest {
    private fun sampleGraph(): LineageGraphResult {
        val root = LineageGraphNode.Work("n1", "visible", 1000L, null, 2, null, null, null)
        val childA = LineageGraphNode.Work("n2", "visible", 2000L, null, 1, null, null, null)
        val childB = LineageGraphNode.Work("n3", "visible", 2500L, null, 0, null, null, null)
        val grandA = LineageGraphNode.Work("n4", "visible", 3000L, null, 0, null, null, null)
        val edges = listOf(
            LineageGraphEdge("e1", "n1", "n2", "layout_change", JSONObject(), 2000L),
            LineageGraphEdge("e2", "n1", "n3", "color_change", JSONObject(), 2500L),
            LineageGraphEdge("e3", "n2", "n4", "touch_change", JSONObject(), 3000L),
        )
        return LineageGraphResult("n4", listOf(root, childA, childB, grandA), edges, 2, 200)
    }

    @Test
    fun collapsingBranchHidesDescendantsAndCountsThem() {
        val graph = sampleGraph()
        val vis = computeVisibleLineageNodes(graph, setOf("n2"))
        assertEquals(listOf("n1", "n2", "n3"), vis.visibleNodes.map { it.id })
        assertEquals(2, vis.visibleEdges.size)
        assertEquals(1, vis.hiddenDescendantCounts["n2"])

        val visRoot = computeVisibleLineageNodes(graph, setOf("n1"))
        assertEquals(listOf("n1"), visRoot.visibleNodes.map { it.id })
        assertEquals(0, visRoot.visibleEdges.size)
        assertEquals(3, visRoot.hiddenDescendantCounts["n1"])
    }

    @Test
    fun colophonWalksFromOriginToFocus() {
        val graph = sampleGraph()
        val ja = buildLineageColophon(graph, "n4", isEnglish = false)
        assertTrue(ja.contains("奥書"))
        assertTrue(ja.contains("世代数：3"))
        assertTrue(ja.contains("第1世代"))
        assertTrue(ja.contains("第3世代"))
        // Each generation is named as the lineage card names it (2026-12-09),
        // not by the stored value of its edge.
        assertTrue(ja.contains("第1世代・起点"))
        assertTrue(ja.contains("第2世代・配置"))
        assertTrue(ja.contains("第3世代・タッチ"))
        assertFalse(ja.contains("layout_change"))
        assertFalse(ja.contains("touch_change"))

        val en = buildLineageColophon(graph, "n4", isEnglish = true)
        assertTrue(en.contains("Colophon"))
        assertTrue(en.contains("Generations: 3"))
        assertTrue(en.contains("Gen 1 · Origin"))
        assertTrue(en.contains("Gen 2 · Placement"))
        assertTrue(en.contains("Gen 3 · Touch"))
    }
}
