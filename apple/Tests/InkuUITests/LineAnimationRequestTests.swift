import Foundation
import ImageIO
import InkuCore
import InkuHost
import XCTest
@testable import InkuExport
@testable import InkuUI

@MainActor final class LineAnimationRequestTests: XCTestCase {
    /// Drawing DDL asks no model, but the work records one: choose a local provider that is never called.
    private func chooseLocalDrawingModel(_ app: AppModel) async throws {
        let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                                        models: [ProviderModelSettings(id: "m")])
        try await app.updateHostSettings(HostSettings(providers: [provider]))
        try await app.selectSharedDrawingModel("check:m")
    }

    func testPreviewLimitsFramesButExportDoesNot() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-preview-limit-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let app = AppModel(databaseURL: directory.appendingPathComponent("works.sqlite"))
        await app.initialize()
        try await chooseLocalDrawingModel(app)
        let drawn = await app.drawNewDDL("place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertTrue(drawn, app.errorText ?? "")
        let work = try XCTUnwrap(app.selectedWork)
        let sources = try await app.prepareExportSources(works: [work], lineAnimation: true)
        let export = try XCTUnwrap(sources.first?.lineAnimationRequest)
        XCTAssertNil(export.object?["frame_limit"])
        let preview = try ExactJSON(data: PhoneDrawingAssembly.previewRequest(export.data))
        XCTAssertEqual(preview["frame_limit"].number, String(PhoneDrawingAssembly.previewFrameCount))
        XCTAssertNil(export.object?["frame_limit"])
    }

    func testExportRequestPassesThePersistedScoreToCore() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-line-score-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let app = AppModel(databaseURL: directory.appendingPathComponent("works.sqlite"))
        await app.initialize()
        try await chooseLocalDrawingModel(app)
        app.seedText = "42"
        let drawn = await app.drawNewDDL("place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertTrue(drawn, app.errorText ?? "")
        let work = try XCTUnwrap(app.selectedWork)
        let sources = try await app.prepareExportSources(works: [work], lineAnimation: true)
        var request = try XCTUnwrap(sources.first?.lineAnimationRequest)
        let savedScore = try ExactJSON(data: Data(work.score.utf8))
        XCTAssertNotNil(savedScore.object)
        XCTAssertEqual(request["saved_score"], savedScore)

        request["show_ddl"] = .bool(false)
        request["font_family"] = .string("")
        let response = try ExactJSON(data: InkuCore.lineAnimation(request.data))
        XCTAssertEqual(response["source"].string, "saved_score", response["message"].string ?? "")
        XCTAssertEqual(response["matches_saved_svg"].bool, true)
        XCTAssertEqual(response["frames"].array?.count, 2)
    }

    // Failure: the core (the Rust artifact in use) refuses `max_frames` within the limit (`invalid_animation_input`)
    // or returns fewer frames, or draws an animation over the limit instead of refusing it with the pixel limit.
    func testCoreTakesMaxFramesWithinTheLimitAndRefusesBeyondIt() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-line-max-frames-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let app = AppModel(databaseURL: directory.appendingPathComponent("works.sqlite"))
        await app.initialize()
        try await chooseLocalDrawingModel(app)
        app.seedText = "42"
        let drawn = await app.drawNewDDL("place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertTrue(drawn, app.errorText ?? "")
        let work = try XCTUnwrap(app.selectedWork)
        let sources = try await app.prepareExportSources(works: [work], lineAnimation: true)
        let request = try XCTUnwrap(sources.first?.lineAnimationRequest)

        // Within the limit: the export sends max_frames and gets the two frames and the completed picture first.
        let mac = ExportService.maximumAnimationPixels
        XCTAssertNotNil(AnimationEncoder.layerMaxFrames(request: request, height: 64, replay: "restart", limit: mac))
        var options = ExportOptions(); options.format = .gif; options.pixelHeight = 64
        let data = try ExportService.render(sources: sources, options: options)[0].data
        let decoder = try XCTUnwrap(CGImageSourceCreateWithData(data as CFData, nil))
        XCTAssertEqual(CGImageSourceGetCount(decoder), 3)

        // Beyond the iPhone limit at 12000 px, one frame fits: the core refuses before drawing.
        let ios = ExportService.animationPixelLimit(isIOS: true)
        let maxFrames = try XCTUnwrap(AnimationEncoder.layerMaxFrames(request: request, height: 12000, replay: "restart", limit: ios))
        XCTAssertEqual(maxFrames, 1)
        var over = request
        over["show_ddl"] = .bool(false)
        over["font_family"] = .string("")
        over["max_frames"] = .integer(maxFrames)
        let refused = try ExactJSON(data: InkuCore.lineAnimation(over.data))
        XCTAssertEqual(refused["error"].string, "too_many_frames", refused["message"].string ?? "")
        XCTAssertNil(refused["frames"].array)
        XCTAssertThrowsError(try AnimationEncoder.checkCoreResponse(refused, workID: work.id, limit: ios)) { error in
            XCTAssertEqual((error as? ExportFailure)?.message, "この解像度とフレーム数はアニメーションの上限（1億5000万画素）を超えます。")
        }
    }
}
