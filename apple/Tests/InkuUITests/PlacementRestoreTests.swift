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

/// No placement controls are mounted during this restore. The editor must still
/// read the restored source when validation clears a transaction later.
@MainActor private struct RestoreProbe: View {
    let model: AppModel
    @Bindable var input: RestoreInput

    var body: some View {
        Text(input.text).modifier(PlacementRefresh(model: model, work: model.displayedWork,
            draft: input.placement, text: $input.text, blocked: input.blocked))
    }
}

@MainActor final class PlacementRestoreTests: XCTestCase {
    func testRestoreQueriesWithoutControlsAfterValidationClears() async throws {
        _ = NSApplication.shared
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let transport = OfflineTransport()
        let model = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: transport)
        await model.initialize()
        let source = "右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。"
        let saved = await model.drawNewDDL(source)
        XCTAssertTrue(saved)
        let work = try XCTUnwrap(model.displayedWork)
        let input = RestoreInput(source.replacingOccurrences(of: "1）", with: "10）"))
        let host = NSHostingView(rootView: RestoreProbe(model: model, input: input))
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 366, height: 100),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(200))
        input.placement.reset()
        input.text = source
        try await Task.sleep(for: .milliseconds(200))
        XCTAssertNil(input.placement.states)
        input.blocked = false
        for _ in 0..<60 {
            try await Task.sleep(for: .milliseconds(25))
            if input.placement.editable { break }
        }
        XCTAssertTrue(input.placement.ready(source, workID: work.id))
        XCTAssertTrue(input.placement.editable)
        let row = try XCTUnwrap(input.placement.states?.rows.first)
        XCTAssertTrue(row.hasMark && row.hasPlacementWords)
        let actions = await transport.actions
        XCTAssertEqual(actions, 0)
    }

    func testNewlyOpenedFoldedLineMapsItsRightEdgeToDocumentEnd() throws {
        _ = NSApplication.shared
        let source = "Aspect ratio 1:1.\nscatter 10 orange circles diameter 0.12 at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        @Bindable var input = RestoreInput(source)
        let content = InkuTextEditor(text: $input.text, accessibilityLabel: "Instructions", style: .ddl,
            marks: { _ in [] }, marksKey: .none, rangeTable: CompositionRanges.table)
        let host = NSHostingView(rootView: content.environment(DisplaySettings()).frame(width: 920, height: 160))
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 920, height: 160),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        func find(_ view: NSView) -> NSTextView? {
            if let editor = view as? NSTextView { return editor }
            for child in view.subviews { if let editor = find(child) { return editor } }
            return nil
        }
        let editor = try XCTUnwrap(find(host))
        let layout = try XCTUnwrap(editor.layoutManager)
        let container = try XCTUnwrap(editor.textContainer)
        layout.ensureLayout(for: container)
        let last = layout.glyphIndexForCharacter(at: source.utf16.count - 1)
        let line = layout.lineFragmentUsedRect(forGlyphAt: last, effectiveRange: nil)
        let point = CGPoint(x: editor.textContainerOrigin.x + line.maxX + 1, y: editor.textContainerOrigin.y + line.midY)
        let index = editor.characterIndexForInsertion(at: point)
        XCTAssertEqual(index, source.utf16.count)
        XCTAssertTrue(window.makeFirstResponder(editor))
        editor.setSelectedRange(NSRange(location: index, length: 0))
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))
        editor.insertText("0", replacementRange: editor.selectedRange())
        XCTAssertEqual(editor.string, source + "0")
    }

    func testDiscardUndoAndRedoRevalidateAndReloadPlacements() async throws {
        try await exerciseRestore(phone: false)
    }

    func testPhoneDiscardAfterClosingKeyboardTwice() async throws {
        try await exerciseRestore(phone: true)
    }

    private func exerciseRestore(phone: Bool) async throws {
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
        let size = phone ? CGSize(width: 366, height: 580) : CGSize(width: 920, height: 600)
        let host = NSHostingView(rootView: pane.environment(model.display).environment(\.inkuPhoneLayout, phone)
            .frame(width: size.width, height: size.height))
        let window = NSWindow(contentRect: CGRect(origin: .zero, size: size),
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
                   blocked ? !input.placement.editable : input.placement.editable && input.placement.ready(expected, workID: work.id) { break }
            }
            XCTAssertEqual(input.text, expected, line: line)
            XCTAssertEqual(input.blocked, blocked, line: line)
            if !blocked {
                XCTAssertTrue(input.placement.ready(expected, workID: work.id), line: line)
                XCTAssertTrue(input.placement.editable, line: line)
                XCTAssertTrue(input.placement.states?.rows.first?.hasMark == true, line: line)
                XCTAssertTrue(input.placement.states?.rows.first?.hasPlacementWords == true, line: line)
                XCTAssertEqual(input.placement.states?.pending, 0, line: line)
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
        if phone {
            XCTAssertTrue(window.makeFirstResponder(nil))
            try await Task.sleep(for: .milliseconds(300))
        }
        input.discard(to: source)
        try await check(source, blocked: false)
        XCTAssertTrue(window.makeFirstResponder(editor))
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
        XCTAssertTrue(window.makeFirstResponder(editor))
        editor.setSelectedRange(NSRange(location: end, length: 0))
        editor.insertText("0", replacementRange: editor.selectedRange())
        try await check(invalid, blocked: true)
        XCTAssertTrue(window.makeFirstResponder(nil))
        try await Task.sleep(for: .milliseconds(300))
        input.discard(to: source)
        try await check(source, blocked: false)
        let actions = await transport.actions
        XCTAssertEqual(actions, 0)
    }
}
