import Foundation
import GRDB
import Testing
@testable import InkuPersistence

struct LineageGenerationTests {
    private struct Fixture: Decodable {
        let name: String
        let input: Input
        let expected: Expected

        struct Input: Decodable {
            let nodes: [String]
            let edges: [LineageGenerationRequest.Edge]
            let trees: [LineageGenerationRequest.Tree]?
        }

        struct Expected: Decodable {
            let outcome: String
            let code: String?
            let generations: [String: Int]?
            let maxGenerations: [String: Int]?
            enum CodingKeys: String, CodingKey {
                case outcome, code, generations
                case maxGenerations = "max_generations"
            }
        }
    }

    @Test func sharedFixtureProjectsGenerationsAndMaxima() async throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let fixtures = try JSONDecoder().decode([Fixture].self,
            from: Data(contentsOf: root.appendingPathComponent("persistence/fixtures/lineage-generations.json")))

        for fixture in fixtures {
            let input = fixture.input
            if fixture.expected.outcome == "refused" {
                // These malformed requests cannot all be represented by the database schema.
                let request = LineageGenerationRequest(nodes: input.nodes, edges: input.edges, trees: input.trees)
                let code = try #require(fixture.expected.code)
                #expect(throws: PersistenceError.invalidRecord(code)) { try request.count() }
                continue
            }
            let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
            defer { try? FileManager.default.removeItem(at: directory) }
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            let url = directory.appendingPathComponent("test.sqlite")
            let database = try InkuDatabase(url: url)
            let raw = try DatabaseQueue(path: url.path)
            try await raw.write { db in
                if fixture.name == "self_parent" { try db.execute(sql: "PRAGMA ignore_check_constraints = ON") }
                let ids = Set(input.nodes + input.edges.flatMap { [$0.child, $0.parent] })
                for id in ids {
                    try db.execute(sql: "INSERT INTO lineage_nodes (id, state, at) VALUES (?, 'active', 0)", arguments: [id])
                }
                for (index, edge) in input.edges.enumerated() {
                    try db.execute(sql: """
                        INSERT INTO lineage_edges (id, child_node_id, parent_node_id, derivation_kind, at)
                        VALUES (?, ?, ?, 'ddl_edit', 0)
                        """, arguments: [String(index), edge.child, edge.parent])
                }
            }
            let projected = try await raw.read { db in
                try InkuDatabase.projectLineageGenerations(nodeIDs: input.nodes, trees: input.trees, in: db)
            }
            let expected = try #require(fixture.expected.generations)
            #expect(projected.generations == expected, Comment(rawValue: fixture.name))
            #expect(projected.maxGenerations == fixture.expected.maxGenerations, Comment(rawValue: fixture.name))
            let requested = Set(input.nodes)
            #expect(try await database.lineageGenerations(nodeIDs: input.nodes + ["missing"])
                == expected.filter { requested.contains($0.key) }, Comment(rawValue: fixture.name))

            if fixture.name == "two_node_cycle_a_first" {
                for _ in 0..<3 {
                    #expect(try await database.lineageGenerations(nodeIDs: ["a", "b", "a"]) == ["a": 2, "b": 1])
                    #expect(try await database.lineageGenerations(nodeIDs: ["b", "a", "b"]) == ["a": 1, "b": 2])
                }
            }
        }
    }
}
