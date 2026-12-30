import Foundation
import GRDB
import Testing
@testable import InkuPersistence

struct SharedLibraryFixturesTests {
    private func fixture(_ name: String) throws -> [String: Any] {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let value = try JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("persistence/fixtures/\(name).json")))
        return try #require(value as? [String: Any])
    }

    @Test func librarySearchUsesSharedFixture() async throws {
        let data = try fixture("library-search-cases")
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-fixture-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let db = try InkuDatabase(url: directory.appendingPathComponent("works.sqlite"))
        for item in try #require(data["items"] as? [[String: Any]]) {
            let row = try #require(item["history"] as? [String: Any])
            let annotation = try #require(item["annotation"] as? [String: Any])
            let id = try #require(row["id"] as? String)
            let nodeID = "node-" + id
            let work = SavedWork(id: id, at: 1, input: row["input"] as? String ?? "", score: "{}", svg: "<svg/>",
                sourceText: row["source_text"] as? String, ddl: row["ddl"] as? String,
                stage1Model: row["stage1_model"] as? String, stage2Model: row["stage2_model"] as? String,
                catalogID: row["catalog_id"] as? String, renderColorCatalogID: row["render_color_catalog_id"] as? String,
                renderCanvasAspect: row["render_canvas_aspect"] as? String, renderCanvasAspectID: row["render_canvas_aspect_id"] as? String,
                renderHash: row["render_hash"] as? String, lineageNodeID: nodeID, title: row["title"] as? String)
            try await db.save(work, node: LineageNode(id: nodeID, historyID: id, at: 1, rootNodeID: nodeID))
            try await db.setAnnotation(id: id, note: annotation["note"] as? String)
        }
        for row in try #require(data["cases"] as? [[String: Any]]) {
            let query = try #require(row["query"] as? String)
            let ids = try #require(row["ids"] as? [String])
            let page = try await db.libraryPage(query: LibraryQuery(text: query))
            #expect(page.items.map(\.id).sorted() == ids.sorted(), Comment(rawValue: "query=\(query)"))
            #expect(page.total == ids.count)
        }
    }

    @Test func lineageWindowUsesSharedFixture() async throws {
        let data = try fixture("lineage-window-cases")
        let edges = try #require(data["edges"] as? [[String: String]])
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-lineage-fixture-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let url = directory.appendingPathComponent("works.sqlite")
        let db = try InkuDatabase(url: url)
        let raw = try DatabaseQueue(path: url.path)
        try await raw.write { db in
            let ids = Set(edges.flatMap { [$0["parent"]!, $0["child"]!] } + ["Z"])
            for id in ids { try db.execute(sql: "INSERT INTO lineage_nodes (id, state, at) VALUES (?, 'active', 0)", arguments: [id]) }
            for edge in edges {
                try db.execute(sql: "INSERT INTO lineage_edges (id, parent_node_id, child_node_id, derivation_kind, at) VALUES (?, ?, ?, 'ddl_edit', 0)",
                               arguments: [edge["id"]!, edge["parent"]!, edge["child"]!])
            }
        }
        for row in try #require(data["cases"] as? [[String: Any]]) {
            let name = try #require(row["name"] as? String)
            let focus = try #require(row["focus"] as? String)
            let path = try #require(row["path_only"] as? Bool)
            let graph = try #require(try await db.lineage(focusNodeID: focus, descendantDepth: row["descendant_depth"] as! Int,
                                                         nodeLimit: row["node_limit"] as! Int, pathOnly: path))
            let nodes = try #require(row["nodes"] as? [String])
            #expect((path ? graph.nodes.map(\.id) : graph.nodes.map(\.id).sorted()) == nodes, Comment(rawValue: name))
            #expect(graph.edges.map(\.id).sorted() == (row["edge_ids"] as? [String]), Comment(rawValue: name))
            #expect(graph.truncated == (row["truncated"] as? Bool), Comment(rawValue: name))
        }
    }
}
