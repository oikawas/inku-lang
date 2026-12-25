import AVFoundation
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

        // Engine 12, Render 112. Hash the complete w01 response for the two
        // test_onpu_route.py render_seed cases, including its provenance.
        let cases: [(String, String?, String)] = [
            ("unseeded", nil, "13ce739a86e8b8cc9a98176b88bcb5eb3d1a219b8b17f42ef61e9640196ff91b"),
            ("seeded", "9007199254740993", "fe74c7aa0dc06743b6a0b00289d5bbd94dfdd2b002fa03aadb2a029a7f484279"),
        ]
        for (id, seed, expected) in cases {
            let work = SavedWork(id: id, at: 1, input: "onpu", score: input["request"]["score"].text, svg: "<svg/>",
                                 ddl: input["ddl"].string, catalogID: "default", renderCanvasAspectID: "square",
                                 renderSeed: seed, instructionLangResolved: input["language"].string, lineageNodeID: id)
            try await database.save(work, node: LineageNode(id: id, historyID: id, at: 1))
            let bytes = try await host.onpu(workID: id, drawingLimits: nil)
            let json = try ExactJSON(data: bytes)
            XCTAssertEqual(json["engine_version"], .integer(12), id)
            XCTAssertEqual(json["provenance"]["render_engine_version"], .string("112"), id)
            let hash = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
            XCTAssertEqual(hash, expected, id)
        }
    }

    /// The saved work's own WAV: one whole cycle that the system's reader opens and finds a sound in.
    func testASavedWorksWAVHoldsOneCycle() async throws {
        let root = (0..<4).reduce(URL(fileURLWithPath: #filePath)) { url, _ in url.deletingLastPathComponent() }
        let input = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-onpu-compose/tests/fixtures/works/w01_black_pen_circles.json")))
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let database = try InkuDatabase(url: folder.appendingPathComponent("works.sqlite"))
        let work = SavedWork(id: "wav", at: 1, input: "onpu", score: input["request"]["score"].text, svg: "<svg/>",
                             ddl: input["ddl"].string, catalogID: "default", renderCanvasAspectID: "square",
                             instructionLangResolved: input["language"].string, lineageNodeID: "wav")
        try await database.save(work, node: LineageNode(id: work.id, historyID: work.id, at: 1))
        let onpu = try await PipelineHost(database: database).onpu(workID: work.id, drawingLimits: nil)
        let frames = try XCTUnwrap(ExactJSON(data: onpu)["cycle"]["length_samples"].number.flatMap { Int($0) })
        let wav = try await OnpuWavExport.render(onpu)
        XCTAssertEqual(wav.prefix(4), Data("RIFF".utf8))
        XCTAssertEqual(wav[8..<16], Data("WAVEfmt ".utf8))
        XCTAssertEqual(wav.count, 112 + frames * 6)

        let url = folder.appendingPathComponent("work.wav")
        try wav.write(to: url)
        let file = try AVAudioFile(forReading: url)
        XCTAssertEqual(file.length, AVAudioFramePosition(frames))
        XCTAssertEqual(file.fileFormat.sampleRate, 48_000)
        XCTAssertEqual(file.fileFormat.channelCount, 2)
        file.framePosition = file.length / 2
        let buffer = try XCTUnwrap(AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: 480_000))
        try file.read(into: buffer)
        let samples = UnsafeBufferPointer(start: try XCTUnwrap(buffer.floatChannelData)[0], count: Int(buffer.frameLength))
        XCTAssertGreaterThan(samples.map(abs).max() ?? 0, 0.001)
    }

    /// Failure: a second export starts beside the first, or a sound is saved after its work has gone.
    func testAWAVRunsOnceAndIsDroppedWithItsWork() async {
        let export = OnpuWavExport()
        var rendering: CheckedContinuation<Data, Never>?
        var saved: [String] = [], ends: [String] = []
        func start(_ id: String, place: URL? = URL(fileURLWithPath: "/dev/null"), fails: Bool = false) -> Bool {
            export.start(workID: id, prepare: { if fails { throw HostError("onpu_unavailable") }; return Data() }, destination: { place },
                         render: { _ in await withCheckedContinuation { rendering = $0 } },
                         save: { _, _ in export.follow([]); saved.append(id); return true },
                         finish: { outcome in
                             switch outcome {
                             case .saved: ends.append("saved"); case .declined: ends.append("declined")
                             case .dropped: ends.append("dropped"); case .failed: ends.append("failed")
                             }
                         })
        }
        XCTAssertTrue(start("a"))
        XCTAssertFalse(start("a"))
        await until { rendering != nil }
        export.follow(["a", "b"])
        XCTAssertTrue(export.preparing)
        export.follow(["b"])
        XCTAssertFalse(export.preparing)
        let late = rendering
        rendering = nil

        XCTAssertTrue(start("b"))
        await until { rendering != nil }
        late?.resume(returning: Data())
        rendering?.resume(returning: Data())
        await until { !export.preparing }
        XCTAssertEqual(saved, ["b"])

        XCTAssertTrue(start("c", place: nil))
        await until { !export.preparing }
        XCTAssertTrue(start("d", fails: true))
        await until { !export.preparing }
        XCTAssertEqual(saved, ["b"])
        XCTAssertEqual(ends, ["dropped", "saved", "declined", "failed"])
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

    func testSavedWorkCanPlayWithoutDeveloperMode() async throws {
        guard !ProviderObservationPolicy.environmentEnabled else { throw XCTSkip("Requires environment mode off") }
        let defaults = UserDefaults.standard
        let key = ProviderObservationPolicy.developerModeKey
        let previous = defaults.object(forKey: key)
        defer {
            if let previous { defaults.set(previous, forKey: key) } else { defaults.removeObject(forKey: key) }
        }
        defaults.set(false, forKey: key)
        let root = (0..<4).reduce(URL(fileURLWithPath: #filePath)) { url, _ in url.deletingLastPathComponent() }
        let input = try ExactJSON(data: Data(contentsOf: root.appendingPathComponent("core/crates/inku-onpu-compose/tests/fixtures/works/w01_black_pen_circles.json")))
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let dbURL = folder.appendingPathComponent("works.sqlite")
        let database = try InkuDatabase(url: dbURL)
        let work = SavedWork(id: "public-onpu", at: 1, input: "onpu", score: input["request"]["score"].text,
                             svg: "<svg/>", ddl: input["ddl"].string, catalogID: "default", renderCanvasAspectID: "square",
                             instructionLangResolved: input["language"].string, lineageNodeID: "public-onpu")
        try await database.save(work, node: LineageNode(id: work.id, historyID: work.id, at: 1))
        let model = AppModel(databaseURL: dbURL)
        await model.initialize()
        XCTAssertFalse(model.developerModeEnabled)
        let audio = Audio()
        let ui = WorkspaceUIState(onpuPlayer: audio)
        ui.listen(to: work, model: model, canStart: true)
        for _ in 0..<500 where audio.starts.isEmpty { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertEqual(audio.starts.count, 1)
        XCTAssertEqual(ui.onpuWorkID, work.id)
    }

    func testAboutShowsTheLinkedCoreOnpuVersion() {
        XCTAssertEqual(AboutInkuView.onpuVersionRow(DisplaySettings()).title, "音譜エンジンの版")
        XCTAssertEqual(AboutInkuView.onpuVersionRow(DisplaySettings()).value, "12")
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
