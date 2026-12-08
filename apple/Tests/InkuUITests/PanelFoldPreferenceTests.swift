import Foundation
import XCTest
@testable import InkuUI

/// Web `the-title-and-thesis-fold-is-remembered.test.ts` (Build 1608): the title and thesis lines' fold and the
/// history strip's fold are kept across launches, start open, and an older interface.json without them reads open.
@MainActor final class PanelFoldPreferenceTests: XCTestCase {
    func testAnOlderPreferenceFileReadsBothFoldsOpen() throws {
        let decoded = try DisplayPreferences.decodeInterfaceFile(Data(#"{"language":"en"}"#.utf8))
        XCTAssertNil(decoded.workHeaderCollapsed)
        XCTAssertNil(decoded.historyStripCollapsed)
        XCTAssertNil(DisplayPreferences().workHeaderCollapsed)
        XCTAssertNil(DisplayPreferences().historyStripCollapsed)
    }

    func testBothFoldsComeBackOnTheNextLaunchAndEachOnItsOwn() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-panel-folds-" + UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        for (header, strip) in [(true, false), (false, true), (true, true), (false, false)] {
            let display = DisplaySettings()
            display.connect(directory: folder)
            display.preferences.workHeaderCollapsed = header
            display.preferences.historyStripCollapsed = strip
            var reread: DisplayPreferences?
            for _ in 0..<200 {
                let next = DisplaySettings()
                next.connect(directory: folder)
                if next.preferences.workHeaderCollapsed == header, next.preferences.historyStripCollapsed == strip {
                    reread = next.preferences; break
                }
                try await Task.sleep(for: .milliseconds(5))
            }
            XCTAssertNotNil(reread, "title and thesis \(header), history strip \(strip) did not come back from interface.json")
        }
    }
}
