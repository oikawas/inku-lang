import CryptoKit
import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor
final class OnpuPlaybackTests: XCTestCase {
    func testSavedWorkMatchesServerWithAbsentAndWideSeeds() async throws {
        let root = (0..<4).reduce(URL(fileURLWithPath: #filePath)) { url, _ in url.deletingLastPathComponent() }
        let fixture = root.appendingPathComponent("core/crates/inku-onpu-compose/tests/fixtures/works/w01_black_pen_circles.json")
        let input = try ExactJSON(data: Data(contentsOf: fixture))
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let database = try InkuDatabase(url: directory.appendingPathComponent("onpu.sqlite"))
        let host = PipelineHost(database: database)

        // The Server's ProductPipelineEffects.onpu on the corresponding w01 rows
        // with the shipping defaults, i.e. the test_onpu_route.py seed cases.
        let cases: [(String, String?, String)] = [
            ("unseeded", nil, "115eb27bc8bf6b0e18f605e8426e620b7324b827ff2ca3dd75238cd8c42acbac"),
            ("seeded", "9007199254740993", "dd0a605c1a6b5211687b398e204a9d0846a433e42229f129d9d6f07abe6b54bf"),
        ]
        for (id, seed, expected) in cases {
            let work = SavedWork(id: id, at: 1, input: "onpu", score: input["request"]["score"].text, svg: "<svg/>",
                                 ddl: input["ddl"].string, catalogID: "default", renderCanvasAspectID: "square",
                                 renderSeed: seed, instructionLangResolved: input["language"].string, lineageNodeID: id)
            try await database.save(work, node: LineageNode(id: id, historyID: id, at: 1))
            let bytes = try await host.onpu(workID: id, drawingLimits: nil)
            let hash = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
            XCTAssertEqual(hash, expected, id)
        }
    }

    func testAWorkChangeDiscardsLatePreparationAndStaleAudioEvents() async {
        let audio = Audio()
        let ui = WorkspaceUIState(onpuPlayer: audio)
        let first = Data([1]), second = Data([2]), third = Data([3])
        var oldPreparation: CheckedContinuation<Data, Never>?
        ui.toggleOnpu(workID: "a", canStart: true, prepare: {
            await withCheckedContinuation { oldPreparation = $0 }
        }, onError: { XCTFail($0) })
        await until { oldPreparation != nil }
        XCTAssertTrue(ui.onpuPreparing)

        ui.followOnpu(workID: "b")
        ui.toggleOnpu(workID: "b", canStart: true, prepare: { second }, onError: { XCTFail($0) })
        oldPreparation?.resume(returning: first)
        await until { audio.starts.count == 1 }
        XCTAssertEqual(audio.starts, [second])
        audio.events.first?(.playing)
        XCTAssertFalse(ui.onpuPreparing)

        ui.followOnpu(workID: "c")
        ui.toggleOnpu(workID: "c", canStart: true, prepare: { third }, onError: { XCTFail($0) })
        await until { audio.starts.count == 2 }
        audio.events.first?(.interrupted)
        XCTAssertEqual(audio.starts, [second, third])
        XCTAssertEqual(ui.onpuWorkID, "c")
        XCTAssertEqual(audio.cuts, 2)
    }

    func testManualStopFadesButAnInterruptionClearsPlaybackState() async {
        let audio = Audio()
        let ui = WorkspaceUIState(onpuPlayer: audio)
        ui.toggleOnpu(workID: "a", canStart: true, prepare: { Data([1]) }, onError: { XCTFail($0) })
        await until { audio.events.count == 1 }
        audio.events.first?(.playing)

        ui.toggleOnpu(workID: "a", canStart: false, prepare: {
            XCTFail("Stop cannot start a new preparation")
            return Data()
        }, onError: { XCTFail($0) })
        XCTAssertTrue(ui.onpuStopping)
        XCTAssertEqual(audio.fades, 1)
        XCTAssertEqual(audio.cuts, 0)

        audio.events.first?(.interrupted)
        XCTAssertFalse(ui.onpuPlaying)
        XCTAssertFalse(ui.onpuStopping)
        XCTAssertEqual(audio.starts.count, 1)
    }

    func testPhoneMenuRequiresTheOnpuFlag() {
        XCTAssertFalse(PhoneViewerMenuItem.items(instructions: "x", inTrash: false).contains(.listen))
        XCTAssertTrue(PhoneViewerMenuItem.items(instructions: "x", inTrash: false, showsOnpu: true).contains(.listen))
        XCTAssertFalse(PhoneViewerMenuItem.libraryItems(instructions: "x").contains(.listen))
    }

    func testDisablingDeveloperModeStopsPlaybackAndHidesListen() async {
        let audio = Audio()
        let ui = WorkspaceUIState(onpuPlayer: audio)
        ui.toggleOnpu(workID: "a", canStart: true, prepare: { Data([1]) }, onError: { XCTFail($0) })
        await until { audio.events.count == 1 }
        audio.events.first?(.playing)
        ui.developerModeChanged(enabled: false)
        XCTAssertFalse(ui.onpuPlaying)
        XCTAssertEqual(audio.cuts, 1)
        XCTAssertFalse(PhoneViewerMenuItem.items(instructions: "x", inTrash: false, showsOnpu: false).contains(.listen))
    }

    private func until(_ done: () -> Bool) async {
        for _ in 0..<100 where !done() { await Task.yield() }
        XCTAssertTrue(done())
    }
}

@MainActor
private final class Audio: OnpuAudioPlaying {
    var starts: [Data] = []
    var events: [@MainActor @Sendable (OnpuAudioEvent) -> Void] = []
    var fades = 0
    var cuts = 0

    func play(_ bytes: Data, notify: @escaping @MainActor @Sendable (OnpuAudioEvent) -> Void) {
        starts.append(bytes)
        events.append(notify)
    }
    func fadeOut() { fades += 1 }
    func cut() { cuts += 1 }
}
