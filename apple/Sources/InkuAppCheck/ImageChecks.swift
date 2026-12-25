import Foundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers
import InkuHost
import InkuPersistence
import InkuUI

/// A missing or changed image must never become a description or persisted image bytes.
@MainActor
func runImageChecks(realOpus: Bool = false) async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-image-check-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let url = folder.appendingPathComponent("works.sqlite")
    let transport = ImageCheckProvider()
    let app = AppModel(databaseURL: url, transport: realOpus ? nil : transport)
    await app.initialize()
    if !realOpus { app.seedText = "7" }
    var settings = await app.hostSettings()
    let providerID = realOpus ? "anthropic" : "fixture"
    let modelID = realOpus ? "claude-opus-5-5" : "vision"
    let reference = providerID + ":" + modelID
    settings.providers = [ProviderSettings(id: providerID, kind: .anthropic,
        baseURL: URL(string: realOpus ? "https://api.anthropic.com" : "https://example.invalid")!, requiresAPIKey: realOpus,
        // The fixture model also draws the DDL child below (llm), now that the default model is chatgpt (8be980267).
        models: [ProviderModelSettings(id: modelID, purposes: realOpus ? ["vision"] : ["llm", "vision"])])]
    settings.models.stage1Model = reference; settings.models.stage2Model = reference
    try await app.updateHostSettings(settings)
    app.activeDrawTab = "image"
    app.selectImageVisionModel(reference)
    let canvas = try XCTImage.context(width: 4000, height: 3000)
    canvas.setFillColor(CGColor(gray: 1, alpha: 1)); canvas.fill(CGRect(x: 0, y: 0, width: 4000, height: 3000))
    canvas.setFillColor(CGColor(red: 0.8, green: 0.1, blue: 0.1, alpha: 1))
    canvas.fillEllipse(in: CGRect(x: 1500, y: 1000, width: 1000, height: 1000))
    guard let image = canvas.makeImage() else { throw CheckFailure.message("image fixture") }
    let bytes = NSMutableData()
    guard let destination = CGImageDestinationCreateWithData(bytes, UTType.jpeg.identifier as CFString, 1, nil) else { throw CheckFailure.message("image fixture encoder") }
    CGImageDestinationAddImage(destination, image, [
        kCGImagePropertyExifDictionary: [kCGImagePropertyExifDateTimeOriginal: "2026:10:27 12:34:56"],
        kCGImagePropertyGPSDictionary: [kCGImagePropertyGPSLatitude: 35.1234, kCGImagePropertyGPSLongitude: 139.1234]
    ] as CFDictionary)
    guard CGImageDestinationFinalize(destination) else { throw CheckFailure.message("image fixture encoding") }
    let imageURL = folder.appendingPathComponent("example.jpg")
    try (bytes as Data).write(to: imageURL)
    let prepared = try ImageInput.prepare(bytes as Data)
    guard prepared.width == 1568, prepared.height == 1176, prepared.nearestFormatID == "sd_monitor" else { throw CheckFailure.message("image canvas") }
    app.newWork(); app.inputMode = "image"; app.activeDrawTab = "describe"; app.canvasID = "square"
    app.activeDrawTab = "image"; app.selectImageVisionModel(reference)
    guard app.canvasID == "image" else { throw CheckFailure.message("image paper default") }
    let provenance = ImageProvenance.text(url: imageURL, includeFileName: true, includeExif: true, language: "ja")
    app.setImageInput(prepared, fileName: imageURL.lastPathComponent, automaticProvenance: provenance)
    guard app.drawSelections["describe"]?.canvasAspect == "square" else { throw CheckFailure.message("image changed description paper") }
    var languageFailures: [String] = []
    for uiLanguage in ["en", "ja"] {
        app.display.preferences.language = uiLanguage
        let request = try app.requestForImage(prepared, provenance: "日本語の来歴")
        let actual = try ExactJSON(data: request.configuration)["language"].string ?? "missing"
        FileHandle.standardError.write(Data("Image request UI=\(uiLanguage): language=\(actual), expected=\(uiLanguage)\n".utf8))
        if actual != uiLanguage { languageFailures.append("UI=\(uiLanguage): expected \(uiLanguage), got \(actual)") }
    }
    app.display.preferences.language = "ja"
    guard languageFailures.isEmpty else { throw CheckFailure.message("image request language: " + languageFailures.joined(separator: "; ")) }
    let automatic = try app.requestForImage(prepared, provenance: "")
    guard try ExactJSON(data: automatic.renderOptions)["canvas_aspect_id"].string == "sd_monitor" else {
        throw CheckFailure.message("automatic image paper")
    }
    app.canvasID = "square"
    let fixed = try app.requestForImage(prepared, provenance: "")
    guard try ExactJSON(data: fixed.renderOptions)["canvas_aspect_id"].string == "square" else {
        throw CheckFailure.message("fixed image paper")
    }
    app.canvasID = "image"
    guard app.imageProvenance.contains("2026:10:27 12:34:56"),
          app.imageProvenance.contains("ファイル名: example.jpg"), !app.imageProvenance.contains("35.1234"),
          !app.imageProvenance.contains("139.1234") else { throw CheckFailure.message("image Exif provenance") }
    if realOpus { await app.generate() }
    else {
        // Core 8be980267 made the default catalog "auto"; the fixture does not answer the catalog selection send.
        app.catalogMode = "fixed"
        let tabs = AutomationModel()
        tabs.selectInputTab("image", app: app)
        await transport.blockFirstRequest()
        let operation = Task { await app.generate() }
        for _ in 0..<500 {
            if await transport.isBlocked, app.providerProgress?.stage == .imageWriting { break }
            try await Task.sleep(for: .milliseconds(10))
        }
        let blocked = await transport.isBlocked
        let progress = app.providerProgress
        let initialIndicators = tabs.inputTabRunning("image", app: app) && !tabs.inputTabRunning("description", app: app)
        let initialStatus = app.singleRunStatusVisible(in: "image") && !app.singleRunStatusVisible(in: "description")
        tabs.selectInputTab("description", app: app)
        let switchedIndicators = tabs.inputTabRunning("image", app: app) && !tabs.inputTabRunning("description", app: app)
        let switchedStatus = app.singleRunStatusVisible(in: "image") && !app.singleRunStatusVisible(in: "description")
        let blockedNewRun = !app.canGenerate
        tabs.selectInputTab("batch", app: app)
        let batchIndicators = tabs.inputTabRunning("image", app: app) && !tabs.inputTabRunning("batch", app: app)
        await transport.resume()
        await operation.value
        guard blocked, progress?.stage == .imageWriting, progress?.modelReference == reference,
              initialIndicators, initialStatus, switchedIndicators, switchedStatus, blockedNewRun, batchIndicators,
              tabs.workspaceInputMode == "batch", !app.isBusy else {
            throw CheckFailure.message("image execution tab switching")
        }
    }
    guard let work = app.selectedWork, let ddl = work.ddl, ddl.contains("画面比4:3"), work.effectiveSourceText.isEmpty,
          work.renderCanvasAspectID == "sd_monitor", work.drawRoute == nil, work.sketchRequested == nil,
          work.compositionRequested == nil, work.koteiRequested == nil, work.catalogMode == nil else {
        throw CheckFailure.message("image run: \(app.errorText ?? app.status)")
    }
    let context = try await app.savedConfiguration(workID: work.id)
    guard context.authority == "ddl_authoritative", context.imageProvenance == app.imageProvenance,
          let record = context.imageDDL, !String(decoding: record, as: UTF8.self).contains("data:image"),
          try ExactJSON(data: record)["image"]["sent"]["sha256"].string == prepared.sha256 else {
        throw CheckFailure.message("image saved context")
    }
    let calls = await transport.tags
    if !realOpus, calls != ["write_image_ddl", "review_image_ddl"] { throw CheckFailure.message("image provider stages: \(calls)") }
    if !realOpus, await transport.provenanceLeaked { throw CheckFailure.message("image provenance entered provider action") }
    if !realOpus {
        let imageRecord = try ExactJSON(data: record)
        guard let before = imageRecord["before_review"].string, before == ddl else { throw CheckFailure.message("pre-review same-DDL fixture") }
        app.canvasFitChoiceHandler = { _ in .contain }
        // Core 8be980267 made the default model chatgpt:gpt-6.2-sol, which the fixture does not route.
        try await app.selectSharedDrawingModel(reference)
        guard await app.drawEditedDDL(work: work, source: before, paperID: "square", forceEdit: true),
              let child = app.selectedWork, child.id != work.id, let node = child.lineageNodeID else {
            throw CheckFailure.message("pre-review DDL child: \(app.errorText ?? app.status)")
        }
        let db = try InkuDatabase(url: url)
        let edge = try await db.edge(childNodeID: node)
        let childContext = try await app.savedConfiguration(workID: child.id)
        guard edge?.derivationKind == "ddl_edit", childContext.imageProvenance == context.imageProvenance,
              childContext.imageDDL == context.imageDDL, try await db.work(id: work.id) == work else {
            throw CheckFailure.message("pre-review child did not preserve its parent and provenance")
        }
        await app.selectWork(work)
        guard app.imageProvenance == provenance, !app.imageProvenanceTyped else { throw CheckFailure.message("saved image provenance") }
        app.setImageInput(prepared, fileName: "new.jpg", automaticProvenance: "new image")
        guard app.imageProvenance == "new image", app.selectedWork?.id == work.id, app.currentSVG == work.svg else {
            throw CheckFailure.message("image replacement lost the displayed work or kept old provenance")
        }
        app.setImageProvenanceFromUser("author note")
        app.setImageInput(prepared, fileName: "another.jpg", automaticProvenance: "another image")
        guard app.imageProvenance == "author note" else { throw CheckFailure.message("typed image provenance lost") }
        app.setImageProvenanceFromUser("  ")
        app.setImageInput(prepared, fileName: "last.jpg", automaticProvenance: "last image")
        guard app.imageProvenance == "last image", !app.imageProvenanceTyped else { throw CheckFailure.message("empty typed provenance") }
        // The batch tab is in front here; "New" empties the tab it is pressed in.
        app.newWork(resetTab: "image")
        guard app.imageProvenance.isEmpty, !app.imageProvenanceTyped else { throw CheckFailure.message("new image provenance") }
    }
    print(realOpus ? "Opus image run: one synthetic image, saved image metadata and 4:3 declaration." :
          "Image run: 1568×1176, nearest 4:3 paper, image write/review and saved metadata; no external provider.")
}

private enum XCTImage {
    static func context(width: Int, height: Int) throws -> CGContext {
        guard let value = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue) else { throw CheckFailure.message("image context") }
        return value
    }
}
private actor ImageCheckProvider: ProviderTransport {
    var tags: [String] = []
    var provenanceLeaked = false
    var isBlocked = false
    private var shouldBlock = false
    private var continuation: CheckedContinuation<Void, Never>?
    func blockFirstRequest() { shouldBlock = true }
    func resume() { continuation?.resume(); continuation = nil; isBlocked = false; shouldBlock = false }
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action)
        captureParityPrompt(value)
        if String(decoding: action, as: UTF8.self).contains("2026:10:27 12:34:56") { provenanceLeaked = true }
        let actionTag = try value.requiredString("tag"); tags.append(actionTag)
        if shouldBlock {
            shouldBlock = false; isBlocked = true
            await withCheckedContinuation { continuation = $0 }
        }
        let tag = actionTag == "write_image_ddl" ? "image_ddl_written" : "image_ddl_reviewed"
        return ExactJSON.object(["tag": .string(tag), "identity": value["identity"],
            "response": .string(#"{"ddl":"赤い円を1個置く。"}"#), "elapsed_ms": .string("1")]).data
    }
}
