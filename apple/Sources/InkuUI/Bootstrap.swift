import Foundation
import InkuCore
import InkuHost

public struct ColorCatalogOption: Identifiable, Sendable {
    public let id: String
    public let name: String
    public let detail: String
    public let japaneseDetail: String?
    public let palette: [ColorCatalogSwatch]

    public func localizedDetail(language: String) -> String {
        language == "ja" ? japaneseDetail ?? detail : detail
    }
}

public struct ColorCatalogSwatch: Sendable {
    public let code: String
    public let name: String
    public let japaneseName: String?
}

public struct CanvasOption: Identifiable, Sendable {
    public let id: String
    public let name: String
    public let widthRatio: UInt32
    public let heightRatio: UInt32
    public let category: String
    public let intentJa: String
    public let intentEn: String
    public var label: String { name }

    public init(id: String, name: String, widthRatio: UInt32, heightRatio: UInt32,
                category: String = "Other", intentJa: String = "", intentEn: String = "") {
        self.id = id; self.name = name; self.widthRatio = widthRatio; self.heightRatio = heightRatio
        self.category = category; self.intentJa = intentJa; self.intentEn = intentEn
    }
}

public struct SaijikiWord: Identifiable, Sendable {
    public let id: String
    public let japanese: String
    public let english: String?
    public let detail: String
    public let isDefault: Bool
    public let englishDetail: String?
    public let preview: SaijikiPreview?
    public var referenceOnly = false
    public var descriptionJa: String? = nil
    public var descriptionEn: String? = nil
    /// The name a Score and a derivation record use for it.
    public var scoreValue: String? = nil

    func effect(language: String) -> String {
        let description = language == "ja" ? descriptionJa : descriptionEn
        return description.flatMap { $0.isEmpty ? nil : $0 } ?? preview?.effect(language: language) ?? ""
    }
}

public struct SaijikiCategory: Identifiable, Sendable {
    public let id: String
    public let name: String
    public let words: [SaijikiWord]
    public let englishName: String?
    public var bundle: String = ""
}

public struct SaijikiBundle: Identifiable, Sendable {
    public let key: String
    public let labelJa: String
    public let labelEn: String
    public var id: String { key }
    public func label(language: String) -> String { language == "ja" ? labelJa : labelEn }
    public func categories(in categories: [SaijikiCategory]) -> [SaijikiCategory] {
        categories.filter { $0.bundle == key }
    }
}

public struct PluginWord: Identifiable, Sendable {
    public let id: String
    public let japanese: [String]
    public let english: [String]
    public let note: String
    public let previewURL: URL?
    public let packageID: String?
    public let sourceFile: String?
    public let englishNote: String?
    public var exampleJapanese: String? = nil
    public var exampleEnglish: String? = nil
    public var previewData: Data? = nil
    public var kind: String = ""
    public var aspect: String? = nil
    public var counter: String? = nil
    public var visibleNames: [String] = []

    public func displayName(language: String) -> String {
        let name = (language == "en" ? english : japanese).first ?? ""
        return language == "en" ? "{\(name)}" : "｛\(name)｝"
    }
}

private struct MacroCatalogKey: Equatable {
    let language: String
    let disabled: [String]
    let imported: [ImportedMacroDefinition]
}

private final class MacroCatalogCache: @unchecked Sendable {
    private let lock = NSLock()
    private var entry: (MacroCatalogKey, ExactJSON)?

    func value(for key: MacroCatalogKey) -> ExactJSON? {
        lock.withLock { entry.flatMap { $0.0 == key ? $0.1 : nil } }
    }
    func store(_ value: ExactJSON, for key: MacroCatalogKey) {
        lock.withLock { entry = (key, value) }
    }
}

// All stored bootstrap resources are immutable after construction.
struct Bootstrap: @unchecked Sendable {
    private let macroCatalogCache = MacroCatalogCache()
    private let catalogRecords: [[String: Any]]
    private let registry: [String: Any]
    let saijiki: [SaijikiCategory]
    let saijikiBundles: [SaijikiBundle]
    let pluginWords: [PluginWord]
    let bundledPluginWords: [PluginWord]
    let installedPluginPackages: [InstalledPluginPackage]
    let productReference: ProductReference
    let drawingLimitDefinition: DrawingLimitDefinition

