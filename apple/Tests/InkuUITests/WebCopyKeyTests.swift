import XCTest
@testable import InkuUI

/// The words the app takes from the Web's exported copy, and the English screens that must not show Japanese.
@MainActor final class WebCopyKeyTests: XCTestCase {
    private func japanese(_ text: String) -> Bool {
        text.unicodeScalars.contains { (0x3040...0x30FF).contains($0.value) || (0x4E00...0x9FFF).contains($0.value) || (0xFF00...0xFF60).contains($0.value) }
    }

    private func sources() throws -> [(name: String, text: String)] {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let files = try XCTUnwrap(FileManager.default.enumerator(at: root.appendingPathComponent("Sources/InkuUI"), includingPropertiesForKeys: nil))
        return try files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
            .map { ($0.lastPathComponent, try String(contentsOf: $0, encoding: .utf8)) }
    }

    /// Failure: a key the Web dropped is still asked for, so the native Japanese fallback shows in English.
    func testEveryNamedWebKeyIsInTheExportedCopy() throws {
        let direct = try NSRegularExpression(pattern: #"(?:webCopy\(|serverKey: |copy\.text\()"([A-Za-z0-9.]+)"(?! \+)"#)
        // A name followed by `+` is the head of a key put together, as "svgExport" + profile + "Name".
        let template = try NSRegularExpression(pattern: #"webCopyFormat\("([A-Za-z0-9.]+)""#)
        let reference = try XCTUnwrap(Bootstrap().productReference)
        var checked = 0
        for file in try sources() {
            let range = NSRange(file.text.startIndex..., in: file.text)
            for (pattern, dynamic) in [(direct, false), (template, true)] {
                for match in pattern.matches(in: file.text, range: range) {
                    let key = String(file.text[Range(match.range(at: 1), in: file.text)!])
                    for language in ["ja", "en"] {
                        let copy = try XCTUnwrap(reference.copy[language])
                        let text = dynamic ? copy.dynamicTexts?[key] : copy.texts[key]
                        XCTAssertNotNil(text, "\(file.name): \(key) (\(language))")
                        if language == "en", key != "appInfoCreatorName", let text { XCTAssertFalse(japanese(text), "\(key): \(text)") }
                    }
                    checked += 1
                }
            }
        }
        XCTAssertGreaterThan(checked, 500)
    }

    /// Web derivation.ts: one table for the lineage, the work's information and the library.
    func testDerivationNamesAreTheWebs() {
        let display = DisplaySettings()
        display.preferences.language = "en"
        for (kind, name) in [("layout_change", "Placement"), ("catalog_change", "Color catalog"), ("tool_change", "Touches"),
                             ("canvas_fit", "Fit"), ("chunk_move", "Chunk move"), ("renga_reply", "Renga")] {
            XCTAssertEqual(derivationKindLabel(kind, display: display), name)
            XCTAssertEqual(LineageView.operation(kind, display: display), name)
        }
        XCTAssertEqual(derivationKindLabel(nil, display: display), "Origin")
        XCTAssertEqual(derivationKindLabel("newer_kind", display: display), "newer_kind")
        display.preferences.language = "ja"
        XCTAssertEqual(derivationKindLabel("layout_change", display: display), "配置")
        XCTAssertEqual(derivationKindLabel(nil, display: display), "起点")
    }

    func testCountsReadInTheSingularAndThePlural() {
        let display = DisplaySettings()
        display.preferences.language = "en"
        XCTAssertEqual(display.webCopyFormat("batchResumeCompleted", "", 1), "1 line is complete.")
        XCTAssertEqual(display.webCopyFormat("batchResumeCompleted", "", 21), "21 lines are complete.")
        XCTAssertEqual(display.webCopyFormat("batchResumeKnown", "", counting: 1, 9, 10, 1), "Resume at line 9 of the original 10-line batch; 1 line remains.")
        XCTAssertEqual(display.webCopyFormat("batchResumeKnown", "", counting: 2, 1, 10, 2), "Resume at line 1 of the original 10-line batch; 2 lines remain.")
        XCTAssertEqual(LibraryGroupCount.text(1, byDescription: false, grid: false, display: display), "1 lineage")
        XCTAssertEqual(LibraryGroupCount.text(2, byDescription: false, grid: true, display: display), "2 lineages (2+ works)")
        XCTAssertEqual(LibraryGroupCount.text(1, byDescription: true, grid: true, display: display), "1 description (2+ works)")
        display.preferences.language = "ja"
        XCTAssertEqual(display.webCopyFormat("batchResumeCompleted", "", 1), "1 件は完了しています。")
        XCTAssertEqual(LibraryGroupCount.text(1, byDescription: true, grid: true, display: display), "1 記述（2 作品以上）")
        XCTAssertEqual(LibraryGroupCount.text(3, byDescription: false, grid: true, display: display), "3 系譜（2 作品以上）")
    }

    /// The Web's functions that take a kind or a list of names.
    func testFunctionTextsAreReadByKindAndByList() throws {
        let display = DisplaySettings()
        for (language, mark, busy, undrawn, unsaved, moved) in [
            ("ja", "固定（物を動かした作品）", "ほかの処理が終わってから、もう一度押してください。", "選んだ画像は、まだ描いていません。",
             "記述・指示書の書きかけは、まだ保存していません。", "「椿」を右へ動かしました。"),
            ("en", "Held (things moved)", "Wait for the other operation to finish, then press again.", "Not drawn yet: 選んだ画像.",
             "Not saved yet: 記述, 指示書.", "Moved 椿 to 右."),
        ] {
            display.preferences.language = language
            XCTAssertEqual(display.webCopy("descriptionHeldBy.moved.mark", ""), mark)
            XCTAssertEqual(display.webCopy("grabNotice.busy", ""), busy)
            XCTAssertEqual(display.webCopyList("leaveWritingUndrawn", ["選んだ画像"]), undrawn)
            XCTAssertEqual(display.webCopyList("leaveWritingMessage", ["記述", "指示書"]), unsaved)
            XCTAssertEqual(display.webCopyFormat("grabMovedTo", "", "椿", "右"), moved)
            for by in ["moved", "both", "either", "picture", "written"] {
                for part in ["mark", "reason", "note", "fork"] {
                    let text = try XCTUnwrap(ServerTips.text("descriptionHeldBy.\(by).\(part)", language: language), "\(by).\(part)")
                    XCTAssertEqual(japanese(text), language == "ja", text)
                }
            }
        }
    }

    func testParenthesesFollowTheLanguage() {
        let display = DisplaySettings()
        XCTAssertEqual("語" + display.inParentheses("3"), "語（3）")
        display.preferences.language = "en"
        XCTAssertEqual("Words" + display.inParentheses("3"), "Words (3)")
    }
}
