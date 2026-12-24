import Foundation
import CoreGraphics
import ImageIO
import InkuHost
import UniformTypeIdentifiers
import XCTest
@testable import InkuUI

/// The iPhone tab bar's camera draws with the image defaults, not the image tab's choice (author 2026-11-13).
@MainActor final class CameraDrawTests: XCTestCase {
    private func photoInput(_ app: AppModel) throws -> PhoneDrawingWait.Photo {
        let prepared = try app.preparedImage(data: photo(), fileName: nil)
        return .init(image: prepared.image, provenance: prepared.provenance)
    }

    private func makeApp(transport: (any ProviderTransport)? = nil) async throws -> (AppModel, URL) {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-camera-\(UUID())")
        let app = AppModel(databaseURL: directory.appendingPathComponent("works.sqlite"), transport: transport)
        await app.initialize()
        let service = ProviderSettings(id: "camera", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
            models: [.init(id: "drawing"), .init(id: "default-eye", purposes: ["vision"]), .init(id: "tab-eye", purposes: ["vision"])])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "camera:drawing", stage2Model: "camera:drawing")))
        return (app, directory)
    }

    private func setDefaultVision(_ reference: String, app: AppModel) throws {
        var defaults = app.drawDefaults
        defaults["image"]?.models.vision = reference
        try app.saveDrawDefaults(defaults)
    }

    private func photo() throws -> Data {
        let context = try XCTUnwrap(CGContext(data: nil, width: 30, height: 20, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue))
        let jpeg = NSMutableData()
        let destination = try XCTUnwrap(CGImageDestinationCreateWithData(jpeg, UTType.jpeg.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(destination, try XCTUnwrap(context.makeImage()), nil)
        XCTAssertTrue(CGImageDestinationFinalize(destination))
        return jpeg as Data
    }

    func testCameraDrawsWithTheImageDefaultsNotTheTabChoice() async throws {
        let transport = CameraFixture()
        let (app, directory) = try await makeApp(transport: transport)
        defer { try? FileManager.default.removeItem(at: directory) }
        try setDefaultVision("camera:default-eye", app: app)
        // The image tab chose another model and paper before the camera was pressed.
        app.activeDrawTab = "image"; app.inputMode = "image"
        app.selectImageVisionModel("camera:tab-eye")
        let chosen = app.drawSelections

        let refusal = await app.drawPhonePhoto(try photoInput(app))

        XCTAssertNil(refusal); XCTAssertNil(app.phoneDrawFailure); XCTAssertEqual(app.phoneBands, [])
        let id = try XCTUnwrap(app.phoneDrawingWait?.completion?.id)
        let saved = try await app.auxiliaryDatabase().work(id: id)
        XCTAssertEqual(saved?.stage1Model, "camera:default-eye")
        XCTAssertEqual(app.drawSelections, chosen)
        XCTAssertNil(app.selectedWorkID, "the creation page keeps its own work")
        let actions = app.phoneDrawingWait?.report["finished"].array?.compactMap { $0["action"].string }
        XCTAssertEqual(actions?.contains("write_image_ddl"), true)
        XCTAssertNotNil(app.phoneDrawingWait?.beforeReview)
    }

    // Failure: a drawing that fails or is stopped loses the only copy of the photo.
    func testAFailedOrStoppedPhotoIsKeptAndDrawnAgain() async throws {
        let transport = CameraFixture()
        let (app, directory) = try await makeApp(transport: transport)
        defer { try? FileManager.default.removeItem(at: directory) }
        try setDefaultVision("camera:default-eye", app: app)
        let photo = try photoInput(app)
        app.phoneDrawText = "the next words"

        await transport.set(.fails)
        _ = await app.drawPhonePhoto(photo)
        XCTAssertNotNil(app.phoneDrawFailure); XCTAssertNil(app.errorText)
        XCTAssertEqual(app.phoneDrawingWait?.photo?.image.jpeg, photo.image.jpeg)
        guard case .failed(_, photo: true)? = app.phoneBands.first else { return XCTFail("\(app.phoneBands)") }

        await transport.set(.waits)
        app.retryPhoneDrawing()
        for _ in 0..<500 {
            if await transport.waiting { break }
            try await Task.sleep(for: .milliseconds(10))
        }
        XCTAssertEqual(app.phoneBands, [.drawing])
        await app.stopPhoneDrawing()
        for _ in 0..<500 where app.phoneProgressIsActive { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertEqual(app.phoneDrawingWait?.photo?.image.jpeg, photo.image.jpeg)
        guard case .failed(_, photo: true)? = app.phoneBands.first else { return XCTFail("\(app.phoneBands)") }

        await transport.set(.draws)
        app.retryPhoneDrawing()
        for _ in 0..<500 where app.phoneDrawingWait?.completion == nil { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertNotNil(app.phoneDrawingWait?.completion)
        XCTAssertEqual(app.phoneDrawText, "the next words")
        for _ in 0..<500 where app.phoneProgressIsActive { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertFalse(app.phoneBands.contains { if case .failed = $0 { true } else { false } })
    }

    func testAPhotoRefusedAfterTheShotIsKeptUntilDismissed() async throws {
        let (app, directory) = try await makeApp()
        defer { try? FileManager.default.removeItem(at: directory) }
        try setDefaultVision("camera:gone-eye", app: app)
        let refusal = await app.drawPhonePhoto(try photoInput(app))
        XCTAssertEqual(refusal, .modelUnavailable("camera:gone-eye"))
        XCTAssertNotNil(app.phoneDrawingWait?.photo)
        XCTAssertEqual(app.phoneDrawingWait?.visible, false)
        XCTAssertEqual(app.phoneBands.count, 1)
        app.dismissPhoneFailure()
        XCTAssertNil(app.phoneDrawingWait); XCTAssertTrue(app.phoneBands.isEmpty)
    }

    func testCameraRefusesBeforeThePhotoWhenTheDefaultCannotDraw() async throws {
        let (app, directory) = try await makeApp()
        defer { try? FileManager.default.removeItem(at: directory) }
        // The core fills an empty default with the release one, whose service is not connected here.
        try setDefaultVision("", app: app)
        let filled = try XCTUnwrap(app.drawDefaults["image"]?.models.vision)
        XCTAssertFalse(filled.isEmpty)
        XCTAssertFalse(filled.hasPrefix("camera:"))
        let empty = await app.cameraDrawRefusal(otherRunActive: false)
        XCTAssertEqual(empty, .modelUnavailable(filled))
        // A model the image tab can still pick does not make the camera's default drawable.
        app.activeDrawTab = "image"
        app.selectImageVisionModel("camera:tab-eye")
        try setDefaultVision("camera:gone-eye", app: app)
        XCTAssertEqual(app.drawDefaults["image"]?.models.vision, "camera:gone-eye")
        let gone = await app.cameraDrawRefusal(otherRunActive: false)
        XCTAssertEqual(gone, .modelUnavailable("camera:gone-eye"))
        try setDefaultVision("camera:default-eye", app: app)
        let busy = await app.cameraDrawRefusal(otherRunActive: true)
        XCTAssertEqual(busy, .busy)
    }
}

private actor CameraFixture: ProviderTransport {
    enum Mode { case draws, fails, waits }
    private var mode = Mode.draws
    private(set) var waiting = false
    func set(_ mode: Mode) { self.mode = mode }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        if mode == .fails { throw HostError("image_ddl_failed") }
        if mode == .waits { waiting = true; try await Task.sleep(for: .seconds(60)) }
        let value = try ExactJSON(data: action)
        let tag: String, response: String
        switch value["tag"].string {
        case "select_image_catalog": tag = "image_catalog_selected"; response = #"{"catalog_id":"default"}"#
        case "write_image_ddl": tag = "image_ddl_written"; response = #"{"ddl":"赤い円を1個置く。"}"#
        default: tag = "image_ddl_reviewed"; response = #"{"ddl":"青い円を1個置く。"}"#
        }
        return ExactJSON.object(["tag": .string(tag), "identity": value["identity"], "response": .string(response), "elapsed_ms": .string("1")]).data
    }
}
