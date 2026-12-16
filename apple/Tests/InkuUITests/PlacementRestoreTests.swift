import AppKit
import SwiftUI
import XCTest
@testable import InkuUI

@MainActor @Observable private final class RestoreInput {
    var text: String
    var insertion: InkuEditorInsertion?
    var blocked = true
    let placement = PlacementDraft()

    init(_ source: String) { text = source }

    func discard(to source: String) {
        placement.reset()
        insertion = InkuEditorInsertion(text: source, replacesAll: true)
    }
}

@MainActor final class PlacementRestoreTests: XCTestCase {
    func testDiscardUndoAndRedoRevalidateAndReloadPlacements() async throws {
        _ = NSApplication.shared
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let transport = OfflineTransport()
        let model = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await model.initialize()
        let source = "Aspect ratio 1:1.\nscatter 10 orange circles diameter 0.12 at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        let saved = await model.drawNewDDL(source)
        XCTAssertTrue(saved)
        let work = try XCTUnwrap(model.displayedWork)
        @Bindable var input = RestoreInput(source)
        let pane = DdlEditorPane(model: model, placement: input.placement, work: work, imported: nil,
            finished: {}, text: $input.text, insertion: $input.insertion, onRangeBlocked: { input.blocked = $0 })
        let host = NSHostingView(rootView: pane.environment(model.display).frame(width: 920, height: 600))
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 920, height: 600),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        func find(_ view: NSView) -> NSTextView? {
            if let editor = view as? NSTextView, editor.string == source { return editor }
            for child in view.subviews { if let editor = find(child) { return editor } }
            return nil
        }
        func check(_ expected: String, blocked: Bool, line: UInt = #line) async throws {
            for _ in 0..<60 {
                host.layoutSubtreeIfNeeded()
                try await Task.sleep(for: .milliseconds(25))
                if input.insertion == nil, input.text == expected, input.blocked == blocked,
                   blocked || input.placement.ready(expected, workID: work.id) { break }
            }
            XCTAssertEqual(input.text, expected, line: line)
            XCTAssertEqual(input.blocked, blocked, line: line)
            if !blocked {
                XCTAssertTrue(input.placement.ready(expected, workID: work.id), line: line)
                XCTAssertTrue(input.placement.states?.rows.first?.hasMark == true, line: line)
            }
        }
        try await check(source, blocked: false)
        let editor = try XCTUnwrap(find(host))
        XCTAssertTrue(window.makeFirstResponder(editor))
        let end = (source as NSString).range(of: ").").location
        editor.setSelectedRange(NSRange(location: end, length: 0))
        editor.insertText("0", replacementRange: editor.selectedRange())
        editor.breakUndoCoalescing()
        let invalid = source.replacingOccurrences(of: "1).", with: "10).")
        try await check(invalid, blocked: true)
        input.discard(to: source)
        try await check(source, blocked: false)
        let undo = try XCTUnwrap(editor.undoManager)
        undo.undo()
        try await check(invalid, blocked: true)
        undo.redo()
        try await check(source, blocked: false)
        editor.setSelectedRange((source as NSString).range(of: "bottom right"))
        editor.insertText("top left", replacementRange: editor.selectedRange())
        editor.breakUndoCoalescing()
        input.discard(to: source)
        try await check(source, blocked: false)
        let actions = await transport.actions
        XCTAssertEqual(actions, 0)
    }
}
