import Foundation
import InkuCoreBindings

/// Immutable core-owned presentation pixels, shared with CoreGraphics without copying.
public struct RasterImage: Sendable {
    let image: InkuCoreBindings.DisplayImage
    public var width: UInt32 { image.width() }
    public var height: UInt32 { image.height() }
    public var stride: UInt32 { image.stride() }
    public var pixelFormat: String { image.pixelFormat() }
    public var byteCount: UInt64 { image.byteCount() }
    /// An explicit copy for pixel inspection; presentation uses the image's retained allocation.
    public var pixels: Data {
        guard let address = UnsafeRawPointer(bitPattern: UInt(image.pixelBufferAddress())) else { return Data() }
        return Data(bytes: address, count: Int(byteCount))
    }

    init(_ image: InkuCoreBindings.DisplayImage) { self.image = image }
}

public enum CoreFailure: Error, Sendable {
    case rasterRefused(code: String, message: String)
    /// Skia display does not take this work; show it with `PreparedSVG` and count the code.
    case displayUnsupported(code: String, message: String)
    case displayRefused(code: String, message: String)
    case internalInvariant
}

/// A validated core-owned synthesizer. Its PCM is interleaved little-endian f32 at 48 kHz.
public struct OnpuSynth: Sendable {
    private let synth: InkuCoreBindings.OnpuSynth

    public enum Refusal: Error, Sendable {
        case invalidOnpu(String)
    }

    fileprivate init(_ json: Data) throws {
        synth = try Self.lift { try InkuCoreBindings.OnpuSynth(onpuJson: json) }
    }