    static func relationBundle(in vocabulary: [String: Any], bundles: [SaijikiBundle]) throws -> String {
        guard let key = vocabulary["relations_bundle"] as? String,
              bundles.contains(where: { $0.key == key }) else { throw HostError("bundled_vocabulary_invalid") }
        return key
    }

    init(pluginDataDirectory: URL? = nil) throws {
        func resource(_ name: String) throws -> Data {
            guard let url = Bundle.module.url(forResource: name, withExtension: "json") else {
                throw HostError("bundled_resources_unavailable")
            }
            return try Data(contentsOf: url)
        }
        let reference = try JSONDecoder().decode(ProductReference.self, from: resource("ui-reference"))
        productReference = reference
        guard reference.schema == "inku.apple-ui-reference.v1", PipelineDefaults.value["limits"]["bytes_per_mark"].object != nil else {
            throw HostError("installation_defaults_invalid")
        }
        let limits = PipelineDefaults.value["limits"]
        let drawing: ExactJSON = .object(["defaults": limits["defaults"], "absoluteMaximum": limits["absolute_maximum"],
            "budgetMapping": limits["budget_mapping"], "normalization": limits["normalization"],
            "groups": .array((limits["groups"].array ?? []).map { .object(["id": $0["group"], "fields": $0["fields"]]) }),
            "bytesPerMark": limits["bytes_per_mark"]])
        drawingLimitDefinition = try JSONDecoder().decode(DrawingLimitDefinition.self, from: drawing.data)
        let colorAnswer = try PipelineDefaults.call(.object(["action": .string("color_catalogs")]))
        guard let records = try JSONSerialization.jsonObject(with: colorAnswer["catalogs"].data) as? [[String: Any]] else {
            throw HostError("color_catalogs_invalid")
        }
        catalogRecords = records
        registry = try Self.object(InkuCore.canvasRegistry)
        let vocabulary = try Self.object(resource("saijiki"))
        guard vocabulary["asset_id"] as? String == SaijikiEdition.current,
              let bundleRecords = vocabulary["bundles"] as? [[String: Any]], !bundleRecords.isEmpty,
              let categories = vocabulary["categories"] as? [[String: Any]] else {
            throw HostError("bundled_vocabulary_invalid")
        }
        let bundles = try bundleRecords.map { record in
            guard let key = record["key"] as? String, !key.isEmpty,
                  let ja = record["name_ja"] as? String, !ja.isEmpty,
                  let en = record["name_en"] as? String, !en.isEmpty else { throw HostError("bundled_vocabulary_invalid") }
            return SaijikiBundle(key: key, labelJa: ja, labelEn: en)
        }
        guard Set(bundles.map(\.key)).count == bundles.count else { throw HostError("bundled_vocabulary_invalid") }
        let relationBundle = try Self.relationBundle(in: vocabulary, bundles: bundles)
        saijikiBundles = bundles
        var displayCategories = try categories.map { category in
            guard let id = category["key"] as? String, let name = category["name_ja"] as? String,
                  let bundle = category["bundle"] as? String,
                  let words = category["words"] as? [[String: Any]] else { throw HostError("bundled_vocabulary_invalid") }
            return SaijikiCategory(id: id, name: name, words: try words.filter { $0["display"] as? Bool == true }.map { word in
                guard let japanese = word["surface_ja"] as? String else { throw HostError("bundled_vocabulary_invalid") }
                let description = word["physical_description"] as? [String: String]
                let displayDescription = word["description"] as? [String: String]
                return SaijikiWord(id: id + ":" + japanese, japanese: japanese,
                    english: word["surface_en"] as? String, detail: description?["ja"] ?? "",
                    isDefault: word["default"] as? Bool ?? false, englishDetail: description?["en"],
                    preview: reference.saijikiPreviews[id + ":" + japanese],
                    descriptionJa: displayDescription?["ja"], descriptionEn: displayDescription?["en"],
                    scoreValue: word["score_value"] as? String)
            }, englishName: category["name_en"] as? String, bundle: bundle)
        }
        guard let groundIndex = displayCategories.firstIndex(where: { $0.id == "ji" }) else {
            throw HostError("bundled_vocabulary_invalid")
        }
        let grounds = displayCategories[groundIndex]
        let ratioDetail = "画面比16:9。のように、横:縦の比をDDLの先頭に書く。数は1〜10000の整数。"
        let ratioDetailEn = "Write the width:height ratio first, as in Aspect ratio 16:9. Use integers from 1 to 10000."
        let ratio = SaijikiWord(id: "ji:画面比", japanese: "画面比", english: "aspect ratio",
            detail: ratioDetail, isDefault: false, englishDetail: ratioDetailEn,
            preview: SaijikiPreview(svg: "", effectJa: ratioDetail, effectEn: ratioDetailEn,
                exampleJa: "画面比16:9。", exampleEn: "Aspect ratio 16:9."), referenceOnly: true)
        displayCategories[groundIndex] = SaijikiCategory(id: grounds.id, name: grounds.name,
            words: grounds.words + [ratio], englishName: grounds.englishName, bundle: grounds.bundle)
        guard let relations = vocabulary["relations"] as? [[String: Any]],
              let relationOrder = vocabulary["relation_display_order"] as? [String] else { throw HostError("bundled_vocabulary_invalid") }
        displayCategories.append(SaijikiCategory(id: "aida", name: "あいだ", words: try relationOrder.map { type in
            guard let relation = relations.first(where: { $0["relation_type"] as? String == type }),
                  let ja = relation["surface_ja"] as? String, let en = relation["surface_en"] as? String else {
                throw HostError("bundled_vocabulary_invalid")
            }
            let description = relation["description"] as? [String: String]
            return SaijikiWord(id: "aida:" + ja, japanese: ja, english: en, detail: "", isDefault: false,
                englishDetail: "", preview: reference.saijikiPreviews["aida:" + ja],
                descriptionJa: description?["ja"], descriptionEn: description?["en"])
        }, englishName: "relations", bundle: relationBundle))
        let grouped = bundles.flatMap { $0.categories(in: displayCategories) }
        guard grouped.count == displayCategories.count, Set(grouped.map(\.id)).count == displayCategories.count else {
            throw HostError("bundled_vocabulary_invalid")
        }
        saijiki = displayCategories
        let bundle = try PluginPackageRepository.call(.object(["action": .string("bundled_nature")]))
        guard bundle["outcome"].string == "ok", let document = bundle["text"].string else { throw HostError("bundled_plugins_invalid") }
        let parsed = try PluginPackageRepository.call(.object(["action": .string("read_stored"), "document": .string(document)]))
        guard parsed["outcome"].string == "ok", let entries = parsed["package"]["words"].array else { throw HostError("bundled_plugins_invalid") }
        let bundled = entries.compactMap { word -> PluginWord? in
            let path = word["preview"].string ?? ""
            let highResolution = path.hasSuffix(".png") ? String(path.dropLast(4)) + "@2x.png" : path
            let data = (bundle["pictures"][highResolution].string ?? bundle["pictures"][path].string).flatMap { Data(base64Encoded: $0) }
            return InstalledPluginPackage.pluginWord(word, packageID: "Nature.leaves", previewURL: nil, previewData: data)
        }
        guard bundled.count == entries.count else { throw HostError("bundled_plugins_invalid") }
        bundledPluginWords = bundled
        installedPluginPackages = try pluginDataDirectory.map { try PluginPackageRepository(dataDirectory: $0).load() } ?? []
        pluginWords = bundled + installedPluginPackages.flatMap { $0.pluginWords() }
    }

