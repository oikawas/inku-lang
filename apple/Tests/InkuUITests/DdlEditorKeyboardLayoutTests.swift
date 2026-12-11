import XCTest
@testable import InkuUI

/// iPhone DDL editor with the keyboard up (2026-12-11): the preview row, the fixed footer and the saijiki go and the
/// editor fills what they leave; an iPad keeps its layout.
final class DdlEditorKeyboardLayoutTests: XCTestCase {
    func testTheKeyboardHidesTheSurroundingPartsOnlyOnAnIPhone() {
        let phone = DdlEditorKeyboardLayout(phone: true, keyboardEditing: true)
        XCTAssertTrue(phone.hidesPreview && phone.hidesFooter && phone.hidesVocabulary && phone.fillsEditor)
        XCTAssertEqual(DdlEditorKeyboardLayout(phone: false, keyboardEditing: true),
                       DdlEditorKeyboardLayout(phone: false, keyboardEditing: false))
        XCTAssertFalse(DdlEditorKeyboardLayout(phone: false, keyboardEditing: true).hidesFooter)
    }
}
