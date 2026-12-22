import XCTest
import InkuPersistence
@testable import InkuUI
#if os(macOS)
import AppKit
import SwiftUI
#endif

@MainActor final class SaijikiInsertionLanguageTests: XCTestCase {
    #if os(macOS)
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
