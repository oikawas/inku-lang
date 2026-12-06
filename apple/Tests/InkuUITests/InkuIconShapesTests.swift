import Foundation
import SwiftUI
import XCTest
@testable import InkuUI

/// The icon strings are copied from the Web's table, not redrawn, and the reader draws all of them or fails here.
final class InkuIconShapesTests: XCTestCase {
    /// Web `INKU_ICON_SHAPES` read from `web/src/lib/icons/inkuIconShapes.ts`, one `"name": "value",` per line.
    private func webShapes() throws -> [String: String] {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let text = try String(contentsOf: root.appendingPathComponent("web/src/lib/icons/inkuIconShapes.ts"), encoding: .utf8)
        let table = try XCTUnwrap(text.components(separatedBy: "export const INKU_ICON_SHAPES = {").dropFirst().first?
            .components(separatedBy: "} as const;").first)
        let line = try NSRegularExpression(pattern: #"^\t"([a-z0-9-]+)": ("(?:[^"\\]|\\.)*"),?$"#, options: [.anchorsMatchLines])
        var shapes: [String: String] = [:]
        for match in line.matches(in: table, range: NSRange(table.startIndex..., in: table)) {
            let name = String(table[Range(match.range(at: 1), in: table)!])
            let literal = String(table[Range(match.range(at: 2), in: table)!])
            shapes[name] = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(literal.utf8), options: [.fragmentsAllowed]) as? String)
        }
        return shapes
    }

    func testCopiedShapesMatchTheWebTable() throws {
        let web = try webShapes()
        XCTAssertGreaterThan(web.count, 40, "the Web table was not read")
        XCTAssertEqual(InkuIconShapes.source.count, InkuIconName.allCases.count)
        for name in InkuIconName.allCases {
            let copied = try XCTUnwrap(InkuIconShapes.source[name], name.rawValue)
            XCTAssertEqual(copied, web[name.rawValue], name.rawValue)
        }
    }

    func testEveryCopiedShapeReads() throws {
        for name in InkuIconName.allCases {
            let glyph = try InkuIconGlyph.read(try XCTUnwrap(InkuIconShapes.source[name]))
            XCTAssertFalse(glyph.stroked.isEmpty, name.rawValue)
            // Only lib-list fills (its three dots); every other part is a line.
            XCTAssertEqual(glyph.filled.isEmpty, name != .libList, name.rawValue)
        }
        func bounds(_ name: InkuIconName) throws -> CGRect {
            let glyph = try InkuIconGlyph.read(try XCTUnwrap(InkuIconShapes.source[name]))
            return glyph.stroked.boundingRect.union(glyph.filled.isEmpty ? glyph.stroked.boundingRect : glyph.filled.boundingRect)
        }
        // Relative moves, numbers run together ("-2.1.6.6-2.1") and Z: the pencil ends at 13 and 12.9.
        assertRect(try bounds(.tabDescribe), CGRect(x: 3, y: 3.2, width: 10, height: 9.7))
        assertRect(try bounds(.libThumbs), CGRect(x: 2.9, y: 3, width: 10.2, height: 10))
        assertRect(try bounds(.libList), CGRect(x: 2.4, y: 2.9, width: 10.8, height: 10.2))
        assertRect(try bounds(.btnLineageVertical), CGRect(x: 3.1, y: 2.8, width: 9.8, height: 10.4))
        assertRect(try bounds(.libChronological), CGRect(x: 2.2, y: 3.4, width: 11.9, height: 9.2))
    }

    func testArcsTurnTheWaySVGDoes() throws {
        // A half circle from (0, 8) to (8, 8): sweep 1 goes over the top, sweep 0 under it, absolute or relative.
        assertRect(try InkuIconGlyph.pathData("M0 8A4 4 0 0 1 8 8").boundingRect, CGRect(x: 0, y: 4, width: 8, height: 4))
        assertRect(try InkuIconGlyph.pathData("M0 8a4 4 0 0 0 8 0").boundingRect, CGRect(x: 0, y: 8, width: 8, height: 4))
        // A radius too small for the chord grows to fit (SVG F.6.6).
        assertRect(try InkuIconGlyph.pathData("M0 8a1 1 0 0 1 8 0").boundingRect, CGRect(x: 0, y: 4, width: 8, height: 4))
    }

    func testReaderRefusesWhatItDoesNotKnow() {
        let refused = [
            #"<line x1="1" y1="1" x2="2" y2="2" />"#,
            #"<path d="M1 1C2 2 3 3 4 4" />"#,
            #"<path d="M1 1Q2 2 3 3" />"#,
            #"<rect x="1" y="1" width="2" height="2" ry="1" />"#,
            #"<path d="M1 1h2" stroke-width="0.9" />"#,
            #"<circle cx="1" cy="1" r="1" opacity="0.65" />"#,
            #"<path d="M1 1h2" fill="red" />"#,
            #"<path d="M1 1h2" fill="none" stroke="none" />"#,
            #"<path d="h2" />"#,
            #"<path d="M1 1Z2" />"#,
            #"<path d="M1 1h" />"#,
            #"<circle cx="1" cy="1" />"#,
            #"<path d="M1 1h2">"#,
            "",
        ]
        for source in refused {
            XCTAssertThrowsError(try InkuIconGlyph.read(source), source)
        }
    }

    private func assertRect(_ got: CGRect, _ expected: CGRect, file: StaticString = #filePath, line: UInt = #line) {
        for (a, b) in [(got.minX, expected.minX), (got.minY, expected.minY), (got.width, expected.width), (got.height, expected.height)] {
            // Path keeps some bounds in single precision (9.80000114 for 9.8).
            XCTAssertEqual(a, b, accuracy: 1e-4, "\(got) != \(expected)", file: file, line: line)
        }
    }
}
