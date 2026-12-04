import CryptoKit
import XCTest
@testable import InkuUI

final class DisplayDigestMemoTests: XCTestCase {
    private func expected(_ svg: String) -> [UInt8] { Array(SHA256.hash(data: Data(svg.utf8))) }

    /// Changing the work must never draw with the previous work's hash, even for an SVG of the same length.
    func testChangedWorkGetsItsOwnDigest() {
        let renderer = DisplayRenderer(windows: .cpu)
        let first = "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"1\" height=\"1\"/></svg>"
        let second = "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"2\" height=\"1\"/></svg>"
        XCTAssertEqual(first.utf8.count, second.utf8.count)
        XCTAssertEqual(renderer.digest(of: first), expected(first))
        XCTAssertEqual(renderer.digest(of: first), expected(first))
        XCTAssertEqual(renderer.digest(of: second), expected(second))
        XCTAssertEqual(renderer.digest(of: first), expected(first))
    }
}
