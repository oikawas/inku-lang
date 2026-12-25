import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

/// The refinement windows while an option is compared, and in a low window.
@MainActor final class RefinementCompareTests: XCTestCase {
    func testTheNeighborStopsAtTheEnds() {
        let ids = ["a", "b", "c"]
        XCTAssertEqual(RefinementOptionsGrid.neighbor(of: "a", by: 1, in: ids), "b")
        XCTAssertEqual(RefinementOptionsGrid.neighbor(of: "c", by: -1, in: ids), "b")
        for (id, by) in [("a", -1), ("c", 1), ("gone", 1), (nil, 1)] as [(String?, Int)] {
            XCTAssertNil(RefinementOptionsGrid.neighbor(of: id, by: by, in: ids))
        }
    }

    /// Web candidate-compare.test.ts.
    func testACardNamesASeedOnlyWhenItTellsTheOptionsApart() {
        func work(_ render: String?, _ layout: String?, _ reading: String? = nil) -> SavedWork {
            SavedWork(id: "w", at: 1, input: "", score: "{}", svg: "<svg/>", renderSeed: render, compositionSeed: layout, interpretationSeed: reading)
        }
        let layouts = [work("7", "1"), work("7", nil)]
        XCTAssertEqual(layouts.map { refinementSeedLine($0, among: layouts, base: "base") }, ["v 1", "v base"])
        XCTAssertEqual(refinementSeedLine(layouts[0], among: [layouts[0]], base: "base"), "")
        XCTAssertEqual(refinementSeedLine(layouts[0], among: [layouts[0], layouts[0]], base: "base"), "")
        let readings = [work("1", nil, "123456789"), work("2", nil, "")]
        XCTAssertEqual(readings.map { refinementSeedLine($0, among: readings, base: "base") }, ["r 1 / i 12345678", "r 2"])
    }

    func testWhatDrawsKeepsItsHeightAndTheChoicesTakeTheRest() {
        XCTAssertTrue(RefinementColumnLayout.heights(choices: 900, drawing: 300, available: 570) == (258, 300))
        XCTAssertTrue(RefinementColumnLayout.heights(choices: 100, drawing: 300, available: 570) == (100, 300))
        XCTAssertTrue(RefinementColumnLayout.heights(choices: 900, drawing: 300, available: 200) == (96, 92), "an iPad's keyboard")
        XCTAssertTrue(RefinementColumnLayout.heights(choices: 900, drawing: nil, available: 570) == (570, 0))
    }

    #if os(macOS)
    @MainActor @Observable final class Shown {
        var previewID: String? = "0"
        var selected: Set<String> = []
        var busy = false
    }

    private struct Grid: View {
        let app: AppModel
        let shown: Shown
        var body: some View {
            RefinementOptionsGrid(model: app, options: ["0", "1", "2"].map {
                RefinementOption(id: $0, work: RefinementCompareTests.work($0), label: "候補 \($0)", selected: shown.selected.contains($0), saved: $0 == "2")
            }, previewID: shown.previewID, maxColumns: 2, busy: shown.busy, placeholder: "", targetWork: RefinementCompareTests.work("target"),
                onPreview: { shown.previewID = $0 },
                onSelect: { if $1 { shown.selected.insert($0) } else { shown.selected.remove($0) } }, onDiscard: {}, onSave: {})
                .environment(app.display)
        }
    }

    nonisolated private static func work(_ id: String) -> SavedWork {
        SavedWork(id: id, at: 1, input: "moon", score: "{}",
                  svg: #"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="30" fill="red"/></svg>"#, lineageNodeID: "n")
    }

    private func makeApp() async throws -> AppModel {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-refinement-compare-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        return app
    }

    private func window(_ view: some View, _ size: CGSize) -> NSWindow {
        let window = NSWindow(contentRect: CGRect(origin: CGPoint(x: -5000, y: -5000), size: size), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: view.frame(width: size.width, height: size.height))
        window.orderFront(nil)
        window.contentView?.layoutSubtreeIfNeeded()
        return window
    }

    private func press(_ key: UInt16, in window: NSWindow, _ modifiers: NSEvent.ModifierFlags = []) async throws {
        let character = String(UnicodeScalar(key == 123 ? NSLeftArrowFunctionKey : NSRightArrowFunctionKey)!)
        let event = try XCTUnwrap(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: modifiers.union([.function, .numericPad]), timestamp: 0,
            windowNumber: window.windowNumber, context: nil, characters: character, charactersIgnoringModifiers: character, isARepeat: false, keyCode: key))
        NSApplication.shared.sendEvent(event)
        try await Task.sleep(for: .milliseconds(60))
    }

