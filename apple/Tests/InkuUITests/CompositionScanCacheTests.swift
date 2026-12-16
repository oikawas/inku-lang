import XCTest
@testable import InkuUI

final class CompositionScanCacheTests: XCTestCase {
    func testRepeatedLongTextScanKeepsRangesAndAvoidsRepeatedParsing() {
        let body = String(repeating: "at left (horizontal 0 to 1/2, vertical 0 to 1).\n", count: 500)
        var cold: [Double] = [], warm: [Double] = []
        for index in 0..<10 {
            let source = body + " #\(index)"
            var start = ContinuousClock.now
            let first = CompositionRanges.scan(source)
            var duration = start.duration(to: .now).components
            cold.append(Double(duration.seconds) * 1000 + Double(duration.attoseconds) / 1e15)
            start = .now
            let second = CompositionRanges.scan(source)
            duration = start.duration(to: .now).components
            warm.append(Double(duration.seconds) * 1000 + Double(duration.attoseconds) / 1e15)
            XCTAssertEqual(first, second)
            XCTAssertEqual(first.count, 500)
        }
        cold.sort(); warm.sort()
        print("Synthetic range scan: rounds=10 ranges=500 cold_median_ms=\((cold[4]+cold[5])/2) warm_median_ms=\((warm[4]+warm[5])/2) warm_p95_ms=\(warm[9])")
    }

    func testCanonicallyEquivalentTextKeepsExactUTF16Offsets() throws {
        let suffix = " at left (horizontal 0 to 1, vertical 0 to 1)"
        let composed = "é" + suffix
        let decomposed = "e\u{301}" + suffix
        let first = try XCTUnwrap(CompositionRanges.scan(composed).first)
        let second = try XCTUnwrap(CompositionRanges.scan(decomposed).first)
        XCTAssertEqual(second.start, first.start + 1)
        XCTAssertEqual(CompositionRanges.scan(composed).first, first)
        XCTAssertEqual(CompositionRanges.scan(decomposed).first, second)
    }
}

extension CompositionScanCacheTests {
    func testLegacyOrientationDoesNotHideOrAddRanges() throws {
        for (range, angles) in [
            ("「岸」（横0〜1/3、縦0〜1）に", ["「右」（回転45/2度）の", "「右」（）の", "回転30度の"]),
            (#"in "shore" (horizontal 0 to 1/3, vertical 0 to 1)"#,
             [#"with orientation "right" (rotated 22.5 degrees)"#, #"with orientation "right" ()"#, "rotated 30 degrees"])
        ] {
            let expected = try XCTUnwrap(CompositionRanges.scan(range).first)
            XCTAssertNotNil(expected.bounds)
            for angle in angles {
                let source = range + " " + angle
                let state = RangeEditorState.derive(text: source, selection: NSRange(location: 0, length: 0),
                                                    focused: false, hover: nil, previous: nil, table: CompositionRanges.table)
                XCTAssertEqual(state.ranges, [expected], source)
                XCTAssertEqual(state.hidden.count, 1, source)
                XCTAssertEqual(state.names.count, 1, source)
            }
        }
    }

    func testQuotedPositionsKeepTheAuthorsWords() throws {
        for text in ["「岸」（横1/2、縦０．５）に", "「線」（横0、縦0から横1、縦1まで）に",
                     "「右」（回転45/2度）の", "「右」（）の", "with orientation “right” (rotated 22.5 degrees)", "with orientation “right” ()",
                     "「道」（横0、縦0から横1、縦1から横1、縦0まで）に", "「空」（）に",
                     #"at "in, on" (horizontal 0.4, vertical 0.5)"#, "on “line” (from horizontal 0, vertical 0 to horizontal 1, vertical 1)", "in “sky” ()"] {
            XCTAssertTrue(CompositionRanges.scan(text).isEmpty, text)
        }
        for (text, name, body) in [("「月を、（右）」（横0〜1、縦0〜1）に", "「月を、（右）」", "横0〜1/3、縦0〜1/3"),
                                   ("in “sky, at night” (horizontal 0 to 1, vertical 0 to 1)", "“sky, at night”", "horizontal 0 to 1/3, vertical 0 to 1/3")] {
            let range = try XCTUnwrap(CompositionRanges.scan(text).first)
            XCTAssertEqual(range.name, name)
            XCTAssertNotNil(range.bounds)
            let bounds = try XCTUnwrap(CompositionRanges.parseBody(body, lang: range.lang))
            let table = [CompositionRanges.Entry(key: "corner", words: [range.lang: "corner"], bounds: bounds, corner: true)]
            XCTAssertEqual(CompositionRanges.edit(text, range: range, body: body, table: table).source,
                           text.replacingOccurrences(of: range.body, with: body))
        }
    }
}
