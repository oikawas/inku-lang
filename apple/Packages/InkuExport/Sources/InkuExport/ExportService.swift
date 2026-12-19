import CoreGraphics
import Foundation
import ImageIO
import InkuCore
import InkuHost
import InkuPersistence
import UniformTypeIdentifiers

/// One immutable saved-work snapshot, including its saved plugin definitions.
public struct ExportSource: Sendable {
    public let work: SavedWork
    public let profiles: [String: String]
    public let pluginDefinitions: [ExactJSON]
    public let pluginSummaries: [String]
    public let pluginLocks: [ExactJSON]
    public let language: String
    public let lineAnimationRequest: ExactJSON?

    public init(work: SavedWork, profiles: [String: String] = [:], pluginDefinitions: [ExactJSON] = [], pluginSummaries: [String] = [], pluginLocks: [ExactJSON] = [], language: String? = nil, lineAnimationRequest: ExactJSON? = nil) {
        self.work = work; self.profiles = profiles
        self.pluginDefinitions = pluginDefinitions; self.pluginSummaries = pluginSummaries; self.pluginLocks = pluginLocks
        self.language = work.instructionLangResolved ?? language ?? "ja"
        self.lineAnimationRequest = lineAnimationRequest
    }

    public func svg(profile: String) throws -> String {
        if profile == "canonical" { return work.svg }
        if profile == "display" {
            // Match Server's _inject_svg_desc: strip XML-invalid controls, then Python str.strip whitespace.
            let raw = String(String.UnicodeScalarView((work.sourceText ?? work.input).unicodeScalars.filter {
                !((0...8).contains($0.value) || $0.value == 11 || $0.value == 12 ||
                  (14...31).contains($0.value) || $0.value == 0xfffe || $0.value == 0xffff)
            }))
            let whitespace = CharacterSet(charactersIn: "\u{0009}\u{000a}\u{000b}\u{000c}\u{000d}\u{0020}\u{0085}\u{00a0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}")
            let cleaned = raw.trimmingCharacters(in: whitespace)
            guard !cleaned.isEmpty else { return work.svg }
            let description = cleaned
                .replacingOccurrences(of: "&", with: "&amp;")
                .replacingOccurrences(of: "<", with: "&lt;")
                .replacingOccurrences(of: ">", with: "&gt;")
            var svg = work.svg
            let replacement = "<desc>" + description + "</desc>"
            if let existing = svg.range(of: #"<desc\b[^>]*>[\s\S]*?</desc>"#, options: [.regularExpression, .caseInsensitive]) {
                svg.replaceSubrange(existing, with: replacement)
            } else if let opening = svg.range(of: #"<svg\b[^>]*>"#, options: [.regularExpression, .caseInsensitive]) {
                svg.insert(contentsOf: replacement, at: opening.upperBound)
            }
            return svg
        }
        guard let svg = profiles[profile], !svg.isEmpty else { throw ExportFailure("保存時の条件から \(profile) SVG を準備できませんでした。") }
        return svg
    }
}

public enum SavedExportFormat: String, CaseIterable, Codable, Sendable {
    case svg, png, ddl, shareCard, reviewSheet, aiSheet, apng, gif
    public var title: String {
        switch self {
        case .svg: "SVG"
        case .png: "PNG"
        case .ddl: "DDL（プラグイン定義付き）"
        case .shareCard: "共有カード"
        case .reviewSheet: "コンタクトシート（閲覧用）"
        case .aiSheet: "コンタクトシート（AI用・説明付き）"
        case .apng: "APNGアニメーション"
        case .gif: "GIFアニメーション"
        }
    }
    public var fileExtension: String {
        switch self { case .svg: "svg"; case .ddl: "json"; case .gif: "gif"; default: "png" }
    }
}

public struct ExportOptions: Codable, Sendable, Equatable {
    public var format: SavedExportFormat = .png
    public var svgProfile = "display"
    public var pixelHeight = 1080
    /// Stable saved-option polarity: true paints white. UI transparency switches adapt at the host boundary.
    public var pngAlphaWhite = false
    public var cardSeal = true
    public var cardIncludeTitle = false
    public var cardIncludeDate = false
    public var cardIncludeModel = false
    public var transition = "crossfade"
    public var holdSeconds = 1.5
    public var showDDL = true
    public var layerIntervalSeconds = 0.3
    public var layerReplay = "restart"
    public var title = "inku"
    public var subtitle = ""
    public var watermark = WatermarkOptions()
    /// Transient override (not persisted) so clipboard PNG copies stamp `export_kind: "clipboard"`.
    public var exportKindOverride: String? = nil
    public init() {}

