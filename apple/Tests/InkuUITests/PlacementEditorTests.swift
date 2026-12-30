import Foundation
import AppKit
import SwiftUI
import SQLite3
import XCTest
import InkuHost
import InkuPersistence
@testable import InkuUI

@MainActor final class PlacementEditorTests: XCTestCase {
    private let corner = "右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。"
    private let top = "「上」（横0〜1、縦0〜1/3）に、赤い円を1個置く。"

    func testClickDottedWordsInNativeEditor() throws {
        _ = NSApplication.shared
        let source = corner + "\n" + top
        let box = InkuTextEditor(text: .constant(source), isEditable: true, accessibilityLabel: "test",
            style: .ddlCompact, marks: { _ in [] }, marksKey: .none, rangeTable: CompositionRanges.table)
            .environment(DisplaySettings()).frame(width: 700, height: 240)
        let host = NSHostingView(rootView: box)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 700, height: 240),
                              styleMask: [.titled], backing: .buffered, defer: false)
        window.contentView = host
        defer { window.orderOut(nil) }
        host.layoutSubtreeIfNeeded()
        func find(_ view: NSView) -> NSTextView? {
            if let text = view as? NSTextView { return text }
            return view.subviews.lazy.compactMap(find).first
        }
        let view = try XCTUnwrap(find(host))
        let layout = try XCTUnwrap(view.layoutManager)
        let container = try XCTUnwrap(view.textContainer)
        window.makeFirstResponder(view)
        func click(_ word: String, drift: CGFloat = 0, count: Int = 1) throws {
            layout.ensureLayout(for: container)
            let index = (source as NSString).range(of: word).location
            let rect = layout.boundingRect(forGlyphRange: NSRange(location: layout.glyphIndexForCharacter(at: index),
                                                                  length: 1), in: container)
            let point = view.convert(NSPoint(x: rect.midX + view.textContainerOrigin.x,
                                             y: rect.midY + view.textContainerOrigin.y), to: nil)
            func event(_ type: NSEvent.EventType) throws -> NSEvent {
                let location = type == .leftMouseUp ? NSPoint(x: point.x + drift, y: point.y - drift) : point
                return try XCTUnwrap(NSEvent.mouseEvent(with: type, location: location, modifierFlags: [],
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                    context: nil, eventNumber: 1, clickCount: count, pressure: 1))
            }
            NSApp.postEvent(try event(.leftMouseUp), atStart: true)
            view.mouseDown(with: try event(.leftMouseDown))
        }
        func folded(_ word: String) -> Bool {
            layout.ensureLayout(for: container)
            let index = (source as NSString).range(of: word).location
            return layout.propertyForGlyph(at: layout.glyphIndexForCharacter(at: index)).contains(.null)
        }
        for (word, body) in [("下", "横2"), ("上", "横0")] {
            XCTAssertTrue(folded(body))
            try click(word)
            XCTAssertFalse(folded(body))
            try click(body)
            XCTAssertFalse(folded(body))
            try click(word, drift: 4)
            XCTAssertTrue(folded(body), "Second click should fold \(word)")
            try click(word)
            XCTAssertFalse(folded(body))
        }
        XCTAssertTrue(folded("横2"))
        try click("上", drift: 5)
        XCTAssertFalse(folded("横0"))
        try click("上")
        XCTAssertTrue(folded("横0"))
        try click("上", count: 2)
        XCTAssertGreaterThan(view.selectedRange().length, 0)
        try click("赤い")
        XCTAssertTrue(folded("横0"))
        XCTAssertTrue(window.firstResponder === view)
        XCTAssertEqual(view.string, source)
        XCTAssertFalse(view.undoManager?.canUndo ?? false)
    }

    func testClickAfterNumberEditFollowsNameOnce() throws {
        let draft = try draft(corner)
        var editing = open(corner)
        let active = try XCTUnwrap(editing.active)
        editing.pendingName = editing.pendingName(afterEditing: NSRange(location: active.bodyStart, length: 1))
        let text = corner.replacingOccurrences(of: "2/3〜1", with: "0〜1/3")
        editing = RangeEditorState.derive(text: text, selection: NSRange(location: active.bodyStart, length: 0),
            focused: true, hover: nil, previous: editing, table: CompositionRanges.table)
        XCTAssertNil(editing.phraseCaret(at: active.bodyStart, text: text))
        let caret = try XCTUnwrap(editing.phraseCaret(at: active.nameStart, text: text))
        let selection = NSRange(location: caret, length: 0)
        var calls = 0
        func leave(_ state: RangeEditorState, _ source: String) -> String? {
            state.followedName(text: source, selection: selection, focused: true, table: CompositionRanges.table,
                move: { source, start, opened in
                    calls += 1
                    return draft.followNumbers(source, bodyStart: start, opened: opened, workID: "one")
                })?.name
        }
        let name = try XCTUnwrap(leave(editing, text))
        XCTAssertEqual(name, "左上")
        let updated = text.replacingOccurrences(of: "右下", with: name)
        let closed = RangeEditorState.derive(text: updated, selection: selection, focused: true,
            hover: nil, previous: editing, table: CompositionRanges.table)
        XCTAssertNil(closed.active)
        XCTAssertNil(leave(closed, updated))
        XCTAssertEqual(calls, 1)
    }

    func testClickAtAdjacentPhraseBoundary() {
        let spans = [NSRange(location: 0, length: 2), NSRange(location: 3, length: 12),
                     NSRange(location: 15, length: 8), NSRange(location: 23, length: 5)]
        XCTAssertEqual(RangeEditorState.caretOutsidePhrases(before: 23, spans: spans), 3)
    }

    private func open(_ text: String) -> RangeEditorState {
        let body = CompositionRanges.scan(text).first!.bodyStart
        return RangeEditorState.derive(text: text, selection: NSRange(location: body + 1, length: 0),
            focused: true, hover: nil, previous: nil, table: CompositionRanges.table)
    }

    private func draft(_ text: String, record: ExactJSON? = nil) throws -> PlacementDraft {
        let input = PlacementQuery(source: text, record: record)
        let draft = PlacementDraft()
        draft.read(input, workID: "one", states: try input.states())
        draft.editable = true
        return draft
    }

    func testNamedRangeNoticeAndDirectDraw() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let script = PlacementScript()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: script)
        await app.initialize()
        let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!,
            requiresAPIKey: false, models: [ProviderModelSettings(id: "a")])
        try await app.updateHostSettings(HostSettings(providers: [provider],
            models: ModelSelection(stage1Model: "check:a", stage2Model: "check:a")))
        try await app.selectSharedDrawingModel("check:a")
        let source = "place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        let saved = await app.drawNewDDL(source)
        XCTAssertTrue(saved)
        let work = try XCTUnwrap(app.displayedWork)
        let original = try XCTUnwrap(work.ddl)
        let draft = app.placementBox
        let query = try await app.placementQuery(source: original, workID: work.id, draft: nil)
        let initial = try query.states()
        let row = try XCTUnwrap(initial.rows.first)
        XCTAssertFalse(row.quoted)
        XCTAssertTrue(row.hasMark)
        XCTAssertTrue(row.tags.isEmpty)
        XCTAssertEqual(initial.pending, 0)
        draft.read(query, workID: work.id, states: initial)
        draft.editable = true
        draft.selected = row.id
        let menu = try XCTUnwrap(PlacementMenu(model: app, work: work))
        XCTAssertEqual(menu.groups.flatMap(\.items).map(\.id), ["placement-bind", "placement-again", "placement-all"])
        draft.perform("bind", index: row.id, source: original) { _ in XCTFail("Bind changed the source") }
        let renamed = original.replacingOccurrences(of: "the bottom right", with: "the top left")
        app.setDdlBoxText(renamed, for: work)
        let edited = try await app.placementQuery(source: renamed, workID: work.id, draft: draft.record)
        let states = try edited.states()
        XCTAssertEqual(states.pending, 1)
        XCTAssertEqual(states.rows.first?.tags, ["words_changed"])
        draft.read(edited, workID: work.id, states: states)
        draft.editable = true
        let captions = PlacementCaption.captions(draft, source: renamed, owner: work.id, display: app.display)
        XCTAssertEqual(captions.first?.end, NSMaxRange(try XCTUnwrap(states.rows.first).span))
        XCTAssertNil(app.placementNotice(pending: initial.pending))
        let name = app.modelDisplayName(app.nextDrawingModelReference, empty: "")
        XCTAssertFalse(name.isEmpty)
        app.display.preferences.language = "ja"
        let notice = try XCTUnwrap(app.placementNotice(pending: states.pending))
        XCTAssertTrue(notice.hasPrefix("LLM を呼びます · " + name))
        XCTAssertTrue(notice.contains("計 1 件"))
        app.display.preferences.language = "en"
        let plural = try XCTUnwrap(app.placementNotice(pending: 2))
        XCTAssertTrue(plural.hasPrefix("Uses an LLM · " + name))
        XCTAssertTrue(plural.contains("2 edited or unplaced phrases"))
        let before = await script.actions
        XCTAssertTrue(before.isEmpty)
        let ok = await app.drawEditedDDL(work: work, source: renamed, placementDraft: draft.record)
        XCTAssertTrue(ok, app.errorText ?? app.status)
        let calls = await script.actions
        XCTAssertEqual(calls, ["the top left"])
        XCTAssertTrue(app.patchProposalJSON.isEmpty)
        let child = try XCTUnwrap(app.displayedWork)
        XCTAssertNotEqual(child.id, work.id)
        let context = try await app.savedConfiguration(workID: child.id)
        XCTAssertNil(context.completionRanges)
        XCTAssertNotNil(context.placementRecord)
    }

    func testLegacyRangeStatesAndRecordedReason() throws {
        let record = try ExactJSON(data: Data(#"{"schema":"inku.completion-ranges.v1","ranges":[{"words":"the bottom right","horizontal":["2/3","1"],"vertical":["2/3","1"],"sentence":"place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."}]}"#.utf8))
        let text = "place one red circle at the top left (horizontal 2/3 to 1, vertical 2/3 to 1)."
        let config = try Bootstrap().request(inputMode: "ddl", source: text, description: "", language: "en",
            catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: HostSettings())
        let settings = try ExactJSON(data: config.configuration)
        let states = try PlacementQuery(source: text, config: settings, completion: record).states()
        XCTAssertEqual(states.pending, 1)
        XCTAssertEqual(states.rows.first?.tags, ["words_changed"])
        let numeric = text.replacingOccurrences(of: "the top left ", with: "")
        let bare = try PlacementQuery(source: numeric, config: settings).states()
        XCTAssertFalse(bare.ranges.isEmpty)
        XCTAssertFalse(bare.rows.contains { $0.hasPlacementWords || $0.hasMark })
        XCTAssertEqual(bare.pending, 0)
        let display = DisplaySettings()
        let code = "range_words_not_kept"
        XCTAssertNil(HoleCompletionReasons.japanese[code])
        for language in ["ja", "en"] {
            display.preferences.language = language
            XCTAssertFalse(HoleCompletionReasons.recordedText(code, display: display).contains(code))
        }
    }

    func testUnloadedResetAndForeignDraftDoNotMove() throws {
        let draft = PlacementDraft()
        let text = top.replacingOccurrences(of: "横0〜1", with: "横0〜1/2")
        let start = try XCTUnwrap(CompositionRanges.scan(text).first?.bodyStart)
        func check() {
            XCTAssertNil(draft.followNumbers(text, bodyStart: start, opened: top, workID: "one"))
            XCTAssertNil(draft.record)
            XCTAssertFalse(draft.failure)
        }
        check()
        let query = PlacementQuery(source: top)
        draft.read(query, workID: "other", states: try query.states())
        check()
        draft.reset()
        check()
    }

    func testMoveKeepsSavedCompositionAndUsesConfiguredIndex() throws {
        let config = try Bootstrap().request(inputMode: "ddl", source: top, description: "", language: "ja",
            catalogID: "default", canvasID: "square", seed: "42", wild: false, settings: HostSettings())
        let old = try ExactJSON(data: Data(#"{"placements":[{"by":"composition","kind":"range","numbers":["0","1","0","1/3"],"sentence":"\ufffcに、青い円を1個置く","words":"空","words_by":"core","layer":1}],"schema":"inku.placement-record.v1"}"#.utf8))
        let prefix = "「空」（横0〜1、縦0〜1/3）に、青い円を1個置く。\n"
        let query = try PlacementQuery(source: prefix + top, config: ExactJSON(data: config.configuration), record: old)
        let draft = PlacementDraft()
        draft.read(query, workID: "one", states: try query.states())
        let text = prefix + top.replacingOccurrences(of: "横0〜1", with: "横0〜1/2")
        let start = try XCTUnwrap(CompositionRanges.scan(text).last?.bodyStart)
        _ = try XCTUnwrap(draft.followNumbers(text, bodyStart: start, opened: query.source, workID: "one"))
        let rows = try ExactJSON(data: XCTUnwrap(draft.record))["placements"].array
        XCTAssertEqual(rows?.first, old["placements"].array?.first)
        XCTAssertEqual(rows?.last?["words"].string, "上")
        XCTAssertEqual(rows?.count, 2)
    }

    func testNameOnlyDoesNotMove() throws {
        var editing = open(corner)
        editing.pendingName = editing.pendingName(afterEditing: NSRange(location: 0, length: 2))
        let text = corner.replacingOccurrences(of: "右下", with: "川辺")
        let result = editing.followedName(text: text, selection: NSRange(), focused: false, table: CompositionRanges.table,
            move: { _, _, _ in XCTFail("Name-only edit called move"); return nil })
        XCTAssertNil(result)
        XCTAssertEqual(try PlacementQuery(source: text).states().pending, 0)
    }

    func testRetypingUsesFullOpenedSource() throws {
        let initial = "紙。\n" + corner
        let draft = try draft(initial)
        var editing = open(initial)
        let active = try XCTUnwrap(editing.active)
        editing.pendingName = editing.pendingName(afterEditing: NSRange(location: active.bodyStart, length: 1))
        let text = initial.replacingOccurrences(of: "2/3〜1", with: "0〜1/3")
        let result = editing.followedName(text: text, selection: NSRange(), focused: false, table: CompositionRanges.table,
            move: { source, start, opened in
                XCTAssertEqual(opened, initial)
                return draft.followNumbers(source, bodyStart: start, opened: opened, workID: "one")
            })
        XCTAssertEqual(result?.name, "左上")
        XCTAssertNotNil(draft.record)
    }

    func testDraggingThroughTableRestoresAuthorName() throws {
        let initial = corner.replacingOccurrences(of: "右下", with: "川辺")
        let draft = try draft(initial)
        var source = initial
        for (drag, name) in [([200.0,200,0,0,300,300],"左上"), ([0,0,30,30,300,300],"川辺")] {
            let row = try XCTUnwrap(draft.states?.rows.first)
            let moved = try draft.move(row, drag: drag)
            try draft.apply(moved, index: row.id, source: source) { source = $0 }
            XCTAssertTrue(source.hasPrefix(name))
        }
    }

    func testQuotedTypedAndRestored() throws {
        let draft = try draft(top)
        var editing = open(top)
        editing.pendingName = true
        let typed = top.replacingOccurrences(of: "横0〜1", with: "横0〜1/2")
        XCTAssertNil(editing.followedName(text: typed, selection: NSRange(), focused: false, table: CompositionRanges.table,
            move: { source, start, opened in draft.followNumbers(source, bodyStart: start, opened: opened, workID: "one") }))
        let record = try ExactJSON(data: XCTUnwrap(draft.record))
        let changed = try PlacementQuery(source: typed, record: record).states()
        XCTAssertEqual(changed.rows.first?.state, "numbers_changed")
        XCTAssertEqual(changed.pending, 0)
        let restored = try PlacementQuery(source: top.replacingOccurrences(of: "上", with: "空"), record: record).states()
        XCTAssertEqual(restored.rows.first?.state, "unrecorded")
        XCTAssertEqual(restored.rows.first?.raw["previous"], .null)
        XCTAssertEqual(restored.pending, 0)
    }

    private let phrase = #"place one red circle at "above" ()."#

    func testPendingOnNewLiveAndReopenedWork() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let script = PlacementScript()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: script)
        await app.initialize()
        let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!,
            requiresAPIKey: false, models: [ProviderModelSettings(id: "a")])
        try await app.updateHostSettings(HostSettings(providers: [provider],
            models: ModelSelection(stage1Model: "check:a", stage2Model: "check:a")))
        try await app.selectSharedDrawingModel("check:a")
        let fresh = try await app.placementQuery(source: phrase, workID: nil, draft: nil)
        XCTAssertEqual(try fresh.states().pending, 1)
        let drawn = await app.drawNewDDL(phrase)
        XCTAssertTrue(drawn)
        let work = try XCTUnwrap(app.displayedWork)
        let source = try XCTUnwrap(work.ddl)
        let renamed = source.replacingOccurrences(of: "above", with: "below")
        for reopened in [false, true] {
            if reopened { await app.selectWork(work) }
            let initial = try await app.placementQuery(source: source, workID: work.id, draft: nil)
            XCTAssertEqual(try initial.states().pending, 0)
            let edited = try await app.placementQuery(source: renamed, workID: work.id, draft: nil)
            XCTAssertEqual(try edited.states().pending, 1)
            XCTAssertEqual(try edited.states().rows.first?.tags, ["words_changed"])
            let unchanged = try await app.beforeReviewPlacementCount(source: source, workID: work.id)
            let changed = try await app.beforeReviewPlacementCount(source: renamed, workID: work.id)
            XCTAssertNil(app.placementNotice(pending: unchanged))
            XCTAssertEqual(changed, 1)
            XCTAssertNotNil(app.placementNotice(pending: changed))
        }
        let calls = await script.actions
        XCTAssertEqual(calls, ["above"])
    }

    func testPendingWithMigrationAllowance() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let url = root.appendingPathComponent("works.sqlite")
        let script = OfflineTransport()
        let app = AppModel(databaseURL: url, transport: script)
        await app.initialize()
        let drawn = await app.drawNewDDL(top)
        XCTAssertTrue(drawn)
        let work = try XCTUnwrap(app.displayedWork)
        let reopened = AppModel(databaseURL: url, transport: script)
        await reopened.initialize()
        var saved = try await reopened.savedConfiguration(workID: work.id)
        for consumed in [false, true] {
            saved.migrationPlacement = ExactJSON.object(["words": .array([.string("上")]),
                "consumed": .bool(consumed), "legacy_redraw": .bool(true)]).data
            let empty = top.replacingOccurrences(of: "横0〜1、縦0〜1/3", with: "")
            let query = try await reopened.placementQuery(source: empty, workID: work.id, draft: nil, saved: saved)
            XCTAssertEqual(try query.states().pending, consumed ? 0 : 1)
            let handwritten = try await reopened.placementQuery(source: empty + "\n「下」（）に、青い円を1個置く。",
                workID: work.id, draft: nil, saved: saved)
            XCTAssertEqual(try handwritten.states().pending, consumed ? 1 : 2)
        }
        let calls = await script.actions
        XCTAssertEqual(calls, 0)
    }

    func testMenuAndDraftSurviveEditorHandoff() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let script = OfflineTransport()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: script)
        await app.initialize()
        let drawn = await app.drawNewDDL(top)
        XCTAssertTrue(drawn)
        let work = try XCTUnwrap(app.displayedWork)
        let source = try XCTUnwrap(work.ddl)
        let draft = app.placementBox
        let query = try await app.placementQuery(source: source, workID: work.id, draft: nil)
        let states = try query.states()
        draft.read(query, workID: work.id, states: states)
        draft.editable = true
        let first = try XCTUnwrap(states.rows.first)
        draft.select(span: first.span, source: source)
        let menu = try XCTUnwrap(PlacementMenu(model: app, work: work))
        XCTAssertEqual(menu.groups.flatMap(\.items).map(\.id), ["placement-bind", "placement-again", "placement-all"])
        draft.perform("bind", index: first.id, source: source) { app.setDdlBoxText($0, for: work) }
        let bound = try XCTUnwrap(draft.record)
        let session = DdlEditingSession(work: work, draft: app.ddlBoxText(for: work), placementRecord: bound)
        let committed = await session.commit(to: app)
        XCTAssertTrue(committed)
        let child = try XCTUnwrap(app.displayedWork)
        XCTAssertNotEqual(child.id, work.id)
        let context = try await app.savedConfiguration(workID: child.id)
        XCTAssertEqual(try ExactJSON(data: XCTUnwrap(context.placementRecord))["placements"].array?.first?["by"].string, "author")
        let calls = await script.actions
        XCTAssertEqual(calls, 0)
    }

    func testRepositionLabel() {
        let display = DisplaySettings()
        XCTAssertEqual(LineageView.operation("placement_change", display: display), "置き直し")
        display.preferences.language = "en"
        XCTAssertEqual(LineageView.operation("placement_change", display: display), "Reposition")
    }

    /// Optional local timing fixture. Only durations and lengths leave this process.
    func testTypingCost() async throws {
        let text: String
        if let path = ProcessInfo.processInfo.environment["INKU_PLACEMENT_TIMING_DB"] {
            var db: OpaquePointer?, stmt: OpaquePointer?
            guard sqlite3_open_v2(path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { return XCTFail("Timing database") }
            defer { sqlite3_close(db) }
            let sql = "SELECT ddl FROM history WHERE trashed=0 ORDER BY length(ddl) DESC LIMIT 1"
            guard sqlite3_prepare_v2(db, sql, -1, &stmt, nil) == SQLITE_OK else { return XCTFail("Timing query") }
            defer { sqlite3_finalize(stmt) }
            guard sqlite3_step(stmt) == SQLITE_ROW, let data = sqlite3_column_text(stmt, 0) else { return XCTFail("Timing source") }
            text = String(cString: data)
        } else {
            text = String(repeating: "右下（横2/3〜1、縦2/3〜1）に、赤い円を1個置く。\n", count: 100)
        }
        let bootstrap = try Bootstrap()
        let highlighter = DdlHighlighter(saijiki: bootstrap.saijiki)
        let table = CompositionRanges.table
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("timing.sqlite"), transport: OfflineTransport())
        await app.initialize()
        var edits = [Double](), queries = [Double]()
        func elapsed(_ start: ContinuousClock.Instant) -> Double {
            let d = start.duration(to: .now).components
            return Double(d.seconds) * 1000 + Double(d.attoseconds) / 1e15
        }
        for n in 0...20 {
            let source = text + String(UnicodeScalar(65 + n)!)
            let start = ContinuousClock.now
            let state = RangeEditorState.derive(text: source, selection: NSRange(location: source.utf16.count, length: 0),
                focused: true, hover: nil, previous: nil, table: table)
            _ = highlighter.marks(source)
            XCTAssertEqual(CompositionRanges.scan(source).count, state.ranges.count)
            if n > 0 { edits.append(elapsed(start)) }
            let begin = ContinuousClock.now
            let input = try await app.placementQuery(source: source, workID: nil, draft: nil)
            _ = try await Task.detached(priority: .userInitiated) { try input.states() }.value
            if n > 0 { queries.append(elapsed(begin)) }
        }
        for (key, values) in [("edit", edits), ("query", queries)] {
            let sorted = values.sorted()
            print("Placement typing \(key) utf16=\(text.utf16.count) bytes=\(text.utf8.count) n=20 median_ms=\((sorted[9]+sorted[10])/2) p95_ms=\(sorted[18])")
        }
    }
}
