import CoreGraphics
import Foundation
import ImageIO
import InkuHost
import InkuPersistence
import InkuCore
import XCTest
@testable import InkuExport

final class ExportBoundaryTests: XCTestCase, @unchecked Sendable {
    private let layered = #"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><rect id="background" width="64" height="64" fill="white"/><g id="layer_1"><rect x="0" y="0" width="32" height="64" fill="red"/><rect x="32" y="0" width="32" height="64" fill="blue"/></g></svg>"#
    private func source(_ svg: String? = nil, id: String = "one") -> ExportSource {
        ExportSource(work: SavedWork(id: id, at: 1, input: "a drawing", score: "{}", svg: svg ?? layered))
    }

    // Failure: custom Y=12000 is silently capped/rejected by the display raster's 8192 limit.
    func testTallExportUsesRequestedHeightAndKeepsBothTileEdges() throws {
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="12000" viewBox="0 0 8 12000"><rect width="8" height="12000" fill="red"/><rect x="0" y="11999" width="8" height="1" fill="blue"/></svg>"#
        let image = try ExportRaster.image(svg: svg, height: 12000)
        XCTAssertEqual(image.width, 8); XCTAssertEqual(image.height, 12000)
        let bytes = try XCTUnwrap(image.dataProvider?.data) as Data
        XCTAssertEqual(Array(bytes.prefix(4)), [255, 0, 0, 255])
        XCTAssertEqual(Array(bytes.suffix(4)), [0, 0, 255, 255])
        XCTAssertThrowsError(try ExportRaster.dimensions(svg: layered, height: 12001))
    }

    // Failure: an odd custom height rounds its half-pixel width differently from the core and crops an animation canvas.
    func testCustomOddHeightUsesCoreAspectRounding() throws {
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2" viewBox="0 0 3 2"><rect width="3" height="2" fill="red"/></svg>"#
        let dimensions = try ExportRaster.dimensions(svg: svg, height: 67)
        let image = try ExportRaster.image(svg: svg, height: 67)
        XCTAssertEqual(dimensions.0, 101); XCTAssertEqual(dimensions.0, image.width)
    }

    func testLineAnimationOrderMatchesServer() {
        XCTAssertEqual(AnimationEncoder.order(frameCount: 4, replay: "restart"), [3, 0, 1, 2, 3])
        XCTAssertEqual(AnimationEncoder.order(frameCount: 4, replay: "once"), [3, 0, 1, 2, 3])
        XCTAssertEqual(AnimationEncoder.order(frameCount: 4, replay: "reverse"), [3, 0, 1, 2, 3, 2, 1, 0])
    }

    // Failure: an iPhone animation over 150 million total pixels is not refused (jetsam), or the macOS 600 million limit changes.
    func testAnimationPixelBudgetIsLowerOnIOSAndUnchangedOnMac() throws {
        XCTAssertEqual(ExportService.animationPixelLimit(isIOS: true), 150_000_000)
        XCTAssertEqual(ExportService.animationPixelLimit(isIOS: false), 600_000_000)
        XCTAssertEqual(ExportService.maximumAnimationPixels, ExportService.animationPixelLimit(isIOS: ExportService.isIOSBuild))
        let ios = ExportService.animationPixelLimit(isIOS: true), mac = ExportService.animationPixelLimit(isIOS: false)
        // 20 frames of 10 million pixels = 200 million: over the iPhone budget, inside the Mac budget.
        XCTAssertThrowsError(try AnimationEncoder.checkPixelBudget(width: 4000, height: 2500, count: 20, limit: ios)) { error in
            XCTAssertEqual((error as? ExportFailure)?.message, "この解像度とフレーム数はアニメーションの上限（1億5000万画素）を超えます。")
        }
        XCTAssertNoThrow(try AnimationEncoder.checkPixelBudget(width: 4000, height: 2500, count: 20, limit: mac))
        XCTAssertNoThrow(try AnimationEncoder.checkPixelBudget(width: 4000, height: 2500, count: 15, limit: ios))
        XCTAssertThrowsError(try AnimationEncoder.checkPixelBudget(width: 4000, height: 2500, count: 61, limit: mac)) { error in
            XCTAssertEqual((error as? ExportFailure)?.message, "この解像度とフレーム数はアニメーションの上限（6億画素）を超えます。")
        }
    }