    static let defaultRender: ExactJSON = {
        let request: ExactJSON = .object(["action": .string("pipeline_manifest"), "kind": .string("ddl"), "language": .string("en"),
            "catalog": .object(["id": .string("default"), "mode": .string("fixed")]), "render_seed": .string("0"),
            "composition_read": .bool(true), "route": .string("stages"), "reads_images": .bool(false)])
        guard let output = try? PipelineDefaults.call(request), output["render"].object != nil else { preconditionFailure("Core render defaults unavailable") }
        return output["render"]
    }()

    var catalogs: [ColorCatalogOption] {
        catalogRecords.compactMap { item in
            guard let id = item["id"] as? String, let name = item["name"] as? String else { return nil }
            let palette = (item["palette"] as? [[String: Any]] ?? []).compactMap { color -> ColorCatalogSwatch? in
                guard let code = color["code"] as? String, let name = color["name"] as? String else { return nil }
                return ColorCatalogSwatch(code: code, name: name, japaneseName: color["name_ja"] as? String)
            }
            return ColorCatalogOption(id: id, name: name, detail: item["sub"] as? String ?? "",
                japaneseDetail: item["sub_ja"] as? String, palette: palette)
        }
    }

    var canvases: [CanvasOption] {
        guard let body = registry["registry"] as? [String: Any],
              let records = body["formats"] as? [[String: Any]] else { return [] }
        return records.compactMap { item in
            guard let id = item["id"] as? String, let width = item["width_units"] as? UInt32,
                  let height = item["height_units"] as? UInt32 else { return nil }
            let display = productReference.canvasMetadata[id]
            return CanvasOption(id: id, name: display?.label ?? id, widthRatio: width, heightRatio: height,
                                category: display?.category ?? "Other", intentJa: display?.intentJa ?? id,
                                intentEn: display?.intentEn ?? id)
        }
    }