    fileprivate static func lift<Value>(_ body: () throws -> Value) throws -> Value {
        do { return try body() }
        catch InkuCoreBindings.CoreCallFailure.InvalidOnpu(let reason) { throw Refusal.invalidOnpu(reason) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public func render(frames: UInt32) -> Data { synth.render(frames: frames) }
    public func fade(inward: Bool, frames: UInt32) { synth.fade(kind: inward ? 0 : 1, frames: frames) }
    public var cyclePosition: Double { synth.cyclePosition() }
}

/// One immutable Rust-owned SVG scene. The last reference releases its tree.
public struct PreparedSVG: Sendable {
    private let scene: InkuCoreBindings.RasterScene
    fileprivate init(_ scene: InkuCoreBindings.RasterScene) { self.scene = scene }
    public var sourceByteCount: UInt64 { scene.sourceByteCount() }
    /// Cache admission weight, not an assertion about allocator bytes or RSS.
    public var cacheCostBytes: UInt64 { scene.cacheCostBytes() }
    public var intrinsicWidth: Double { scene.intrinsicWidth() }
    public var intrinsicHeight: Double { scene.intrinsicHeight() }

    public func rasterize(targetWidth: UInt32? = nil, targetHeight: UInt32? = nil) throws -> RasterImage {
        try lift { try scene.rasterizeImage(targetWidth: targetWidth, targetHeight: targetHeight) }
    }
    public func region(fullWidth: UInt32, fullHeight: UInt32, x: UInt32, y: UInt32, width: UInt32, height: UInt32) throws -> RasterImage {
        try lift { try scene.regionImage(fullWidth: fullWidth, fullHeight: fullHeight, x: x, y: y, width: width, height: height) }
    }
    private func lift(_ body: () throws -> InkuCoreBindings.DisplayImage) throws -> RasterImage {
        do { return RasterImage(try body()) }
        catch InkuCoreBindings.RasterFailure.Refused(let code, let message) { throw CoreFailure.rasterRefused(code: code, message: message) }
        catch InkuCoreBindings.RasterFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }
}

/// Reuses the explicitly supplied font database across animation frames.
public struct PreparedRasterFonts: Sendable {
    private let fonts: InkuCoreBindings.RasterFonts
    fileprivate init(_ fonts: InkuCoreBindings.RasterFonts) { self.fonts = fonts }
    public func prepareSVG(_ svg: String) throws -> PreparedSVG {
        do { return PreparedSVG(try fonts.prepareScene(svg: svg)) }
        catch InkuCoreBindings.RasterFailure.Refused(let code, let message) { throw CoreFailure.rasterRefused(code: code, message: message) }
        catch InkuCoreBindings.RasterFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }
}

/// A window on a canvas `fullWidth` × `fullHeight` pixels.
public struct DisplayRegion: Sendable, Equatable {
    public let fullWidth: UInt32
    public let fullHeight: UInt32
    public let x: UInt32
    public let y: UInt32
    public let width: UInt32
    public let height: UInt32

    public init(fullWidth: UInt32, fullHeight: UInt32, x: UInt32, y: UInt32, width: UInt32, height: UInt32) {
        self.fullWidth = fullWidth
        self.fullHeight = fullHeight
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }

    init(_ region: InkuCoreBindings.DisplayRegion) {
        self.init(fullWidth: region.fullWidth, fullHeight: region.fullHeight, x: region.x, y: region.y,
                  width: region.width, height: region.height)
    }

    var binding: InkuCoreBindings.DisplayRegion {
        InkuCoreBindings.DisplayRegion(fullWidth: fullWidth, fullHeight: fullHeight, x: x, y: y, width: width, height: height)
    }
}

/// One work recorded by Skia for the screen. Its windows may be drawn on several threads at once.
/// The sides the display is drawn in, and the largest window and full canvas the core draws.
public struct DisplayLayout: Sendable {
    /// The coarse whole's longest side.
    public let coarseSide: UInt32
    public let tileSide: UInt32
    public let maxWindowSide: UInt32
    public let maxWindowPixels: UInt64
    /// The full canvas a window is cut from.
    public let maxCanvasSide: UInt32

    fileprivate init(_ layout: InkuCoreBindings.DisplayLayout) {
        coarseSide = layout.coarseSide
        tileSide = layout.tileSide
        maxWindowSide = layout.maxWindowSide
        maxWindowPixels = layout.maxWindowPixels
        maxCanvasSide = layout.maxCanvasSide
    }

    var binding: InkuCoreBindings.DisplayLayout {
        InkuCoreBindings.DisplayLayout(coarseSide: coarseSide, tileSide: tileSide, maxWindowSide: maxWindowSide,
                                       maxWindowPixels: maxWindowPixels, maxCanvasSide: maxCanvasSide)
    }
}

public struct PreparedDisplay: Sendable {
    private let scene: InkuCoreBindings.DisplayScene
    fileprivate init(_ scene: InkuCoreBindings.DisplayScene) { self.scene = scene }
    public var sourceByteCount: UInt64 { scene.sourceByteCount() }
    /// Skia's estimate of the recorded picture, for cache weight.
    public var pictureByteCount: UInt64 { scene.pictureByteCount() }
    public var intrinsicWidth: Double { scene.intrinsicWidth() }
    public var intrinsicHeight: Double { scene.intrinsicHeight() }
    /// How many places the display-time compatibility rewrite changed (href, ellipse, seed).
    public var rewrites: (href: UInt64, ellipse: UInt64, seed: UInt64) {
        let rewrites = scene.rewrites()
        return (rewrites.href, rewrites.ellipse, rewrites.seed)
    }

    public func rasterize(targetWidth: UInt32? = nil, targetHeight: UInt32? = nil) throws -> RasterImage {
        try lift { try scene.rasterizeImage(targetWidth: targetWidth, targetHeight: targetHeight) }
    }
    /// The whole work fitted to the box, as a window to draw in tiles.
    public func whole(targetWidth: UInt32? = nil, targetHeight: UInt32? = nil) throws -> DisplayRegion {
        do { return DisplayRegion(try scene.whole(targetWidth: targetWidth, targetHeight: targetHeight)) }
        catch let failure as InkuCoreBindings.DisplayFailure { throw CoreFailure(failure) }
    }
    public func region(_ region: DisplayRegion) throws -> RasterImage {
        try lift { try scene.regionImage(region: region.binding) }
    }
    /// One window joined in the core from tiles drawn on several threads.
    public func composite(window: DisplayRegion) throws -> DisplayComposite {
        do { return DisplayComposite(try scene.composite(window: window.binding)) }
        catch let failure as InkuCoreBindings.DisplayFailure { throw CoreFailure(failure) }
    }
    private func lift(_ body: () throws -> InkuCoreBindings.DisplayImage) throws -> RasterImage {
        do { return RasterImage(try body()) }
        catch let failure as InkuCoreBindings.DisplayFailure { throw CoreFailure(failure) }
    }
}

extension CoreFailure {
    init(_ failure: InkuCoreBindings.DisplayFailure) {
        switch failure {
        case .Unsupported(let code, let message): self = .displayUnsupported(code: code, message: message)
        case .Refused(let code, let message): self = .displayRefused(code: code, message: message)
        case .InternalInvariant: self = .internalInvariant
        }
    }
}

/// A synchronous owned-byte facade. Hosts schedule heavy calls off MainActor.
public enum InkuCore {
    public static func lineageGenerations(_ input: Data) -> Data { InkuCoreBindings.lineageGenerations(inputBytes: input) }

    public static func imageInputPolicy() -> String { InkuCoreBindings.imageInputPolicy() }
    public static func imageCanvas(_ input: Data) -> Data { InkuCoreBindings.imageCanvas(inputBytes: input) }
    public static func imageReviewSvg(snapshot: Data, request: Data) -> Data {
        InkuCoreBindings.imageReviewSvg(snapshotBytes: snapshot, requestBytes: request)
    }
    public static let svgConsumerMaximumBytes: UInt64 = 64 * 1_024 * 1_024
    public static var versionReport: String { InkuCoreBindings.versionReport() }
    /// The newest Score version this core reads and writes (Server `/api/info` `score_version`).
    public static var scoreVersion: String { InkuCoreBindings.scoreVersion() }
    /// The sound engine version compiled into this core.
    public static var onpuEngineVersion: String { InkuCoreBindings.onpuEngineVersion() }
    public static var rasterAPIVersion: String { InkuCoreBindings.rasterApiVersion() }
    public static var canvasRegistry: Data { Data(InkuCoreBindings.canvasRegistry().utf8) }

    /// The work-title rule, owned by the core (`normalize_work_title`): trimmed, empty means no title,
    /// at most 100 characters, no control character or line break.
    public enum WorkTitleOutcome: Sendable, Equatable {
        case title(String?)
        case tooLong
        case controlCharacter
    }

    public static func workTitle(_ text: String) throws -> WorkTitleOutcome {
        let answer: String
        do { answer = try InkuCoreBindings.workTitle(text: text) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
        guard let object = try? JSONSerialization.jsonObject(with: Data(answer.utf8)) as? [String: Any] else {
            throw CoreFailure.internalInvariant
        }
        switch object["error"] as? String {
        case "too_long": return .tooLong
        case "control_character": return .controlCharacter
        case nil:
            if let title = object["title"] as? String { return .title(title) }
            if object["title"] is NSNull { return .title(nil) }
            throw CoreFailure.internalInvariant
        default: throw CoreFailure.internalInvariant
        }
    }

    public static func descriptionHash(_ text: String) throws -> String {
        do { return try InkuCoreBindings.descriptionHash(text: text) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func renderHash(itemJSON: String) -> String? {
        InkuCoreBindings.renderHash(itemJson: itemJSON)
    }

    public static func canonicalJSON(_ valueJSON: String) -> String? {
        InkuCoreBindings.canonicalJson(valueJson: valueJSON)
    }

    public static func resolveInstructionLanguage(text: String, requested: String?, fallback: String) -> String? {
        InkuCoreBindings.resolveInstructionLanguage(text: text, requested: requested, fallback: fallback)
    }

    public static func normalizeInstructionLanguage(value: String?, defaultLanguage: String) -> String? {
        InkuCoreBindings.normalizeInstructionLanguage(value: value, defaultLanguage: defaultLanguage)
    }

    public static func descriptionWithoutLabels(_ text: String) throws -> String {
        do { return try InkuCoreBindings.descriptionWithoutLabels(text: text) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func descriptionSourceLabels(_ text: String) throws -> String {
        do { return try InkuCoreBindings.descriptionSourceLabels(text: text) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func descriptionRewords(_ text: String, _ description: String) throws -> Bool {
        do { return try InkuCoreBindings.descriptionRewords(text: text, description: description) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func ddlTitleLines(_ source: String) throws -> String {
        do { return try InkuCoreBindings.ddlTitleLines(source: source) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func withoutDdlTitleLines(_ source: String) throws -> String {
        do { return try InkuCoreBindings.withoutDdlTitleLines(source: source) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    /// `[[start, end, kind], ...]`, with Unicode scalar offsets owned by the shared core.
    public static func descriptionLabelSpans(_ text: String) throws -> Data {
        do { return Data(try InkuCoreBindings.descriptionLabelSpans(text: text).utf8) }
        catch InkuCoreBindings.CoreCallFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func countDescriptionMeter(text: String, languageCode: String, dictionaryDirectory: String) -> Data {
        InkuCoreBindings.countDescriptionMeter(text: text, languageCode: languageCode, dictionaryDirectory: dictionaryDirectory)
    }

    public static func prepareSVG(svg: String) throws -> PreparedSVG {
        do { return PreparedSVG(try InkuCoreBindings.prepareRasterScene(svg: svg)) }
        catch InkuCoreBindings.RasterFailure.Refused(let code, let message) { throw CoreFailure.rasterRefused(code: code, message: message) }
        catch InkuCoreBindings.RasterFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func prepareRasterFonts(_ paths: [String]) throws -> PreparedRasterFonts {
        do { return PreparedRasterFonts(try InkuCoreBindings.prepareRasterFonts(fontFiles: paths)) }
        catch InkuCoreBindings.RasterFailure.Refused(let code, let message) { throw CoreFailure.rasterRefused(code: code, message: message) }
        catch InkuCoreBindings.RasterFailure.InternalInvariant { throw CoreFailure.internalInvariant }
    }

    public static func lineAnimation(_ input: Data) -> Data {
        InkuCoreBindings.lineAnimation(inputBytes: input)
    }

    public static func onpuFromWork(_ input: Data) -> Data {
        InkuCoreBindings.onpuFromWork(inputBytes: input)
    }

    public static func onpuSynth(_ json: Data) throws -> OnpuSynth { try OnpuSynth(json) }

    /// One steady cycle as a loopable 24-bit stereo WAV at 48 kHz, the bytes the Web saves.
    /// Throws `OnpuSynth.Refusal` like `onpuSynth`. It renders the whole cycle: call it off the main actor.
    public static func onpuSteadyCycleWAV(_ json: Data) throws -> Data {
        try OnpuSynth.lift { try InkuCoreBindings.onpuSteadyCycleWav(onpuJson: json) }
    }

    public static var displayAPIVersion: String { InkuCoreBindings.displayApiVersion() }
    public static var displayLayout: DisplayLayout { DisplayLayout(InkuCoreBindings.displayLayout()) }

    public static func prepareDisplay(svg: String) throws -> PreparedDisplay {
        do { return PreparedDisplay(try InkuCoreBindings.prepareDisplayScene(svg: svg)) }
        catch let failure as InkuCoreBindings.DisplayFailure { throw CoreFailure(failure) }
    }

    /// The tiles covering a window, nearest to its centre first.
    public static func displayTiles(window: DisplayRegion, side: UInt32) -> [DisplayRegion] {
        InkuCoreBindings.displayTiles(window: window.binding, side: side).map(DisplayRegion.init)
    }

    public static func providerAttempt(snapshot: Data) -> Data {
        InkuCoreBindings.providerAttempt(snapshotBytes: snapshot)
    }

    public static func runProgress(snapshot: Data) -> Data {
        InkuCoreBindings.runProgress(snapshotBytes: snapshot)
    }

    /// `inku.composition-ranges.v1`: the named composition ranges and corners the hosts fold in their display.
    public static func compositionRanges() -> Data {
        Data(InkuCoreBindings.compositionRanges().utf8)
    }

    /// `inku.composition-recompose.v1` for `{config, source, mode, seed, work_id}`: the source with its numeric ranges
    /// chosen again by principle or by chance, or why they stay.
    public static func recompose(_ input: Data) -> Data {
        InkuCoreBindings.recompose(inputBytes: input)
    }

    public static func savedVariants(_ input: Data) -> Data {
        InkuCoreBindings.savedVariants(inputBytes: input)
    }

    public static func compositionNames() -> Data {
        Data(InkuCoreBindings.compositionNames().utf8)
    }

    public static func chunkMoves(_ input: Data) -> Data {
        InkuCoreBindings.chunkMoves(inputBytes: input)
    }

    public static func compositionRules(_ input: Data) -> Data {
        InkuCoreBindings.compositionRules(inputBytes: input)
    }

    public static func descriptionGroups(_ input: Data) -> Data {
        InkuCoreBindings.descriptionGroups(inputBytes: input)
    }

    public static func workpackReadLine(_ line: Data, lineNumber: UInt64) -> Data {
        InkuCoreBindings.workpackReadLine(line: line, lineNumber: lineNumber)
    }

    public static func workpackPlan(_ request: Data) -> Data {
        InkuCoreBindings.workpackPlan(request: request)
    }

    public static func savedWork(_ request: Data) -> Data {
        InkuCoreBindings.savedWork(inputBytes: request)
    }

    public static func workpackEncodeLine(_ request: Data) -> (line: Data?, error: Data?) {
        let result = InkuCoreBindings.workpackEncodeLine(request: request)
        return (result.line, result.error)
    }

    public static func compositionTheses(_ input: Data) -> Data {
        InkuCoreBindings.compositionTheses(inputBytes: input)
    }

    public static func providerWire(_ input: Data) -> Data {
        InkuCoreBindings.providerWire(inputBytes: input)
    }

    public static func modelCatalog(_ input: Data) -> Data {
        InkuCoreBindings.modelCatalog(inputBytes: input)
    }

    public static func providerAdmission(_ input: Data) -> Data {
        InkuCoreBindings.providerAdmission(inputBytes: input)
    }

    public static func pluginPackage(_ input: Data) -> Data {
        InkuCoreBindings.pluginPackage(inputBytes: input)
    }

    public static func pluginCalls(_ input: Data) -> Data {
        InkuCoreBindings.pluginCalls(bytes: input)
    }



    /// The experimental 3D viewer's input (`inku.ddl3d.v1`, Web `snapshot()`), shared with Android:
    /// `{"score": "<stored Score text>", "metadata": "<render metadata object text>"}` in, `{"json": "<input>"}` or
    /// `{"error": "<reason>"}` out.
    public static func ddl3dSnapshot(_ input: Data) -> Data {
        InkuCoreBindings.ddl3dSnapshot(inputBytes: input)
    }

    public static func placementStates(_ input: Data) -> Data {
        InkuCoreBindings.placementStates(inputBytes: input)
    }

    public static func placementRewrite(_ input: Data) -> Data {
        InkuCoreBindings.placementRewrite(inputBytes: input)
    }

    public static func compile(_ input: Data) -> Data {
        InkuCoreBindings.compileDocument(inputBytes: input)
    }

    public static func compileAndRenderSvgLimited(_ input: Data, maxSvgBytes: UInt64) -> (json: Data, svg: String?) {
        let output = InkuCoreBindings.compileAndRenderSvgLimited(inputBytes: input, maxSvgBytes: maxSvgBytes)
        return (output.jsonBytes, output.svg)
    }

    public static func renderSavedSvgLimited(_ input: Data, maxSvgBytes: UInt64) -> (json: Data, svg: String?) {
        let output = InkuCoreBindings.renderSavedSvgLimited(inputBytes: input, maxSvgBytes: maxSvgBytes)
        return (output.jsonBytes, output.svg)
    }

    /// `inku.saved-layers.v1` for `{render, held}`: a saved picture split at the held instructions, in painting order.
    /// `render` is the input of `renderSavedSvgLimited`; a part that draws nothing is nil.
    public static func renderSavedLayers(_ input: Data, maxSvgBytes: UInt64) -> (json: Data, below: String?, held: String?, above: String?) {
        let output = InkuCoreBindings.renderSavedLayers(inputBytes: input, maxSvgBytes: maxSvgBytes)
        return (output.jsonBytes, output.below, output.held, output.above)
    }

    public static func resolvePalette(_ input: Data) -> Data {
        InkuCoreBindings.resolvePalette(inputBytes: input)
    }

    public static func resolveMacroCatalog(_ input: Data) -> Data {
        InkuCoreBindings.resolveMacroCatalog(inputBytes: input)
    }

    public static func explainPluginDiagnostics(_ input: Data) -> Data {
        InkuCoreBindings.explainPluginDiagnostics(inputBytes: input)
    }

    public static func migrateSaijikiV1(_ input: Data) -> Data {
        InkuCoreBindings.migrateSaijikiV1(inputBytes: input)
    }

    public static func migrateSaijikiV4(_ input: Data) -> Data {
        InkuCoreBindings.migrateSaijikiV4(inputBytes: input)
    }

    public static func migrateSaijikiV2(_ input: Data) -> Data {
        InkuCoreBindings.migrateSaijikiV2(inputBytes: input)
    }

    public static func migrateSaijikiV3(_ input: Data) -> Data {
        InkuCoreBindings.migrateSaijikiV3(inputBytes: input)
    }

    public static func rasterize(
        svg: String,
        targetWidth: UInt32? = nil,
        targetHeight: UInt32? = nil
    ) throws -> RasterImage {
        do {
            return RasterImage(try InkuCoreBindings.rasterizeSvgImage(
                svg: svg, targetWidth: targetWidth, targetHeight: targetHeight
            ))
        } catch InkuCoreBindings.RasterFailure.Refused(let code, let message) {
            throw CoreFailure.rasterRefused(code: code, message: message)
        } catch InkuCoreBindings.RasterFailure.InternalInvariant {
            throw CoreFailure.internalInvariant
        }
    }

}
