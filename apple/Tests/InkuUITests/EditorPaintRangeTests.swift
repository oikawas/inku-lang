import AppKit
import XCTest
@testable import InkuUI

final class EditorPaintRangeTests: XCTestCase {
    func testPartialPaintMatchesFullPaint() {
        let cases: [(String, [InkuEditorMark], NSRange?, String, [InkuEditorMark])] = [
            ("hello world", [.init(range: NSRange(location: 6, length: 5), style: .muted)], NSRange(location: 0, length: 0), "X", [.init(range: NSRange(location: 7, length: 5), style: .muted)]),
            ("hello world", [.init(range: NSRange(location: 0, length: 5), style: .muted)], NSRange(location: 2, length: 0), "X", []),
            ("hello world", [.init(range: NSRange(location: 0, length: 5), style: .muted), .init(range: NSRange(location: 6, length: 5), style: .title)], NSRange(location: 3, length: 5), "", []),
            ("hello world", [.init(range: NSRange(location: 0, length: 5), style: .muted)], nil, "", [.init(range: NSRange(location: 6, length: 5), style: .title)])
        ]
        let base: [NSAttributedString.Key: Any] = [.foregroundColor: NSColor.labelColor]
        func paint(_ storage: NSTextStorage, _ range: NSRange, _ marks: [InkuEditorMark]) {
            guard range.length > 0 else { return }
            storage.setAttributes(base, range: range)
            for mark in marks {
                let intersection = NSIntersectionRange(mark.range, range)
                if intersection.length > 0 {
                    storage.addAttribute(.foregroundColor, value: mark.style == .muted ? NSColor.red : NSColor.blue, range: intersection)
                }
            }
        }
        for (source, old, replacementRange, replacement, new) in cases {
            let partial = NSTextStorage(string: source)
            paint(partial, NSRange(location: 0, length: partial.length), old)
            var edit: InkuEditorPaintEdit?
            if let replacementRange {
                partial.replaceCharacters(in: replacementRange, with: replacement)
                edit = .init(range: NSRange(location: replacementRange.location, length: replacement.utf16.count),
                             changeInLength: replacement.utf16.count - replacementRange.length)
            }
            let expected = NSTextStorage(string: partial.string)
            paint(expected, NSRange(location: 0, length: expected.length), new)
            let area = inkuEditorPaintRange(oldMarks: old, newMarks: new, oldNames: [], newNames: [], edit: edit, length: partial.length)
            paint(partial, area, new)
            XCTAssertEqual(partial, expected)
        }
    }
}
