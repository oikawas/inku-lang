import AppKit
import SwiftUI
import XCTest
@testable import InkuUI

@MainActor private final class CompositionTestState {
    var text = ""
    var setExternal: ((String) -> Void)?
}

@MainActor private struct CompositionTestView: View {
    let state: CompositionTestState
    @State private var text = ""
    @State private var status = RangeEditorStatus()
    var body: some View {
        InkuTextEditor(text: $text, accessibilityLabel: "composition test", style: .ddlCompact,
                       marks: { _ in [] }, marksKey: .none, rangeTable: CompositionRanges.table,
                       onRangeStatus: { status = $0 })
            .onAppear { state.setExternal = { text = $0 } }
            .onChange(of: text) { _, value in state.text = value }
            .accessibilityValue(status.composing ? "composing" : "idle")
    }
}

final class EditorCompositionTests: XCTestCase {
    @MainActor func testCompositionSurvivesParentUpdatesAndExternalChanges() {
        _ = NSApplication.shared
        func runloop() { RunLoop.main.run(until: Date().addingTimeInterval(0.15)) }
        func find(_ view: NSView) -> NSTextView? {
            if let editor = view as? NSTextView { return editor }
            for child in view.subviews { if let editor = find(child) { return editor } }
            return nil
        }
        let state = CompositionTestState()
        let host = NSHostingView(rootView: CompositionTestView(state: state).environment(DisplaySettings()).frame(width: 600, height: 300))
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 300), styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        runloop()
        guard let editor = find(host) else { XCTFail("editor missing"); return }
        for useInsert in [false, true] {
            state.setExternal?("")
            runloop()
            editor.setSelectedRange(NSRange(location: 0, length: 0))
            editor.setMarkedText("かな", selectedRange: NSRange(location: 2, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
            runloop()
            XCTAssertEqual(state.text, "")
            if useInsert { editor.insertText("かな", replacementRange: NSRange(location: NSNotFound, length: 0)) }
            else { editor.unmarkText() }
            runloop()
            XCTAssertEqual(editor.string, "かな")
            XCTAssertEqual(state.text, "かな")
        }
        state.setExternal?("")
        runloop()
        editor.setSelectedRange(NSRange(location: 0, length: 0))
        editor.setMarkedText("かな", selectedRange: NSRange(location: 2, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        runloop()
        state.setExternal?("外部")
        runloop()
        editor.unmarkText()
        runloop()
        XCTAssertEqual(editor.string, "外部")
        XCTAssertEqual(state.text, "外部")
    }
}