    struct BatchInvariant: Sendable {
        let catalogs: [String: ExactJSON]
        let settings: HostSettings
    }

    func batchInvariant(languages: Set<String>, settings: HostSettings) throws -> BatchInvariant {
        var catalogs: [String: ExactJSON] = [:]
        for language in languages { catalogs[language] = try macroCatalogValue(language: language, settings: settings) }
        return BatchInvariant(catalogs: catalogs, settings: settings)
    }

    func reseedBatchRequest(_ template: GenerationRequest, seed: String, language: String,
                            invariant: BatchInvariant) throws -> GenerationRequest {
        guard let parsed = UInt64(seed), String(parsed) == seed else { throw HostError("invalid_seed") }
        let options = try ExactJSON(data: template.renderOptions)
        guard let selected = options["catalog_id"].string, let canvas = options["canvas_aspect_id"].string else { throw HostError("color_catalogs_invalid") }
        let built = try request(inputMode: "description", source: "", description: template.description, language: language,
            catalogID: selected, canvasID: canvas, seed: seed, wild: options["wild"].bool ?? false, settings: invariant.settings,
            catalogMode: template.catalogMode ?? "fixed", batchInvariant: invariant, batchSelectedCatalog: selected,
            route: template.drawRoute ?? "stages", readsImages: template.descriptionReview == true, kotei: template.kotei == true,
            placement: try template.savedPositionNotation())
        var result = template
        result.configuration = built.configuration; result.renderOptions = built.renderOptions; result.renderColorMaps = built.renderColorMaps
        return result
    }

