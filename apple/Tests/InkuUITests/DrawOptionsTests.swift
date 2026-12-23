import Foundation
import CoreGraphics
import ImageIO
import InkuHost
import InkuPersistence
import UniformTypeIdentifiers
import SwiftUI
import XCTest
@testable import InkuUI

@MainActor final class DrawOptionsTests: XCTestCase {
    func testLegacyModelReferenceSplitsOnlyAtAKnownProvider() throws {
        let ollama = ProviderSettings(id: "ollama", baseURL: URL(string: "http://localhost:11434/v1")!, requiresAPIKey: false,
                                      models: [ProviderModelSettings(id: "gpt-oss:20b")])
        func legacy(_ reference: String) throws -> [String: Any] {
            var settings = HostSettings(providers: [ollama])
            settings.models.stage1Model = reference
            return try DrawOptionsCore.legacySettings(settings, preferences: DisplayPreferences())
        }
        let bare = try legacy("gpt-oss:20b")
        XCTAssertNil(bare["stage1_provider"])
        XCTAssertNil(bare["stage1_model"])
        let qualified = try legacy("ollama:gpt-oss:20b")
        XCTAssertEqual(qualified["stage1_provider"] as? String, "ollama")
        XCTAssertEqual(qualified["stage1_model"] as? String, "gpt-oss:20b")
        let empty = try legacy("openai:")
        XCTAssertNil(empty["stage1_provider"])
    }

    func testDrawingDefaultsFileFailureAndRetry() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let display = DisplaySettings()
        display.connect(directory: directory)
        let file = directory.appendingPathComponent("interface.json")
        try FileManager.default.createDirectory(at: file, withIntermediateDirectories: false)
        try Data().write(to: file.appendingPathComponent("blocker"))

        var defaults = DrawOptionsCore.release
        defaults["describe"]?.sketch = "off"
        defaults["describe"]?.placement = "numbers"
        display.saveDrawDefaults(defaults)
        for _ in 0..<200 where !display.drawDefaultsSaveFailed {
            try await Task.sleep(for: .milliseconds(5))
        }
        XCTAssertTrue(display.drawDefaultsSaveFailed)
        XCTAssertEqual(display.preferences.drawDefaults, defaults)

