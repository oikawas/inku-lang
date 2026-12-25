import Foundation
import GRDB
import Testing
@testable import InkuPersistence

/// What a permanent deletion leaves of the description lock, by the cases the Server and Android read too.
struct DescriptionLockDeletionTests {
    @Test func whatIsHeldStaysHeld() async throws {
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root.deleteLastPathComponent() }
        let data = try Data(contentsOf: root.appendingPathComponent("persistence/fixtures/description-lock-deletions.json"))
        let document = try #require(JSONSerialization.jsonObject(with: data) as? [String: Any])
        for item in try #require(document["cases"] as? [[String: Any]]) { for order in try #require(item["orders"] as? [[Any]]) {
            let name = Comment(rawValue: "\(item["id"]!) \(order)")
            let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-lock-\(UUID())")
            defer { try? FileManager.default.removeItem(at: folder) }
            let file = folder.appendingPathComponent("db.sqlite")
            let db = try InkuDatabase(url: file), raw = try DatabaseQueue(path: file.path)
            let works = try #require(item["works"] as? [[String: Any]])
            func id(_ work: [String: Any]) -> String { work["id"] as! String }
            func describe(_ work: [String: Any], authority: String?) async throws {
                guard let authority else { return }
                var context: [String: Any] = ["schema": "inku.saved-work-context.v2", "authority": ["authority": authority]]
                if work["image"] != nil { context["image_ddl"] = [String: Any]() }
                let bytes = try JSONSerialization.data(withJSONObject: context), workID = id(work)
                try await raw.write { try $0.execute(sql: "INSERT INTO imported_performance_contexts(work_id, context) VALUES (?, ?)", arguments: [workID, bytes]) }
            }
            func saved(_ work: [String: Any]) -> SavedWork {
                SavedWork(id: id(work), at: 1, input: "", score: "{}", svg: "<svg/>", ddl: work["ddl"] as? String, lineageNodeID: "n-" + id(work))
            }
            for work in works {
                let edge = try (work["parent"] as? String).map { parent in
                    LineageEdge(id: "e-" + id(work), parentNodeID: "n-" + parent, childNodeID: "n-" + id(work), derivationKind: work["kind"] as! String,
                                metadataJSON: String(decoding: try JSONSerialization.data(withJSONObject: work["metadata"] ?? [String: Any]()), as: UTF8.self), at: 1)
                }
                try await db.save(saved(work), node: LineageNode(id: "n-" + id(work), historyID: id(work), at: 1), edge: edge)
                try await describe(work, authority: work["authority"] as? String)
            }
            func expected(_ key: String) -> Any { (item["apple"] as? [String: Any])?[key] ?? item[key]! }
            var left = Set(works.map(id))
            func held() async throws -> Set<String> { Set(try await db.descriptionLocks(workIDs: Array(left)).filter(\.value).keys) }
            #expect(try await held() == Set(expected("before") as! [String]), name)
            for step in order {
                if let ids = step as? [String] {
                    #expect(try await db.permanentlyDelete(ids: ids, requireTrashed: false) == ids.count, name)
                    left.subtract(ids)
                } else if let step = step as? [String: String], let restored = step["restore"] {
                    let work = try #require(works.first { id($0) == restored }), row = saved(work)
                    try await raw.write {
                        try row.insert($0)
                        try $0.execute(sql: "UPDATE lineage_nodes SET history_id = ?, state = 'active', deleted_at = NULL WHERE id = ?", arguments: [restored, "n-" + restored])
                    }
                    try await describe(work, authority: step["authority"])
                    left.insert(restored)
                }
            }
            #expect(try await held() == Set(expected("after") as! [String]), name)
            let edges = try await raw.read { try Row.fetchAll($0, sql: "SELECT child_node_id, metadata_json FROM lineage_edges WHERE metadata_json != '{}'")
                .map { (String(($0["child_node_id"] as String).dropFirst(2)), $0["metadata_json"] as String) } }
            var kept: [String: Any] = [:]
            for (child, metadata) in edges { kept[child] = try JSONSerialization.jsonObject(with: Data(metadata.utf8)) }
            #expect(NSDictionary(dictionary: kept) == NSDictionary(dictionary: expected("edges") as! [String: Any]), name)
        } }
    }
}