    /// Failure: the arrows leave the pressed option, take a field's caret, answer for another window, or go on in the list.
    func testTheArrowsStepThroughTheOptionsOnlyWhileOneIsCompared() async throws {
        let app = try await makeApp(), shown = Shown()
        let window = window(Grid(app: app, shown: shown), CGSize(width: 860, height: 600))
        defer { window.close() }
        try await Task.sleep(for: .milliseconds(100))
        let left: UInt16 = 123, right: UInt16 = 124
        try await press(left, in: window); XCTAssertEqual(shown.previewID, "0", "the first stays")
        try await press(right, in: window); XCTAssertEqual(shown.previewID, "1")
        try await press(right, in: window); XCTAssertEqual(shown.previewID, "2")
        try await press(right, in: window); XCTAssertEqual(shown.previewID, "2", "the last stays")
        try await press(left, in: window); XCTAssertEqual(shown.previewID, "1")
        try await press(left, in: window, .option); XCTAssertEqual(shown.previewID, "1", "with a modifier the key is not ours")

        let text = NSTextView(frame: CGRect(x: 0, y: 0, width: 80, height: 20))
        window.contentView?.addSubview(text)
        XCTAssertTrue(window.makeFirstResponder(text))
        try await press(left, in: window)
        XCTAssertEqual(shown.previewID, "1", "the writing keeps its caret keys")
        XCTAssertTrue(window.makeFirstResponder(nil))

        let other = self.window(Color.clear, CGSize(width: 100, height: 100))
        defer { other.close() }
        try await press(left, in: other); XCTAssertEqual(shown.previewID, "1", "another window's key")

        shown.busy = true
        try await Task.sleep(for: .milliseconds(60))
        try await press(left, in: window); XCTAssertEqual(shown.previewID, "1")
        shown.busy = false; shown.previewID = nil
        try await Task.sleep(for: .milliseconds(60))
        try await press(right, in: window); XCTAssertNil(shown.previewID, "the list has no arrows")
        XCTAssertTrue(shown.selected.isEmpty, "comparing picks nothing")
    }

    /// The frame of what draws, in a refinement window of an app window 700 high.
    func testWhatDrawsIsInViewInALowWindow() async throws {
        let app = try await makeApp()
        let size = InkuDialogSize.comparison.resolved(in: CGSize(width: 1100, height: 700))
        for (width, drawing, whole) in [(280.0, 260.0, true), (388, 420, true), (388, 900, false)] as [(CGFloat, CGFloat, Bool)] {
            var frame = CGRect.zero
            let dialog = RefinementDialog(model: app, title: "配置を変える", work: Self.work("target"), closeDisabled: false, onClose: {}, columnWidth: width,
                bottomControls: AnyView(Color.red.frame(height: drawing).onGeometryChange(for: CGRect.self) { $0.frame(in: .named("dialog")) } action: { frame = $0 })) {
                Color.blue.frame(height: 2000)
            } options: { Color.clear }.coordinateSpace(.named("dialog")).environment(app.display)
            let window = window(dialog, size)
            defer { window.close() }
            for _ in 0..<50 where frame == .zero { try await Task.sleep(for: .milliseconds(20)) }
            XCTAssertEqual(frame.height, drawing)
            if whole { XCTAssertLessThanOrEqual(frame.maxY, size.height - 15.5) }
            XCTAssertGreaterThan(frame.minY, 48 + 96, "the choices keep a strip")
        }
    }

    /// The buttons of every window with a run's longest status and lanes under them, at that height.
    func testEachWindowsButtonsAndStopFitTheLowWindow() async throws {
        let app = try await makeApp()
        let work = Self.work("target")
        // The window's title, its rule and the padding above and below the columns.
        let column = InkuDialogSize.comparison.resolved(in: CGSize(width: 1100, height: 700)).height - 49 - 32
        for language in ["ja", "en"] {
            app.display.preferences.language = language
            let law = CompositionFormView(model: app, work: work)
            law.form.change = .mainLaw
            let drawings: [(String, CGFloat, AnyView)] = [
                ("layout", 280, AnyView(RefinementView(model: app, work: work).drawing)),
                ("place", 388, AnyView(RefinementPlaceView(model: app, work: work, boxes: Self.boxes, onClose: {}, onCommitted: { _ in }).places)),
                ("catalog", 280, AnyView(ComparisonView(model: app, work: work, kind: .catalog).drawing)),
                ("arrangement", 280, AnyView(SavedScoreVariantView(model: app, work: work, kind: .colorArrangement).drawing)),
                ("ground", 280, AnyView(SavedScoreVariantView(model: app, work: work, kind: .ground).drawing)),
                ("tool", 280, AnyView(ToolChangeView(model: app, work: work).drawing)),
                ("form", 388, AnyView(CompositionFormView(model: app, work: work).controlsFooter)),
                ("law", 388, AnyView(law.controlsFooter)),
            ]
            for (name, width, drawing) in drawings {
                let running = VStack(spacing: 12) {
                    drawing
                    // A place is drawn one at a time, with a line of its own and nothing to stop.
                    if name == "place" { ProgressView("候補の準備中") } else {
                        RunStatusView(display: app.display, label: "候補の準備中", onStop: {}) {
                            VStack { ForEach(0..<7, id: \.self) { Text(String($0)).inkuFont(11) } }
                        }
                        VariationLanesView(display: app.display, states: Array(repeating: .running, count: name == "arrangement" ? 8 : 4))
                    }
                }.environment(app.display)
                let height = NSHostingController(rootView: running).sizeThatFits(in: CGSize(width: width, height: 5000)).height
                XCTAssertLessThanOrEqual(height, column - RefinementColumnLayout.spacing - RefinementColumnLayout.leastChoices, "\(name) \(language)")
            }
        }
    }

    private static let boxes = try! ExactJSON(data: Data(#"{"units":[{"title":"moon","at":"center","box":[0.3,0.3,0.7,0.7],"places":{"golden_ul":"ok","third_top":"clamped"}}]}"#.utf8))
    #endif
}
