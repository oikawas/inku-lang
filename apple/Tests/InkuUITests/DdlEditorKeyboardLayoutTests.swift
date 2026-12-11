import XCTest
@testable import InkuUI

/// iPhone DDL editor with the keyboard up (2026-12-11): the preview row, the fixed footer and the saijiki go, the
/// support area takes only its content (at most a third), and the editor fills what they leave; an iPad keeps its layout.
final class DdlEditorKeyboardLayoutTests: XCTestCase {
    func testTheKeyboardHidesTheSurroundingPartsOnlyOnAnIPhone() {
        let phone = DdlEditorKeyboardLayout(phone: true, keyboardEditing: true)
        XCTAssertTrue(phone.hidesPreview && phone.hidesFooter && phone.hidesVocabulary && phone.fillsEditor)
        XCTAssertEqual(DdlEditorKeyboardLayout(phone: false, keyboardEditing: true),
                       DdlEditorKeyboardLayout(phone: false, keyboardEditing: false))
        XCTAssertFalse(DdlEditorKeyboardLayout(phone: false, keyboardEditing: true).hidesFooter)
    }

    func testTheSupportAreaTakesItsContentUpToAThirdWithTheKeyboardUp() {
        let phone = DdlEditorKeyboardLayout(phone: true, keyboardEditing: true)
        XCTAssertEqual(phone.supportHeight(content: 50, viewport: 330), 50, "no reserved space under a short warning")
        XCTAssertEqual(phone.supportHeight(content: 400, viewport: 330), 110, "a long guide scrolls inside a third")
        XCTAssertNil(DdlEditorKeyboardLayout(phone: false, keyboardEditing: true).supportHeight(content: 50, viewport: 330))
    }
}