    // Failure: the frame count given to the core differs from Server `_layer_max_frames` (canvas width rounded down,
    // height up; F + 1 encoded frames, 2F on reverse; at least 1), or an unreadable canvas still sends one.
    func testLayerMaxFramesFollowsServer() throws {
        let request = try ExactJSON(data: Data(#"{"options":{"canvas":{"width":1600.9,"height":899.1}}}"#.utf8))
        let mac = ExportService.animationPixelLimit(isIOS: false), ios = ExportService.animationPixelLimit(isIOS: true)
        // 1080 × 1600 ÷ 900 = 1920 wide; 600 million ÷ (1920 × 1080) = 289 encoded frames.
        XCTAssertEqual(AnimationEncoder.layerMaxFrames(request: request, height: 1080, replay: "restart", limit: mac), 288)
        XCTAssertEqual(AnimationEncoder.layerMaxFrames(request: request, height: 1080, replay: "reverse", limit: mac), 144)
        XCTAssertEqual(AnimationEncoder.layerMaxFrames(request: request, height: 1080, replay: "once", limit: ios), 71)
        XCTAssertEqual(AnimationEncoder.layerMaxFrames(request: request, height: 12000, replay: "restart", limit: ios), 1)
        for unreadable in [#"{}"#, #"{"options":{"canvas":{"width":"wide","height":900}}}"#, #"{"options":{"canvas":{"width":0.5,"height":900}}}"#] {
            XCTAssertNil(AnimationEncoder.layerMaxFrames(request: try ExactJSON(data: Data(unreadable.utf8)), height: 1080, replay: "restart", limit: mac))
        }
    }

    // Failure: the core's refusal before drawing shows its code instead of the pixel limit the check after drawing gives.
    func testTooManyFramesRefusalGivesThePixelLimit() throws {
        let response = try ExactJSON(data: Data(#"{"error":"too_many_frames","message":"the animation has 9 frames, more than max_frames 3"}"#.utf8))
        XCTAssertThrowsError(try AnimationEncoder.checkCoreResponse(response, workID: "work", limit: ExportService.animationPixelLimit(isIOS: true))) { error in
            XCTAssertEqual((error as? ExportFailure)?.message, "この解像度とフレーム数はアニメーションの上限（1億5000万画素）を超えます。")
            XCTAssertNil((error as? ExportFailure)?.detail)
        }
        XCTAssertThrowsError(try AnimationEncoder.checkCoreResponse(response, workID: "work", limit: ExportService.animationPixelLimit(isIOS: false))) { error in
            XCTAssertEqual((error as? ExportFailure)?.message, "この解像度とフレーム数はアニメーションの上限（6億画素）を超えます。")
        }
    }

    func testLineAnimationRefusalPreservesCodeAndReason() throws {
        let response = try ExactJSON(data: Data(#"{"error":"render_refused","message":"render identity mismatch: ResolvedCatalog"}"#.utf8))
        XCTAssertThrowsError(try AnimationEncoder.checkCoreResponse(response, workID: "work")) { error in
            guard let failure = error as? ExportFailure else { return XCTFail("Expected ExportFailure") }
            XCTAssertEqual(failure.message, "render_refused")
            XCTAssertEqual(failure.detail, "render identity mismatch: ResolvedCatalog")
            XCTAssertEqual(failure.displayMessage(language: "ja"), "この作品は描いた時の設定と指示書の設定が食い違っているため、行ごとのアニメーションを作れません。\nrender identity mismatch: ResolvedCatalog")
            XCTAssertTrue(failure.displayMessage(language: "en").hasSuffix("\nrender identity mismatch: ResolvedCatalog"))
            XCTAssertEqual(ExportFailure("other", detail: "reason").displayMessage(language: "en"), "other\nreason")
        }
    }

    func testBundledFontPaintsTextInRaster() throws {
        let font = try XCTUnwrap(AnimationEncoder.fontURL)
        let fonts = try InkuCore.prepareRasterFonts([font.path])
        let svg = #"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><text x="10" y="70" font-family="Noto Serif JP" font-size="60">花</text></svg>"#
        let image = try ExportRaster.image(scene: fonts.prepareSVG(svg), height: 100)
        let pixels = try XCTUnwrap(image.dataProvider?.data) as Data
        XCTAssertTrue(pixels.contains { $0 != 0 })
    }

    // Failure: multi-work GIF omits transitions or applies the next work's canvas to all frames.
    func testMultiWorkGIFCarriesTransitionFramesOnFirstCanvas() throws {
        var options = ExportOptions(); options.format = .gif; options.pixelHeight = 64; options.transition = "crossfade"
        let blue = #"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="64" viewBox="0 0 128 64"><rect width="128" height="64" fill="blue"/></svg>"#
        let data = try ExportService.render(sources: [source(), source(blue, id: "two")], options: options)[0].data
        let decoder = try XCTUnwrap(CGImageSourceCreateWithData(data as CFData, nil))
        XCTAssertEqual(CGImageSourceGetCount(decoder), 8)
        let last = try XCTUnwrap(CGImageSourceCreateImageAtIndex(decoder, 7, nil))
        XCTAssertEqual(last.width, 64); XCTAssertEqual(last.height, 64)
        options.pixelHeight = 12000
        XCTAssertThrowsError(try ExportService.render(sources: [source(), source(blue, id: "two"), source(id: "three")], options: options))
    }

    // Failure: Display SVG omits the saved description even though canonical SVG must remain unchanged.
    func testDisplaySVGUsesSavedDescriptionAndKeepsCanonicalIdentity() throws {
        let canonical = #"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><desc>original SVG note</desc><rect width="64" height="64" fill="red"/></svg>"#
        let description = "保存した & < > \" ' 説明\n二行目"
        let work = SavedWork(id: "saved-display", at: 42, input: "saved fallback\nsecond line", score: "{}", svg: canonical,
                             sourceText: description, renderEngineVersion: "saved-engine", renderHash: "saved-render-hash",
                             lineageNodeID: "saved-node")
        let saved = ExportSource(work: work)
        var options = ExportOptions(); options.format = .svg

        func display(_ source: ExportSource) throws -> (ExportArtifact, DisplaySVGDescriptionDecoder) {
            let artifact = try XCTUnwrap(ExportService.render(sources: [source], options: options).first)
            let decoded = DisplaySVGDescriptionDecoder()
            let parser = XMLParser(data: artifact.data)
            parser.shouldResolveExternalEntities = false
            parser.delegate = decoded
            XCTAssertTrue(parser.parse(), parser.parserError?.localizedDescription ?? "Display SVG did not parse")
            return (artifact, decoded)
        }

        let expectedDisplay = "<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"64\"><desc>保存した &amp; &lt; &gt; \" ' 説明\n二行目</desc><rect width=\"64\" height=\"64\" fill=\"red\"/></svg>"
        let expectedStamped = expectedDisplay.replacingOccurrences(of: "</svg>", with: #"<metadata id="inku_watermark">{"digest":"3ab6564ba534411daa7487a11c59588fd5fa7525cb611604f7e2baceb8e7c0e8","generator":"inku","render_hash":"saved-render-hash","v":1}</metadata></svg>"#)
        let (artifact, decoded) = try display(saved)
        XCTAssertEqual(decoded.descriptions, [description])
        XCTAssertEqual(decoded.rootChildren, ["desc", "rect", "metadata"])
        XCTAssertEqual(artifact.data, Data(expectedStamped.utf8))
        XCTAssertEqual(try WatermarkCore.read(svg: String(decoding: artifact.data, as: UTF8.self))["valid"].bool, true)
        XCTAssertEqual(artifact.name, "inku-saved-display.svg")
        XCTAssertEqual(saved.work, work)
        XCTAssertEqual(try saved.svg(profile: "canonical"), canonical)
        options.watermark.enabled = false
        let (plain, plainDecoded) = try display(saved)
        XCTAssertEqual(plainDecoded.descriptions, [description])
        XCTAssertEqual(plainDecoded.rootChildren, ["desc", "rect"])
        XCTAssertEqual(plain.data, Data(expectedDisplay.utf8))
        XCTAssertEqual(try WatermarkCore.read(svg: String(decoding: plain.data, as: UTF8.self))["found"].bool, false)
        options.svgProfile = "canonical"
        XCTAssertEqual(try ExportService.render(sources: [saved], options: options)[0].data, Data(canonical.utf8))
        options.watermark.enabled = true
        let stampedCanonical = try ExportService.render(sources: [saved], options: options)[0].data
        XCTAssertNotEqual(stampedCanonical, Data(canonical.utf8))
        XCTAssertEqual(try WatermarkCore.read(svg: String(decoding: stampedCanonical, as: UTF8.self))["valid"].bool, true)
        XCTAssertEqual(saved.work, work)

        options.svgProfile = "display"; options.watermark.enabled = false
        var fallback = work; fallback.sourceText = nil
        XCTAssertEqual(try display(ExportSource(work: fallback)).1.descriptions, [work.input])
        var empty = work; empty.sourceText = ""
        XCTAssertEqual(try display(ExportSource(work: empty)).0.data, Data(canonical.utf8))
    }

    func testDisplayDescriptionFollowsServerFirstMatchAndCleaning() throws {
        var work = source().work
        work.sourceText = " \u{0} A & < > \" ' \u{b}B \n"
        work.svg = "<SVG><g><DESC lang=\"en\">old\nfirst</DESC><desc>second</desc></g></SVG>"
        XCTAssertEqual(try ExportSource(work: work).svg(profile: "display"),
                       "<SVG><g><desc>A &amp; &lt; &gt; \" ' B</desc><desc>second</desc></g></SVG>")
        work.svg = "<SVG width=\"1\"><rect/></SVG>"
        XCTAssertEqual(try ExportSource(work: work).svg(profile: "display"),
                       "<SVG width=\"1\"><desc>A &amp; &lt; &gt; \" ' B</desc><rect/></SVG>")
        work.sourceText = "\u{0}\u{fffe} \n"
        XCTAssertEqual(try ExportSource(work: work).svg(profile: "display"), work.svg)
    }

    // Failure: the DDL envelope loses aliases, includes unused plugins, or rounds a u64 definition value.
    func testDDLExportRetainsOnlyNamedDefinitionsWithoutRounding() throws {
        let definition = try ExactJSON(data: Data(#"{"schema":"inku.macro-definition.v2","namespace":"Nature","id":"leaves","names":{"ja":["葉"],"en":["foliage"]},"kind":"scene","version":"1.0.0","parameters":{},"components":{},"body":[]}"#.utf8))
        let unused = try ExactJSON(data: Data(#"{"schema":"inku.macro-definition.v2","namespace":"Nature","id":"unused","names":{"ja":["未使用"],"en":["unused"]},"kind":"scene","version":"1.0.0","parameters":{},"components":{},"body":[]}"#.utf8))
        var work = source().work; work.ddl = "{foliage} 18446744073709551615"; work.instructionLangResolved = "en"
        let originalSVG = work.svg
        let lock: ExactJSON = .object(["qualified_name": .string("Nature.leaves"), "version": .string("1.0.0")])
        let exported = try ExactJSON(data: ExportService.ddl(ExportSource(work: work, pluginDefinitions: [definition, unused, definition], pluginSummaries: ["saved definition"], pluginLocks: [lock])))
        XCTAssertEqual(exported["schema"].string, "inku.ddl-export.v2")
        XCTAssertEqual(exported["saijiki"].string, "inku.saijiki.v5")
        XCTAssertEqual(exported["ddl"].string, work.ddl)
        let plugins = try XCTUnwrap(exported["plugins"].array)
        XCTAssertEqual(plugins.count, 1)
        XCTAssertEqual(plugins[0]["definition"], definition)
        XCTAssertEqual(plugins[0]["note"].string, "saved definition")
        var options = ExportOptions(); options.format = .svg; options.svgProfile = "canonical"
        options.watermark.enabled = false
        XCTAssertEqual(try ExportService.render(sources: [ExportSource(work: work)], options: options)[0].data, Data(originalSVG.utf8))
        options.watermark.enabled = true
        let stamped = try ExportService.render(sources: [ExportSource(work: work)], options: options)[0].data
        XCTAssertNotEqual(stamped, Data(originalSVG.utf8))
        XCTAssertEqual(try WatermarkCore.read(svg: String(decoding: stamped, as: UTF8.self))["valid"].bool, true)
        XCTAssertEqual(work.svg, originalSVG)
        options.svgProfile = "compat"
        XCTAssertThrowsError(try ExportService.render(sources: [ExportSource(work: work)], options: options))
    }

    // Failure: AI sheets drop trailing selections or omit the full description-to-badge mapping.
    func testAISheetPaginationNotesAndBundledCardFont() throws {
        let sources = (1...13).map { number in
            var work = source(id: String(number)).work
            work.sourceText = "作品\(number)の説明\n省略しない二行目"
            return ExportSource(work: work)
        }
        var options = ExportOptions(); options.format = .aiSheet
        let artifacts = try ExportService.render(sources: sources, options: options)
        XCTAssertEqual(artifacts.count, 3)
        let first = try XCTUnwrap(CGImageSourceCreateWithData(artifacts[0].data as CFData, nil))
        let image = try XCTUnwrap(CGImageSourceCreateImageAtIndex(first, 0, nil))
        XCTAssertEqual(max(image.width, image.height), 1568)
        let notes = String(decoding: artifacts[2].data, as: UTF8.self)
        XCTAssertTrue(notes.contains("sheet: inku-ai-sheet-2.png (No.13)"))
        XCTAssertTrue(notes.contains("## No.13\ndescription:\n```\n作品13の説明\n省略しない二行目\n```"))
        options.format = .shareCard; options.pixelHeight = 300
        let card = try ExportService.render(sources: [sources[0]], options: options)
        let decoder = try XCTUnwrap(CGImageSourceCreateWithData(card[0].data as CFData, nil))
        let cardImage = try XCTUnwrap(CGImageSourceCreateImageAtIndex(decoder, 0, nil))
        XCTAssertGreaterThan(cardImage.width, 0); XCTAssertEqual(cardImage.height, 300)
    }

    // Failure: a broken SVG gets written because emit no longer checks it on its own.
    func testBrokenSVGIsRefusedBeforeAnythingIsEmitted() {
        let broken = source("<svg", id: "broken")
        let options = ExportOptions()
        var received: [String] = []
        XCTAssertThrowsError(try ExportService.validate(sources: [source(), broken], options: options))
        XCTAssertThrowsError(try ExportService.emit(sources: [source(), broken], options: options) { received.append($0.name) })
        XCTAssertTrue(received.isEmpty)
        // After the caller's own validation the good works are still written.
        let good = [source(id: "g1"), source(id: "g2")]
        XCTAssertNoThrow(try ExportService.validate(sources: good, options: options))
        XCTAssertNoThrow(try ExportService.emit(sources: good, options: options, validated: true) { received.append($0.name) })
        XCTAssertEqual(received.count, 2)
    }
}

private final class DisplaySVGDescriptionDecoder: NSObject, XMLParserDelegate {
    var descriptions: [String] = []
    var rootChildren: [String] = []
    private var depth = 0
    private var descriptionIndex: Int?

    func parser(_ parser: XMLParser, didStartElement elementName: String, namespaceURI: String?, qualifiedName qName: String?, attributes attributeDict: [String: String]) {
        if depth == 1 {
            rootChildren.append(elementName)
            if elementName == "desc" {
                descriptionIndex = descriptions.count
                descriptions.append("")
            }
        }
        depth += 1
    }

    func parser(_ parser: XMLParser, foundCharacters string: String) {
        if let descriptionIndex { descriptions[descriptionIndex] += string }
    }

    func parser(_ parser: XMLParser, didEndElement elementName: String, namespaceURI: String?, qualifiedName qName: String?) {
        if depth == 2, elementName == "desc" { descriptionIndex = nil }
        depth -= 1
    }

}
