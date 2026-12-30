import Foundation

/// A service's saved model catalog, using the provider's unmodified model ID.
public struct ProviderModelSettings: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var label: String
    public var recommendationLevel: Int?
    public var recommendationLLM: Int?
    public var recommendationStage1: Int?
    public var recommendationStage2: Int?
    public var drawingQualityLLM: Int?
    public var speedClass: String?
    public var speedLabel: String?
    public var commentJA: String?
    public var commentEN: String?
    public var eol: Bool?
    public var eolDate: String?
    public var labels: [String]
    public var speedLLMSeconds: Double?
    public var costUSDLLM: Double?
    /// The core's list gave this row's 0 costs (a `cost_free` provider or row, the author 2026-12-08).
    /// Such a 0 is no measurement: it is neither sent back for labels nor stored, as the core's `normalize_models` drops it.
    public var costFree: Bool?
    public var catalogMeasurementPresent: Bool?

    public init(id: String, label: String? = nil,
                recommendationLevel: Int? = nil, recommendationLLM: Int? = nil,
                recommendationStage1: Int? = nil,
                recommendationStage2: Int? = nil, speedClass: String? = nil,
                speedLabel: String? = nil, commentJA: String? = nil, commentEN: String? = nil,
                eol: Bool? = nil, eolDate: String? = nil,
                labels: [String] = [],
                speedLLMSeconds: Double? = nil,
                costUSDLLM: Double? = nil,
                drawingQualityLLM: Int? = nil, costFree: Bool? = nil,
                catalogMeasurementPresent: Bool? = nil) {
        self.drawingQualityLLM = drawingQualityLLM
        self.id = id; self.label = label ?? id
        self.recommendationLevel = recommendationLevel; self.recommendationLLM = recommendationLLM
        self.recommendationStage1 = recommendationStage1
        self.recommendationStage2 = recommendationStage2; self.speedClass = speedClass
        self.speedLabel = speedLabel; self.commentJA = commentJA; self.commentEN = commentEN
        self.eol = eol; self.eolDate = eolDate
        self.labels = labels
        self.speedLLMSeconds = speedLLMSeconds
        self.costUSDLLM = costUSDLLM
        self.costFree = costFree
        self.catalogMeasurementPresent = catalogMeasurementPresent
    }

    public var resolvedLabels: [ModelCatalogLabelDefinition] { ModelCatalogLabels.resolve(for: self) }
    public var modelFold: String? { SharedModelCatalog.decision(for: self).fold }
    public var isSelectable: Bool { !SharedModelCatalog.decision(for: self).selection.unselectable }
    public var isPublishable: Bool { isSelectable }

    public var hasCatalogMeasurement: Bool { !SharedModelCatalog.measurementKeys.isDisjoint(with: coreCatalogRecord.keys) }

    /// Translate stored labels and local observations into the Server-shaped core input.
    public var coreCatalogRecord: [String: Any] {
        var record: [String: Any] = ["id": id, "label": label]
        var stored = Set(labels)
        if let eol { if eol { stored.insert("eol") } else { stored.remove("eol") } }
        for (label, key) in [("legacy", "legacy"), ("not_supported", "not_supported"), ("eol", "eol")] where stored.contains(label) { record[key] = true }
        let given = { (value: Double?) -> Double? in costFree == true && value == 0 ? nil : value }
        let measurements: [(String, Any?)] = [
            ("recommendation_level", recommendationLevel), ("recommendation_llm", recommendationLLM),
            ("recommendation_stage1", recommendationStage1),
            ("recommendation_stage2", recommendationStage2), ("speed_class", speedClass), ("speed_label", speedLabel),
            ("comment_ja", commentJA), ("comment_en", commentEN),
            ("speed_llm_seconds", speedLLMSeconds),
            ("cost_usd_llm", given(costUSDLLM)), ("drawing_quality_llm", drawingQualityLLM)]
        for (key, value) in measurements { if let value { record[key] = value } }
        if let eolDate { record["eol_date"] = eolDate }
        if let eol { record["eol"] = eol }
        if catalogMeasurementPresent == true && measurements.allSatisfy({ $0.1 == nil }) { record["recommendation_level"] = NSNull() }
        return record
    }

    public func catalogLevel(stage: String = "none") -> Int? {
        guard let value = SharedModelCatalog.decision(for: self).selection.levels["llm"]?[stage], value > 0 else { return nil }
        return Int(value)
    }
    public func catalogTier(stage: String = "none") -> Int? {
        guard let value = SharedModelCatalog.decision(for: self).selection.tiers["llm"]?[stage], value > 0 else { return nil }
        return value
    }
    /// Drawing quality's tier (the author and Fable's marks, 2026-12-05); it never orders the list.
    public func catalogDrawingTier() -> Int? {
        let tier = SharedModelCatalog.decision(for: self).selection.drawing?.tier ?? 0
        return tier > 0 ? tier : nil
    }
    public func catalogSortKey(stage: String = "none") -> String {
        guard let key = SharedModelCatalog.decision(for: self).selection.sortKeys["llm"]?[stage] else {
            preconditionFailure("Core model catalog sort key unavailable")
        }
        return key
    }

    public func validate() throws {
        let response = try ProviderCoreSettings.call("normalize_models", ["models": [coreCatalogRecord]])
        guard !(response["models"] as? [[String: Any]] ?? []).isEmpty else { throw HostError("provider_model_settings_invalid") }
    }

    private enum CodingKeys: String, CodingKey {
        case id, label, recommendationLevel, recommendationLLM
        case recommendationStage1, recommendationStage2, drawingQualityLLM, speedClass, speedLabel, commentJA, commentEN
        case eol, eolDate
        case labels, speedLLMSeconds, costUSDLLM, costFree
        case catalogMeasurementPresent
    }

    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        id = try values.decode(String.self, forKey: .id)
        label = try values.decodeIfPresent(String.self, forKey: .label) ?? id
        recommendationLevel = try values.decodeIfPresent(Int.self, forKey: .recommendationLevel)
        recommendationLLM = try values.decodeIfPresent(Int.self, forKey: .recommendationLLM)
        recommendationStage1 = try values.decodeIfPresent(Int.self, forKey: .recommendationStage1)
        recommendationStage2 = try values.decodeIfPresent(Int.self, forKey: .recommendationStage2)
        drawingQualityLLM = try values.decodeIfPresent(Int.self, forKey: .drawingQualityLLM)
        speedClass = try values.decodeIfPresent(String.self, forKey: .speedClass)
        speedLabel = try values.decodeIfPresent(String.self, forKey: .speedLabel)
        commentJA = try values.decodeIfPresent(String.self, forKey: .commentJA)
        commentEN = try values.decodeIfPresent(String.self, forKey: .commentEN)
        eol = try values.decodeIfPresent(Bool.self, forKey: .eol)
        eolDate = try values.decodeIfPresent(String.self, forKey: .eolDate)
        labels = try values.decodeIfPresent([String].self, forKey: .labels) ?? []
        speedLLMSeconds = try values.decodeIfPresent(Double.self, forKey: .speedLLMSeconds)
        costUSDLLM = try values.decodeIfPresent(Double.self, forKey: .costUSDLLM)
        costFree = try values.decodeIfPresent(Bool.self, forKey: .costFree)
        catalogMeasurementPresent = try values.decodeIfPresent(Bool.self, forKey: .catalogMeasurementPresent)
    }
}