    func request(inputMode: String, source: String, description: String, language: String,
                 catalogID: String, canvasID: String, seed: String, wild: Bool,
                 settings: HostSettings, parentWorkID: String? = nil, derivationKind: String = "new",
                 catalogMode: String = "fixed", sketch: SketchRequest = .off,
                 savedConfiguration: Data? = nil, importedPlugins: [ImportedMacroDefinition] = [],
                 compositionSeed: String? = nil, batchInvariant: BatchInvariant? = nil,
                 batchSelectedCatalog: String? = nil, route: String = "stages", readsImages: Bool = false,
                 canvasFit: String? = nil, parentCompositionSeed: String? = nil,
                 parentCatalogID: String? = nil, parentColorMap: Data? = nil,
                 parentRenderOptions: Data? = nil, parentClipPolicy: Data? = nil,
                 kotei: Bool = false, placement: String = "words") throws -> GenerationRequest {
        if derivationKind != "new" { try CoreDerivations.requireWritable(derivationKind) }
        let selectedID: String
        if catalogMode == "random" {
            guard let id = batchSelectedCatalog ?? catalogs.filter({ $0.id != catalogID }).randomElement()?.id else { throw HostError("catalog_selection_unavailable") }
            selectedID = id
        } else { selectedID = catalogID }
        let saved = try savedConfiguration.map { try ExactJSON(data: $0) }
        guard ["en", "ja"].contains(language), ["fixed", "auto", "random"].contains(catalogMode) else {
            throw HostError("installation_defaults_invalid")
        }
        let actualSeed = seed.isEmpty ? String(UInt64.random(in: 0...((UInt64(1) << 53) - 1))) : seed
        guard let parsedSeed = UInt64(actualSeed), String(parsedSeed) == actualSeed else { throw HostError("invalid_seed") }
        if let compositionSeed {
            guard let parsed = UInt64(compositionSeed), String(parsed) == compositionSeed else { throw HostError("invalid_composition_seed") }
        }
        var plugins: ExactJSON = .object([:])
        if let catalog = batchInvariant?.catalogs[language], let entries = catalog["entries"].array {
            plugins["definitions"] = .array(entries.map { $0["definition"] })
            plugins["macro_summaries"] = .array(entries.map { $0["summary"] })
        } else {
            try updatePluginDefinitions(in: &plugins, language: language, settings: settings,
                                        importedPlugins: saved == nil && inputMode == "ddl" ? importedPlugins : [])
        }
        let limits = drawingLimitDefinition.normalized(settings.drawingLimits).mapValues { ExactJSON.number(String($0)) }
        var input: ExactJSON = .object(["action": .string("pipeline_manifest"), "kind": .string(inputMode), "language": .string(language),
            "canvas_format_id": .string(canvasID), "catalog": .object(["id": .string(selectedID), "mode": .string(catalogMode == "auto" ? "auto" : "fixed")]),
            "render_seed": .string(actualSeed), "composition_read": .bool(saved?["composition"]["read"].bool ?? true),
            "route": .string(route), "reads_images": .bool(readsImages), "limits": .object(limits),
            "definitions": plugins["definitions"], "macro_summaries": plugins["macro_summaries"]])
        // The core reads which paint the work's words fix; an image has only a note.
        if inputMode != "image", !description.isEmpty { input["description"] = .string(description) }
        if let compositionSeed { input["composition_seed"] = .string(compositionSeed) }
        // The process words (P9, 2026-12-06): the core adds them to the writer's configuration for read and draw only.
        // Off sends nothing, so an off configuration is the one before the key existed.
        if kotei { input["kotei"] = .bool(true) }
        if inputMode == "description", route == "read_and_draw" { input["placement"] = .string(placement) }
        if let fit = canvasFit ?? (inputMode == "image" ? "contain" : nil) { input["canvas_fit"] = .string(fit) }
        if let saved {
            let colorMap = try parentColorMap.map { try ExactJSON(data: $0) } ?? .null
            input["parent"] = .object(["config": saved, "composition_seed": parentCompositionSeed.map(ExactJSON.string) ?? .null,
                "catalog_id": parentCatalogID.map(ExactJSON.string) ?? .null, "color_map": colorMap])
        }
        let result = try PipelineDefaults.call(input)
        let config = result["config"]
        let maps = result["color_maps"]
        var render = result["render"]
        if let parentRenderOptions { render["options"] = try ExactJSON(data: parentRenderOptions) }
        if let parentClipPolicy { render["clip"] = try ExactJSON(data: parentClipPolicy) }
        guard let colorMaps = maps.object else { throw HostError("color_catalogs_invalid") }
        let rendered = try PipelineDefaults.call(.object(["action": .string("render_options"), "compiler_options": config["compiler"],
                                                          "color_maps": maps, "render": render]))
        var options = rendered["options"]
        options["render_seed"] = .string(actualSeed); options["wild"] = .bool(wild)
        let description = description.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace)
        let authoring: GenerationAuthoring = inputMode == "ddl"
            ? .directDDL(source) : .description(description, autoCatalog: catalogMode == "auto", sketch: sketch)
        let pluginState = try pluginWorkContext(language: language, settings: settings, importedPlugins: saved == nil && inputMode == "ddl" ? importedPlugins : [])
        var request = GenerationRequest(authoring: authoring, configuration: config.data,
            renderOptions: options.data, clipPolicy: rendered["clip"].data,
            models: settings.models, providers: settings.providers, renderColorMaps: colorMaps.mapValues(\.data),
            description: description, parentWorkID: parentWorkID,
            derivationKind: derivationKind,
            disabledPluginNames: (pluginState["disabled"].array ?? []).compactMap(\.string),
            enabledPluginNames: (pluginState["enabled"].array ?? []).compactMap(\.string),
            pluginNames: try JSONDecoder().decode([PluginDiagnosticName].self, from: pluginState["plugin_names"].data),
            provenance: GenerationProvenance(ddlVersion: productReference.versions["ddlSpec"],
                ddlEngineVersion: productReference.versions["ddlEngine"],
                build: Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String,
                referenceBuild: productReference.build),
            declareCanvas: inputMode == "ddl" && parentWorkID == nil ? true : nil)
        request.catalogMode = catalogMode
        request.kotei = kotei ? true : nil
        return request
    }

    func macroCatalog(language: String, settings: HostSettings = .init(), importedPlugins: [ImportedMacroDefinition] = []) throws -> [String: Any] {
        try Self.object(macroCatalogValue(language: language, settings: settings, importedPlugins: importedPlugins).data)
    }

    func updatePluginDefinitions(in configuration: inout ExactJSON, language: String, settings: HostSettings,
                                 importedPlugins: [ImportedMacroDefinition] = []) throws {
        let catalog = try macroCatalogValue(language: language, settings: settings, importedPlugins: importedPlugins)
        guard let entries = catalog["entries"].array else { throw HostError("macro_catalog_invalid") }
        configuration["definitions"] = .array(entries.map { $0["definition"] })
        configuration["macro_summaries"] = .array(entries.map { $0["summary"] })
    }

    func pluginWorkContext(language: String, settings: HostSettings, kind: String = "new", bytes: Data? = nil,
                           importedPlugins: [ImportedMacroDefinition] = []) throws -> ExactJSON {
        let packages: [ExactJSON] = installedPluginPackages.filter { !$0.rejected }.map { package in
            let words: [ExactJSON] = package.words.map { word in
                let primary = word[language == "en" ? "note_en" : "note_ja"].string ?? ""
                let fallback = word[language == "en" ? "note_ja" : "note_en"].string ?? ""
                return .object(["definition": word["definition"], "summary": .string(primary.isEmpty ? fallback : primary)])
            }
            return .object(["id": .string(package.id), "words": .array(words)])
        }
        var request: ExactJSON = .object(["action": .string("work_plugin_context"), "work_kind": .string(kind),
            "language": .string(language), "packages": .array(packages),
            "disabled_packages": .array((settings.plugins?.disabledPackageIDs ?? []).sorted().map(ExactJSON.string)),
            "imported": .array(importedPlugins.map { .object(["definition": $0.definition, "note": .string($0.note)]) })])
        if let bytes {
            guard let text = String(data: bytes, encoding: .utf8) else { throw HostError("plugin_context_invalid") }
            request[kind == "execution" ? "snapshot_bytes" : "context_bytes"] = .string(text)
        }
        if kind == "new" {
            request["manifest"] = .object(["kind": .string("ddl"), "language": .string(language),
                "catalog": .object(["id": .string("default"), "mode": .string("fixed")]),
                "render_seed": .string("0"), "composition_read": .bool(true), "route": .string("stages"), "reads_images": .bool(false)])
        }
        return try PluginWorkCore.call(request)
    }

    func macroCatalogValue(language: String, settings: HostSettings = .init(), importedPlugins: [ImportedMacroDefinition] = []) throws -> ExactJSON {
        let key = MacroCatalogKey(language: language, disabled: (settings.plugins?.disabledPackageIDs ?? []).sorted(),
                                  imported: importedPlugins)
        if let value = macroCatalogCache.value(for: key) { return value }
        let context = try pluginWorkContext(language: language, settings: settings, importedPlugins: importedPlugins)
        let definitions = context["definitions"].array ?? [], summaries = context["summaries"].array ?? []
        let canonical: [ExactJSON] = definitions.enumerated().map { index, value in
            .object(["source_id": .string("work:\(index)"), "definition_json": .string(value.text),
                     "summary": index < summaries.count ? summaries[index] : .string("")])
        }
        let request: ExactJSON = .object(["maximum_entries": .integer(max(1, definitions.count)), "language": .string(language),
            "canonical": .array(canonical), "legacy": .array([]), "bundled_packages": .array([])])
        var output = try ExactJSON(data: InkuCore.resolveMacroCatalog(request.data))
        guard output["schema"].string == "inku.macro-catalog-resolution.v1", output["error"] == .null else {
            throw HostError(output["error"].string ?? "macro_catalog_invalid")
        }
        output["diagnostics"] = context["diagnostics"]
        output["locks"] = context["locks"]
        macroCatalogCache.store(output, for: key)
        return output
    }

    /// Every catalog's render color map, for the core to fill an imported work that left its map empty.
    func workPackColorMaps() throws -> Data {
        try Self.bytes(Dictionary(uniqueKeysWithValues: catalogRecords.map { item -> (String, [String: String]) in
            guard let id = item["id"] as? String else { throw HostError("color_catalogs_invalid") }
            guard let map = item["render_color_map"] as? [String: String] else { throw HostError("color_catalogs_invalid") }
            return (id, map)
        }))
    }

    func workPackRenderDefaults() throws -> Data {
        return ExactJSON.object(["canvas_height": Self.defaultRender["options"]["canvas"]["height"], "clip": Self.defaultRender["clip"]]).data
    }

    func replayOptions(catalogID: String, canvasID: String) throws -> ReplayOptions {
        guard let record = catalogRecords.first(where: { $0["id"] as? String == catalogID }),
              let canvas = canvases.first(where: { $0.id == canvasID }) else {
            throw HostError("replay_options_invalid")
        }
        guard let baseHeight = Self.defaultRender["options"]["canvas"]["height"].number.flatMap(Double.init) else {
            throw HostError("installation_defaults_invalid")
        }
        guard let map = record["render_color_map"] as? [String: String] else { throw HostError("color_catalogs_invalid") }
        return ReplayOptions(catalogID: catalogID, colorMap: try Self.bytes(map), canvasID: canvasID,
            widthRatio: canvas.widthRatio, heightRatio: canvas.heightRatio,
            canvasWidth: Self.canvasWidth(height: baseHeight, canvas: canvas), canvasHeight: baseHeight)
    }

    /// Server keeps the manifest height and derives the width with Python's half-to-even round.
    static func canvasWidth(height: Double, canvas: CanvasOption) -> Double {
        (height * Double(canvas.widthRatio) / Double(canvas.heightRatio)).rounded(.toNearestOrEven)
    }

    static func object(_ data: Data) throws -> [String: Any] {
        guard let value = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw HostError("expected_json_object")
        }
        return value
    }
    static func bytes(_ value: Any) throws -> Data {
        guard JSONSerialization.isValidJSONObject(value) else { throw HostError("invalid_json_value") }
        return try JSONSerialization.data(withJSONObject: value, options: [.sortedKeys, .withoutEscapingSlashes])
    }
}
