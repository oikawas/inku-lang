import Foundation
import SwiftUI
import XCTest
@testable import InkuUI

/// The icon strings are the Web's table, not redrawn (`apple/scripts/sync-inku-icons.py` writes them), and the
/// reader draws all of them or fails here.
final class InkuIconShapesTests: XCTestCase {
    /// One table of `web/src/lib/icons/inkuIconShapes.ts`, one `"name": "value",` per line, in order.
    private func webShapes(_ table: String) throws -> [(String, String)] {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let text = try String(contentsOf: root.appendingPathComponent("web/src/lib/icons/inkuIconShapes.ts"), encoding: .utf8)
        let body = try XCTUnwrap(text.components(separatedBy: "export const \(table) = {").dropFirst().first?
            .components(separatedBy: "} as const;").first, table)
        let line = try NSRegularExpression(pattern: #"^\t"([a-z0-9-]+)": ("(?:[^"\\]|\\.)*"),?$"#, options: [.anchorsMatchLines])
        var shapes: [(String, String)] = []
        for match in line.matches(in: body, range: NSRange(body.startIndex..., in: body)) {
            let name = String(body[Range(match.range(at: 1), in: body)!])
            let literal = String(body[Range(match.range(at: 2), in: body)!])
            shapes.append((name, try XCTUnwrap(JSONSerialization.jsonObject(with: Data(literal.utf8), options: [.fragmentsAllowed]) as? String)))
        }
        return shapes
    }

    /// Every Web shape is in Swift under its name, in the Web's order, with the same characters, and nothing more:
    /// 105 on the 16 grid and 17 on the 22 grid since extra-v6 (2026-12-09).
    func testShapesAreTheWebTable() throws {
        let web = try webShapes("INKU_ICON_SHAPES")
        let headings = try webShapes("INKU_HEADING_ICON_SHAPES")
        XCTAssertGreaterThanOrEqual(web.count, 105, "the Web table was not read whole")
        XCTAssertGreaterThanOrEqual(headings.count, 17, "the Web heading table was not read whole")
        XCTAssertEqual(InkuIconName.allCases.map(\.rawValue), web.map(\.0))
        XCTAssertEqual(InkuIconName.allCases.map(\.source), web.map(\.1))
        XCTAssertEqual(InkuHeadingIconName.allCases.map(\.rawValue), headings.map(\.0))
        XCTAssertEqual(InkuHeadingIconName.allCases.map(\.source), headings.map(\.1))
    }

    /// A name in both tables is two shapes, one per type: the heading one is drawn again on the 22 grid.
    func testSharedNamesAreSeparateShapes() throws {
        let shared = InkuHeadingIconName.allCases.compactMap { heading in InkuIconName(rawValue: heading.rawValue).map { ($0, heading) } }
        XCTAssertGreaterThan(shared.count, 0)
        for (icon, heading) in shared {
            XCTAssertNotEqual(icon.source, heading.source, icon.rawValue)
        }
        let change = try XCTUnwrap(InkuHeadingIconName(rawValue: "btn-change"))
        XCTAssertNotNil(InkuIconName(rawValue: "btn-change"))
        XCTAssertGreaterThan(try InkuIconGlyph.read(change.source, grid: .heading).bounds.maxX, 16)
        XCTAssertNil(InkuIconName(rawValue: "rail-logo-inku"), "the logo has no 16 shape")
    }

    func testEveryShapeReads() throws {
        for name in InkuIconName.allCases {
            let glyph = try InkuIconGlyph.read(name.source, grid: .icon)
            XCTAssertFalse(glyph.layers.isEmpty, name.rawValue)
            XCTAssertFalse(glyph.layers.contains { $0.path.isEmpty }, name.rawValue)
        }
        for name in InkuHeadingIconName.allCases {
            let glyph = try InkuIconGlyph.read(name.source, grid: .heading)
            XCTAssertFalse(glyph.layers.isEmpty, name.rawValue)
            XCTAssertFalse(glyph.layers.contains { $0.path.isEmpty }, name.rawValue)
        }
        func bounds(_ name: InkuIconName) throws -> CGRect { try InkuIconGlyph.read(name.source).bounds }
        // The five shapes of Web Build 1584 keep their outlines. Relative moves, numbers run together
        // ("-2.1.6.6-2.1") and Z: the pencil ends at 13 and 12.9.
        assertRect(try bounds(.tabDescribe), CGRect(x: 3, y: 3.2, width: 10, height: 9.7))
        assertRect(try bounds(.libThumbs), CGRect(x: 2.9, y: 3, width: 10.2, height: 10))
        assertRect(try bounds(.libList), CGRect(x: 2.4, y: 2.9, width: 10.8, height: 10.2))
        assertRect(try bounds(.btnLineageVertical), CGRect(x: 3.1, y: 2.8, width: 9.8, height: 10.4))
        assertRect(try bounds(.libChronological), CGRect(x: 2.2, y: 3.4, width: 11.9, height: 9.2))
    }

    /// The parts each element carries reach its layer: lib-list's dots are filled and not stroked; the logo's red
    /// square keeps its own colour; the dashed bars, the thinner star and the opacity stay on their own elements.
    func testElementPaintReachesItsLayer() throws {
        let list = try InkuIconGlyph.read(InkuIconName.libList.source)
        XCTAssertEqual(list.layers.map(\.fill), [.foreground, .foreground, .foreground, nil])
        XCTAssertEqual(list.layers.map(\.stroke), [nil, nil, nil, .foreground])
        let logo = try InkuIconGlyph.read(InkuHeadingIconName.railLogoInku.source, grid: .heading)
        XCTAssertEqual(logo.layers.filter { $0.fill == .fixed(red: 0xc4 / 255.0, green: 0x45 / 255.0, blue: 0x36 / 255.0) }.count, 1)
        XCTAssertTrue(logo.layers.allSatisfy { $0.stroke == nil })
        let simple = try InkuIconGlyph.read(InkuIconName.railUiModeSimple.source)
        XCTAssertTrue(simple.layers.contains { $0.dash == [1.2, 1.8] })
        XCTAssertTrue(simple.layers.contains { $0.opacity < 1 })
        let paint = try InkuIconGlyph.read(InkuIconName.btnPaint.source)
        XCTAssertTrue(paint.layers.contains { $0.lineWidth == 0.9 && $0.fill == .foreground && $0.stroke == .foreground })
        let db = try InkuIconGlyph.read(InkuIconName.setDb.source)
        XCTAssertTrue(db.layers.contains { $0.path.boundingRect.width > 0 && $0.opacity == 1 })
    }

    /// extra-v6 (2026-12-09): the filled filter and the three dots are filled shapes, not outlines; the second
    /// speech bubble of Reading is faint; the chunk that moved away is a faint dashed square beside a solid one.
    func testExtraV6PaintReachesItsLayer() throws {
        let filter = try InkuIconGlyph.read(InkuIconName.btnFilter.source)
        XCTAssertEqual(filter.layers.map(\.fill), [nil])
        let active = try InkuIconGlyph.read(InkuIconName.btnFilterActive.source)
        XCTAssertEqual(active.layers.map(\.fill), [.foreground])
        XCTAssertEqual(active.layers.map(\.stroke), [.foreground])
        assertRect(active.bounds, filter.bounds)
        let more = try InkuIconGlyph.read(InkuIconName.btnMore.source)
        XCTAssertEqual(more.layers.map(\.fill), [.foreground, .foreground, .foreground])
        XCTAssertEqual(more.layers.map(\.stroke), [nil, nil, nil])
        let reading = try InkuIconGlyph.read(InkuIconName.changeReinterpretation.source)
        XCTAssertEqual(reading.layers.map(\.opacity), [1, 0.65])
        let chunk = try InkuIconGlyph.read(InkuIconName.changeChunkMove.source)
        XCTAssertEqual(chunk.layers.map(\.opacity), [0.5, 1, 1])
        XCTAssertEqual(chunk.layers.map(\.dash), [[1.5, 1.4], [], []])
    }

    func testArcsTurnTheWaySVGDoes() throws {
        // A half circle from (0, 8) to (8, 8): sweep 1 goes over the top, sweep 0 under it, absolute or relative.
        assertRect(try InkuIconGlyph.pathData("M0 8A4 4 0 0 1 8 8").boundingRect, CGRect(x: 0, y: 4, width: 8, height: 4))
        assertRect(try InkuIconGlyph.pathData("M0 8a4 4 0 0 0 8 0").boundingRect, CGRect(x: 0, y: 8, width: 8, height: 4))
        // A radius too small for the chord grows to fit (SVG F.6.6).
        assertRect(try InkuIconGlyph.pathData("M0 8a1 1 0 0 1 8 0").boundingRect, CGRect(x: 0, y: 4, width: 8, height: 4))
    }

    func testSmoothCurvesMirrorTheLastControlPoint() throws {
        // S after C mirrors (4, 0) about (4, 4) to (4, 8): the curve dips to y 6 between x 4 and 8.
        let s = try InkuIconGlyph.pathData("M0 4C0 0 4 0 4 4S8 8 8 4")
        let c = try InkuIconGlyph.pathData("M0 4C0 0 4 0 4 4C4 8 8 8 8 4")
        assertRect(s.boundingRect, c.boundingRect)
        // Relative c and s, from the current point; s after a line takes the current point as its first control.
        assertRect(try InkuIconGlyph.pathData("M0 4c0-4 4-4 4 0s4 4 4 0").boundingRect, c.boundingRect)
        let afterLine = try InkuIconGlyph.pathData("M0 4h4s4 4 4 0")
        let explicit = try InkuIconGlyph.pathData("M0 4h4C4 4 8 8 8 4")
        assertRect(afterLine.boundingRect, explicit.boundingRect)
    }

    func testReaderRefusesWhatItDoesNotKnow() {
        let refused = [
            #"<line x1="1" y1="1" x2="2" y2="2" />"#,
            #"<path d="M1 1Q2 2 3 3" />"#,
            #"<path d="M1 1T3 3" />"#,
            #"<rect x="1" y="1" width="2" height="2" ry="1" />"#,
            #"<ellipse cx="1" cy="1" rx="1" />"#,
            #"<path d="M1 1h2" stroke-linecap="butt" />"#,
            #"<circle cx="1" cy="1" r="1" opacity="1.5" />"#,
            #"<path d="M1 1h2" stroke-width="0" />"#,
            #"<path d="M1 1h2" stroke-dasharray="none" />"#,
            #"<path d="M1 1h2" fill="red" />"#,
            ##"<path d="M1 1h2" fill="#c445" />"##,
            #"<path d="M1 1h2" fill="none" stroke="none" />"#,
            #"<path d="h2" />"#,
            #"<path d="M1 1Z2" />"#,
            #"<path d="M1 1h" />"#,
            #"<path d="M1 1C2 2 3 3" />"#,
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
