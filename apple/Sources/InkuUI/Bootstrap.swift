import Foundation
import CryptoKit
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

// All stored bootstrap resources are immutable after construction.
struct Bootstrap: @unchecked Sendable {
    private let manifest: [String: Any]
    private let catalogRecords: [[String: Any]]
    private let registry: [String: Any]
    private let macroSources: [String: Any]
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
        manifest = try Self.coreDefaultsManifest(resource("server-defaults"))
        let reference = try JSONDecoder().decode(ProductReference.self, from: resource("ui-reference"))
        productReference = reference
        guard reference.schema == "inku.apple-ui-reference.v1", let drawingLimits = manifest["drawing_limits"] else {
            throw HostError("installation_defaults_invalid")
        }
        drawingLimitDefinition = try JSONDecoder().decode(DrawingLimitDefinition.self, from: Self.bytes(drawingLimits))
        guard let records = try JSONSerialization.jsonObject(with: resource("color-catalogs")) as? [[String: Any]] else {
            throw HostError("color_catalogs_invalid")
        }
        catalogRecords = records
        registry = try Self.object(InkuCore.canvasRegistry)
        macroSources = try Self.object(resource("macro-sources"))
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
                    descriptionJa: displayDescription?["ja"], descriptionEn: displayDescription?["en"])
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

    static func coreDefaultsManifest(_ data: Data) throws -> [String: Any] {
        var manifest = try ExactJSON(data: data)
        let defaults = PipelineDefaults.value
        let limits = defaults["limits"]
        var drawing = manifest["drawing_limits"]
        drawing["defaults"] = limits["defaults"]
        drawing["absoluteMaximum"] = limits["absolute_maximum"]
        drawing["budgetMapping"] = limits["budget_mapping"]
        drawing["normalization"] = limits["normalization"]
        drawing["groups"] = .array((limits["groups"].array ?? []).map { .object(["id": $0["group"], "fields": $0["fields"]]) })
        manifest["drawing_limits"] = drawing
        manifest["host_limits"] = defaults["host_limits"]
        manifest["provider"] = defaults["answer_tokens"]
        var render = manifest["render"]
        render["clip"] = defaults["clip"]
        manifest["render"] = render
        var pipeline = manifest["pipeline"]
        for (name, retry) in defaults["retry"].object ?? [:] { pipeline[name + "_retry"] = retry }
        pipeline["envelope_limits"] = defaults["envelope_limits"]
        pipeline["prompt_limits"] = defaults["prompt_limits"]
        var compiler = pipeline["compiler"]
        compiler["macro_expansion_limits"] = defaults["macro_expansion_limits"]
        var maximum = limits["structural"].object ?? [:]
        for (field, name) in limits["budget_mapping"].object ?? [:] {
            if let key = name.string { maximum[field] = limits["defaults"][key] }
        }
        var hard = compiler["hard_resource_policy"]
        var budget = hard["budget"]; budget["maximum"] = .object(maximum); hard["budget"] = budget
        compiler["hard_resource_policy"] = hard
        var operational = compiler["operational_resource_budget"]; operational["maximum"] = .object(maximum)
        compiler["operational_resource_budget"] = operational
        pipeline["compiler"] = compiler
        manifest["pipeline"] = pipeline
        return try Self.object(manifest.data)
    }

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

    // Server color_catalogs.render_color_map_for_catalog uses the base map for
    // fallbacks and every named palette entry for seeded work-color assignment.
    // Keep names verbatim and later duplicate names authoritative, as on Server.
    private static func renderColorMap(for record: [String: Any]) throws -> [String: String] {
        guard var map = record["map"] as? [String: String],
              let palette = record["palette"] as? [[String: Any]] else {
            throw HostError("color_catalogs_invalid")
        }
        for color in palette {
            guard let name = color["name"] as? String, let code = color["code"] as? String else {
                throw HostError("color_catalogs_invalid")
            }
            map["palette:" + name] = code
        }
        return map
    }

    /// Server `_paint_names`: the catalog's names of the palette's observed paints, in their order; a paint the
    /// catalog does not name is null.
    static func withPaintNames(_ palette: Any?, record: [String: Any], language: String) -> Any? {
        guard var palette = palette as? [String: Any] else { return palette }
        let key = language == "ja" ? "name_ja" : "name"
        var named: [String: String] = [:]
        for entry in record["palette"] as? [[String: Any]] ?? [] {
            guard let code = entry["code"] as? String else { continue }
            let name = (entry[key] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? entry["name"] as? String
            named[code.lowercased()] = name
        }
        palette["paints"] = (palette["observations"] as? [[String: Any]] ?? []).map { observation -> Any in
            let rgb = (observation["concrete_rgb"] as? [Any] ?? []).compactMap { ($0 as? NSNumber)?.intValue }
            guard rgb.count == 3 else { return NSNull() }
            return named[String(format: "#%02x%02x%02x", rgb[0], rgb[1], rgb[2])] ?? NSNull()
        }
        return palette
    }

    struct BatchInvariant: Sendable {
        let maps: [String: [String: String]]
        let encodedMaps: [String: Data]
        let catalogs: [String: ExactJSON]
    }

    func batchInvariant(languages: Set<String>, settings: HostSettings) throws -> BatchInvariant {
        var maps: [String: [String: String]] = [:]
        var encoded: [String: Data] = [:]
        for record in catalogRecords {
            guard let id = record["id"] as? String else { throw HostError("color_catalogs_invalid") }
            let map = try Self.renderColorMap(for: record)
            maps[id] = map; encoded[id] = try Self.bytes(map)
        }
        var catalogs: [String: ExactJSON] = [:]
        for language in languages { catalogs[language] = try macroCatalogValue(language: language, settings: settings) }
        return BatchInvariant(maps: maps, encodedMaps: encoded, catalogs: catalogs)
    }

    func reseedBatchRequest(_ template: GenerationRequest, seed: String, language: String,
                            invariant: BatchInvariant) throws -> GenerationRequest {
        guard let parsed = UInt64(seed), String(parsed) == seed else { throw HostError("invalid_seed") }
        var request = template
        var options = try Self.object(request.renderOptions)
        guard let selected = options["catalog_id"] as? String else { throw HostError("color_catalogs_invalid") }
        options["render_seed"] = seed
        request.renderOptions = try Self.bytes(options)
        var config = try ExactJSON(data: request.configuration)
        let host = config["compiler"]["host"]
        let background = try Self.object(host.data)["background"] ?? "white"
        let hasColors = config["colors"].object != nil
        func palette(_ id: String) throws -> ExactJSON {
            guard let map = invariant.maps[id], let record = catalogRecords.first(where: { $0["id"] as? String == id }) else {
                throw HostError("color_catalogs_invalid")
            }
            let value = try Self.object(InkuCore.resolvePalette(Self.bytes([
                "color_map": map, "catalog_id": id, "render_seed": seed, "background": background,
            ])))
            let named = hasColors ? Self.withPaintNames(value, record: record, language: language) ?? value : value
            return try ExactJSON(data: Self.bytes(named))
        }
        config["compiler"]["host"]["palette"] = try palette(selected)
        if hasColors { config["colors"]["render_seed"] = .string(seed) }
        if template.catalogMode == "auto" {
            config["catalog_seed"] = .string(seed)
            guard var catalogs = config["catalogs"].array else { throw HostError("color_catalogs_invalid") }
            for index in catalogs.indices {
                guard let id = catalogs[index]["prompt"]["catalog_id"].string else { throw HostError("color_catalogs_invalid") }
                catalogs[index]["resolved"]["palette"] = try palette(id)
            }
            config["catalogs"] = .array(catalogs)
        }
        request.configuration = config.data
        return request
    }

    func request(inputMode: String, source: String, description: String, language: String,
                 catalogID: String, canvasID: String, seed: String, wild: Bool,
                 settings: HostSettings, parentWorkID: String? = nil, derivationKind: String = "new",
                 catalogMode: String = "fixed", sketch: SketchRequest = .off,
                 variationAmplitude: String? = nil, variationSeed: String? = nil,
                 savedConfiguration: Data? = nil, importedPlugins: [ImportedMacroDefinition] = [],
                 compositionSeed: String? = nil, batchInvariant: BatchInvariant? = nil,
                 batchSelectedCatalog: String? = nil) throws -> GenerationRequest {
        guard variationAmplitude == nil, variationSeed == nil else {
            throw HostError("variation_retired")
        }
        if derivationKind != "new" { try CoreDerivations.requireWritable(derivationKind) }
        let selectedID: String
        if catalogMode == "random" {
            guard let id = batchSelectedCatalog ?? catalogs.filter({ $0.id != catalogID }).randomElement()?.id else { throw HostError("catalog_selection_unavailable") }
            selectedID = id
        } else { selectedID = catalogID }
        let saved = try savedConfiguration.map(Self.object)
        guard ["en", "ja"].contains(language),
              ["fixed", "auto", "random"].contains(catalogMode),
              let record = catalogRecords.first(where: { $0["id"] as? String == selectedID }),
              let canvas = canvases.first(where: { $0.id == canvasID }),
              let originalPipeline = saved ?? manifest["pipeline"] as? [String: Any],
              let originalCompiler = originalPipeline["compiler"] as? [String: Any],
              let originalHost = originalCompiler["host"] as? [String: Any],
              let render = manifest["render"] as? [String: Any],
              let defaults = render["options"] as? [String: Any],
              let base = defaults["canvas"] as? [String: Any],
              let baseHeight = base["height"] as? Double,
              let clip = render["clip"] as? [String: Any],
              let registryBody = registry["registry"] as? [String: Any] else {
            throw HostError("installation_defaults_invalid")
        }
        let colorMap = try batchInvariant?.maps[selectedID] ?? Self.renderColorMap(for: record)
        let actualSeed = seed.isEmpty ? String(UInt64.random(in: 0...((UInt64(1) << 53) - 1))) : seed
        guard let parsedSeed = UInt64(actualSeed), String(parsedSeed) == actualSeed else { throw HostError("invalid_seed") }
        if let compositionSeed {
            guard let parsed = UInt64(compositionSeed), String(parsed) == compositionSeed else { throw HostError("invalid_composition_seed") }
        }
        var config = originalPipeline
        var compiler = originalCompiler
        var host = originalHost
        host["canvas_format_id"] = canvasID
        host["canvas_format_registry_id"] = registryBody["schema"]
        host["canvas_format_registry_digest"] = registry["digest"]
        host["resolved_catalog_id"] = selectedID
        host["catalog_mode"] = selectedID == "default" ? "default" : "explicit"
        host["palette"] = try Self.object(InkuCore.resolvePalette(Self.bytes([
            "color_map": colorMap, "catalog_id": selectedID, "render_seed": actualSeed,
            "background": host["background"] ?? "white",
        ])))
        // Server `pipeline_product.py`: the color stage estimates the drawing with the seed the work is drawn with,
        // and shows each of the nine colors by the paint it draws.
        let colorStage = config["colors"] as? [String: Any]
        if var colors = colorStage {
            colors["render_seed"] = actualSeed
            config["colors"] = colors
            host["palette"] = Self.withPaintNames(host["palette"], record: record, language: language)
        }
        compiler["host"] = host
        compiler["composition_seed"] = compositionSeed.map { $0 as Any } ?? NSNull()
        if saved == nil, let selectedLimits = settings.operationalLimits {
            let bounds = try operationalLimitDefaults()
            guard selectedLimits.allSatisfy({ key, value in bounds[key].map { value <= $0 } ?? false }) else { throw HostError("invalid_operational_limits") }
            var budget = originalCompiler["operational_resource_budget"] as? [String: Any] ?? [:]
            var maximum = budget["maximum"] as? [String: Any] ?? [:]
            for (key, value) in selectedLimits { maximum[key] = value }
            budget["maximum"] = maximum
            compiler["operational_resource_budget"] = budget
        }
        if saved == nil {
            let limits = drawingLimitDefinition.normalized(settings.drawingLimits ?? [:])
            var hardPolicy = compiler["hard_resource_policy"] as? [String: Any] ?? [:]
            var hardBudget = hardPolicy["budget"] as? [String: Any] ?? [:]
            var hardMaximum = hardBudget["maximum"] as? [String: Any] ?? [:]
            var operational = compiler["operational_resource_budget"] as? [String: Any] ?? [:]
            var operationalMaximum = operational["maximum"] as? [String: Any] ?? [:]
            for (field, setting) in drawingLimitDefinition.budgetMapping {
                hardMaximum[field] = limits[setting]
                operationalMaximum[field] = limits[setting]
            }
            hardBudget["maximum"] = hardMaximum
            hardPolicy["budget"] = hardBudget
            let digest = SHA256.hash(data: try JSONSerialization.data(withJSONObject: hardBudget, options: [.sortedKeys, .withoutEscapingSlashes]))
            hardPolicy["identity"] = "host-settings:" + digest.map { String(format: "%02x", $0) }.joined()
            operational["maximum"] = operationalMaximum
            compiler["hard_resource_policy"] = hardPolicy
            compiler["operational_resource_budget"] = operational
        }
        compiler.removeValue(forKey: "stage15_variation")
        config["language"] = language
        config["compiler"] = compiler
        config["catalogs"] = [] as [Any]
        config.removeValue(forKey: "catalog_seed")
        if catalogMode == "auto" {
            config["catalog_seed"] = actualSeed
            config["catalogs"] = try catalogRecords.map { record in
                guard let id = record["id"] as? String,
                      let name = record["name"] as? String else { throw HostError("color_catalogs_invalid") }
                let map = try batchInvariant?.maps[id] ?? Self.renderColorMap(for: record)
                var resolved = host
                resolved["resolved_catalog_id"] = id
                // Server marks the default candidate "default" only through the host it shares when default is chosen.
                resolved["catalog_mode"] = id == "default" && selectedID == "default" ? "default" : "explicit"
                resolved["palette"] = try Self.object(InkuCore.resolvePalette(Self.bytes([
                    "color_map": map, "catalog_id": id, "render_seed": actualSeed, "background": host["background"] ?? "white",
                ])))
                if colorStage != nil { resolved["palette"] = Self.withPaintNames(resolved["palette"], record: record, language: language) }
                return ["prompt": ["catalog_id": id, "label": name,
                                    "description": record[language == "ja" ? "sub_ja" : "sub"] ?? ""], "resolved": resolved]
            }
        }
        let width = Self.canvasWidth(height: baseHeight, canvas: canvas)
        let options: [String: Any] = [
            "resolved_color_map": colorMap, "catalog_id": selectedID,
            "canvas": ["width": width, "height": baseHeight],
            "canvas_aspect_id": canvasID, "svg_profile": "display",
            "render_seed": actualSeed, "composition_seed": compositionSeed.map { $0 as Any } ?? NSNull(),
            "wild": wild, "error_policy": compiler["error_policy"] ?? "omit_and_continue",
        ]
        let authoring: GenerationAuthoring = inputMode == "ddl"
            ? .directDDL(source) : .description(description, autoCatalog: catalogMode == "auto", sketch: sketch)
        let colorMaps = try batchInvariant?.encodedMaps ?? Dictionary(uniqueKeysWithValues: catalogRecords.map { item -> (String, Data) in
            guard let id = item["id"] as? String else { throw HostError("color_catalogs_invalid") }
            let map = try Self.renderColorMap(for: item)
            return (id, try Self.bytes(map))
        })
        var exactConfiguration = try ExactJSON(data: Self.bytes(config))
        if saved == nil || inputMode == "description" {
            if let catalog = batchInvariant?.catalogs[language], let entries = catalog["entries"].array {
                exactConfiguration["definitions"] = .array(entries.map { $0["definition"] })
                exactConfiguration["macro_summaries"] = .array(entries.map { $0["summary"] })
            } else {
                try updatePluginDefinitions(in: &exactConfiguration, language: language, settings: settings,
                                            importedPlugins: saved == nil && inputMode == "ddl" ? importedPlugins : [])
            }
        }
        var request = GenerationRequest(authoring: authoring, configuration: exactConfiguration.data,
            renderOptions: try Self.bytes(options), clipPolicy: try Self.bytes(clip),
            models: settings.models, providers: settings.providers, renderColorMaps: colorMaps,
            description: description, parentWorkID: parentWorkID,
            derivationKind: derivationKind,
            disabledPluginNames: pluginWords.filter {
                $0.packageID.map { settings.plugins?.disabledPackageIDs.contains($0) == true } ?? false
            }.map(\.id) + Array(settings.plugins?.disabledPackageIDs ?? []),
            provenance: GenerationProvenance(ddlVersion: productReference.versions["ddlSpec"],
                ddlEngineVersion: productReference.versions["ddlEngine"],
                build: Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String,
                referenceBuild: productReference.build),
            declareCanvas: inputMode == "ddl" && parentWorkID == nil ? true : nil)
        request.catalogMode = catalogMode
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

    func macroCatalogValue(language: String, settings: HostSettings = .init(), importedPlugins: [ImportedMacroDefinition] = []) throws -> ExactJSON {
        var request = macroSources
        request["language"] = language
        let disabled = settings.plugins?.disabledPackageIDs ?? []
        request["bundled_packages"] = (macroSources["bundled_packages"] as? [String] ?? []).filter { !disabled.contains($0) }
        request["legacy"] = []
        var exact = try ExactJSON(data: Self.bytes(request))
        let installed = installedPluginPackages.filter { !disabled.contains($0.id) }.flatMap { $0.candidateWords(language: language) }
        exact["canonical"] = .array(importedPlugins.enumerated().map { $0.element.canonicalCandidate(index: $0.offset) }
                                    + (exact["canonical"].array ?? []) + installed)
        let output = try ExactJSON(data: InkuCore.resolveMacroCatalog(exact.data))
        guard output["schema"].string == "inku.macro-catalog-resolution.v1", output["error"] == .null else {
            throw HostError(output["error"].string ?? "macro_catalog_invalid")
        }
        let diagnostics = output["diagnostics"].array ?? []
        guard !diagnostics.contains(where: { $0["reason"].string == "catalog_entry_limit" || $0["source_id"].string?.hasPrefix("imported:") == true && $0["disposition"].string == "omitted" }) else {
            throw HostError("imported_macro_catalog_incomplete")
        }
        return output
    }

    func operationalLimitDefaults() throws -> [String: UInt32] {
        guard let pipeline = manifest["pipeline"] as? [String: Any], let compiler = pipeline["compiler"] as? [String: Any],
              let policy = compiler["hard_resource_policy"] as? [String: Any], let budget = policy["budget"] as? [String: Any],
              let maximum = budget["maximum"] as? [String: UInt32] else { throw HostError("installation_defaults_invalid") }
        return maximum
    }

    /// Every catalog's render color map, for the core to fill an imported work that left its map empty.
    func workPackColorMaps() throws -> Data {
        try Self.bytes(Dictionary(uniqueKeysWithValues: catalogRecords.map { item -> (String, [String: String]) in
            guard let id = item["id"] as? String else { throw HostError("color_catalogs_invalid") }
            return (id, try Self.renderColorMap(for: item))
        }))
    }

    func workPackRenderDefaults() throws -> Data {
        guard let render = manifest["render"] as? [String: Any],
              let options = render["options"] as? [String: Any],
              let canvas = options["canvas"] as? [String: Any],
              let height = canvas["height"], let clip = render["clip"] else {
            throw HostError("installation_defaults_invalid")
        }
        return try Self.bytes(["canvas_height": height, "clip": clip])
    }

    func replayOptions(catalogID: String, canvasID: String) throws -> ReplayOptions {
        guard let record = catalogRecords.first(where: { $0["id"] as? String == catalogID }),
              let canvas = canvases.first(where: { $0.id == canvasID }) else {
            throw HostError("replay_options_invalid")
        }
        guard let render = manifest["render"] as? [String: Any], let defaults = render["options"] as? [String: Any],
              let base = defaults["canvas"] as? [String: Any], let baseHeight = base["height"] as? Double else {
            throw HostError("installation_defaults_invalid")
        }
        let map = try Self.renderColorMap(for: record)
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
