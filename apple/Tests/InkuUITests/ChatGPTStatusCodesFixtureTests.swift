import Foundation
import XCTest
@testable import InkuUI

final class ChatGPTStatusCodesFixtureTests: XCTestCase {
    func testEveryFixtureCodeHasWording() throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        let data = try Data(contentsOf: root.appendingPathComponent("fixtures/chatgpt-status-codes.json"))
        let expected = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String])
        XCTAssertFalse(expected.isEmpty)
        let missing = Set(expected).subtracting(ChatGPTStatusCopy.codes)
        XCTAssertTrue(missing.isEmpty, "codes without wording: \(missing.sorted())")
    }
}