        try FileManager.default.removeItem(at: file)
        display.saveDrawDefaults(defaults)
        for _ in 0..<200 where display.drawDefaultsSaveFailed {
            try await Task.sleep(for: .milliseconds(5))
        }
        XCTAssertFalse(display.drawDefaultsSaveFailed)
        let persisted = try DisplayPreferences.decodeInterfaceFile(Data(contentsOf: file))
        XCTAssertEqual(persisted.drawDefaults, defaults)
    }

    func testUpperPanelUsesContentHeightAndReservesTheWorkRecord() {
        let roomy = CreationPanelSizing.heights(content: 320, available: 900, action: 60, footer: 20)
        XCTAssertEqual(roomy.upper, 320)
        XCTAssertTrue(roomy.lower.isFinite)
        XCTAssertEqual(roomy.lower, 900 - 60 - 20 - roomy.upper)
        let constrained = CreationPanelSizing.heights(content: 900, available: 500, action: 60, footer: 20)
        XCTAssertEqual(constrained.upper, 210)
        XCTAssertEqual(constrained.lower, 210)
        let upperViewport = CreationPanelSizing.viewportSize(proposal: ProposedViewSize(width: 420, height: constrained.upper),
                                                            natural: CGSize(width: 420, height: 900))
        XCTAssertTrue(upperViewport.height.isFinite)
        XCTAssertLessThan(upperViewport.height, 900)
        XCTAssertEqual(upperViewport.height, constrained.upper)
        let unbounded = CreationPanelSizing.viewportSize(proposal: ProposedViewSize(width: 420, height: .infinity),
                                                        natural: CGSize(width: 420, height: 900))
        XCTAssertEqual(unbounded.height, 900)
        XCTAssertEqual(CreationPanelSizing.heights(content: 0, available: 900, action: 60, footer: 20).upper, 120)
        XCTAssertEqual(CreationPanelSizing.heights(content: 900, available: 0, action: 60, footer: 20).upper, 0)
        XCTAssertEqual(CreationPanelSizing.heights(content: .infinity, available: 500, action: 60, footer: 20).upper, 210)
        XCTAssertEqual(CreationPanelSizing.heights(content: 900, available: 240, action: 60, footer: 20).upper, 120)
        XCTAssertEqual(CreationPanelSizing.heights(content: 900, available: 180, action: 60, footer: 20).upper, 100)
    }

    func testImageFolderSummaryFormatsCountsInBothLanguages() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        XCTAssertEqual(CreationView.imageFolderSummary(display: display, folder: "/tmp/photos", total: 12, completed: 3),
                       "photos：12 枚（描き終えた 3 枚）")
        display.preferences.language = "en"
        XCTAssertEqual(CreationView.imageFolderSummary(display: display, folder: "/tmp/photos", total: 12, completed: 3),
                       "photos: 12 pictures (3 painted)")
    }

    func testEmptyVisionReferenceIsNotReportedUnavailable() {
        let settings = HostSettings()
        XCTAssertFalse(CreationView.imageVisionUnavailable(reference: "", settings: settings))
        XCTAssertFalse(CreationView.imageVisionUnavailable(reference: "missing:model", settings: nil))
        XCTAssertTrue(CreationView.imageVisionUnavailable(reference: "missing:model", settings: settings))
    }

    func testADrawingDefaultSavedWithoutProcessWordsIsKeptAndReadsOff() throws {
        let saved = Data(#"{"route":"stages","sketch":"on","composition":"on","wild":"on","catalog":{"id":"ink","mode":"fixed"},"canvas_aspect":"a4","models":{"stage1":"openai:a","stage2":"openai:a"}}"#.utf8)
        let options = try JSONDecoder().decode(DrawOptions.self, from: saved)
        XCTAssertEqual(options.kotei, "off")
        XCTAssertEqual(options.placement, "words")
        XCTAssertEqual(options.route, "stages")
        XCTAssertEqual(options.wild, "on")
        XCTAssertEqual(options.catalog.id, "ink")
        let object = try XCTUnwrap(DrawOptionsCore.object(options) as? [String: Any])
        XCTAssertEqual(object["kotei"] as? String, "off")
    }
    /// I-730: a requested automatic choice whose run fell back to the default is marked from the saved context's
    /// resolved mode; nothing else is, and opening the work does not carry the mark.
    func testAnAutomaticCatalogChoiceThatFellBackIsMarked() throws {
        var work = SavedWork(id: "work", at: 1, input: "test", score: "{}", svg: "<svg/>")
        work.catalogMode = "auto"; work.catalogID = "default"
        let configuration = Data(#"{"compiler":{"host":{"catalog_mode":"auto_fallback_default","resolved_catalog_id":"default"}}}"#.utf8)
        let mode = DrawOptionsCore.resolvedCatalogMode(configuration: configuration)
        XCTAssertEqual(mode, "auto_fallback_default")
        for isImage in [false, true] {
            let marked = try DrawOptionsCore.recorded(work, isImage: isImage, resolvedCatalogMode: mode)
            XCTAssertTrue(DrawOptionsCore.catalogFellBack(marked))
            let tab = isImage ? "image" : "describe"
            let selected = try DrawOptionsCore.forRecorded(marked, tab: tab, defaults: DrawOptionsCore.release)
            XCTAssertEqual(selected.catalog.mode, "auto")
        }
        XCTAssertFalse(DrawOptionsCore.catalogFellBack(try DrawOptionsCore.recorded(work, isImage: false)))
        XCTAssertFalse(DrawOptionsCore.catalogFellBack(try DrawOptionsCore.recorded(work, isImage: false, resolvedCatalogMode: "auto_selected")))
        work.catalogMode = "fixed"
        XCTAssertFalse(DrawOptionsCore.catalogFellBack(try DrawOptionsCore.recorded(work, isImage: false, resolvedCatalogMode: mode)))
        XCTAssertNil(DrawOptionsCore.resolvedCatalogMode(configuration: Data("{}".utf8)))
        // The work information's row is the author's sample: the name, then why, without the strip's mode.
        XCTAssertEqual(CreationWorkInfoView.catalogFallbackRecord(name: "inku Default", note: "記述からの自動選択に失敗し、既定にした"),
                       "inku Default — 記述からの自動選択に失敗し、既定にした")
    }
    /// P9 (2026-12-06): a work's process-words record is shown with the work, and opening it keeps the tab's default.
    func testRecordedProcessWordsAreShownAndOpeningKeepsTheDefault() throws {
        var work = SavedWork(id: "work", at: 1, input: "test", score: "{}", svg: "<svg/>")
        work.drawRoute = "read_and_draw"; work.koteiRequested = "1"
        let recorded = try DrawOptionsCore.recorded(work, isImage: false)
        XCTAssertEqual(recorded["kotei"] as? String, "on")
        let selected = try DrawOptionsCore.forRecorded(recorded, tab: "describe", defaults: DrawOptionsCore.release)
        XCTAssertEqual(selected.kotei, DrawOptionsCore.release["describe"]?.kotei)
        XCTAssertEqual(selected.kotei, "off")
        var defaults = DrawOptionsCore.release
        defaults["describe"]?.kotei = "on"
        work.koteiRequested = nil
        let unrecorded = try DrawOptionsCore.recorded(work, isImage: false)
        XCTAssertTrue(unrecorded["kotei"] is NSNull)
        XCTAssertEqual(try DrawOptionsCore.forRecorded(unrecorded, tab: "describe", defaults: defaults).kotei, "on")
        XCTAssertTrue(AppModel.koteiRecorded(work.with(kotei: "1")))
        XCTAssertFalse(AppModel.koteiRecorded(work.with(kotei: "0")))
        XCTAssertFalse(AppModel.koteiRecorded(nil))
    }
    func testPositionNotationIsOnlyARecordedFactForInWords() throws {
        var work = SavedWork(id: "test", at: 1, input: "test data", score: "{}", svg: "<svg/>")
        work.drawRoute = "read_and_draw"
        for value in ["words", "numbers"] {
            work.positionNotation = value
            let record = try DrawOptionsCore.recorded(work, isImage: false)
            XCTAssertEqual(record["placement"] as? String, value)
            var defaults = DrawOptionsCore.release
            defaults["describe"]?.placement = value == "words" ? "numbers" : "words"
            XCTAssertEqual(try DrawOptionsCore.forRecorded(record, tab: "describe", defaults: defaults).placement,
                           defaults["describe"]?.placement)
            XCTAssertTrue(try DrawOptionsCore.recorded(work, isImage: true)["placement"] is NSNull)
        }
        work.positionNotation = "unknown"
        XCTAssertTrue(try DrawOptionsCore.recorded(work, isImage: false)["placement"] is NSNull)
        work.drawRoute = "stages"
        work.positionNotation = "words"
        XCTAssertTrue(try DrawOptionsCore.recorded(work, isImage: false)["placement"] is NSNull)
        for tab in ["image", "batch_image"] {
            XCTAssertFalse(DrawDefaultsSettingsView.optionKeys(tab: tab).contains("placement"))
        }
    }

    func testPositionNotationChangesImmediatelyAndBatchKeepsStartValue() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = AppModel(databaseURL: folder.appendingPathComponent("test.sqlite"))
        await app.initialize()
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "https://fixture.invalid")!,
                                       requiresAPIKey: false, models: [.init(id: "writer", purposes: ["llm"])])
        try await app.updateHostSettings(HostSettings(providers: [service],
            models: .init(stage1Model: "fixture:writer", stage2Model: "fixture:writer")))
        var defaults = app.drawDefaults
        XCTAssertEqual(defaults["describe"]?.placement, "words")
        defaults["describe"]?.placement = "numbers"
        defaults["batch_text"]?.placement = "words"
        try app.saveDrawDefaults(defaults)
        app.activeDrawTab = "describe"
        try await app.selectSharedDrawingModel("fixture:writer")
        app.drawRoute = "read_and_draw"
        let child = try app.requestForCurrentInput(inputMode: "description", description: "test data",
            parentWorkID: "other", derivationKind: "description_edit")
        XCTAssertEqual(try ExactJSON(data: child.configuration)["description_ddl"]["placement"].string, "numbers")
        app.drawRoute = "stages"
        let plan = try app.requestForCurrentInput(inputMode: "description", description: "test data")
        XCTAssertNil(try ExactJSON(data: plan.configuration)["description_ddl"]["placement"].string)
        let direct = try app.requestForCurrentInput(inputMode: "ddl", source: "test data")
        XCTAssertNil(try ExactJSON(data: direct.configuration)["description_ddl"]["placement"].string)
        app.activeDrawTab = "batch_text"
        try await app.selectSharedDrawingModel("fixture:writer")
        app.drawRoute = "read_and_draw"
        let rows = try await app.makeBatchRows([(1, "test data"), (2, "test data")], sketchMode: "off", batchRunID: "test")
        defaults["batch_text"]?.placement = "numbers"
        try app.saveDrawDefaults(defaults)
        XCTAssertEqual(app.drawSelections["batch_text"]?.placement, "numbers")
        let restored = try JSONDecoder().decode([BatchRow].self, from: JSONEncoder().encode(rows))
        XCTAssertEqual(try restored.map { try $0.request.savedPositionNotation() }, ["words", "words"])
        var explicit = try XCTUnwrap(restored.first)
        try explicit.restorePositionNotation()
        XCTAssertEqual(explicit.request.configuration, restored.first?.request.configuration)
        var old = explicit
        old.request.configuration = Data(#"{"description_ddl":{"review":true}}"#.utf8)
        var stages = old
        stages.request.drawRoute = "stages"
        try stages.restorePositionNotation()
        XCTAssertEqual(stages.request.configuration, old.request.configuration)
        try old.restorePositionNotation()
        let writer = try ExactJSON(data: old.request.configuration)["description_ddl"]
        XCTAssertEqual(writer["placement"].string, "numbers")
        XCTAssertEqual(writer["review"].bool, true)
    }

    func testRecordedWildKeepsDefault() throws {
        var defaults = DrawOptionsCore.release
        defaults["describe"]?.wild = "off"
        let options = try DrawOptionsCore.forRecorded(["wild": true], tab: "describe", defaults: defaults)
        XCTAssertEqual(options.wild, "off")
    }
    func testUnrecordedWorkOpensAndRefinementUsesSelectedModel() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-unrecorded-selection-\(UUID())")
        defer { try? FileManager.default.removeItem(at: folder) }
        let app = AppModel(databaseURL: folder.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let service = ProviderSettings(id: "choice", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
            models: [.init(id: "default"), .init(id: "chosen")])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "choice:default", stage2Model: "choice:default")))
        try await app.selectSharedDrawingModel("choice:chosen")
        let source = "place one red circle at horizontal 0.5, vertical 0.5."
        let drawn = await app.drawNewDDL(source)
        XCTAssertTrue(drawn)
        XCTAssertEqual(app.nextDrawingModelReference, "choice:chosen")
        var work = try XCTUnwrap(app.selectedWork)
        work.stage1Model = nil; work.stage2Model = nil
        await app.selectWork(work)
        XCTAssertEqual(app.selectedWorkID, work.id)
        try await app.selectSharedDrawingModel("choice:chosen")
        let request = try app.requestForCurrentInput(inputMode: "ddl", source: source, parentWorkID: work.id, derivationKind: "ddl_edit")
        XCTAssertEqual(request.models.stage1Model, "choice:chosen")
        XCTAssertEqual(request.models.stage2Model, "choice:chosen")
    }
    func testImplicitClearsPreserveChoicesAndExplicitNewResets() async throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-clear-choice-\(UUID())")
        defer { try? FileManager.default.removeItem(at: directory) }
        let app = AppModel(databaseURL: directory.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let service = ProviderSettings(id: "choice", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
            models: [.init(id: "drawing"), .init(id: "saved"), .init(id: "vision", purposes: ["vision"])])
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "choice:saved", stage2Model: "choice:saved")))
        try? await app.selectSharedDrawingModel("choice:drawing")
        app.wild = true
        let ddlRequest = try app.requestForCurrentInput(inputMode: "ddl", source: "place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertEqual(ddlRequest.models.stage1Model, "choice:drawing")
        XCTAssertEqual(ddlRequest.models.stage2Model, "choice:drawing")
        XCTAssertEqual(try ExactJSON(data: ddlRequest.renderOptions)["wild"].bool, true)
        app.catalogID = try XCTUnwrap(app.catalogs.first { $0.id != "default" }?.id)
        app.canvasID = try XCTUnwrap(app.canvases.first { $0.id != "square" }?.id)
        let chosen = try XCTUnwrap(app.drawSelections["describe"])
        await app.clearPreview()
        XCTAssertEqual(app.drawSelections["describe"], chosen)
        try app.applyDDLImport(DDLPackageImport.parse(Data("place one red circle at horizontal 0.5, vertical 0.5.".utf8)))
        XCTAssertEqual(app.drawSelections["describe"], chosen)
        let drawn = await app.drawNewDDL("place one red circle at horizontal 0.5, vertical 0.5.")
        XCTAssertTrue(drawn)
        XCTAssertEqual(app.nextDrawingModelReference, "choice:drawing", "drawing must retain the author's selection")
        await app.clearPreview()
        XCTAssertEqual(app.drawSelections["describe"], chosen)
        app.activeDrawTab = "image"
        app.selectImageVisionModel("choice:vision"); app.catalogID = chosen.catalog.id; app.canvasID = chosen.canvasAspect
        let imageChoice = try XCTUnwrap(app.drawSelections["image"])
        let context = try XCTUnwrap(CGContext(data: nil, width: 20, height: 20, bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue))
        let png = NSMutableData()
        let destination = try XCTUnwrap(CGImageDestinationCreateWithData(png, UTType.png.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(destination, try XCTUnwrap(context.makeImage()), nil)
        XCTAssertTrue(CGImageDestinationFinalize(destination))
        app.setImageInput(try ImageInput.prepare(png as Data), fileName: "test.png")
        XCTAssertEqual(app.drawSelections["image"], imageChoice)
        let shown = SavedWork(id: "shown", at: 1, input: "test", score: "{}", svg: "<svg>shown</svg>")
        await app.selectWork(shown, adoptDrawOptions: false)
        app.setImageProvenanceFromUser("手書きの来歴")
        app.setImageInput(try ImageInput.prepare(png as Data), fileName: "other.png", automaticProvenance: "自動の来歴")
        XCTAssertEqual(app.selectedWorkID, shown.id)
        XCTAssertEqual(app.currentSVG, shown.svg)
        XCTAssertEqual(app.imageProvenance, "手書きの来歴")
        XCTAssertEqual(app.drawSelections["image"], imageChoice)
        app.newWork()
        XCTAssertEqual(app.drawSelections["image"], app.drawDefaults["image"])
    }

    func testLegacyVisionMigratesBeforeOldKeyIsRemoved() throws {
        let data = Data(#"{"visionModelReference":"old:vision"}"#.utf8)
        let decoded = try DisplayPreferences.decodeInterfaceFile(data)
        XCTAssertEqual(decoded.auxiliaryVisionModelReference, "old:vision")
        let beforeSave = decoded.forPersistence()
        XCTAssertNil(beforeSave.visionModelReference)
        XCTAssertEqual(beforeSave.legacyImageVisionModelReference, "old:vision")
        let reopened = try DisplayPreferences.decodeInterfaceFile(JSONEncoder().encode(beforeSave))
        XCTAssertEqual(reopened.legacyImageVisionModelReference, "old:vision")
        let already = try DisplayPreferences.decodeInterfaceFile(Data(#"{"visionModelReference":"old:vision","auxiliaryVisionModelReference":"new:vision"}"#.utf8))
        XCTAssertEqual(already.auxiliaryVisionModelReference, "new:vision")
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-vision-migration-\(UUID())")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appendingPathComponent("interface.json")
        try data.write(to: file)
        let display = DisplaySettings(); display.connect(directory: directory)
        display.preferences.drawDefaults = DrawOptionsCore.release
        // The persisted snapshot is exposed for a deterministic check of the key migration.
        let snapshot = display.preferences.forPersistence()
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(snapshot)) as? [String: Any])
        XCTAssertNil(object["visionModelReference"])
        XCTAssertEqual(object["auxiliaryVisionModelReference"] as? String, "old:vision")
    }
    func testCoreKeysReachStripRecordedSelectionSettingsAndReset() throws {
        let keys = Set(DrawOptionsCore.keys)
        // The process words are set in Settings and shown in the work's record,
        // not on the strip or the input panel (Web INPUT_PANEL_ORDER, P9 §2-3).
        XCTAssertEqual(Set(DrawOptionPresentation.keys(isImage: false)), keys.subtracting(["kotei"]))
        XCTAssertEqual(Set(DrawDefaultsSettingsView.optionKeys(tab: "describe")), keys)
        XCTAssertEqual(Set(DrawDefaultsSettingsView.optionKeys(tab: "batch_text")), keys)
        // A picture has no process words (Web TEXT_ONLY_OPTIONS).
        XCTAssertFalse(DrawDefaultsSettingsView.optionKeys(tab: "image").contains("kotei"))
        XCTAssertFalse(DrawDefaultsSettingsView.optionKeys(tab: "batch_image").contains("kotei"))
        var work = SavedWork(id: "work", at: 1, input: "test", score: "{}", svg: "<svg/>",
                             stage1Model: "nvidia:test", stage2Model: "nvidia:test", catalogID: "default",
                             renderCanvasAspectID: "square", renderWild: true)
        work.drawRoute = "stages"; work.sketchRequested = "1"; work.compositionRequested = "1"; work.catalogMode = "fixed"
        work.koteiRequested = "0"
        let recorded = try DrawOptionsCore.recorded(work, isImage: false)
        let selected = try DrawOptionsCore.forRecorded(recorded, tab: "describe", defaults: DrawOptionsCore.release)
        let selectedObject = try XCTUnwrap(DrawOptionsCore.object(selected) as? [String: Any])
        for key in keys {
            XCTAssertNotNil(recorded[key], "work record: \(key)")
            XCTAssertNotNil(selectedObject[key], "opening work: \(key)")
            XCTAssertEqual(recorded[key] is NSNull, key == "placement", "work record: \(key)")
        }
        let legacy = SavedWork(id: "legacy", at: 0, input: "test", score: "{}", svg: "<svg/>", renderWild: true)
        let legacyOptions = try DrawOptionsCore.recorded(legacy, isImage: false)
        XCTAssertTrue(legacyOptions["route"] is NSNull)
        XCTAssertTrue(legacyOptions["sketch"] is NSNull)
        XCTAssertTrue(legacyOptions["composition"] is NSNull)
        XCTAssertTrue(legacyOptions["placement"] is NSNull)
        XCTAssertTrue(legacyOptions["kotei"] is NSNull)
        XCTAssertEqual(legacyOptions["wild"] as? String, "on")
        let legacySelection = try DrawOptionsCore.forRecorded(legacyOptions, tab: "describe", defaults: DrawOptionsCore.release)
        XCTAssertEqual(legacySelection.route, DrawOptionsCore.release["describe"]?.route)
        XCTAssertEqual(legacySelection.sketch, "off")
        XCTAssertEqual(legacySelection.composition, "off")
        XCTAssertEqual(legacySelection.wild, DrawOptionsCore.release["describe"]?.wild)
        let app = AppModel()
        for tab in app.drawDefaults.keys {
            app.activeDrawTab = tab; app.drawRoute = "stages"; app.sketchMode = "off"
            app.descriptionComposition = true; app.wild = true; app.catalogID = "other"; app.canvasID = "a4"
            app.newWork()
            let reset = try XCTUnwrap(app.drawSelections[tab])
            let resetObject = try XCTUnwrap(DrawOptionsCore.object(reset) as? [String: Any])
            let defaultObject = try XCTUnwrap(DrawOptionsCore.object(app.drawDefaults[tab]!) as? [String: Any])
            for key in keys {
                XCTAssertEqual(try JSONSerialization.data(withJSONObject: ["value": resetObject[key]!], options: [.sortedKeys]),
                               try JSONSerialization.data(withJSONObject: ["value": defaultObject[key]!], options: [.sortedKeys]), "new work \(tab): \(key)")
            }
        }
        let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
        let web = try String(contentsOf: root.appendingPathComponent("web/src/lib/features/draw-options.ts"), encoding: .utf8)
        let line = try XCTUnwrap(web.split(separator: "\n").first { $0.contains("export const INPUT_PANEL_ORDER =") })
        let regex = try NSRegularExpression(pattern: "'([^']+)'")
        let text = String(line) as NSString
        let webOrder = regex.matches(in: String(line), range: NSRange(location: 0, length: text.length)).map { text.substring(with: $0.range(at: 1)) }
        XCTAssertEqual(DrawOptionPresentation.inputOrder, webOrder)
        let creation = try String(contentsOf: root.appendingPathComponent("apple/Sources/InkuUI/Views/CreationView.swift"), encoding: .utf8)
        let input = try XCTUnwrap(creation.components(separatedBy: "private var nextConditions: some View {").dropFirst().first?.components(separatedBy: "private var catalogSummary:").first)
        XCTAssertLessThan(try XCTUnwrap(input.range(of: "modelButton")?.lowerBound), try XCTUnwrap(input.range(of: "colorCatalogButton")?.lowerBound))
        XCTAssertLessThan(try XCTUnwrap(input.range(of: "colorCatalogButton")?.lowerBound), try XCTUnwrap(input.range(of: "DrawConditionsView")?.lowerBound))
        XCTAssertLessThan(try XCTUnwrap(input.range(of: "DrawingConditionsHeading")?.lowerBound), try XCTUnwrap(input.range(of: "modelButton")?.lowerBound))
        let steps = try String(contentsOf: root.appendingPathComponent("apple/Sources/InkuUI/Views/DrawConditionsView.swift"), encoding: .utf8)
        XCTAssertLessThan(try XCTUnwrap(steps.range(of: "routeButton(")?.lowerBound), try XCTUnwrap(steps.range(of: "DrawSwitchChip(title:")?.lowerBound))
        XCTAssertTrue(steps.contains("wild == true"))
    }
    func testCustomProvidersSurviveSavingAndReading() throws {
        let providers = ["custom-a", "custom-b", "custom-c"].map { id in
            ProviderSettings(id: id, baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                             models: [ProviderModelSettings(id: "model")])
        }
        let settings = HostSettings(providers: providers)
        let preferences = DisplayPreferences()
        var draft = try DrawOptionsCore.normalized(settings: settings, preferences: preferences, colorIDs: ["default"])
        draft["describe"]?.models.stage1 = "custom-a:model"
        draft["batch_text"]?.models.stage1 = "custom-b:model"
        draft["image"]?.models.vision = "custom-c:model"
        let saved = try DrawOptionsCore.update(draft, settings: settings, preferences: preferences, colorIDs: ["default"])
        var reopened = preferences
        reopened.drawDefaults = saved
        let decoded = try JSONDecoder().decode(DisplayPreferences.self, from: JSONEncoder().encode(reopened))
        let restored = try DrawOptionsCore.normalized(settings: settings, preferences: decoded, colorIDs: ["default"])
        XCTAssertEqual(restored["describe"]?.models.stage1, "custom-a:model")
        XCTAssertEqual(restored["batch_text"]?.models.stage1, "custom-b:model")
        XCTAssertEqual(restored["image"]?.models.vision, "custom-c:model")
    }
    func testLegacyDefaultsOnlyCarryModelAndCatalog() throws {
        var preferences = DisplayPreferences()
        preferences.nextCatalogID = "ink"; preferences.nextCatalogMode = "auto"
        preferences.visionModelReference = "custom-c:vision"
        let providers = ["custom-a", "custom-c"].map { ProviderSettings(id: $0, baseURL: URL(string: "http://localhost:1/v1")!) }
        let settings = HostSettings(providers: providers, models: ModelSelection(stage1Model: "custom-a:model"))
        let old = try DrawOptionsCore.normalized(settings: settings, preferences: preferences, colorIDs: ["default", "ink"])
        let fresh = try DrawOptionsCore.normalized(settings: HostSettings(), preferences: DisplayPreferences(), colorIDs: ["default", "ink"])
        XCTAssertEqual(old["describe"]?.models.stage1, "custom-a:model")
        XCTAssertEqual(old["batch_text"]?.models.stage1, "custom-a:model")
        XCTAssertEqual(old["image"]?.models.vision, "custom-c:vision")
        XCTAssertEqual(old["describe"]?.catalog.mode, "auto")
        XCTAssertEqual(old["describe"]?.canvasAspect, DrawOptionsCore.release["describe"]?.canvasAspect)
        XCTAssertEqual(old["describe"]?.wild, DrawOptionsCore.release["describe"]?.wild)
        XCTAssertEqual(fresh, DrawOptionsCore.release)
    }
}

private extension SavedWork {
    func with(kotei: String?) -> SavedWork { var work = self; work.koteiRequested = kotei; return work }
}
