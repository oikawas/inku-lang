import XCTest
import InkuPersistence
@testable import InkuUI

@MainActor final class LibraryModelFilterCopyTests: XCTestCase {
    /// Web `historyModelFilterChoice`: ja `${model}（${count}）`, en `${model} (${count})`.
    func testChoiceCountUsesTheWebBracketsPerLanguage() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertEqual(display.webCopyFormat("historyModelFilterChoice", "%@（%@）", "gemini / gemma-4-31b-it", "1,165"),
                       "gemini / gemma-4-31b-it（1,165）")
        display.preferences.language = "en"
        XCTAssertEqual(display.webCopyFormat("historyModelFilterChoice", "%@（%@）", "gemini / gemma-4-31b-it", "1,165"),
                       "gemini / gemma-4-31b-it (1,165)")
    }
}
