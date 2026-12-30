import XCTest
import InkuHost
@testable import InkuUI

final class ProviderPublicationTests: XCTestCase {
    @MainActor func testImageDefaultsAndOldSettings() throws {
        let rows = try JSONDecoder().decode([ProviderModelSettings].self, from: Data(#"[{"id":"a-first"},{"id":"draw","purposes":[]},{"id":"off","purposes":["vision"]}]"#.utf8))
        let provider = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid")!,
                                        requiresAPIKey: false, models: rows)
        var settings = HostSettings(providers: [provider], models: .init(stage1Model: "fixture:draw", stage2Model: "fixture:draw"))
        settings.providers[0].enabledModels = ["off": false]
        let published = SettingsModel.registeredModels(for: settings.providers[0], purpose: "llm")
        XCTAssertEqual(published.map(\.id), ["a-first", "draw"])
        XCTAssertEqual(published, SettingsModel.registeredModels(for: settings.providers[0], purpose: "vision"))
        XCTAssertEqual(AuxiliaryModel.defaultVisionModel(saved: "fixture:a-first", settings: settings), "fixture:a-first")
        XCTAssertEqual(AuxiliaryModel.defaultVisionModel(saved: "fixture:off", settings: settings), "fixture:draw")
        XCTAssertEqual(AuxiliaryModel.defaultVisionModel(saved: "chatgpt:missing", settings: settings), "chatgpt:missing")
        settings.models.stage1Model = "fixture:missing"
        XCTAssertEqual(AuxiliaryModel.defaultVisionModel(saved: nil, settings: settings), "fixture:a-first")
        let shipping = try XCTUnwrap(DrawOptionsCore.release["image"]?.models.vision)
        let parts = shipping.split(separator: ":", maxSplits: 1)
        let id = String(parts[1])
        var facts = ProviderRoutingFacts()
        if parts[0] == "chatgpt" {
            let session = ChatGPTPlanSession(profileID: UUID().uuidString, generation: 1)
            let publication = ChatGPTPlanPublication(profileID: session.profileID, generation: 1,
                models: [.init(id: id, label: id)], published: [id])
            var personal = ProviderSettings.personalPlan
            personal.models = [.init(id: id)]
            settings.providers.append(personal)
            facts = .init(plan: .init(session: session, activeSession: session, publication: publication))
        } else {
            settings.providers.append(.init(id: String(parts[0]), baseURL: provider.baseURL, requiresAPIKey: false,
                                            models: [.init(id: id)]))
        }
        XCTAssertEqual(AuxiliaryModel.defaultVisionModel(saved: nil, settings: settings, facts: facts, drawing: "fixture:draw"), shipping)
    }

    @MainActor func testReviewAndImageRefusal() throws {
        let record = try ExactJSON(data: Data(#"{"rounds":[{"stage":"review_image_ddl"}],"stops":[{"stage":"review_image_ddl","reason":"undrawable"},{"stage":"review_image_ddl","reason":"provider_rejected"},{"stage":"write_image_ddl","reason":"prompt"}]}"#.utf8))
        XCTAssertEqual(ReadDrawInfoView.reviewStateNote(record, japanese: true), "見比べて直せなかった（提供元が要求を断った。画像を読めないモデルの場合もある）")
        XCTAssertTrue(ReadDrawInfoView.reviewStateNote(record, japanese: false).contains("may not read images"))
        let corrected = try ExactJSON(data: Data(#"{"rounds":[{"stage":"review_description_ddl"}]}"#.utf8))
        XCTAssertEqual(ReadDrawInfoView.reviewStateNote(corrected, japanese: true), "描いた画を見て一度直した")
        XCTAssertEqual(ReadDrawInfoView.reviewStateNote(.null, japanese: true), "見比べなし")
        let failure: ExactJSON = .object(["failure": .string("provider_rejected")])
        XCTAssertTrue(DrawingFailureMessage.imageFailure(failure, english: false, hasDiagnostic: false).contains("画像を読めない"))
        XCTAssertFalse(DrawingFailureMessage.imageFailure(failure, english: false, hasDiagnostic: true).contains("画像を読めない"))
        for key in ["detail", "chatgpt"] {
            let specific: ExactJSON = .object(["failure": .string("provider_rejected"), key: .string("specific")])
            XCTAssertFalse(DrawingFailureMessage.imageFailure(specific, english: true, hasDiagnostic: false).contains("may not read"))
        }
    }

    func testPublicationAnswerWithoutPurposeFields() throws {
        let data = Data(#"{"profile_id":"profile-aaaa1111","generation":3,"models":[{"id":"m","label":"M","selection":{"unselectable":false}}],"enabled_models":{"m":false}}"#.utf8)
        let publication = ChatGPTPlanPublication(profileID: "profile-aaaa1111", generation: 3,
            models: [.init(id: "m", label: "M")], published: [], coreAnswer: data)
        var draft = try XCTUnwrap(SignInPublicationDraft(publication: publication))
        draft.toggleModel("m", selected: true)
        XCTAssertEqual(draft.savedModels, ["m"])
        draft.update(from: ["rows": [["id": "m", "selected": true, "can_toggle": true]],
                            "dirty": true, "save": ["published_models": ["m"]]])
        XCTAssertEqual(draft.row("m")?.selected, true)
        XCTAssertTrue(draft.canSave)
        XCTAssertEqual(draft.savedModels, ["m"])
    }

    func testModelPublication() {
        let models = (0..<50).map { ProviderModelSettings(id: "measure-\($0)") }
        let enabled = Dictionary(uniqueKeysWithValues: models.enumerated().map { ($0.element.id, $0.offset % 2 != 0) })
        let draft = ProviderModelsDraft(models: models, enabled: enabled)
        let ids = draft.filteredModels(search: "", filter: .enabled).map(\.id)
        let count = draft.enabledCount
        XCTAssertEqual(count, 25)
        XCTAssertEqual(Set(ids), Set(models.enumerated().filter { $0.offset % 2 != 0 }.map { $0.element.id }))
    }

    func testMemoEditIsKeptAndKeepsTheOfferedSet() {
        let models = (0..<4).map { ProviderModelSettings(id: "memo-\($0)") }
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