    enum CodingKeys: String, CodingKey {
        case format, svgProfile, pixelHeight, pngAlphaWhite, cardSeal
        case cardIncludeTitle, cardIncludeDate, cardIncludeModel
        case transition, holdSeconds
        case showDDL, layerIntervalSeconds, layerReplay, title, subtitle, watermark
    }
    public init(from decoder: Decoder) throws {
        self.init()
        let values = try decoder.container(keyedBy: CodingKeys.self)
        format = (try values.decodeIfPresent(String.self, forKey: .format)).flatMap(SavedExportFormat.init(rawValue:)) ?? format
        svgProfile = try values.decodeIfPresent(String.self, forKey: .svgProfile) ?? svgProfile
        pixelHeight = try values.decodeIfPresent(Int.self, forKey: .pixelHeight) ?? pixelHeight
        pngAlphaWhite = try values.decodeIfPresent(Bool.self, forKey: .pngAlphaWhite) ?? pngAlphaWhite
        cardSeal = try values.decodeIfPresent(Bool.self, forKey: .cardSeal) ?? cardSeal
        cardIncludeTitle = try values.decodeIfPresent(Bool.self, forKey: .cardIncludeTitle) ?? cardIncludeTitle
        cardIncludeDate = try values.decodeIfPresent(Bool.self, forKey: .cardIncludeDate) ?? cardIncludeDate
        cardIncludeModel = try values.decodeIfPresent(Bool.self, forKey: .cardIncludeModel) ?? cardIncludeModel
        transition = try values.decodeIfPresent(String.self, forKey: .transition) ?? transition
        holdSeconds = try values.decodeIfPresent(Double.self, forKey: .holdSeconds) ?? holdSeconds
        showDDL = try values.decodeIfPresent(Bool.self, forKey: .showDDL) ?? showDDL
        layerIntervalSeconds = try values.decodeIfPresent(Double.self, forKey: .layerIntervalSeconds) ?? layerIntervalSeconds
        layerReplay = try values.decodeIfPresent(String.self, forKey: .layerReplay) ?? layerReplay
        title = try values.decodeIfPresent(String.self, forKey: .title) ?? title
        subtitle = try values.decodeIfPresent(String.self, forKey: .subtitle) ?? subtitle
        watermark = try values.decodeIfPresent(WatermarkOptions.self, forKey: .watermark) ?? watermark
        self = normalized()
    }

    public func normalized() -> Self {
        var value = self
        if !["display", "editable", "compat", "live"].contains(value.svgProfile) { value.svgProfile = "display" }
        value.pixelHeight = min(12000, max(64, value.pixelHeight))
        if !["cut", "crossfade", "fade_white", "slide"].contains(value.transition) { value.transition = "crossfade" }
        if !["restart", "reverse", "once"].contains(value.layerReplay) { value.layerReplay = "restart" }
        value.holdSeconds = value.holdSeconds.isFinite ? min(30, max(0.1, value.holdSeconds)) : 1.5
        value.layerIntervalSeconds = value.layerIntervalSeconds.isFinite ? min(30, max(0.1, value.layerIntervalSeconds)) : 0.3
        value.watermark = value.watermark.normalized()
        return value
    }
}

public struct ExportArtifact: Sendable {
    public let name: String
    public let data: Data
    public let matchesSavedSVG: Bool?
    public let compileOutcome: String?
    public init(name: String, data: Data, matchesSavedSVG: Bool? = nil, compileOutcome: String? = nil) {
        self.name = name; self.data = data; self.matchesSavedSVG = matchesSavedSVG; self.compileOutcome = compileOutcome
    }
}

public struct ExportFailure: LocalizedError, Sendable {
    public let message: String
    public let detail: String?
    public var errorDescription: String? { [message, detail].compactMap { $0 }.joined(separator: "\n") }
    public init(_ message: String, detail: String? = nil) { self.message = message; self.detail = detail }

