import Foundation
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
