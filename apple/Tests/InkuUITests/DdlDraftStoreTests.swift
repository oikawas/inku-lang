import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor private final class MemoryDraftStorage: DdlDraftStorage {
    var items: [String: String] = [:]
    var refuses = false
    func text(_ key: String) -> String? { refuses ? nil : items[key] }
    func keep(_ text: String, _ key: String) -> Bool { if refuses { return false }; items[key] = text; return true }
    func remove(_ key: String) { if !refuses { items[key] = nil } }
    var keys: [String] { Array(items.keys) }
}

/// The cases of `web/src/lib/features/ddl-editor/ddl-draft.test.ts`, on a device without accounts.
@MainActor final class DdlDraftStoreTests: XCTestCase {
    func testNewInstructionsHaveOneKeyAndAnEditOnePerWork() {
        XCTAssertEqual(DdlDraftStore.key(.new), "inku.ddlEditor.draft.v1:new")
        XCTAssertEqual(DdlDraftStore.key(.work("h1")), "inku.ddlEditor.draft.v1:edit:h1")
        XCTAssertNotEqual(DdlDraftStore.key(.work("h2")), DdlDraftStore.key(.work("h1")))
    }

    func testADraftIsReadBackAndABlankOneIsNotKept() throws {
        let name = "ddl-draft-\(UUID())"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        for storage in [MemoryDraftStorage(), DefaultsDdlDraftStorage(defaults)] as [any DdlDraftStorage] {
            let store = DdlDraftStore(storage)
            XCTAssertNil(store.read(.work("h1")))
            XCTAssertTrue(store.write("紙。\n赤い円。", .work("h1")))
            XCTAssertEqual(store.read(.work("h1")), "紙。\n赤い円。")
            XCTAssertNil(store.read(.new)); XCTAssertNil(store.read(.work("h2")))
            XCTAssertEqual(store.works, ["h1"])
            store.clear(.work("h1"))
            XCTAssertNil(store.read(.work("h1")))
            XCTAssertTrue(store.write("紙。", .new)); XCTAssertTrue(store.write("  \n", .new))
            XCTAssertNil(store.read(.new)); XCTAssertEqual(store.works, [])
        }
    }

    func testARefusingStorageKeepsNothingAndStopsNothing() {
        let storage = MemoryDraftStorage(); storage.refuses = true
        let store = DdlDraftStore(storage)
        XCTAssertFalse(store.write("紙。", .new))
        XCTAssertNil(store.read(.new))
        store.clear(.new)
        let window = DdlWindowDraft(store, .new, initial: "")
        XCTAssertFalse(window.save("紙。")); XCTAssertTrue(window.refused); XCTAssertNil(window.notice("紙。"))
    }

    func testAWindowOpensWithADraftOnlyWhenItDiffers() {
        XCTAssertTrue(DdlDraftStore.opening("紙。", draft: "紙。\n赤い円。") == ("紙。\n赤い円。", true))
        XCTAssertTrue(DdlDraftStore.opening("紙。", draft: "紙。") == ("紙。", false))
        XCTAssertTrue(DdlDraftStore.opening("紙。", draft: nil) == ("紙。", false))
    }

    func testWhatClosingAsksAndWhatTheWindowSays() {
        let store = DdlDraftStore(MemoryDraftStorage())
        let window = DdlWindowDraft(store, .work("h1"), initial: "紙。")
        XCTAssertEqual(window.question("紙。\n"), .none); XCTAssertNil(window.notice("紙。"))
        XCTAssertEqual(window.question("赤い円。"), .discardOrDraft)
        XCTAssertTrue(window.save("赤い円。"))
        XCTAssertEqual(window.question("赤い円。"), .none, "it is kept"); XCTAssertEqual(window.notice("赤い円。"), .kept)
        XCTAssertEqual(window.question("青い円。"), .discardOrDraft); XCTAssertNil(window.notice("青い円。"))
        let again = DdlWindowDraft(store, .work("h1"), initial: "紙。")
        XCTAssertEqual(again.opened, "赤い円。"); XCTAssertEqual(again.notice("赤い円。"), .loaded)
        again.forget()
        XCTAssertNil(store.read(.work("h1"))); XCTAssertNil(again.notice("赤い円。"))
        XCTAssertEqual(DdlWindowDraft(store, nil, initial: "紙。").question("赤い円。"), .discard, "nowhere to keep it")
    }

    /// Failure: drawing a file dropped on the window removes a draft the author was never shown.
    func testAWindowOpenedOnAFileLeavesTheDraftOfNewInstructions() {
        let store = DdlDraftStore(MemoryDraftStorage())
        XCTAssertTrue(store.write("書きかけ。", .new))
        let window = DdlWindowDraft(store, .new, initial: "読んだファイル。", loads: false)
        XCTAssertEqual(window.opened, "読んだファイル。")
        window.forget()
        XCTAssertEqual(store.read(.new), "書きかけ。")
        XCTAssertTrue(window.save("直したファイル。")); window.forget()
        XCTAssertNil(store.read(.new))
    }
}

