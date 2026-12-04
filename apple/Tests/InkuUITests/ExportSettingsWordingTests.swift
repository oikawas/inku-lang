import XCTest
@testable import InkuUI

final class ExportSettingsWordingTests: XCTestCase {
    // Failure: the iPhone and iPad export settings show the macOS-only status bar menu text or "macOS" heading.
    func testPhoneExportSettingsNameNoMacOnlyThing() throws {
        let phone = try XCTUnwrap(ExportSettingsView.phoneWording(isMac: false))
        for text in [phone.templatesJA, phone.templatesEN, phone.additionalJA, phone.additionalEN] {
            XCTAssertFalse(text.contains("macOS"), text)
            XCTAssertFalse(text.contains("ステータスバー"), text)
            XCTAssertFalse(text.lowercased().contains("status bar"), text)
        }
        XCTAssertNil(ExportSettingsView.phoneWording(isMac: true), "the Mac keeps the Web text and the macOS heading")
    }
}