    public func displayMessage(language: String) -> String {
        let heading: String
        if message == "render_refused", detail?.hasPrefix("render identity mismatch") == true {
            heading = language == "en"
                ? "This work's drawing settings differ from its instruction settings, so a line-by-line animation cannot be created."
                : "この作品は描いた時の設定と指示書の設定が食い違っているため、行ごとのアニメーションを作れません。"
        } else {
            heading = message
        }
        return [heading, detail].compactMap { $0 }.joined(separator: "\n")
    }
}

public enum ExportService {
    static func stampPNG(_ png: Data, date: Date, timeZone: TimeZone = .current) throws -> Data {
        let request: ExactJSON = .object(["action": .string("png_stamp_capture_date"), "png_base64": .string(png.base64EncodedString()),
            "epoch_ms": .number(String(Int64((date.timeIntervalSince1970 * 1000).rounded()))),
            "utc_offset_minutes": .integer(timeZone.secondsFromGMT(for: date) / 60)])
        let result = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard result["outcome"].string == "ok", let encoded = result["png_base64"].string, let data = Data(base64Encoded: encoded) else {
            throw ExportFailure("PNG capture date could not be written")
        }
        return data
    }
    public static let maximumImagePixels = 144_000_000
    /// The total pixel budget of a GIF/APNG (all frames are held in memory until Finalize).
    /// iPhone and iPad hold it to 150 million pixels (about 600 MB); macOS keeps 600 million.
    public static let maximumAnimationPixels = animationPixelLimit(isIOS: isIOSBuild)
    #if os(iOS)
    static let isIOSBuild = true
    #else
    static let isIOSBuild = false
    #endif
    static func animationPixelLimit(isIOS: Bool) -> Int { isIOS ? 150_000_000 : 600_000_000 }
    static func animationPixelLimitPhrase(_ limit: Int) -> String { limit == 150_000_000 ? "1億5000万画素" : "6億画素" }

    /// Cancellation follows the detached worker; no database or provider is read.
    public static func prepare(sources: [ExportSource], options: ExportOptions) async throws -> [ExportArtifact] {
        try Task.checkCancellation()
        let worker = Task.detached(priority: .userInitiated) { try render(sources: sources, options: options) }
        return try await withTaskCancellationHandler { try await worker.value } onCancel: { worker.cancel() }
    }

    static func render(sources: [ExportSource], options: ExportOptions) throws -> [ExportArtifact] {
        var artifacts: [ExportArtifact] = []
        try emit(sources: sources, options: options) { artifacts.append($0) }
        return artifacts
    }

    public static func artifactNames(sources: [ExportSource], options: ExportOptions) -> [String] {
        switch options.format {
        case .apng, .gif: return ["inku-animation.\(options.format.fileExtension)"]
        case .reviewSheet, .aiSheet:
            let ai = options.format == .aiSheet
            let capacity = ai ? 12 : 28
            let pages = (sources.count + capacity - 1) / capacity
            return (0..<pages).map { "inku-\(ai ? "ai" : "review")-sheet-\($0 + 1).png" }
                + (ai ? ["inku-contact-sheet-notes.md"] : [])
        default: return sources.map { "inku-" + safeName($0.work.id) + "." + options.format.fileExtension }
        }
    }

