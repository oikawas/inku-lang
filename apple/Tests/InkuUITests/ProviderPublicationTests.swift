import XCTest
import InkuHost
@testable import InkuUI

final class ProviderPublicationTests: XCTestCase {
    func testModelPublication() {
        let models = (0..<50).map { ProviderModelSettings(id: "measure-\($0)", purposes: ["llm"]) }
        let enabled = Dictionary(uniqueKeysWithValues: models.enumerated().map { ($0.element.id, $0.offset % 2 != 0) })
        let draft = ProviderModelsDraft(models: models, enabled: enabled)
        let ids = draft.filteredModels(search: "", filter: .enabled).map(\.id)
        let count = draft.enabledCount
        XCTAssertEqual(count, 25)
        XCTAssertEqual(Set(ids), Set(models.enumerated().filter { $0.offset % 2 != 0 }.map { $0.element.id }))
    }

    func testMemoEditIsKeptAndKeepsTheOfferedSet() {
        let models = (0..<4).map { ProviderModelSettings(id: "memo-\($0)", purposes: ["llm"]) }
        var draft = ProviderModelsDraft(models: models, enabled: ["memo-0": true, "memo-1": false])
        let before = models.map { draft.isEnabled(modelID: $0.id) }
        var edited = draft.model(modelID: "memo-1")!
        edited.commentJA = "確認済み"; edited.commentEN = "Checked"; edited.speedLabel = "local"
        draft.updateModel(edited)
        XCTAssertEqual(draft.model(modelID: "memo-1")?.commentJA, "確認済み")
        XCTAssertEqual(draft.model(modelID: "memo-1")?.speedLabel, "local")
        XCTAssertTrue(draft.isDirty)
        XCTAssertEqual(models.map { draft.isEnabled(modelID: $0.id) }, before)
    }
}
