#if os(macOS)
import AppKit
#endif
import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

/// The example descriptions: what the device keeps, the copy the settings edit, and what choosing one does. The first
/// texts are read from the core, never written here.
@MainActor final class ExampleTextsTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")
    private var file: URL { root.appendingPathComponent("interface.json") }

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("examples-\(UUID())")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    }
    override func tearDown() async throws {
        try? lock(false)
        try? FileManager.default.removeItem(at: root)
    }
    private func lock(_ locked: Bool) throws {
        try FileManager.default.setAttributes([.posixPermissions: locked ? 0o500 : 0o700], ofItemAtPath: root.path)
    }

    private final class Store {
        var kept: ExampleTexts.Kept?
        var writes: [ExampleTexts.Kept] = []
        var refusal: String?
    }
    private func make(_ store: Store) -> ExampleTexts {
        let examples = ExampleTexts(read: { store.kept }, write: { kept in
            store.writes.append(kept)
            if let refusal = store.refusal { return refusal }
            store.kept = kept.isEmpty ? nil : kept
            return nil
        })
        examples.load(); examples.startEditing()
        return examples
    }
    private func words(_ examples: ExampleTexts, _ language: ExampleLanguage = .ja) -> [String] { (examples.rows?[language] ?? []).map(\.text) }
    private func empty(_ examples: ExampleTexts, _ language: ExampleLanguage = .ja) {
        for row in examples.rows?[language] ?? [] { examples.remove(row.id, in: language) }
    }

    // MARK: - The copy being edited

    func testTheFirstTextsAndTheLimitsAreTheCores() throws {
        let examples = make(Store())
        for language in ExampleLanguage.allCases {
            let core = try XCTUnwrap(PipelineDefaults.settings["example_descriptions"][language.rawValue].array).compactMap(\.string)
            XCTAssertFalse(core.isEmpty)
            XCTAssertEqual(examples.saved[language], core)
            XCTAssertEqual(words(examples, language), core)
            XCTAssertTrue(examples.isFirst(language))
        }
        XCTAssertEqual(ExampleTexts.limits.count, 10); XCTAssertEqual(ExampleTexts.limits.text, 1000)
        XCTAssertFalse(examples.dirty); XCTAssertFalse(examples.canSave)
        XCTAssertEqual(ExampleLanguage.ordered(screen: "ja"), [.ja, .en]); XCTAssertEqual(ExampleLanguage.ordered(screen: "en"), [.en, .ja])
    }

    func testTextsAreRewrittenOrderedRemovedAndKeptOnlyBySaving() async throws {
        let store = Store(), examples = make(store)
        empty(examples)
        XCTAssertTrue(examples.dirty, "an emptied list is a change")
        let ids = try (0..<ExampleTexts.limits.count).map { _ in try XCTUnwrap(examples.add(.ja)) }
        XCTAssertNil(examples.add(.ja), "the limit")
        examples.setText("月", of: ids[0], in: .ja); examples.setText(" 椿\r\n ", of: ids[1], in: .ja); examples.setText("舟\r花", of: ids[2], in: .ja)
        examples.move(ids[1], by: -1, in: .ja)
        examples.move(ids[1], by: -1, in: .ja)
        XCTAssertEqual(words(examples).prefix(3), [" 椿\r\n ", "月", "舟\r花"])
        examples.remove(ids[0], in: .ja)
        examples.setText("gone", of: ids[0], in: .ja)
        XCTAssertTrue(examples.changed(.ja)); XCTAssertFalse(examples.changed(.en))
        XCTAssertEqual(store.writes, [])
        await examples.save()
        XCTAssertEqual(store.writes, [["ja": ["椿", "舟\n花"]]], "only the changed language, without the empty boxes")
        XCTAssertTrue(examples.justSaved); XCTAssertFalse(examples.dirty); XCTAssertFalse(examples.saving); XCTAssertNil(examples.saveError)
        XCTAssertEqual(words(examples), ["椿", "舟\n花"])
        XCTAssertEqual(examples.saved[.en], ExampleTexts.first[.en])
        // Back to the first texts, one language at a time, saved like the rest; then the device keeps nothing.
        examples.putBack(.ja)
        XCTAssertTrue(examples.isFirst(.ja)); XCTAssertTrue(examples.dirty)
        await examples.save()
        XCTAssertNil(store.kept); XCTAssertEqual(store.writes.last, [:])
        XCTAssertEqual(make(store).saved, ExampleTexts.first)
    }

    func testAnEmptyBoxIsNoChangeAndAnEmptyListIsKept() async {
        let store = Store(), examples = make(store)
        examples.remove(examples.rows![.en]![0].id, in: .en)
        XCTAssertTrue(examples.dirty)
        examples.discard()
        XCTAssertFalse(examples.dirty)
        empty(examples, .en)
        await examples.save()
        XCTAssertEqual(store.kept, ["en": []])
        XCTAssertEqual(make(store).saved[.en], [])
        examples.add(.en)
        XCTAssertFalse(examples.dirty)
    }

    func testATextOverTheLimitIsNotSaved() async {
        let store = Store(), examples = make(store), id = examples.rows![.en]![0].id
        examples.setText(String(repeating: "字", count: ExampleTexts.limits.text + 1), of: id, in: .en)
        XCTAssertTrue(examples.tooLong(examples.rows![.en]![0])); XCTAssertFalse(examples.canSave)
        await examples.save()
        XCTAssertEqual(store.writes, [])
        // Counted by code point, without the space around it, as the core counts.
        examples.setText(" " + String(repeating: "𠮷", count: ExampleTexts.limits.text) + "\n", of: id, in: .en)
        XCTAssertTrue(examples.canSave)
        await examples.save()
        XCTAssertNil(examples.saveError); XCTAssertEqual(store.writes.count, 1)
        examples.setText(String(repeating: "か\u{3099}", count: ExampleTexts.limits.text / 2 + 1), of: examples.rows![.en]![0].id, in: .en)
        XCTAssertFalse(examples.canSave)
    }

    /// Failure: a kana typed with a separate voicing mark counts as the composed one, and the change cannot be saved.
    func testTextsAreComparedByCodePoint() async {
        let store = Store(); store.kept = ["ja": ["が"]]
        let examples = make(store)
        examples.setText("か\u{3099}", of: examples.rows![.ja]![0].id, in: .ja)
        XCTAssertTrue(examples.dirty)
    }

    func testARefusedSaveKeepsTheWriting() async {
        let store = Store(), examples = make(store)
        examples.setText("梅", of: examples.rows![.ja]![0].id, in: .ja)
        store.refusal = "no room"
        await examples.save()
        XCTAssertEqual(examples.saveError, "no room"); XCTAssertFalse(examples.justSaved)
        XCTAssertTrue(examples.dirty); XCTAssertTrue(examples.canSave); XCTAssertEqual(words(examples)[0], "梅")
        XCTAssertEqual(examples.saved, ExampleTexts.first)
        // Opening the window or the page again leaves what is being written.
        examples.load()
        XCTAssertEqual(words(examples)[0], "梅")
        examples.discard()
        XCTAssertNil(examples.saveError); XCTAssertEqual(words(examples), ExampleTexts.first[.ja])
    }

    // MARK: - The settings file

    private func reopened() throws -> DisplaySettings {
        let display = DisplaySettings()
        display.connect(directory: root)
        XCTAssertNil(display.saveError)
        return display
    }

    func testSavedTextsAreInTheFileWhenItSaysSo() async throws {
        let display = try reopened(), examples = ExampleTexts(display: display)
        examples.startEditing()
        examples.setText("梅", of: examples.rows![.ja]![0].id, in: .ja)
        let saving = Task { await examples.save() }
        // Another choice made meanwhile is a newer save of the same file.
        await Task.yield()
        display.preferences.batchRetries = 2
        await saving.value
        XCTAssertTrue(examples.justSaved, examples.saveError ?? "")
        let again = try reopened()
        XCTAssertEqual(again.preferences.exampleDescriptions?["ja"]?.first, "梅")
        XCTAssertNil(again.preferences.exampleDescriptions?["en"])
        XCTAssertEqual(ExampleTexts(display: again).saved, examples.saved)
    }

    func testAFailedWriteGoesBackWithoutAnotherNotice() async throws {
        let display = try reopened()
        display.preferences.batchRetries = 2
        for _ in 0..<300 where !FileManager.default.fileExists(atPath: file.path) { try await Task.sleep(for: .milliseconds(10)) }
        try await Task.sleep(for: .milliseconds(50))
        let examples = ExampleTexts(display: display)
        examples.startEditing()
        examples.setText("梅", of: examples.rows![.ja]![0].id, in: .ja)
        try lock(true)
        await examples.save()
        XCTAssertFalse(try XCTUnwrap(examples.saveError).isEmpty)
        XCTAssertTrue(examples.dirty); XCTAssertEqual(words(examples)[0], "梅")
        XCTAssertNil(display.preferences.exampleDescriptions, "a later save of something else must not carry them")
        XCTAssertEqual(display.saveFailures, 0, "the settings' own notice stays closed"); XCTAssertNil(display.saveError)
        try lock(false)
        await examples.save()
        XCTAssertNil(examples.saveError); XCTAssertTrue(examples.justSaved)
        XCTAssertEqual(try reopened().preferences.exampleDescriptions?["ja"]?.first, "梅")
        XCTAssertEqual(try reopened().preferences.batchRetries, 2)
    }

    func testWhatTheCoreWouldNotTakeIsLeftOutOfAFile() throws {
        try Data(#"{"batchRetries":3,"exampleDescriptions":{"ja":["月",1," "],"en":5}}"#.utf8).write(to: file)
        let display = try reopened()
        XCTAssertEqual(display.preferences.exampleDescriptions, ["ja": ["月"]]); XCTAssertEqual(display.preferences.batchRetries, 3)
        try Data(#"{"exampleDescriptions":"x"}"#.utf8).write(to: file)
        XCTAssertNil(try reopened().preferences.exampleDescriptions)
    }

    // MARK: - Choosing one

    private func drawn() async throws -> AppModel {
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        app.display.preferences.language = "ja"
        app.descriptionText = "a red circle"
        await app.generate()
        XCTAssertNotNil(app.selectedWork)
        return app
    }
    private func answer(_ confirmer: InkuConfirmer, _ answer: InkuConfirmation.Answer) async throws {
        for _ in 0..<300 where !confirmer.isAsking { try await Task.sleep(for: .milliseconds(5)) }
        XCTAssertTrue(confirmer.isAsking)
        confirmer.answer(answer)
    }

    func testAnExampleStartsANewWorkAndIsNoWriting() async throws {
        let app = try await drawn()
        var defaults = app.drawDefaults
        defaults["describe"]?.wild = "on"
        try app.saveDrawDefaults(defaults)
        app.wild = false
        var left = false
        let started = await app.startFromExample("月と舟", leaving: { left = app.selectedWork != nil })
        XCTAssertTrue(started); XCTAssertTrue(left)
        XCTAssertEqual(app.descriptionText, "月と舟")
        XCTAssertNil(app.selectedWork); XCTAssertFalse(app.nextDrawIsChild); XCTAssertFalse(app.isBusy)
        XCTAssertTrue(app.wild, "the conditions are the drawing defaults, as after New")
        XCTAssertEqual(app.unfinishedWriting(), [])
        // Left as it is, another replaces it without a question; rewritten, it is the author's.
        let again = await app.startFromExample("花")
        XCTAssertTrue(again); XCTAssertEqual(app.descriptionText, "花")
        app.descriptionText = "花と舟"
        XCTAssertEqual(app.unfinishedWriting(), [.description])
    }

    func testStayingChangesNothing() async throws {
        let app = try await drawn(), work = try XCTUnwrap(app.selectedWork)
        app.descriptionText = "still writing"
        let staying = Task { await app.startFromExample("月と舟", leaving: { XCTFail("left") }) }
        try await answer(app.windowConfirmer, .stay)
        let stayed = await staying.value
        XCTAssertFalse(stayed)
        XCTAssertEqual(app.descriptionText, "still writing"); XCTAssertEqual(app.selectedWork?.id, work.id)
        let going = Task { await app.startFromExample("月と舟") }
        try await answer(app.windowConfirmer, .run)
        let went = await going.value
        XCTAssertTrue(went); XCTAssertEqual(app.descriptionText, "月と舟"); XCTAssertNil(app.selectedWork)
    }

    func testTheIPhonesBoxAsksOnlyAboutTheAuthorsWords() async throws {
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite")), confirmer = InkuConfirmer()
        app.usesDrawDefaults = true
        for text in ["月", "舟"] {
            let put = await app.putExampleInPhoneBox(text, asking: confirmer)
            XCTAssertTrue(put); XCTAssertEqual(app.phoneDrawText, text)
        }
        app.phoneDrawText = "my own words"
        let staying = Task { await app.putExampleInPhoneBox("月", asking: confirmer) }
        try await answer(confirmer, .stay)
        XCTAssertEqual(confirmer.question?.heading, "書きかけを捨てて入れ替えますか？")
        let stayed = await staying.value
        XCTAssertFalse(stayed); XCTAssertEqual(app.phoneDrawText, "my own words")
        let going = Task { await app.putExampleInPhoneBox("月", asking: confirmer) }
        try await answer(confirmer, .run)
        let went = await going.value
        XCTAssertTrue(went); XCTAssertEqual(app.phoneDrawText, "月")
    }

    // MARK: - The end of the app

    func testUnsavedExamplesAreAskedAboutBeforeTheEnd() async throws {
        let app = try await drawn()
        XCTAssertNil(app.endingQuestion())
        app.examples.startEditing()
        app.examples.setText("梅", of: app.examples.rows![.ja]![0].id, in: .ja)
        XCTAssertEqual(app.lostByEnding().writing, [.examples])
        let question = try XCTUnwrap(app.endingQuestion())
        XCTAssertEqual(question.message, "例文の書きかけは、まだ保存していません。"); XCTAssertEqual(question.stayLabel, "書き続ける")
        app.ending.demoRunning = { true }
        XCTAssertEqual(app.lostByEnding().writing, [.examples], "the demo does not touch them")
        XCTAssertEqual(app.unfinishedWriting(), [], "no step inside the app loses them")
        app.ending.demoRunning = { false }
        await app.examples.save()
        XCTAssertNil(app.examples.saveError); XCTAssertNil(app.endingQuestion())
    }

    // MARK: - The page

    #if os(macOS)
    /// Failure: the boxes are not as tall as their texts, or a box asked for does not take the keyboard.
    func testThePagesBoxesGrowAndTakeTheFocus() async throws {
        let store = Store(); store.kept = ["ja": ["月", "舟"]]
        let examples = make(store), display = DisplaySettings()
        let host = NSHostingView(rootView: ExampleTextsSettingsView(display: display, examples: examples).environment(display))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 640, height: 700), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        defer { window.contentView = nil; window.close() }
        func editors(in view: NSView) -> [BatchEditorTextView] {
            (view as? BatchEditorTextView).map { [$0] } ?? view.subviews.flatMap { editors(in: $0) }
        }
        func wait(_ what: String, until condition: () -> Bool) async throws {
            for _ in 0..<150 where !condition() { window.layoutIfNeeded(); try await Task.sleep(for: .milliseconds(20)) }
            XCTAssertTrue(condition(), what)
        }
        try await wait("two boxes") { editors(in: host).count == 2 }
        let short = try XCTUnwrap(editors(in: host).first { $0.string == "月" }?.enclosingScrollView)
        try await wait("laid out") { short.frame.height >= 100 }
        let before = short.frame.height
        examples.setText(String(repeating: "月が昇る。\n", count: 12), of: examples.rows![.ja]![0].id, in: .ja)
        try await wait("the box grows with its text") { short.frame.height > before + 100 }
        // Failure: a box is left wrapped at a width its row only tried.
        window.setContentSize(NSSize(width: 375, height: 700))
        window.contentView = NSHostingView(rootView: ExampleTextsSettingsView(display: display, examples: examples)
            .environment(display).environment(\.inkuPhoneLayout, true))
        try await wait("the narrow page") { window.contentView.map { editors(in: $0).count } == 2 }
        try await wait("wrapped at its own width") {
            editors(in: window.contentView!).allSatisfy {
                $0.frame.width > 200 && abs($0.textContainer!.containerSize.width + 2 * $0.textContainerInset.width - $0.frame.width) < 1
            }
        }
        for request in [UUID(), UUID()] {
            window.makeFirstResponder(nil)
            window.contentView = NSHostingView(rootView: InkuTextEditor(text: .constant("花"), accessibilityLabel: "", style: .description,
                                                                        growsToFit: true, focusRequest: request).environment(display))
            try await wait("the focus") { (window.firstResponder as? BatchEditorTextView)?.string == "花" }
        }
    }
    #endif
}
