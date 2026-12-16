import AppKit
import SwiftUI
import XCTest
import InkuHost
@testable import InkuUI

@MainActor private struct CaptionEditor: View {
    let draft: PlacementDraft
    @State var source: String

    var body: some View {
        InkuTextEditor(text: $source, accessibilityLabel: "Instructions", style: .ddl,
                       marks: { _ in [] }, marksKey: .none, rangeTable: CompositionRanges.table,
                       placementDraft: draft, placementWorkID: "fixture")
    }
}

@MainActor final class PlacementCaptionTests: XCTestCase {
    private func render(source: String, language: String, width: CGFloat, file: String, original: String? = nil) throws {
        _ = NSApplication.shared
        let display = DisplaySettings()
        display.preferences.language = language
        let draft = PlacementDraft()
        let saved = try original.map { try PlacementQuery(source: $0).rewrite("bind", index: 0)["placement_record"] }
        let query = PlacementQuery(source: source, record: saved)
        draft.read(query, workID: "fixture", states: try query.states())
        let captions = PlacementCaption.captions(draft, source: source, owner: "fixture", display: display)
        XCTAssertEqual(captions.count, 2)
        let host = NSHostingView(rootView: CaptionEditor(draft: draft, source: source)
            .environment(display).frame(width: width, height: 115).background(Color.white))
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: width, height: 115),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: .aqua)
        window.contentView = host
        func settle() {
            host.layoutSubtreeIfNeeded()
            RunLoop.main.run(until: Date().addingTimeInterval(0.12))
        }
        func find(_ view: NSView) -> NSTextView? {
            if let editor = view as? NSTextView { return editor }
            for child in view.subviews { if let editor = find(child) { return editor } }
            return nil
        }
        settle()
        let editor = try XCTUnwrap(find(host))
        let container = try XCTUnwrap(editor.textContainer)
        let layout = try XCTUnwrap(editor.layoutManager as? PlacementTextLayout)
        layout.ensureLayout(for: container)
        XCTAssertEqual(editor.string, source)
        XCTAssertEqual(layout.badgeCount, 2)
        for badge in captions {
            let glyph = layout.glyphIndexForCharacter(at: badge.end - 1)
            XCTAssertTrue(layout.propertyForGlyph(at: glyph).contains(.controlCharacter))
            let next = layout.glyphIndexForCharacter(at: badge.end)
            let line = layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil)
            let x = layout.location(forGlyphAt: glyph).x
            if line == layout.lineFragmentRect(forGlyphAt: next, effectiveRange: nil) {
                XCTAssertGreaterThan(layout.location(forGlyphAt: next).x - x, 45)
            }
        }
        if let folder = ProcessInfo.processInfo.environment["INKU_CAPTION_EVIDENCE"] {
            let rep = try XCTUnwrap(host.bitmapImageRepForCachingDisplay(in: host.bounds))
            host.cacheDisplay(in: host.bounds, to: rep)
            let png = try XCTUnwrap(rep.representation(using: .png, properties: [:]))
            try png.write(to: URL(fileURLWithPath: folder).appendingPathComponent(file + ".png"))
        }
        XCTAssertTrue(window.makeFirstResponder(editor))
        editor.setSelectedRange(NSRange(location: captions[0].end - 1, length: 0))
        settle()
        XCTAssertEqual(layout.badgeCount, 2)
        XCTAssertEqual(editor.string, source)
        editor.setSelectedRange(NSRange(location: 0, length: source.utf16.count))
        settle()
        XCTAssertEqual(layout.badgeCount, 0)
        XCTAssertEqual((editor.string as NSString).substring(with: editor.selectedRange()), source)
        let board = NSPasteboard.withUniqueName()
        defer { board.releaseGlobally() }
        XCTAssertTrue(editor.writeSelection(to: board, types: editor.writablePasteboardTypes), String(describing: editor.writablePasteboardTypes))
        XCTAssertEqual(board.string(forType: .string), source)
        editor.setSelectedRange(NSRange(location: 0, length: 0))
        settle()
        XCTAssertEqual(layout.badgeCount, 2)
        let undo = try XCTUnwrap(editor.undoManager)
        XCTAssertFalse(undo.canUndo)
        editor.insertText("A", replacementRange: NSRange(location: 0, length: 0))
        editor.breakUndoCoalescing()
        settle()
        XCTAssertEqual(editor.string, "A" + source)
        XCTAssertEqual(layout.badgeCount, 0)
        undo.undo()
        settle()
        XCTAssertEqual(editor.string, source)
        XCTAssertEqual(layout.badgeCount, 2)
        editor.setSelectedRange(NSRange(location: 0, length: 0))
        editor.setMarkedText("かな", selectedRange: NSRange(location: 2, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        settle()
        XCTAssertTrue(editor.hasMarkedText())
        XCTAssertEqual(layout.badgeCount, 0)
        editor.unmarkText()
        settle()
        XCTAssertEqual(editor.string, "かな" + source)
        XCTAssertFalse(editor.string.contains(captions.first?.titles.first ?? "missing"))
    }

    func testMovedAndPendingBadgesWithUnicodePrefix() throws {
        let original = "「🌙」（横0.5、縦0.5）に、青い円を1個置く。\n「星」（）に、赤い四角を1個置く。"
        try render(source: original.replacingOccurrences(of: "横0.5", with: "横0.3"),
                   language: "ja", width: 420, file: "mixed", original: original)
    }

    func testFoldedJapaneseBadgesAndSelection() throws {
        try render(source: "「月」（）に、青い円を1個置く。「星」（）に、赤い四角を1個置く。",
                   language: "ja", width: 650, file: "ja")
    }

    func testWrappedEnglishBadgesAndSelection() throws {
        try render(source: #"Place one red circle at "above" (). Place one blue square at "below" ()."#,
                   language: "en", width: 440, file: "en")
    }
}
