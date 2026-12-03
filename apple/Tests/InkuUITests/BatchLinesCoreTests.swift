import Foundation
import InkuCore
import InkuHost
import XCTest
@testable import InkuUI

final class BatchLinesCoreTests: XCTestCase {
    func testLineIndexReusesEditRange() {
        var text = "alpha\nbeta\ngamma"
        var index = BatchEditorLineIndex(text)
        let edits: [(NSRange, String)] = [
            (NSRange(location: 0, length: 0), "X"),
            (NSRange(location: 3, length: 0), "Y"),
            (NSRange(location: 4, length: 0), "\n"),
            (NSRange(location: 4, length: 1), ""),
            (NSRange(location: 4, length: 7), ""),
        ]
        for (range, replacement) in edits {
            text = (text as NSString).replacingCharacters(in: range, with: replacement)
            let length = (replacement as NSString).length
            let edit = InkuEditorPaintEdit(range: NSRange(location: range.location, length: length),
                                           changeInLength: length - range.length)
            index = BatchEditorLineIndex(text, reusing: index, edit: edit)
            XCTAssertEqual(index.starts, BatchEditorLineIndex(text).starts)
        }
    }
    /// The core's `batch_line_positions` is the reference for the line starts of the editor's own index.
    private func coreStarts(_ text: String) throws -> [Int] {
        let request = try JSONSerialization.data(withJSONObject: ["action": "batch_line_positions", "text": text])
        let answer = try XCTUnwrap(JSONSerialization.jsonObject(with: InkuCore.savedWork(request)) as? [String: Any])
        XCTAssertEqual(answer["outcome"] as? String, "ok")
        return try XCTUnwrap(answer["line_starts"] as? [[String: Any]]).map { try XCTUnwrap($0["start_utf16"] as? Int) }
    }

    func testLineIndexMatchesCoreLinePositions() throws {
        let samples = ["", "a", "a\nb", "a\rb", "a\r\nb", "a\u{0085}b", "a\u{2028}b\u{2029}c", "\r\n\r\n", "x\r",
                       "😀\r\n次\u{2028}", "e\u{301}\ne\u{301}\u{2029}", "👨‍👩‍👧\n🇯🇵\r雪\u{85}"]
        for text in samples {
            XCTAssertEqual(BatchEditorLineIndex(text).starts, try coreStarts(text), text.debugDescription)
        }
        var text = "😀\ne\u{301}\r\n雪\u{2028}x"
        var index = BatchEditorLineIndex(text)
        let edits: [(NSRange, String)] = [
            (NSRange(location: 3, length: 0), "\r"), (NSRange(location: 4, length: 0), "\n"), (NSRange(location: 0, length: 2), ""),
            (NSRange(location: 2, length: 0), "😀\u{2029}"), (NSRange(location: 1, length: 3), ""), (NSRange(location: 0, length: 0), "\u{85}e\u{301}"),
        ]
        for (range, replacement) in edits {
            text = (text as NSString).replacingCharacters(in: range, with: replacement)
            let length = (replacement as NSString).length
            index = BatchEditorLineIndex(text, reusing: index, edit: InkuEditorPaintEdit(
                range: NSRange(location: range.location, length: length), changeInLength: length - range.length))
            XCTAssertEqual(index.starts, try coreStarts(text), text.debugDescription)
        }
    }

    func testPhysicalLineNumbersAndPaintabilityMatchPreviousRules() {
        let separators = ["\n", "\r", "\r\n", "\u{0085}", "\u{2028}", "\u{2029}"]
        for first in separators {
            for second in separators {
                let source = "  #1 描く  " + first + " \t " + second + "【注】\n  青い円  " + first
                let previous = source.replacingOccurrences(of: "\r\n", with: "\n")
                    .replacingOccurrences(of: "\r", with: "\n")
                    .replacingOccurrences(of: "\u{0085}", with: "\n")
                    .replacingOccurrences(of: "\u{2028}", with: "\n")
                    .replacingOccurrences(of: "\u{2029}", with: "\n")
                let oldLines = previous.components(separatedBy: "\n")
                let expectedEntries = [(1, "#1 描く"), (3, "【注】"), (4, "青い円")]
                let expected = [(1, "#1 描く"), (3, "【注】"), (4, "青い円")]
                XCTAssertEqual(BatchInputLines.normalizedText(source), previous)
                XCTAssertEqual(BatchInputLines.physicalLines(in: source).count, oldLines.count)
                let editor = BatchEditorLineIndex(source)
                XCTAssertEqual(editor.count, oldLines.count)
                XCTAssertEqual(editor.line(containing: (source as NSString).range(of: "青い円").location) + 1, 4)
                let actual = BatchInputLines.entries(in: source)
                XCTAssertEqual(actual.map(\.line), expectedEntries.map(\.0))
                XCTAssertEqual(actual.map(\.text), expectedEntries.map(\.1))
                let paintable = BatchInputLines.paintableEntries(in: source)
                XCTAssertEqual(paintable.map(\.line), expected.map(\.0))
                XCTAssertEqual(paintable.map(\.text), expected.map(\.1))
            }
        }
    }

    func testFEFFEdgesAndEmptyDescription() {
        let input = "\u{FEFF}　雪\u{FEFF}\n\u{FEFF}\n\u{FEFF}海\u{FEFF}"
        XCTAssertEqual(BatchInputLines.entries(in: input).map(\.text), ["雪", "海"])
        XCTAssertFalse(DescriptionLabels.hasDrawableText("\u{FEFF}"))
        XCTAssertTrue(DescriptionLabels.hasDrawableText("\u{FEFF}雪\u{FEFF}"))
        XCTAssertEqual(BatchPromptHistory.normalized(["\u{FEFF}雪\u{FEFF}"]), ["雪"])
    }

    func testZeroWidthSpaceIsPreservedByCoreTrim() {
        let input = "\u{200b}\n\u{200b}円\u{200b}"
        let lines = BatchInputLines.entries(in: input)
        XCTAssertEqual(lines.map(\.line), [1, 2])
        XCTAssertEqual(lines.map(\.text), ["\u{200b}", "\u{200b}円\u{200b}"])
        XCTAssertEqual(BatchInputLines.paintableEntries(in: input).map(\.line), [1, 2])
        XCTAssertEqual(BatchPromptHistory.normalized(["\u{200b}円\u{200b}"]), ["\u{200b}円\u{200b}"])
    }
}
