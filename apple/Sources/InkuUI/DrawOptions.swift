import Foundation
import InkuHost
import InkuPersistence

/// Per-input choices have the same shape as the core's draw_defaults.
public struct DrawOptions: Codable, Equatable, Sendable {
    public struct Catalog: Codable, Equatable, Sendable {
        public var id: String
        public var mode: String
    }
    public struct Models: Codable, Equatable, Sendable {
        public var stage1: String?
        public var stage2: String?
        public var vision: String?
    }
    public var route: String
    public var sketch: String
    public var composition: String
    /// The process words (P9, 2026-12-06). A drawing default saved before
    /// the key existed reads as "off" (`init(from:)` below), so the saved
    /// defaults are kept whole.
    public var kotei: String = "off"
    public var placement: String = "words"
    public var wild: String
    public var catalog: Catalog
    public var canvasAspect: String
    public var models: Models

    static let empty = DrawOptions(route: "", sketch: "", composition: "", kotei: "", wild: "",
                                   catalog: Catalog(id: "", mode: ""), canvasAspect: "",
                                   models: Models(stage1: nil, stage2: nil, vision: nil))

    enum CodingKeys: String, CodingKey {
        case route, sketch, composition, kotei, placement, wild, catalog, models
        case canvasAspect = "canvas_aspect"
    }
}

extension DrawOptions {
    /// Missing preferences keep the other saved choices, including pre-A20 defaults.
    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(route: try container.decode(String.self, forKey: .route),
                  sketch: try container.decode(String.self, forKey: .sketch),
                  composition: try container.decode(String.self, forKey: .composition),
                  kotei: try container.decodeIfPresent(String.self, forKey: .kotei) ?? "off",
                  placement: try container.decodeIfPresent(String.self, forKey: .placement) ?? "words",
                  wild: try container.decode(String.self, forKey: .wild),
                  catalog: try container.decode(Catalog.self, forKey: .catalog),
                  canvasAspect: try container.decode(String.self, forKey: .canvasAspect),
                  models: try container.decode(Models.self, forKey: .models))
    }
}

/// Web INPUT_PANEL_ORDER, shared by the canvas strip and its ordering check.
enum DrawOptionPresentation {
    static let inputOrder = ["canvas_aspect", "models", "catalog", "route", "sketch", "composition", "placement", "wild"]
    static func keys(isImage: Bool) -> [String] {
        inputOrder.filter { !isImage || !["route", "sketch", "composition", "placement"].contains($0) }
    }
}

extension DisplaySettings {
    func positionNotationLabel(_ value: String?) -> String? {
        switch value {
        case "words": webCopy("placementWords", "言葉と数")
        case "numbers": webCopy("placementNumbers", "数だけ")
        default: nil
        }
    }
}

enum DrawOptionsCore {
    static let keys = (try! call("release_defaults"))["draw_options"] as! [String]
    static let release: [String: DrawOptions] = {
        let response = try! call("release_defaults")
        let release = response["release"] as! [String: Any]
        return try! decode([String: DrawOptions].self, release["tabs"])
    }()
    static func call(_ action: String, _ fields: [String: Any] = [:]) throws -> [String: Any] {
        try ProviderCoreSettings.call(action, fields)
    }

    static func decode<T: Decodable>(_ type: T.Type, _ value: Any?) throws -> T {
        guard let value else { throw HostError("draw_options_invalid") }
        return try JSONDecoder().decode(type, from: JSONSerialization.data(withJSONObject: value, options: [.sortedKeys]))
    }

    static func object<T: Encodable>(_ value: T) throws -> Any {
        try JSONSerialization.jsonObject(with: JSONEncoder().encode(value))
    }

    static func providers(_ settings: HostSettings) -> [String: Any] {
        Dictionary(uniqueKeysWithValues: settings.providers.map { provider in
            (provider.id, ["models": (provider.models ?? []).map { ["id": $0.id] }])
        })
    }

