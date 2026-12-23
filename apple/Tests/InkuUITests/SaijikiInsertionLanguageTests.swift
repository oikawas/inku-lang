import XCTest
import InkuPersistence
@testable import InkuUI
#if os(macOS)
import AppKit
import SwiftUI

@MainActor @Observable private final class VocabularyEditorState {
    var text = "circle"
    var insertion: InkuEditorInsertion?
}

@MainActor private struct VocabularyEditorProbe: View {
    @Bindable var state: VocabularyEditorState
    var body: some View {
        InkuTextEditor(text: $state.text, accessibilityLabel: "test", style: .ddlCompact,
                       marks: { _ in [] }, marksKey: .none, insertion: $state.insertion)
    }
}
#endif

@MainActor final class SaijikiInsertionLanguageTests: XCTestCase {
    #if os(macOS)
    func testNativeVocabularyInsertionAndUndoAreOneEdit() async throws {
        _ = NSApplication.shared
        let state = VocabularyEditorState()
        let host = NSHostingView(rootView: VocabularyEditorProbe(state: state).environment(DisplaySettings()).frame(width: 400, height: 200))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 200),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(150))
        func findEditor(_ view: NSView) -> NSTextView? {
            if let editor = view as? NSTextView { return editor }
            for child in view.subviews { if let found = findEditor(child) { return found } }
            return nil
        }
        let editor = try XCTUnwrap(findEditor(host))
        XCTAssertTrue(window.makeFirstResponder(editor))
        editor.setSelectedRange(NSRange(location: 6, length: 0))
        state.insertion = .vocabulary("watercolor")
        for _ in 0..<40 {
            try await Task.sleep(for: .milliseconds(25))
            if state.insertion == nil { break }
        }
        XCTAssertEqual(editor.string, "circle watercolor")
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 17, length: 0))
        let undo = try XCTUnwrap(editor.undoManager)
        XCTAssertTrue(undo.canUndo)
        undo.undo()
        XCTAssertEqual(editor.string, "circle")
        editor.setSelectedRange(NSRange(location: 6, length: 0))
        for word in ["watercolor", "pen"] {
            state.insertion = .vocabulary(word)
            for _ in 0..<40 {
                try await Task.sleep(for: .milliseconds(25))
                if state.insertion == nil { break }
            }
        }
        XCTAssertEqual(editor.string, "circle watercolor pen")
        undo.undo()
        XCTAssertEqual(editor.string, "circle watercolor")
        undo.undo()
        XCTAssertEqual(editor.string, "circle")
    }

    func testPhonePreviewHeaderCoversTheContentBehindIt() throws {
        let model = AppModel()
        let pick = SaijikiPick()
        func render(_ background: Color, scheme: ColorScheme) throws -> NSBitmapImageRep {
            let header = SaijikiView(model: model, onInsertWord: nil, wordLanguage: "ja", inline: true,
                                     pick: pick, phonePart: .header)
                .environment(\.inkuPhoneLayout, true)
                .frame(width: 360)
                .background(background)
                .environment(\.colorScheme, scheme)
            let renderer = ImageRenderer(content: header)
            renderer.scale = 1
            let image = try XCTUnwrap(renderer.cgImage)
            return NSBitmapImageRep(cgImage: image)
        }
        for scheme in [ColorScheme.light, .dark] {
            let red = try render(.red, scheme: scheme)
            let blue = try render(.blue, scheme: scheme)
            XCTAssertEqual(red.pixelsWide, blue.pixelsWide)
            XCTAssertEqual(red.pixelsHigh, blue.pixelsHigh)
            for (x, y) in [(0, 0), (red.pixelsWide - 1, 0), (0, red.pixelsHigh - 1),
                           (red.pixelsWide - 1, red.pixelsHigh - 1), (red.pixelsWide / 2, red.pixelsHigh / 2)] {
                let first = try XCTUnwrap(red.colorAt(x: x, y: y)?.usingColorSpace(.sRGB))
                let second = try XCTUnwrap(blue.colorAt(x: x, y: y)?.usingColorSpace(.sRGB))
                XCTAssertEqual(first.redComponent, second.redComponent, accuracy: 0.01)
                XCTAssertEqual(first.greenComponent, second.greenComponent, accuracy: 0.01)
                XCTAssertEqual(first.blueComponent, second.blueComponent, accuracy: 0.01)
                XCTAssertEqual(first.alphaComponent, 1, accuracy: 0.01)
            }
        }
    }
    #endif

    func testEditorVocabularyFocusAndConsecutiveInsertions() {
        let first = InkuEditorInsertion.vocabulary("ペン", phone: true)
        let second = InkuEditorInsertion.vocabulary("円", phone: true)
        XCTAssertFalse(first.focusAfterInsertion)
        XCTAssertTrue(InkuEditorInsertion.vocabulary("pen", phone: false).focusAfterInsertion)
        XCTAssertTrue(InkuEditorInsertion(text: "word", atEndUnlessUsed: true).focusAfterInsertion)
        XCTAssertTrue(InkuEditorInsertion(text: "all", replacesAll: true).focusAfterInsertion)

        var source = "青い線"
        var selected = NSRange(location: 2, length: 1)
        for insertion in [first, second] {
            let range = insertion.replacementRange(length: (source as NSString).length, selected: selected, used: true)
            source = (source as NSString).replacingCharacters(in: range, with: insertion.text)
            selected = insertion.caret(after: range)
        }
        XCTAssertEqual(source, "青いペン円")
        XCTAssertEqual(selected, NSRange(location: 5, length: 0))
    }

    func testVocabularySpacingUsesTheCharactersOutsideTheSelection() {
        let cases: [(String, NSRange, String, String, Int)] = [
            ("circle", NSRange(location: 6, length: 0), "watercolor", "circle watercolor", 17),
            ("a red circle", NSRange(location: 6, length: 0), "small", "a red small circle", 11),
            ("a circle", NSRange(location: 2, length: 0), "red", "a red circle", 5),
            ("circle, ", NSRange(location: 8, length: 0), "pen", "circle, pen", 11),
            ("円", NSRange(location: 1, length: 0), "水彩", "円水彩", 3),
            ("a,b", NSRange(location: 1, length: 1), "pen", "a pen b", 5),
            ("😀circle", NSRange(location: 2, length: 0), "red", "😀red circle", 5),
            ("circle,", NSRange(location: 7, length: 0), "pen", "circle, pen", 11),
            ("a\ncircle", NSRange(location: 2, length: 0), "red", "a\nred circle", 5)
        ]
        for (source, selected, word, expected, caret) in cases {
            let insertion = InkuEditorInsertion.vocabulary(word, phone: true)
            let range = insertion.replacementRange(length: (source as NSString).length, selected: selected, used: true)
            let edit = insertion.edit(in: source, range: range)
            XCTAssertEqual((source as NSString).replacingCharacters(in: range, with: edit.text), expected)
            XCTAssertEqual(edit.caret, NSRange(location: caret, length: 0))
            XCTAssertFalse(insertion.focusAfterInsertion)
        }
        let generic = InkuEditorInsertion(text: "pen")
        let edit = generic.edit(in: "ab", range: NSRange(location: 1, length: 0))
        XCTAssertEqual(edit.text, "pen")
        XCTAssertEqual(edit.caret.location, 4)
        let replacement = InkuEditorInsertion(text: "pen", replacesAll: true)
        XCTAssertEqual(replacement.edit(in: "ab", range: NSRange(location: 0, length: 2)).text, "pen")
        let drawer = InkuEditorInsertion.vocabulary("pen", atEndUnlessUsed: true)
        let range = drawer.replacementRange(length: 6, selected: NSRange(location: 0, length: 0), used: false)
        XCTAssertEqual(drawer.edit(in: "circle", range: range).text, " pen")
    }

    func testRecreatedVocabularyViewsUseTheEditorsSelection() {
        let model = AppModel()
        let pick = SaijikiPick()
        let first = SaijikiView(model: model, onInsertWord: nil, wordLanguage: "ja", inline: true, pick: pick, phonePart: .words)
        first.pick.selection = .builtin("ji:紙")
        let recreated = SaijikiView(model: model, onInsertWord: nil, wordLanguage: "ja", inline: true, pick: pick, phonePart: .header)
        XCTAssertTrue(first.pick === recreated.pick)
        XCTAssertEqual(recreated.pick.selection, .builtin("ji:紙"))
    }

    func testDrawerInsertionUsesDisplayedInstructionLanguageAndEmptyFallsBackToUI() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-saijiki-language-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let model = AppModel(databaseURL: folder.appendingPathComponent("test.sqlite"))
        await model.initialize()
        model.display.preferences.language = "en"
        let work = SavedWork(id: "language-fixture", at: 1, input: "", score: "{}", svg: "<svg/>",
                             ddl: "青い線を引く。", instructionLangResolved: "ja")
        await model.selectWork(work)
        XCTAssertEqual(model.shownDDLLanguage, "ja")
        var inserted: [String] = []
        let japaneseDrawer = SaijikiView(model: model, onInsertWord: { inserted.append($0) }, wordLanguage: model.shownDDLLanguage)
        japaneseDrawer.insertSelection(.builtin("ji:紙"))
        XCTAssertEqual(inserted, ["紙"])
        let paper = try XCTUnwrap(model.saijiki.first { $0.id == "ji" }?.words.first { $0.japanese == "紙" })
        XCTAssertEqual(paper.effect(language: model.display.preferences.language), "Makes the ground plain paper, with faint specks of fiber.")

        model.ddlText = ""
        XCTAssertNil(model.shownDDLLanguage)
        let emptyDrawer = SaijikiView(model: model, onInsertWord: { inserted.append($0) }, wordLanguage: model.shownDDLLanguage)
        emptyDrawer.insertSelection(.builtin("ji:紙"))
        XCTAssertEqual(inserted, ["紙", "paper"])

        var recordedEnglish = work
        recordedEnglish.instructionLangResolved = "en"
        await model.selectWork(recordedEnglish)
        XCTAssertEqual(model.shownDDLLanguage, "en")
        var noRecordedLanguage = work
        noRecordedLanguage.instructionLangResolved = nil
        await model.selectWork(noRecordedLanguage)
        XCTAssertEqual(model.shownDDLLanguage, "ja")
        noRecordedLanguage.instructionLangResolved = "unknown"
        await model.selectWork(noRecordedLanguage)
        XCTAssertEqual(model.shownDDLLanguage, "ja")
    }
}
