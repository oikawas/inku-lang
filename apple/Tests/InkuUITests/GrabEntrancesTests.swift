import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

/// Where moving things starts, what waits for it, and what stands under the picture meanwhile.
@MainActor final class GrabEntrancesTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("grab-entrances-\(UUID())")
    }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    private func app() async throws -> (AppModel, SavedWork) {
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: OfflineTransport())
        await app.initialize()
        let drew = await app.drawNewDDL("背景を白で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の赤の塗りの円を1個置く。\n画面の横0.35、縦0.62の位置に、直径0.1の青の塗りの円を1個置く。")
        XCTAssertTrue(drew, app.errorText ?? app.status)
        return (app, try XCTUnwrap(app.selectedWork))
    }

    private func until(_ done: () -> Bool, line: UInt = #line) async throws {
        for _ in 0..<3_000 where !done() { try await Task.sleep(for: .milliseconds(5)) }
        XCTAssertTrue(done(), "it never came", line: line)
    }

    private func move(_ app: AppModel, _ work: SavedWork, to place: GrabPlace = .center) async throws {
        app.grab.canvas = .init(width: 128, height: 128)
        app.grab.begin(workID: work.id)
        try await until { app.grab.ready && !app.grab.units.isEmpty }
        app.grab.place(try XCTUnwrap(app.grab.units.first), at: place)
        try await until { app.grab.ready && app.grab.moveCount == 1 }
    }

    // MARK: Why not

    func testTheReasonsInTheirOrder() async throws {
        func of(_ id: String?, unsaved: Bool = false, trashed: Bool = false, drawing: Bool = false, deep: Bool = false) -> GrabBlock? {
            GrabBlock.of(workID: id, unsaved: unsaved, trashed: trashed, drawing: drawing, threeDimensional: deep)
        }
        XCTAssertNil(of("a"))
        XCTAssertEqual(of(nil), .unsaved); XCTAssertEqual(of(""), .unsaved); XCTAssertEqual(of("a", unsaved: true), .unsaved)
        XCTAssertEqual(of("a", trashed: true, deep: true), .trashed); XCTAssertEqual(of("a", deep: true), .threeDimensional)
        XCTAssertEqual(of(nil, trashed: true, drawing: true, deep: true), .drawing)
        let display = DisplaySettings()
        for language in ["ja", "en"] {
            display.preferences.language = language
            let words = [GrabBlock.drawing, .unsaved, .trashed, .threeDimensional].map { $0.text(display) }
            XCTAssertEqual(Set(words).count, 4); XCTAssertFalse(words.contains(""))
        }
        let (app, work) = try await app()
        XCTAssertNil(app.grabBlock(for: work, locked: false, threeDimensional: false))
        XCTAssertEqual(app.grabBlock(for: work, locked: true, threeDimensional: false), .drawing)
        XCTAssertEqual(app.grabBlock(for: nil, locked: false, threeDimensional: false), .unsaved)
        var trashed = work; trashed.trashed = true
        XCTAssertEqual(app.grabBlock(for: trashed, locked: false, threeDimensional: false), .trashed)
    }

    func testWhatWaitsWhileThingsAreMoved() {
        for action in ["layout", "ddl", "draw-ddl", "color", "color-arrangement", "ground", "tool", "model", "composition-form", "description",
                       "sketch", "presentation", "placement-bind", "placement-refit:0", "placement-again:-1"] {
            XCTAssertTrue(SavedWorkActionState.waitsForGrab(action), action)
        }
        for action in ["grab", "refine-menu", "export", "export-png", "export-workpack"] { XCTAssertFalse(SavedWorkActionState.waitsForGrab(action), action) }
    }

    /// Failure: a new way to the refinements passes `openWorkAction` by a name that does not wait, or the strip's and the
    /// Library's menu offers what only the lineage's does.
    func testEveryActionOfTheMenusIsKnownAndOnlyTheLineageOffersTheGrab() throws {
        let sources = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Sources/InkuUI")
        func text(_ path: String) throws -> String { try String(contentsOf: sources.appendingPathComponent(path), encoding: .utf8) }
        let menu = try text("SavedWorkActionState.swift")
        let used = menu.matches(of: /onAction\(work, "([a-z-]+)"\)/).map { String($0.1) }
        XCTAssertGreaterThan(used.count, 8)
        for action in Set(used) where action != "grab" { XCTAssertTrue(SavedWorkActionState.waitsForGrab(action), action) }
        XCTAssertFalse(try text("Views/LibraryView.swift").contains("offersGrab"))
        for path in ["Views/LineageView.swift", "Views/LineageDetailsView.swift"] {
            for line in try text(path).split(separator: "\n") where line.contains("SavedWorkRefinementActions(") {
                XCTAssertTrue(line.contains("offersGrab: true"), String(line))
            }
        }
    }

    // MARK: From the hand to the kept work

    func testAKeptWorkOpensAsTheChildAndLeavingAsks() async throws {
        let (app, work) = try await app()
        XCTAssertTrue(app.grab === app.grab)
        app.grab.begin(workID: work.id)
        try await until { app.grab.canMove }
        await app.leaveGrab()
        XCTAssertFalse(app.grab.isOpen, "nothing was moved, nothing is asked")

        try await move(app, work)
        for (answer, open) in [(InkuConfirmation.Answer.stay, true), (.run, false)] {
            let leaving = Task { await app.leaveGrab() }
            try await until { app.windowConfirmer.isAsking }
            XCTAssertEqual(app.windowConfirmer.question?.destructive, true)
            app.windowConfirmer.answer(answer)
            await leaving.value
            XCTAssertEqual(app.grab.isOpen, open); XCTAssertEqual(app.grab.hasUnkeptMoves, open)
        }

        try await move(app, work)
        app.grab.keep()
        try await until { app.selectedWorkID != work.id && app.grab.phase == .saved }
        let child = try XCTUnwrap(app.selectedWork), node = try XCTUnwrap(child.lineageNodeID)
        app.grab.follow(workID: child.id); app.grab.pictureShown(workID: child.id)
        XCTAssertFalse(app.grab.isOpen)
        let edge = try await app.auxiliaryDatabase().edge(childNodeID: node)
        XCTAssertEqual(edge?.derivationKind, "layout_change"); XCTAssertEqual(edge?.parentNodeID, work.lineageNodeID)
        try await until { app.library.graph?.focusNodeID == node }
    }

    // MARK: Before the picture is left

    /// Runs a step that asks once, and answers it.
    private func press(_ app: AppModel, _ answer: InkuConfirmation.Answer, _ step: @escaping @MainActor () async -> Bool) async throws -> Bool {
        let going = Task { await step() }
        try await until { app.windowConfirmer.isAsking }
        app.windowConfirmer.answer(answer)
        let went = await going.value
        XCTAssertFalse(app.windowConfirmer.isAsking)
        return went
    }

    func testAskingWhatWouldGoMakesNoSession() async throws {
        let (app, work) = try await app()
        XCTAssertFalse(app.unfinishedWriting().contains(.moved)); XCTAssertTrue(app.lostByEnding().isEmpty)
        let opened = await app.openWorkForAuthor(work, then: {}), left = await app.mayLeaveMoves(for: "other")
        XCTAssertTrue(opened && left)
        XCTAssertNil(app.grabInUse)
        weak var session: GrabSession?, model: AppModel?
        try { @MainActor in
            let other = AppModel(databaseURL: self.root.appendingPathComponent("other.sqlite"), transport: OfflineTransport())
            session = other.grab; model = other
            XCTAssertFalse(other.unfinishedWriting().contains(.moved))
        }()
        XCTAssertNil(session); XCTAssertNil(model, "neither keeps the other")
    }

    func testStayingKeepsTheMovesAndGoingOnPutsThemBack() async throws {
        let (app, first) = try await app()
        let drew = await app.drawNewDDL("背景を黒で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の白の塗りの円を1個置く。")
        XCTAssertTrue(drew, app.errorText ?? app.status)
        let second = try XCTUnwrap(app.selectedWork)
        try await move(app, second)
        app.grab.showList(true)
        XCTAssertEqual(app.unfinishedWriting(), [.moved]); XCTAssertEqual(app.lostByEnding(), EndingLoss(writing: [.moved]))
        let picture = app.grab.picture?.drawnAt
        var steps = 0
        let stayed = try await press(app, .stay) { await app.openWorkForAuthor(first, leaving: { steps += 1 }) { steps += 1 } }
        XCTAssertFalse(stayed); XCTAssertEqual(steps, 0); XCTAssertEqual(app.selectedWorkID, second.id)
        XCTAssertTrue(app.grab.hasUnkeptMoves); XCTAssertTrue(app.grab.listOpen); XCTAssertEqual(app.grab.workID, second.id)
        XCTAssertEqual(app.grab.picture?.drawnAt, picture)
        // A batch's row that shows this very work changes nothing.
        let same = await app.mayLeaveMoves(for: second.id)
        XCTAssertTrue(same); XCTAssertTrue(app.grab.hasUnkeptMoves)

        // From another card of the lineage: asked once, and its things can be moved then.
        let went = try await press(app, .run) { await app.openWorkForAuthor(first) { app.grab.begin(workID: first.id) } }
        XCTAssertTrue(went); XCTAssertEqual(app.selectedWorkID, first.id); XCTAssertEqual(app.grab.workID, first.id)
        try await until { app.grab.ready }
        XCTAssertFalse(app.grab.hasUnkeptMoves); XCTAssertEqual(app.unfinishedWriting(), [])
        // Nothing moved, nothing asked; opened over itself, the work shows as it is saved.
        let again = await app.openWorkForAuthor(first, then: {})
        XCTAssertTrue(again); XCTAssertFalse(app.grab.isOpen)

        for step in [{ await app.mayStartNew() }, { await app.askBeforeDrawing(fromPicture: false) == .draw }, { await app.mayStart(.demo) }] as [@MainActor () async -> Bool] {
            try await move(app, first)
            let stays = try await press(app, .stay, step)
            XCTAssertFalse(stays); XCTAssertTrue(app.grab.hasUnkeptMoves)
            let goes = try await press(app, .run, step)
            XCTAssertTrue(goes); XCTAssertFalse(app.grab.isOpen)
        }

        // The question about the paper names the moves; only drawing puts them back.
        try await move(app, first)
        for (choice, open) in [(CanvasFitChoice.cancel, true), (.paper, false)] {
            var losing: [[WritingField]] = []
            app.canvasFitChoiceHandler = { losing.append($0.losing); return choice }
            _ = await app.drawNewDDLForAuthor("画面比16:9。\n背景を黒で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の白の塗りの円を1個置く。",
                                              imported: nil, placementDraft: nil, writing: .newInstructions)
            XCTAssertEqual(losing, [[.moved]]); XCTAssertEqual(app.grab.isOpen, open)
        }
    }

    /// Failure: a save under way holds the author, ends with the picture, or is lost without a word when the app ends.
    func testASaveGoesOnWhileAnotherWorkIsOpened() async throws {
        let (app, first) = try await app()
        let drew = await app.drawNewDDL("背景を黒で埋める。\n画面の横0.3、縦0.6の位置に、直径0.2の白の塗りの円を1個置く。")
        XCTAssertTrue(drew, app.errorText ?? app.status)
        let second = try XCTUnwrap(app.selectedWork)
        try await move(app, second)
        app.grab.keep()
        XCTAssertEqual(app.unfinishedWriting(), []); XCTAssertEqual(app.lostByEnding(), EndingLoss(saving: true))
        let opened = await app.openWorkForAuthor(first, then: {})
        XCTAssertTrue(opened); XCTAssertFalse(app.windowConfirmer.isAsking)
        try await until { !app.grab.hasSavesUnderWay }
        XCTAssertEqual(app.selectedWorkID, first.id); XCTAssertTrue(app.lostByEnding().isEmpty); XCTAssertNil(app.grabLost.reason)
        let node = try XCTUnwrap(second.lineageNodeID)
        let works = try await app.auxiliaryDatabase().libraryPage(limit: 10).items.map(\.work)
        XCTAssertEqual(works.count, 3)
        let edge = try await app.auxiliaryDatabase().edge(childNodeID: try XCTUnwrap(works.first?.lineageNodeID))
        XCTAssertEqual(edge?.parentNodeID, node)

        // Its original gone meanwhile, it cannot be saved: said in its own window, which the next work does not close.
        try await move(app, first)
        _ = try await app.auxiliaryDatabase().setTrashed(ids: [first.id], trashed: true)
        app.grab.keep()
        let on = await app.openWorkForAuthor(second, then: {})
        XCTAssertTrue(on)
        try await until { !app.grab.hasSavesUnderWay && app.grabLost.reason != nil }
        let next = await app.openWorkForAuthor(second, then: {})
        XCTAssertTrue(next); XCTAssertNotNil(app.grabLost.reason)
        app.grabLost.close()
        XCTAssertNil(app.grabLost.reason)
    }

    #if os(macOS)
    // MARK: Under and beside the picture

    private static let place = CGSize(width: 1000, height: 420)

    private func image(_ view: some View, _ display: DisplaySettings, size: CGSize = place) throws -> NSBitmapImageRep {
        let window = NSWindow(contentRect: NSRect(origin: .zero, size: size), styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: view.environment(display).environment(\.inkuTextScale, display.preferences.textScale).environment(\.colorScheme, .light))
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        let image = try XCTUnwrap(NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size.width), pixelsHigh: Int(size.height), bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
        host.cacheDisplay(in: host.bounds, to: image)
        window.contentView = nil
        if let folder = ProcessInfo.processInfo.environment["GRAB_PICTURES"] {
            Self.pictures += 1
            try image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: folder).appendingPathComponent("grab-\(Self.pictures).png"))
        }
        return image
    }
    private static var pictures = 0

    /// In the smallest window the canvas has 600 of width; with every button there at once, in the longest words.
    func testTheBandAndTheListStayInTheirWidthAndTheBandKeepsItsHeight() async throws {
        let (app, work) = try await app()
        let display = app.display, before = display.preferences
        defer { display.preferences = before }
        try await move(app, work)
        app.grab.showList(true)
        XCTAssertTrue(app.grab.showsScope, "the blue lies over the red")
        for language in ["ja", "en"] {
            for step in [2, 4] {
                display.preferences.language = language; display.preferences.textSizeStep = step
                for width in [400.0, 560, 582, 900] {
                    let name = "\(language) \(step) \(width)"
                    let band = GrabBandView(session: app.grab, display: display, width: width, listBeside: false, locked: false, onQuit: {})
                    let seen = try image(band.frame(width: width).frame(width: Self.place.width, height: Self.place.height, alignment: .center).background(Color.white), display)
                    try assertBlank(seen, outside: (Self.place.width - width) / 2, name)
                    // What stands above the band is not reached either.
                    XCTAssertLessThan(NSHostingView(rootView: band.environment(display).environment(\.inkuTextScale, display.preferences.textScale).frame(width: width)).fittingSize.height, 330, name)
                }
                let list = GrabListView(session: app.grab, display: display, beside: true)
                let seen = try image(list.frame(width: Self.place.width, height: Self.place.height).background(Color.white), display)
                try assertBlank(seen, outside: (Self.place.width - GrabListView.besideWidth) / 2, "list \(language) \(step)")
            }
        }
        // Whatever it says, and with or without the two choices, the picture above keeps its size.
        display.preferences.language = "en"; display.preferences.textSizeStep = 4
        app.grab.showList(false)
        func height(_ width: CGFloat) -> CGFloat {
            NSHostingView(rootView: GrabBandView(session: app.grab, display: display, width: width, listBeside: true, locked: false, onQuit: {})
                .environment(display).environment(\.inkuTextScale, display.preferences.textScale).frame(width: width)).fittingSize.height
        }
        let moved = [582, 900].map { height($0) }
        app.grab.end(); app.grab.begin(workID: work.id)
        XCTAssertEqual([582, 900].map { height($0) }, moved, "the things are read")
        try await until { app.grab.phase == .on }
        XCTAssertEqual([582, 900].map { height($0) }, moved, "nothing is held")
        XCTAssertFalse(GrabListView.standsBeside(CGSize(width: 582, height: 620))); XCTAssertTrue(GrabListView.standsBeside(CGSize(width: 582, height: 470)))
        XCTAssertTrue(GrabListView.standsBeside(CGSize(width: 862, height: 800)))
    }

    private func assertBlank(_ image: NSBitmapImageRep, outside margin: CGFloat, _ name: String) throws {
        let data = try XCTUnwrap(image.bitmapData), wide = Int(Self.place.width)
        var ink = 0
        for y in 0..<Int(Self.place.height) {
            for x in 0..<wide where x < Int(margin) - 1 || x > wide - Int(margin) {
                let at = y * image.bytesPerRow + x * 4
                if data[at] < 235 || data[at + 1] < 235 || data[at + 2] < 235 { ink += 1 }
            }
        }
        XCTAssertEqual(ink, 0, name)
    }

    /// The whole work tab, as the smallest window has it.
    private struct Page: View {
        let model: AppModel, ui: WorkspaceUIState
        let onAction: (SavedWork, String) -> Void
        @State private var history = HistoryModel()
        @State private var automation = AutomationModel()
        @State private var maintenance = LocalMaintenance()
        @State private var batch = BatchWorkspaceSelection()
        @State private var importer = DDLImportController()
        var body: some View {
            CreationView(model: model, history: history, automation: automation, maintenance: maintenance, ui: ui, batchWorkspace: $batch,
                         onReplayWork: { _ in }, onWorkAction: onAction, onLineageExport: { _ in })
                .environment(importer).environment(ui).environment(\.inkuWindowSize, CGSize(width: 1000, height: 680))
        }
    }

    func testTheWorkTabWhileThingsAreMoved() async throws {
        let (app, work) = try await app()
        let display = app.display, before = display.preferences
        defer { display.preferences = before }
        display.preferences.language = "en"; display.preferences.textSizeStep = 4
        let ui = WorkspaceUIState(), size = NSRect(x: 0, y: 0, width: 1000, height: 680)
        let window = NSWindow(contentRect: size, styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: Page(model: app, ui: ui) { _, _ in }.environment(display).environment(\.inkuTextScale, display.preferences.textScale).environment(\.colorScheme, .light))
        defer { window.contentView = nil }
        func shot(_ name: String) throws {
            guard let folder = ProcessInfo.processInfo.environment["GRAB_PICTURES"], let view = window.contentView,
                  let image = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { return }
            view.cacheDisplay(in: view.bounds, to: image)
            try image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: folder).appendingPathComponent("page-\(name).png"))
        }
        func find<V: NSView>(_ kind: V.Type, in view: NSView?) -> V? {
            view.flatMap { view in view as? V ?? view.subviews.lazy.compactMap { find(kind, in: $0) }.first }
        }
        window.contentView?.layoutSubtreeIfNeeded()
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertNil(find(MacGrabEscapeView.self, in: window.contentView))
        try shot("before")
        try await move(app, work)
        try await until { find(GrabPointerView.self, in: window.contentView) != nil && find(MacGrabEscapeView.self, in: window.contentView) != nil }
        try await Task.sleep(for: .milliseconds(400)); try shot("moved")
        app.grab.showList(true)
        try await Task.sleep(for: .milliseconds(400)); try shot("list")

        // Escape: the list, then the question; a field nearer keeps its own.
        let escape = try XCTUnwrap(find(MacGrabEscapeView.self, in: window.contentView))
        func key(_ flags: NSEvent.ModifierFlags = []) -> NSEvent {
            NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0, windowNumber: window.windowNumber, context: nil,
                             characters: "\u{1b}", charactersIgnoringModifiers: "\u{1b}", isARepeat: false, keyCode: 53)!
        }
        XCTAssertTrue(escape.takes(key())); XCTAssertFalse(escape.takes(key(.command)))
        escape.action?()
        XCTAssertFalse(app.grab.listOpen); XCTAssertTrue(app.grab.isOpen)
        ui.saijikiOpen = true
        try await Task.sleep(for: .milliseconds(100))
        escape.action?()
        XCTAssertFalse(ui.saijikiOpen); XCTAssertFalse(app.windowConfirmer.isAsking)
        try await Task.sleep(for: .milliseconds(100))
        escape.action?()
        try await until { app.windowConfirmer.isAsking }
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertNil(find(MacGrabEscapeView.self, in: window.contentView), "the question comes first")
        app.windowConfirmer.answer(.stay)
        try await until { find(MacGrabEscapeView.self, in: window.contentView) != nil }

        // The lineage in front, the moves go on; the 3D view is another picture.
        ui.workspaceTab = "lineage"
        try await Task.sleep(for: .milliseconds(300)); try shot("lineage")
        XCTAssertTrue(app.grab.hasUnkeptMoves)
        XCTAssertNil(find(MacGrabEscapeView.self, in: window.contentView))
        ui.workspaceTab = "artwork"
        try await Task.sleep(for: .milliseconds(200))
        ui.canvasViewport.scale = 2
        app.grab.keep()
        ui.workspaceTab = "lineage"
        try await until { app.selectedWorkID != work.id && !app.grab.isOpen }
        XCTAssertEqual(ui.workspaceTab, "artwork"); XCTAssertEqual(ui.canvasViewport.scale, 2)
        try await Task.sleep(for: .milliseconds(300)); try shot("kept")

        try await move(app, try XCTUnwrap(app.selectedWork), to: .thirdTop)
        await app.showSavedRefinement(work)
        try await until { !app.grab.isOpen }
    }
    #endif
}
