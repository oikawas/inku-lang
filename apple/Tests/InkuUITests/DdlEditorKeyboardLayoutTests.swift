import XCTest
@testable import InkuUI
#if os(macOS)
import AppKit
import SwiftUI
#endif

/// iPhone DDL editor with the keyboard up (2026-12-11): the preview row, the fixed footer and the saijiki go, the
/// support area takes only its content (at most a third), and the editor fills what they leave; an iPad keeps its layout.
@MainActor final class DdlEditorKeyboardLayoutTests: XCTestCase {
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

    #if os(macOS)
    func testPhoneKeyboardEditorUsesTheAvailableViewportForShortAndLongText() async throws {
        _ = NSApplication.shared
        for source in ["赤い円", String(repeating: "赤い円を描く。\n", count: 100)] {
            let model = AppModel()
            let pane = DdlEditorPane(model: model, placement: PlacementDraft(), work: nil, imported: nil,
                finished: {}, text: .constant(source), insertion: .constant(nil), keyboardEditing: .constant(true))
            let host = NSHostingView(rootView: pane.environment(model.display).environment(\.inkuPhoneLayout, true)
                .frame(width: 390, height: 480))
            let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 390, height: 480),
                                  styleMask: [.borderless], backing: .buffered, defer: false)
            window.contentView = host
            host.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(100))
            host.layoutSubtreeIfNeeded()
            func findEditor(_ view: NSView) -> NSTextView? {
                if let text = view as? NSTextView, text.string == source { return text }
                for child in view.subviews { if let found = findEditor(child) { return found } }
                return nil
            }
            let editor = try XCTUnwrap(findEditor(host))
            let scroller = try XCTUnwrap(editor.enclosingScrollView)
            XCTAssertGreaterThan(scroller.frame.height, 200, "the editor expands beyond its 72-point minimum")
            XCTAssertLessThanOrEqual(scroller.frame.height, 480, "long content remains inside the viewport")
        }
    }
    #endif
}