/// The draft beside the works, and the windows' closing.
@MainActor final class InstructionWindowTests: XCTestCase {
    private var root: URL!
    private var app: AppModel!
    private var work: SavedWork!
    private let storage = MemoryDraftStorage()

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("instruction-window-\(UUID())")
        app = try await WritingFixture.app(root: root, transport: WritingFixture())
        app.display.preferences.language = "ja"
        app.ddlDrafts = DdlDraftStore(storage)
        app.descriptionText = "a red circle"
        await app.generate()
        work = try XCTUnwrap(app.selectedWork)
    }
    override func tearDown() async throws { app = nil; try? FileManager.default.removeItem(at: root) }

    private func close(_ answer: InkuConfirmation.Answer, _ session: DdlEditingSession) async -> (closes: Bool, asked: InkuConfirmation?) {
        let app = app!
        var asked: InkuConfirmation?
        let answering = Task { @MainActor in
            while !Task.isCancelled {
                if app.editorConfirmer.isAsking { asked = app.editorConfirmer.question; app.editorConfirmer.answer(answer) }
                try? await Task.sleep(for: .milliseconds(2))
            }
        }
        let closes = await app.mayCloseEditor(session.window, text: { session.draft })
        answering.cancel(); await answering.value
        return (closes, asked)
    }

    func testADraftKeptOnClosingComesBackForItsWorkOnly() async throws {
        let app = app!, work = work!, record = Data("{}".utf8)
        let session = DdlEditingSession(work: work, drafts: app.ddlDrafts)
        let unchanged = await close(.stay, session)
        XCTAssertTrue(unchanged.closes); XCTAssertNil(unchanged.asked)
        session.draft = "place one blue circle."
        let stayed = await close(.stay, session)
        XCTAssertFalse(stayed.closes)
        XCTAssertEqual(stayed.asked, InkuConfirmation(heading: "書きかけを捨てて閉じますか？", message: "指示書の書きかけは、まだ保存していません。",
            runLabel: "捨てて閉じる", destructive: true, stayLabel: "書き続ける", secondaryLabel: "下書きを保存して閉じる"))
        XCTAssertEqual(session.draft, "place one blue circle."); XCTAssertEqual(storage.items, [:])
        let kept = await close(.secondary, session)
        XCTAssertTrue(kept.closes)
        let again = DdlEditingSession(work: work, draft: "the box's text", placementRecord: record, drafts: app.ddlDrafts)
        XCTAssertEqual(again.draft, "place one blue circle."); XCTAssertNil(again.placement.record, "it belongs to the box's text")
        XCTAssertEqual(again.discardTarget, work.ddl)
        // Discarding leaves the draft that was there before.
        again.draft = "something else"
        let discarded = await close(.run, again)
        XCTAssertTrue(discarded.closes); XCTAssertEqual(app.ddlDrafts.read(.work(work.id)), "place one blue circle.")
        app.ddlDrafts.clear(.work(work.id))
        let plain = DdlEditingSession(work: work, draft: "the box's text", placementRecord: record, drafts: app.ddlDrafts)
        XCTAssertEqual(plain.draft, "the box's text"); XCTAssertEqual(plain.placement.record, record)
    }

    func testADraftTheDeviceDoesNotKeepLeavesTheWindowOpen() async {
        let session = DdlEditingSession(work: work, drafts: app.ddlDrafts)
        session.draft = "place one blue circle."
        storage.refuses = true
        let answer = await close(.secondary, session)
        XCTAssertFalse(answer.closes); XCTAssertTrue(session.window.refused)
    }

    func testTheIPhoneClosesWithoutAQuestion() async {
        let session = DdlEditingSession(work: work, drafts: app.ddlDrafts)
        session.draft = "place one blue circle."
        app.usesDrawDefaults = true
        let answer = await close(.stay, session)
        XCTAssertTrue(answer.closes); XCTAssertNil(answer.asked)
    }

    func testADraftGoesWithItsWorkAndStaysInTheTrash() async throws {
        let app = app!, first = work!
        app.descriptionText = "a blue circle"
        await app.generate()
        let second = try XCTUnwrap(app.selectedWork)
        for work in [first, second] { XCTAssertTrue(app.ddlDrafts.write("draft", .work(work.id))) }
        await app.library.trash(ids: [first.id, second.id])
        XCTAssertEqual(Set(app.ddlDrafts.works), [first.id, second.id])
        await app.library.permanentlyDelete(ids: [first.id])
        XCTAssertEqual(app.ddlDrafts.works, [second.id])
        await app.library.emptyTrash()
        XCTAssertEqual(app.ddlDrafts.works, [])
    }

    func testARestoreDropsTheDraftsOfWorksItDoesNotHold() async throws {
        let app = app!, first = work!, backup = root.appendingPathComponent("backup.sqlite")
        let saved = await app.backup(to: backup, cleanup: false)
        XCTAssertTrue(saved)
        app.descriptionText = "a blue circle"
        await app.generate()
        let second = try XCTUnwrap(app.selectedWork)
        for target in [.new, .work(first.id), .work(second.id)] as [DdlDraftStore.Target] { XCTAssertTrue(app.ddlDrafts.write("draft", target)) }
        await app.restore(from: backup)
        XCTAssertNil(app.errorText)
        XCTAssertEqual(app.ddlDrafts.works, [first.id]); XCTAssertEqual(app.ddlDrafts.read(.new), "draft")
    }

    func testAChangedDescriptionIsWritingUntilItIsDrawn() {
        let work = work!
        let editor = WorkEditModel(work: work, mode: .description)
        XCTAssertFalse(editor.writing.holdsUnsavedWriting)
        editor.draftText += " and a moon"
        XCTAssertTrue(editor.writing.holdsUnsavedWriting)
        let sketch = WorkEditModel(work: work, mode: .sketch)
        sketch.sketchMode = "on"
        XCTAssertFalse(sketch.writing.holdsUnsavedWriting)
        XCTAssertNil(app.display.closeQuestion([.description], keepsDraft: false).secondaryLabel)
    }
}