    /// `validated` says the caller has just run `validate` on these same sources and options (the export screen
    /// does, to name the files and ask for a destination), so the full parse of every work is not done twice.
    public static func emit(sources: [ExportSource], options: ExportOptions, validated: Bool = false,
                            receive: (ExportArtifact) throws -> Void) throws {
        try Task.checkCancellation()
        if !validated { try validate(sources: sources, options: options) }
        switch options.format {
        case .apng, .gif:
            let result = try AnimationEncoder.encode(sources: sources, options: options)
            try receive(ExportArtifact(name: "inku-animation.\(options.format.fileExtension)", data: result.data,
                                       matchesSavedSVG: result.matches, compileOutcome: result.outcome))
        case .reviewSheet, .aiSheet:
            try ExportSheets.emit(sources: sources, options: options, receive: receive)
        default:
            for source in sources {
              try autoreleasepool {
                try Task.checkCancellation()
                let prefix = "inku-" + safeName(source.work.id)
                let data: Data
                switch options.format {
                case .svg:
                    let rawSVG = try source.svg(profile: options.svgProfile)
                    let stampedSVG = try WatermarkCore.applySVG(rawSVG, options: options.watermark, work: source.work, exportKind: "svg", allowVisible: true)
                    data = Data(stampedSVG.utf8)
                case .png:
                    let exportKind = options.exportKindOverride ?? "png"
                    let image: CGImage
                    if options.watermark.enabled && options.watermark.visible {
                        let rasterSVG = try WatermarkCore.applySVG(source.work.svg, options: options.watermark, work: source.work, exportKind: exportKind, allowVisible: true)
                        if let font = AnimationEncoder.fontURL {
                            let fonts = try InkuCore.prepareRasterFonts([font.path])
                            let scene = try fonts.prepareSVG(rasterSVG)
                            image = try ExportRaster.image(scene: scene, height: options.pixelHeight, white: options.pngAlphaWhite)
                        } else {
                            image = try ExportRaster.image(svg: rasterSVG, height: options.pixelHeight, white: options.pngAlphaWhite)
                        }
                    } else {
                        image = try ExportRaster.image(svg: source.work.svg, height: options.pixelHeight, white: options.pngAlphaWhite)
                    }
                    // The work's own generation time, not the export time, as Web's downloadPNG stamps it.
                    let dated = try stampPNG(png(image), date: Date(timeIntervalSince1970: Double(source.work.at) / 1000))
                    data = try WatermarkCore.applyPNG(dated, options: options.watermark, work: source.work, exportKind: exportKind)
                case .ddl: data = try ddl(source)
                case .shareCard:
                    let rawCard = try png(cardImage(source: source, options: options))
                    data = try WatermarkCore.applyPNG(rawCard, options: options.watermark, work: source.work, exportKind: "card")
                default: throw ExportFailure("この形式を単独の作品として書き出せません。")
                }
                try receive(ExportArtifact(name: prefix + "." + options.format.fileExtension, data: data))
              }
            }
        }
    }

    public static func validate(sources: [ExportSource], options: ExportOptions) throws {
        guard !sources.isEmpty, sources.count <= 1000 else { throw ExportFailure("1〜1000作品を選択してください。") }
        var ids = Set<String>()
        for source in sources {
            try Task.checkCancellation()
            guard !source.work.id.isEmpty, !source.work.trashed, ids.insert(source.work.id).inserted else { throw ExportFailure("書き出し対象に重複・削除済み・不明な作品があります。") }
            _ = try SVGDocument(source.work.svg)
            _ = try ExactJSON(data: Data(source.work.score.utf8))
        }
        guard (64...12000).contains(options.pixelHeight) else { throw ExportFailure("Y軸は64〜12000pxで指定してください。") }
        if options.format == .svg {
            guard ["canonical", "display", "editable", "compat", "live"].contains(options.svgProfile) else { throw ExportFailure("SVGプロファイルが不明です。") }
        }
        if options.format == .apng || options.format == .gif {
            guard ["cut", "crossfade", "fade_white", "slide"].contains(options.transition),
                  ["restart", "reverse", "once"].contains(options.layerReplay),
                  options.holdSeconds.isFinite, (0.1...30).contains(options.holdSeconds),
                  options.layerIntervalSeconds.isFinite, (0.1...30).contains(options.layerIntervalSeconds) else {
                throw ExportFailure("アニメーションの間隔・再生方式を確認してください。")
            }
        }
    }

