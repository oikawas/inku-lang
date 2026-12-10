import Foundation
import XCTest
@testable import InkuUI

/// The saijiki's category headings take the Web's icons: Swift's table is `web/src/lib/icons/saijikiCategoryIcons.ts`
/// `SAIJIKI_CATEGORY_ICON`, key for key and name for name, in order.
final class SaijikiCategoryIconTests: XCTestCase {
    /// The Web table, one `key: 'name',` per line, in order.
    private func webTable() throws -> [(String, String)] {
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let text = try String(contentsOf: root.appendingPathComponent("web/src/lib/icons/saijikiCategoryIcons.ts"), encoding: .utf8)
        let body = try XCTUnwrap(text.components(separatedBy: "export const SAIJIKI_CATEGORY_ICON: Record<string, InkuIconName> = {")
            .dropFirst().first?.components(separatedBy: "};").first)
        let line = try NSRegularExpression(pattern: #"^\t([a-z]+): '([a-z0-9-]+)',?$"#, options: [.anchorsMatchLines])
        return line.matches(in: body, range: NSRange(body.startIndex..., in: body)).map { match in
            (String(body[Range(match.range(at: 1), in: body)!]), String(body[Range(match.range(at: 2), in: body)!]))
        }
    }

    func testTableIsTheWebTable() throws {
        let web = try webTable()
        XCTAssertEqual(web.count, 18, "the Web table was not read whole")
        XCTAssertEqual(SaijikiCategoryIcon.table.map(\.key), web.map(\.0))
        XCTAssertEqual(SaijikiCategoryIcon.table.map(\.icon.rawValue), web.map(\.1))
        for (key, name) in web {
            XCTAssertEqual(SaijikiCategoryIcon.icon(key)?.rawValue, name, key)
        }
        XCTAssertNil(SaijikiCategoryIcon.icon("a-category-the-server-adds-later"))
    }
}
