import XCTest
@testable import InkuUI

@MainActor final class SaijikiSelectionLookupTests: XCTestCase {
    /// The preview of a hovered word comes from the id table: it must name the same word the old linear search found.
    func testEveryWordIsFoundByIdAsBefore() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-saijiki-lookup-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let model = AppModel(databaseURL: folder.appendingPathComponent("test.sqlite"))
        await model.initialize()
        let words = model.saijiki.flatMap(\.words)
        XCTAssertFalse(words.isEmpty)
        for word in words {
            let first = try XCTUnwrap(words.first { $0.id == word.id })
            XCTAssertEqual(model.saijikiWordsByID[word.id]?.japanese, first.japanese, word.id)
        }
        // Two different words give two different insertions: the second hover does not keep the first word.
        var inserted: [String] = []
        let drawer = SaijikiView(model: model, onInsertWord: { inserted.append($0) }, wordLanguage: "ja")
        let other = try XCTUnwrap(words.first { $0.id != "ji:紙" && !$0.referenceOnly })
        drawer.insertSelection(.builtin("ji:紙"))
        drawer.insertSelection(.builtin(other.id))
        XCTAssertEqual(inserted, ["紙", other.japanese])
    }
}
