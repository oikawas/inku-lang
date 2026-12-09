import XCTest
@testable import InkuUI

final class ScoreDisplayTests: XCTestCase {
    /// The shown score must be what it was: the same line count and the same colouring for each scheme,
    /// and a changed score must not keep the old colouring.
    func testScoreDisplayMatchesDirectHighlighting() {
        let first = "{\n  \"a\": 1,\n  \"b\": [true, null]\n}"
        var display = ScoreDisplay(text: first)
        XCTAssertEqual(display.lineCount, 4)
        display.prepare(dark: false)
        XCTAssertEqual(display.highlighted(dark: false), JSONHighlight.attributed(first, dark: false))
        XCTAssertEqual(display.highlighted(dark: true), JSONHighlight.attributed(first, dark: true))
        let second = "{\n  \"c\": \"x\"\n}"
        var next = ScoreDisplay(text: second)
        next.prepare(dark: true)
        XCTAssertEqual(next.lineCount, 3)
        XCTAssertEqual(next.highlighted(dark: true), JSONHighlight.attributed(second, dark: true))
        XCTAssertNotEqual(next.highlighted(dark: true), display.highlighted(dark: true))
    }

    /// iOS (2026-12-09 A3): the score is shown in blocks of lines, each coloured as the whole text colours its lines,
    /// with the block's line numbers beside it; the rows are as wide as the line with the most columns (a wide
    /// character counting two).
    func testScoreBlocksMatchTheWholeColouring() {
        let lines = ["{"] + (1...85).map { "  \"key\($0)\": \"値\($0)\"," } + ["  \"number_with_a_much_longer_name\": 12", "}"]
        let text = lines.joined(separator: "\n")
        var display = ScoreDisplay(text: text)
        XCTAssertEqual(display.lineCount, 88)
        display.prepare(dark: true, byBlock: true)
        let blocks = display.highlightedBlocks(dark: true)
        XCTAssertEqual(blocks.count, 3)
        var joined = AttributedString()
        for (index, block) in blocks.enumerated() {
            if index > 0 { joined.append(AttributedString("\n")) }
            joined.append(block)
        }
        XCTAssertEqual(joined, JSONHighlight.attributed(text, dark: true))
        XCTAssertEqual(display.blockNumbers.map { $0.split(separator: "\n").count }, [8, 40, 40])
        XCTAssertEqual(display.blockNumbers[1].split(separator: "\n").first, "9")
        XCTAssertEqual(display.blockNumbers[2].split(separator: "\n").last, "88")
        XCTAssertEqual(display.widestLine, "  \"number_with_a_much_longer_name\": 12")
        XCTAssertEqual(ScoreDisplay.columns("値の文"), 6)
        XCTAssertEqual(ScoreDisplay(text: "ab\n値値").widestLine, "値値")
    }

    /// 2026-12-09 recheck: the last block is as tall as the others (the short block comes first), so the lazy stack's
    /// guess for the blocks it has not laid out leaves no blank under the last line. The production's longest score
    /// has 5,531 lines: 11, then 138 blocks of 40.
    func testTheLastBlockIsFullAndTheShortOneComesFirst() {
        XCTAssertEqual(ScoreDisplay.blockRanges(count: 5531).first, 0..<11)
        XCTAssertEqual(ScoreDisplay.blockRanges(count: 5531).count, 139)
        XCTAssertEqual(ScoreDisplay.blockRanges(count: 5531).last, 5491..<5531)
        XCTAssertTrue(ScoreDisplay.blockRanges(count: 5531).dropFirst().allSatisfy { $0.count == ScoreDisplay.blockLines })
        XCTAssertEqual(ScoreDisplay.blockRanges(count: 80), [0..<40, 40..<80])
        XCTAssertEqual(ScoreDisplay.blockRanges(count: 13), [0..<13])
        XCTAssertEqual(ScoreDisplay.blockRanges(count: 0), [])
        let ranges = ScoreDisplay.blockRanges(count: 5531)
        XCTAssertEqual(ranges.map(\.count).reduce(0, +), 5531)
        XCTAssertTrue(zip(ranges, ranges.dropFirst()).allSatisfy { $0.upperBound == $1.lowerBound })
    }
}
