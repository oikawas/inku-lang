import AppKit
import SwiftUI
import XCTest
import InkuHost
@testable import InkuUI

@MainActor final class PhonePlacementTests: XCTestCase {
    private let parent = "Aspect ratio 1:1.\nscatter 10 orange circles diameter 0.12 at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."

    func testCaretAtClosingEdgeOpensCoordinates() throws {
        for source in [parent, "右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。"] {
            func state(_ caret: Int, focused: Bool = true) -> RangeEditorState {
                RangeEditorState.derive(text: source, selection: NSRange(location: caret, length: 0),
                    focused: focused, hover: nil, previous: nil, table: CompositionRanges.table)
            }
            let fold = try XCTUnwrap(state(0).hidden.first, source)
            let end = NSMaxRange(fold)
            for caret in fold.location...end {
                XCTAssertTrue(state(caret).hidden.isEmpty, "\(source) at \(caret)")
            }
            XCTAssertEqual(state(end, focused: false).hidden, [fold])
            XCTAssertNotNil(state(end).active)
            XCTAssertEqual(state(end + 1).hidden, [fold])
        }
    }

    func testPhoneEditorAtClosingEdge() async throws {
        _ = NSApplication.shared
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let script = OfflineTransport()
        let model = AppModel(databaseURL: root.appendingPathComponent("test.sqlite"), transport: script)
        await model.initialize()
        model.display.preferences.language = "ja"
        let saved = await model.drawNewDDL(parent)
        XCTAssertTrue(saved)
        let work = try XCTUnwrap(model.displayedWork)
        let record = try PlacementQuery(source: parent).rewrite("bind", index: 0)["placement_record"]
        let moved = parent.replacingOccurrences(of: "the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)",
            with: "the chosen place (horizontal 0.421296 to 0.75463, vertical 0.481481 to 0.814815)")
        for source in [parent, moved] {
            let draft = PlacementDraft()
            draft.record = record.data
            let input = PlacementQuery(source: source, record: record)
            draft.read(input, workID: work.id, states: try input.states())
            draft.visible = true
            draft.selected = 0
            let dialog = DdlEditorDialogLayout(model: model, title: "", subtitle: "", work: work, placement: draft,
                text: .constant(source), insertion: .constant(nil), disabled: false, onClose: {}, onRangeBlocked: { _ in }) { EmptyView() }
            let content = VStack(alignment: .leading, spacing: 8) {
                InkuTextEditor(text: .constant(source), accessibilityLabel: "Instructions", style: .ddl,
                    marks: { _ in [] }, marksKey: .none, rangeTable: CompositionRanges.table,
                    placementDraft: draft, placementWorkID: work.id).frame(height: 130)
                PlacementControls(model: model, work: work, draft: draft, text: .constant(source), blocked: false)
                dialog.phonePreview(width: 366)
            }.padding(18).frame(width: 402).background(InkuColor.panel)
                .environment(model.display).environment(\.inkuPhoneLayout, true)
            let host = NSHostingView(rootView: content)
            let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 402, height: 380),
                                  styleMask: [.borderless], backing: .buffered, defer: false)
            window.appearance = NSAppearance(named: .darkAqua)
            window.contentView = host
            host.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(400))
            func find(_ view: NSView) -> NSTextView? {
                if let editor = view as? NSTextView { return editor }
                for child in view.subviews { if let editor = find(child) { return editor } }
                return nil
            }
            let editor = try XCTUnwrap(find(host))
            let layout = try XCTUnwrap(editor.layoutManager)
            let row = try XCTUnwrap(draft.states?.rows.first)
            if source == moved { XCTAssertTrue(row.tags.contains("numbers_changed"), "\(row.tags)") }
            func capture(_ name: String) throws {
                host.layoutSubtreeIfNeeded()
                XCTAssertEqual(host.bounds.width, 402)
                guard let folder = ProcessInfo.processInfo.environment["INKU_PHONE_EVIDENCE"] else { return }
                let rep = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
                host.cacheDisplay(in: host.bounds, to: rep)
                let png = try XCTUnwrap(rep.representation(using: .png, properties: [:]))
                try png.write(to: URL(fileURLWithPath: folder).appendingPathComponent(name + ".png"))
            }
            try capture(source == parent ? "preview" : "commands")
            if source == parent {
                let number = (source as NSString).range(of: "2/3").location
                func folded() -> Bool {
                    layout.propertyForGlyph(at: layout.glyphIndexForCharacter(at: number)).contains(.null)
                }
                XCTAssertTrue(folded())
                XCTAssertTrue(window.makeFirstResponder(editor))
                editor.setSelectedRange(NSRange(location: NSMaxRange(row.span), length: 0))
                try await Task.sleep(for: .milliseconds(100))
                XCTAssertFalse(folded())
                XCTAssertEqual(editor.string, source)
                try capture("caret")
            }
        }
        let actions = await script.actions
        XCTAssertEqual(actions, 0)
    }
}