    /// The app's CFBundleVersion, standing where Server writes its web/BUILD_NUMBER; null when the bundle has none.
    public static var applicationBuildNumber: String? {
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String)
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }.flatMap { $0.isEmpty ? nil : $0 }
    }

    /// Server ddl_export.build_ddl_export: a definition without a string namespace and heading is skipped.
    public static func ddl(_ source: ExportSource, buildNumber: String? = applicationBuildNumber) throws -> Data {
        let result = try PluginWorkCore.call(.object(["action": .string("ddl_export"), "ddl": .optional(source.work.ddl),
            "ddl_source_origin": .optional(source.work.ddlSourceOrigin),
            "language": .string(source.language), "definitions": .array(source.pluginDefinitions),
            "summaries": .array(source.pluginSummaries.map(ExactJSON.string)), "locks": .array(source.pluginLocks),
            "exported_from": .object(["build_number": .optional(buildNumber), "render_engine_version": .optional(source.work.renderEngineVersion)])]))
        return try result.requiredObject("file").data
    }

    private static func cardDateLabel(_ at: Int64) -> String {
        guard at > 0 else { return "" }
        let seconds = at > 100_000_000_000 ? TimeInterval(at) / 1000.0 : TimeInterval(at)
        let formatter = DateFormatter()
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(secondsFromGMT: 0)
        formatter.dateFormat = "yyyy.MM.dd"
        return formatter.string(from: Date(timeIntervalSince1970: seconds))
    }

    /// Server history._KNOWN_MODEL_PROVIDERS: a model reference is "provider:model". The provider ids come from the
    /// core catalog (built in, retired such as "ovms", and the "chatgpt" sign-in), so a provider added there is
    /// stripped on the card too. The rest are vendor names the card stripped before it read the catalog; kept so
    /// those cards do not change.
    static let knownModelProviders: Set<String> = {
        let builtin = ProviderCoreSettings.definitions.compactMap { $0["id"] as? String }
        let retired = ((try? ProviderCoreSettings.call("retired_providers"))?["providers"] as? [[String: Any]] ?? [])
            .compactMap { $0["id"] as? String }
        return Set(builtin).union(retired).union([ProviderKind.chatGPTPlan.rawValue]).union([
            "azure", "bedrock", "cohere", "deepseek", "fireworks", "google", "groq", "local", "mistral", "mlx",
            "openrouter", "together", "vertex", "xai"
        ])
    }()

    static func cardModelLabel(_ work: SavedWork) -> String {
        for candidate in [work.stage2Model, work.stage1Model] {
            let trimmed = (candidate ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { continue }
            if let colon = trimmed.firstIndex(of: ":") {
                let prefix = String(trimmed[..<colon]).trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
                let suffix = String(trimmed[trimmed.index(after: colon)...]).trimmingCharacters(in: .whitespacesAndNewlines)
                if knownModelProviders.contains(prefix), !suffix.isEmpty {
                    return suffix
                }
            }
            return trimmed
        }
        return ""
    }

    static func cardImage(source: ExportSource, options: ExportOptions) throws -> CGImage {
        let text = source.work.sourceText.flatMap { $0.isEmpty ? nil : $0 } ?? source.work.input
        var fields: [String: ExactJSON] = [
            "action": .string("card_svg"),
            "work_svg": .string(source.work.svg),
            "headnote": .string(text),
            "seal": .bool(options.cardSeal)
        ]
        if options.cardIncludeTitle, let title = source.work.title?.trimmingCharacters(in: .whitespacesAndNewlines), !title.isEmpty {
            fields["title"] = .string(title)
        }
        if options.cardIncludeDate {
            let date = cardDateLabel(source.work.at)
            if !date.isEmpty { fields["date"] = .string(date) }
        }
        if options.cardIncludeModel {
            let model = cardModelLabel(source.work)
            if !model.isEmpty { fields["model"] = .string(model) }
        }
        let request: ExactJSON = .object(fields)
        let result = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard result["outcome"].string == "ok", let svg = result["svg"].string,
              let font = AnimationEncoder.fontURL else { throw ExportFailure("共有カードを作れませんでした。") }
        let fonts = try InkuCore.prepareRasterFonts([font.path])
        let scene = try fonts.prepareSVG(svg)
        return try ExportRaster.image(scene: scene, height: options.pixelHeight)
    }

    static func png(_ image: CGImage) throws -> Data {
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else { throw ExportFailure("PNGエンコーダーを準備できませんでした。") }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { throw ExportFailure("PNGを書き出せませんでした。") }
        return data as Data
    }

    static func safeName(_ name: String) -> String {
        String(name.unicodeScalars.map { CharacterSet.alphanumerics.contains($0) || "-_.".unicodeScalars.contains($0) ? Character(String($0)) : "_" }.prefix(120))
    }
}
