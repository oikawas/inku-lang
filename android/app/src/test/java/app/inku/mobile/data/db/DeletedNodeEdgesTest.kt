package app.inku.mobile.data.db

import org.junit.Assert.assertEquals
import org.junit.Test

class DeletedNodeEdgesTest {
    private val moves = """[{"dx":0.25,"dy":0.0,"lines":[2]}]"""
    private val laws = """"laws_basis":{"main_layer":null},"laws_layers":{"layers":[]}"""

    /** root -> moved -> colored, with a sibling of moved made by a DDL edit. */
    private fun lineage(host: HostSqlite) {
        host.db.execSQL("CREATE TABLE lineage_edges(id TEXT, parent_node_id TEXT, child_node_id TEXT, derivation_kind TEXT, metadata_json TEXT)")
        for ((child, parent, edge) in listOf(
            Triple("moved", "root", "layout_change" to """{"moves":$moves,"things":[1],$laws}"""),
            Triple("edited", "root", "ddl_edit" to """{"moves":$moves,"private_source":"exact",$laws}"""),
            Triple("colored", "moved", "color_arrangement_change" to """{"color_arrangement_index":1,$laws}"""),
        )) host.db.execSQL("INSERT INTO lineage_edges VALUES (?, ?, ?, ?, ?)", arrayOf<Any>("e-$child", parent, child, edge.first, edge.second))
    }
    private fun metadata(host: HostSqlite, child: String): String =
        host.db.query("SELECT metadata_json FROM lineage_edges WHERE child_node_id = ?", arrayOf<Any>(child)).use { it.moveToFirst(); it.getString(0) }

    @Test fun aChildThatStaysKeepsItsMovesAndLawsRecords() = HostSqlite().use { h ->
        lineage(h)
        emptyEdgeMetadataTouching(h.db, "root")
        assertEquals("{$laws,\"moves\":$moves}", metadata(h, "moved"))
        assertEquals("{}", metadata(h, "edited"))
        assertEquals("""{"color_arrangement_index":1,$laws}""", metadata(h, "colored"))
        emptyEdgeMetadataTouching(h.db, "moved")
        assertEquals("{}", metadata(h, "moved"))
        assertEquals("{$laws}", metadata(h, "colored"))
    }

    @Test fun theOrderOfDeletionsDoesNotMatter() {
        for (order in listOf(listOf("root", "moved"), listOf("moved", "root"))) HostSqlite().use { h ->
            lineage(h)
            order.forEach { emptyEdgeMetadataTouching(h.db, it) }
            assertEquals("{}", metadata(h, "moved"))
            assertEquals("{}", metadata(h, "edited"))
            assertEquals("{$laws}", metadata(h, "colored"))
        }
    }

    @Test fun onlyMovesMadeByHandAndRecordsThatAreObjectsAreKept() {
        fun kept(kind: String, metadata: String) = metadataKeptForChild(kind, metadata)
        assertEquals("""{"moves":[{"at":"left"},{"dx":null,"dy":1}]}""", kept("layout_change", """{"moves":[{"at":"left"},{"dx":null,"dy":1}]}"""))
        for (moves in listOf("[]", """[{"at":"left"}]""", """[{"dx":1}]""", "[1]", "{}", "null", "\"dx dy\""))
            assertEquals("{}", kept("layout_change", """{"moves":$moves}"""))
        assertEquals("{}", kept("canvas_fit", """{"moves":$moves}"""))
        assertEquals("""{"laws_basis":{}}""", kept("replay", """{"laws_basis":{},"laws_layers":[]}"""))
        assertEquals("{}", kept("laws_change", "{$laws}"))
        assertEquals("{}", kept("layout_change", ""))
        assertEquals("{}", kept("layout_change", "not json"))
        assertEquals("{}", kept("layout_change", "[]"))
    }
}
