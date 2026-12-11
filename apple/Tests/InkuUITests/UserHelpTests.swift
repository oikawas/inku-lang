import XCTest
@testable import InkuUI

/// Web `help.ts` `helpUrl`: Japanese and English have pages; any other display language opens the English one.
final class UserHelpTests: XCTestCase {
    func testMacOSHelpPageFollowsTheDisplayLanguage() {
        XCTAssertEqual(UserHelp.macOSURL(language: "ja").absoluteString, "https://oikawas.github.io/inku-lang/help/ja/macos.html")
        XCTAssertEqual(UserHelp.macOSURL(language: "en").absoluteString, "https://oikawas.github.io/inku-lang/help/en/macos.html")
        XCTAssertEqual(UserHelp.macOSURL(language: "fr").absoluteString, "https://oikawas.github.io/inku-lang/help/en/macos.html")
        XCTAssertEqual(UserHelp.macOSURL(language: "").absoluteString, "https://oikawas.github.io/inku-lang/help/en/macos.html")
    }
}
