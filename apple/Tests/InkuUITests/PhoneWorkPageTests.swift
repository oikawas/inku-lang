import Foundation
import InkuHost
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

@MainActor final class PhoneWorkPageTests: XCTestCase {
    private func links(_ description: String, _ ddl: String) -> [String] {
        let phrases = InstructionSections(description: description, ddl: ddl).phrases
        let text = PhoneWorkWords.attributed(description, phrases: phrases)
        XCTAssertEqual(String(text.characters), description)
        return text.runs.compactMap { run in
            guard let url = run.link else {
                XCTAssertNil(run.swiftUI.underlineStyle)
                return nil
            }
            XCTAssertNotNil(run.swiftUI.underlineStyle)
            return "\(String(text[run.range].characters))>\(PhoneWorkWords.section(for: url, in: phrases) ?? "-")"
        }
    }

    func testUnderlinedWordsOpenTheirSection() {
        XCTAssertEqual(links("山の月と、水の月。\n静かな丘", "「月」\n円を置く。\n\n「月2」\n円を置く。\n\n「海」\n線を引く。\n\n「丘」\n円を置く。"),
                       ["月>月", "月>月2", "丘>丘"])
        XCTAssertEqual(links("A small boat under the Sun", "\"sun\"\nplace one circle.\n\n\"a small boat\"\nplace one square."),
                       ["A small boat>a small boat", "Sun>sun"])
        XCTAssertEqual(links("静かな朝", "中央に円を置く。"), [])
        XCTAssertNil(PhoneWorkWords.section(for: URL(string: "https://0")!, in: []))
        XCTAssertNil(PhoneWorkWords.section(for: URL(string: "inku-section://4")!, in: []))
    }

    func testAWorkWithoutWordsSaysWhereItCameFrom() {
        let display = DisplaySettings()
        let work = SavedWork(id: "a", at: 1, input: "", score: "{}", svg: "<svg/>", ddl: "「丘」\n中央に円を置く。\n線を引く。")
        XCTAssertEqual(PhoneWorkWords.text(work), "")
        XCTAssertEqual(PhoneWorkWords.stand(work, fromPhoto: false, display: display), "中央に円を置く。")
        XCTAssertEqual(PhoneWorkWords.stand(work, fromPhoto: true, display: display), display.label("写真から", "From a photo"))
        XCTAssertNil(PhoneWorkWords.stand(SavedWork(id: "b", at: 1, input: "", score: "{}", svg: "<svg/>"), fromPhoto: false, display: display))
    }

    func testSwipesOverThePicture() {
        XCTAssertEqual(PhoneWorkSwipe(CGSize(width: -90, height: 20), scale: 1), .move(1))
        XCTAssertEqual(PhoneWorkSwipe(CGSize(width: 90, height: -20), scale: 1), .move(-1))
        XCTAssertEqual(PhoneWorkSwipe(CGSize(width: 20, height: 120), scale: 1), .back)
        XCTAssertNil(PhoneWorkSwipe(CGSize(width: 20, height: -120), scale: 1))
        XCTAssertNil(PhoneWorkSwipe(CGSize(width: 90, height: 90), scale: 1))
        XCTAssertNil(PhoneWorkSwipe(CGSize(width: -200, height: 0), scale: 2))
    }

    func testThePictureLeavesRoomForTheWords() {
        let phone = CGSize(width: 393, height: 759), small = CGSize(width: 375, height: 647)
        XCTAssertEqual(PhoneWorkLayout.pictureHeight(in: phone, aspect: 1), 393)
        XCTAssertEqual(PhoneWorkLayout.pictureHeight(in: small, aspect: 1), 375)
        XCTAssertEqual(PhoneWorkLayout.pictureHeight(in: phone, aspect: 2), 196.5)
        XCTAssertEqual(PhoneWorkLayout.pictureHeight(in: phone, aspect: 0.4), 759 * 0.6, accuracy: 0.001)
        XCTAssertEqual(PhoneWorkLayout.pictureHeight(in: phone, aspect: 0), 393)
    }

