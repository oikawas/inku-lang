import Foundation
import InkuHost
import InkuPersistence

func compareCompositionRecords(databaseURL: URL) async throws {
    guard databaseURL.lastPathComponent == "composition-copy.sqlite",
          FileManager.default.fileExists(atPath: databaseURL.path) else {
        throw CheckFailure.message("Expected disposable composition-copy.sqlite")
    }
    let db = try InkuDatabase(url: databaseURL)
    let host = PipelineHost(database: db)
    var works: [SavedWork] = []
    var offset = 0
    while true {
        let page = try await db.list(limit: 1000, offset: offset)
        works.append(contentsOf: page)
        if page.isEmpty { break }
        offset += page.count
    }
    func check(_ works: [SavedWork], label: String) async throws -> Int {
        var differences = 0
        let batch = try? await host.compositionRecords(works: works)
        for work in works {
            let single = try? await host.compositionRecord(work: work)
            let combined: CompositionRecordSnapshot?
            if let batch { combined = batch[work.id] }
            else { combined = try? await host.compositionRecords(works: [work])[work.id] }
            var fields: [String] = []
            if (single == nil) != (combined == nil) { fields.append("failure") }
            if let single, let combined {
                if single.own != combined.own { fields.append("own") }
                if single.inherited != combined.inherited { fields.append("inherited") }
                if single.places != combined.places { fields.append("places") }
                if single.derivationKind != combined.derivationKind { fields.append("derivationKind") }
                if single.metadata != combined.metadata { fields.append("metadata") }
            }
            if !fields.isEmpty { differences += 1; print("DIFFERENCE \(label) \(work.id) \(fields.joined(separator: ","))") }
        }
        print("COMPARE \(label) works=\(works.count) differences=\(differences)")
        return differences
    }
    var differences = try await check(works, label: "original")
    if !works.contains(where: \.trashed) {
        var parentNodes = Set<String>()
        for work in works {
            if let node = work.lineageNodeID, let edge = try await db.edge(childNodeID: node) {
                parentNodes.insert(edge.parentNodeID)
            }
        }
        let parents = works.filter { $0.lineageNodeID.map(parentNodes.contains) == true }
        let ids = Array((parents + works.filter { $0.lineageNodeID.map(parentNodes.contains) != true }).prefix(3)).map(\.id)
        _ = try await db.setTrashed(ids: ids, trashed: true)
        let modified = try await db.list(limit: 1000, offset: 0)
        differences += try await check(modified, label: "trash-copy")
    }
    guard differences == 0 else { throw CheckFailure.message("Composition record comparison differed") }
}
