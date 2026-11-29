import Foundation
import InkuHost
import XCTest
@testable import InkuUI

final class BatchLinesCoreTests: XCTestCase {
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
                let oldEntries = oldLines.enumerated().compactMap { index, line -> (Int, String)? in
                    let trimmed = line.trimmingCharacters(in: .whitespacesAndNewlines)
                    return trimmed.isEmpty ? nil : (index + 1, trimmed)
                }
                let expected = oldEntries.filter { DescriptionLabels.hasDrawableText($0.1) }
                XCTAssertEqual(BatchInputLines.normalizedText(source), previous)
                XCTAssertEqual(BatchInputLines.physicalLines(in: source).count, oldLines.count)
                let editor = BatchEditorLineIndex(source)
                XCTAssertEqual(editor.count, oldLines.count)
                XCTAssertEqual(editor.line(containing: (source as NSString).range(of: "青い円").location) + 1, 4)
                let actual = BatchInputLines.entries(in: source)
                XCTAssertEqual(actual.map(\.line), oldEntries.map(\.0))
                XCTAssertEqual(actual.map(\.text), oldEntries.map(\.1))
                let paintable = BatchInputLines.paintableEntries(in: source)
                XCTAssertEqual(paintable.map(\.line), expected.map(\.0))
                XCTAssertEqual(paintable.map(\.text), expected.map(\.1))
            }
        }
    }

    func testZeroWidthSpaceIsPreservedByCoreTrim() {
        let input = "\u{200b}\n\u{200b}円\u{200b}"
        let lines = BatchInputLines.entries(in: input)
        XCTAssertEqual(lines.map(\.line), [1, 2])
        XCTAssertEqual(lines.map(\.text), ["\u{200b}", "\u{200b}円\u{200b}"])
        XCTAssertEqual(BatchInputLines.paintableEntries(in: input).map(\.line), [2])
        XCTAssertEqual(BatchPromptHistory.normalized(["\u{200b}円\u{200b}"]), ["\u{200b}円\u{200b}"])
    }
}