    func testAnOlderWorkOfASeriesTakesItsOwnStar() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-page-star-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let url = folder.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: url)
        for index in 1...2 {
            let work = SavedWork(id: "work-\(index)", at: Int64(index), input: "moon", score: "{}", svg: "<svg/>", lineageNodeID: "node-\(index)")
            try await database.save(work, node: LineageNode(id: "node-\(index)", historyID: work.id, at: Int64(index), rootNodeID: "node-1"))
        }
        let model = AppModel(databaseURL: url)
        await model.initialize()
        model.library.continuous = true
        await model.library.refresh()
        XCTAssertEqual(model.library.works.map(\.id), ["work-2"])
        let older = try await database.work(id: "work-1")
        await model.library.toggleStar(try XCTUnwrap(older))
        let first = try await model.auxiliaryDatabase().work(id: "work-1"), second = try await model.auxiliaryDatabase().work(id: "work-2")
        XCTAssertEqual(first?.starred, true)
        XCTAssertEqual(second?.starred, false)
    }

    #if os(macOS)
    func testTheExhibitPlaysWhileOpenAndStopsWhenClosed() async throws {
        let (model, work, folder) = try await library(score: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let audio = ExhibitAudio(), ui = WorkspaceUIState(onpuPlayer: audio)
        let window = show(PhoneExhibitView(model: model, work: work, onClose: {}), model, ui)
        try await until { audio.starts == 1 }
        XCTAssertEqual(ui.onpuWorkID, work.id)
        XCTAssertEqual(audio.cuts, 0)
        window.contentView = NSView()
        try await until { audio.cuts == 1 }
        XCTAssertFalse(ui.onpuPlaying)
        XCTAssertNil(model.errorText)
    }

    func testAWorkWithoutMusicKeepsThePictureAndRaisesNoAlert() async throws {
        let (model, work, folder) = try await library(score: false)
        defer { try? FileManager.default.removeItem(at: folder) }
        let audio = ExhibitAudio(), ui = WorkspaceUIState(onpuPlayer: audio)
        let window = show(PhoneExhibitView(model: model, work: work, onClose: {}), model, ui)
        try await until { ui.onpuPlaying }
        try await until { !ui.onpuPlaying }
        XCTAssertEqual(audio.starts, 0)
        XCTAssertNil(model.errorText)
        window.contentView = NSView()
    }

    func testTheExhibitIsSilentDuringARun() async throws {
        let (model, work, folder) = try await library(score: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let audio = ExhibitAudio(), ui = WorkspaceUIState(onpuPlayer: audio)
        let (gate, open) = AsyncStream.makeStream(of: Void.self)
        let running = Task { await model.performComparison(status: "fixture") { _ in for await _ in gate {} } }
        try await until { model.isBusy }
        let window = show(PhoneExhibitView(model: model, work: work, onClose: {}), model, ui)
        try await Task.sleep(for: .milliseconds(300))
        XCTAssertFalse(ui.onpuPlaying)
        XCTAssertEqual(audio.starts, 0)
        open.finish()
        _ = await running.value
        window.contentView = NSView()
    }

    private func library(score: Bool) async throws -> (AppModel, SavedWork, URL) {
        let root = (0..<4).reduce(URL(fileURLWithPath: #filePath)) { url, _ in url.deletingLastPathComponent() }
        let input = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent(
            "core/crates/inku-onpu-compose/tests/fixtures/works/w01_black_pen_circles.json")))
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-exhibit-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appendingPathComponent("works.sqlite")
        let work = SavedWork(id: "exhibit", at: 1, input: "円", score: score ? input["request"]["score"].text : "{}",
                             svg: "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 10'><rect width='10' height='10' fill='white'/><circle cx='5' cy='5' r='4'/></svg>",
                             ddl: input["ddl"].string, catalogID: "default", renderCanvasAspectID: "square",
                             instructionLangResolved: input["language"].string, lineageNodeID: "exhibit")
        try await InkuDatabase(url: url).save(work, node: LineageNode(id: work.id, historyID: work.id, at: 1))
        let model = AppModel(databaseURL: url)
        await model.initialize()
        return (model, work, folder)
    }

    private func show(_ view: some View, _ model: AppModel, _ ui: WorkspaceUIState) -> NSWindow {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 393, height: 759), styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: view.environment(model.display).environment(ui))
        window.contentView?.layoutSubtreeIfNeeded()
        return window
    }

    private func until(_ done: () -> Bool) async throws {
        for _ in 0..<500 where !done() { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertTrue(done())
    }
    #endif
}

@MainActor private final class ExhibitAudio: OnpuAudioPlaying {
    var starts = 0, cuts = 0
    func play(_ bytes: Data, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) { starts += 1; notify(.playing) }
    func fadeOut() {}
    func cut() { cuts += 1 }
}