    static func legacySettings(_ settings: HostSettings, preferences: DisplayPreferences) throws -> [String: Any] {
        var legacy: [String: Any] = [:]
        let known = providers(settings)
        // The core decides whether a reference carries a provider prefix (`model_catalog` `split_ref`).
        func putModel(_ value: String?, provider: String, model: String) throws {
            guard let value, !value.isEmpty else { return }
            let split = try call("split_ref", ["ref": value, "providers": known])
            guard let head = split["provider"] as? String, let rest = split["model"] as? String else { return }
            legacy[provider] = head
            legacy[model] = rest
        }
        try putModel(settings.models.stage1Model, provider: "stage1_provider", model: "stage1_model")
        try putModel(preferences.visionModelReference ?? preferences.legacyImageVisionModelReference,
                     provider: "vision_provider", model: "vision_model")
        if preferences.nextCatalogMode == "auto" { legacy["color_catalog_id"] = "auto" }
        else if let id = preferences.nextCatalogID { legacy["color_catalog_id"] = id }
        if let defaults = preferences.drawDefaults { legacy["draw_defaults"] = try object(defaults) }
        return legacy
    }

    static func normalized(settings: HostSettings, preferences: DisplayPreferences, colorIDs: [String]) throws -> [String: DrawOptions] {
        let legacy = try legacySettings(settings, preferences: preferences)
        let response = try call("normalize_user", ["settings": legacy, "color_ids": colorIDs,
                                                    "providers": providers(settings)])
        return try decode([String: DrawOptions].self, (response["settings"] as? [String: Any])?["draw_defaults"])
    }

    static func update(_ defaults: [String: DrawOptions], settings: HostSettings,
                       preferences: DisplayPreferences, colorIDs: [String]) throws -> [String: DrawOptions] {
        let response = try call("update_user", ["settings": legacySettings(settings, preferences: preferences),
            "patch": ["draw_defaults": object(defaults)], "color_ids": colorIDs, "providers": providers(settings)])
        return try decode([String: DrawOptions].self, (response["settings"] as? [String: Any])?["draw_defaults"])
    }

    /// `resolvedCatalogMode`: the mode the run resolved, from the saved context (`resolvedCatalogMode(configuration:)`).
    /// With `auto_fallback_default` and a requested `auto`, the core marks the catalog `fallback` (I-730).
    static func recorded(_ work: InkuPersistence.SavedWork, isImage: Bool, resolvedCatalogMode: String? = nil) throws -> [String: Any] {
        var record: [String: Any] = [:]
        record["draw_route"] = work.drawRoute
        if !isImage { record["placement"] = work.positionNotation }
        record["sketch_requested"] = work.sketchRequested
        record["composition_requested"] = work.compositionRequested
        record["kotei_requested"] = work.koteiRequested
        record["catalog_mode"] = work.catalogMode
        record["render_color_catalog_id"] = work.renderColorCatalogID
        record["catalog_id"] = work.catalogID
        record["render_canvas_aspect_id"] = work.renderCanvasAspectID
        record["render_canvas_aspect"] = work.renderCanvasAspect
        record["stage1_model"] = work.stage1Model
        record["stage2_model"] = work.stage2Model
        if let wild = work.renderWild { record["render_wild"] = wild ? "1" : "0" }
        if isImage { record["image_ddl"] = [:] }
        if let resolvedCatalogMode { record["resolved_catalog_mode"] = resolvedCatalogMode }
        let result = try call("options_of_work", ["record": record])
        guard let options = result["options"] as? [String: Any] else { throw HostError("draw_options_invalid") }
        return options
    }

    /// The catalog mode a saved run resolved (`config.compiler.host.catalog_mode`), such as
    /// `auto_fallback_default` when its automatic choice fell back to the default (I-730).
    static func resolvedCatalogMode(configuration: Data) -> String? {
        (try? ExactJSON(data: configuration))?["compiler"]["host"]["catalog_mode"].string
    }

    /// Whether recorded options say the automatic catalog choice fell back to the default.
    static func catalogFellBack(_ options: [String: Any]?) -> Bool {
        ((options?["catalog"] as? [String: Any])?["fallback"] as? Bool) == true
    }

    static func forRecorded(_ options: [String: Any], tab: String, defaults: [String: DrawOptions]) throws -> DrawOptions {
        let result = try call("options_for_recorded", ["options": options, "tab": tab, "defaults": object(defaults)])
        return try decode(DrawOptions.self, result["options"])
    }
}
