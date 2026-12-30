import Foundation
import InkuHost
import InkuUI

@MainActor func runModelCatalogChecks(casesURL: URL) async throws {
    // The old two-flag selector missed four labels, metadata and ChatGPT evaluations.
    // Exercise the shared cases through Swift's record conversion and the real core.
    let data = try Data(contentsOf: casesURL)
    guard let fixture = try JSONSerialization.jsonObject(with: data) as? [String: Any],
          fixture["schema"] as? String == "inku.model-catalog-cases.v1",
          let cases = fixture["cases"] as? [[String: Any]], cases.count == 9 else {
        throw CheckFailure.message("Shared model catalog cases unavailable")
    }
    for item in cases {
        guard let record = item["model"] as? [String: Any],
              let expectedLabels = item["labels"] as? [String],
              let expectedPublishable = item["publishable"] as? Bool else {
            throw CheckFailure.message("Shared model catalog case malformed")
        }
        let model = try ModelGuidanceCatalog.modelSettings(recordData: JSONSerialization.data(withJSONObject: record))
        guard model.resolvedLabels.map(\.id) == expectedLabels,
              model.modelFold == item["fold"] as? String,
              model.isSelectable == expectedPublishable else {
            throw CheckFailure.message("Model catalog rules disagree: \(item["name"] as? String ?? "unnamed")")
        }
    }

    for item in fixture["drawing_cases"] as? [[String: Any]] ?? [] {
        guard let record = item["model"] as? [String: Any], let tier = item["tier"] as? Int else {
            throw CheckFailure.message("Shared drawing quality case malformed")
        }
        let model = try ModelGuidanceCatalog.modelSettings(recordData: JSONSerialization.data(withJSONObject: record))
        guard (model.catalogDrawingTier() ?? 0) == tier else {
            throw CheckFailure.message("Drawing quality disagrees: \(item["name"] as? String ?? "unnamed")")
        }
    }

    guard let selectionCases = fixture["selection_cases"] as? [[String: Any]],
          let sortCases = fixture["sort_cases"] as? [[String: Any]] else {
        throw CheckFailure.message("Shared model selection cases unavailable")
    }
    for item in selectionCases {
        guard let record = item["model"] as? [String: Any],
              let stage = item["stage"] as? String, let level = item["level"] as? Int,
              let unselectable = item["unselectable"] as? Bool else {
            throw CheckFailure.message("Shared model selection case malformed")
        }
        let model = try ModelGuidanceCatalog.modelSettings(recordData: JSONSerialization.data(withJSONObject: record))
        guard !model.isSelectable == unselectable,
              (model.catalogLevel(stage: stage) ?? 0) == level else {
            throw CheckFailure.message("Model selection disagrees: \(item["name"] as? String ?? "unnamed")")
        }
    }
    for item in sortCases {
        guard let records = item["models"] as? [[String: Any]], let order = item["order"] as? [String] else {
            throw CheckFailure.message("Shared model sort case malformed")
        }
        let models = try records.map { try ModelGuidanceCatalog.modelSettings(recordData: JSONSerialization.data(withJSONObject: $0)) }
        let sorted = models.enumerated().sorted { left, right in
            let a = left.element.catalogSortKey(), b = right.element.catalogSortKey()
            return a == b ? left.offset < right.offset : a < b
        }.map { $0.element.id }
        guard sorted == order else { throw CheckFailure.message("Model sort disagrees: \(item["name"] as? String ?? "unnamed")") }
    }

    let sourceURL = casesURL.deletingLastPathComponent().appendingPathComponent("model_catalog.json")
    let source = try JSONSerialization.jsonObject(with: Data(contentsOf: sourceURL)) as? NSDictionary
    let manifest = try JSONSerialization.jsonObject(with: PipelineDefaults.value.data) as? [String: Any]
    guard let source else { throw CheckFailure.message("Source catalog unavailable") }
    let sourceCanonical = try ExactJSON(data: Data(contentsOf: sourceURL)).canonicalText
    let coreCanonical = try ExactJSON(data: SharedModelCatalog.catalogData).canonicalText
    guard sourceCanonical != nil, sourceCanonical == coreCanonical else {
        throw CheckFailure.message("Core catalog differs from canonical source")
    }
    guard manifest?["model_catalog"] == nil, manifest?["model_guidance"] == nil else {
        throw CheckFailure.message("Manifest retains copied model catalog")
    }
    let catalog = try ModelGuidanceCatalog.loadBundled()
    guard catalog.labelDefinitions == ModelCatalogLabels.definitions else {
        throw CheckFailure.message("Host and UI label tables differ")
    }
    let emptyUnsupported = try ModelGuidanceCatalog.modelSettings(recordData: Data(#"{"unsupported_purposes":[]}"#.utf8))
    let nullMeasurement = try ModelGuidanceCatalog.modelSettings(recordData: Data(#"{"speed_llm_seconds":null}"#.utf8))
    guard emptyUnsupported.resolvedLabels.map(\.id) == ["unmeasured"], nullMeasurement.resolvedLabels.map(\.id) == ["unmeasured"] else {
        throw CheckFailure.message("A legacy flag or null measurement became measured")
    }
    let storedUnsupported = try ModelGuidanceCatalog.modelSettings(
        recordData: Data(#"{"purposes":["llm","vision"],"unsupported_purposes":["vision"]}"#.utf8))
    guard storedUnsupported.isPublishable,
          storedUnsupported.resolvedLabels.map(\.id) == ["unmeasured"] else {
        throw CheckFailure.message("A stored unsupported_purposes still decided the purposes")
    }

    let endpoint = URL(string: "http://127.0.0.1:1/v1")!
    guard let sourceProviders = source["providers"] as? [String: Any],
          let sourceChatGPT = sourceProviders["chatgpt"] as? [String: Any],
          let chatGPTRecords = sourceChatGPT["models"] as? [[String: Any]],
          let measuredPlanRecord = chatGPTRecords.first,
          let sourceCloud = sourceProviders["ollama-cloud"] as? [String: Any],
          let cloudRecords = sourceCloud["models"] as? [[String: Any]],
          let paidRecord = cloudRecords.first,
          let paidID = paidRecord["id"] as? String else {
        throw CheckFailure.message("Canonical measured ChatGPT or Ollama Cloud records unavailable")
    }
    let expectedPlan = try ModelGuidanceCatalog.modelSettings(recordData: JSONSerialization.data(withJSONObject: measuredPlanRecord))
    let saved = ProviderModelSettings(id: expectedPlan.id, label: "My selected plan model",
                                      recommendationLLM: 1, labels: ["legacy", "not_supported"])
    let plan = ProviderSettings(id: "chatgpt", kind: .chatGPTPlan, baseURL: endpoint,
                                requiresAPIKey: false, models: [saved], enabledModels: [saved.id: false])
    let updated = catalog.registeredModelSettings(for: plan)
    guard updated.count == 1, let chatGPT = updated.first,
          chatGPT.label == saved.label,
          chatGPT.recommendationLLM == expectedPlan.recommendationLLM,
          chatGPT.speedLLMSeconds == expectedPlan.speedLLMSeconds,
          chatGPT.costUSDLLM == expectedPlan.costUSDLLM,
          chatGPT.commentJA == expectedPlan.commentJA, chatGPT.commentEN == expectedPlan.commentEN,
          chatGPT.labels == expectedPlan.labels,
          catalog.registeredModelSettings(for: .personalPlan).isEmpty,
          catalog.registeredModels(for: plan).isEmpty,
          catalog.guidance(for: "chatgpt:\(saved.id)", providers: [plan]) != nil else {
        throw CheckFailure.message("ChatGPT metadata, local label, stale source labels or unpublished defaults changed")
    }

    let paid = ProviderModelSettings(id: paidID)
    var retired = paid
    retired.eol = true; retired.eolDate = "2026-10-12"
    let merged = try ProviderModelCatalog.merge(fetched: [.init(id: paid.id, label: paid.id)], previous: [retired],
                                           previousEnabled: [paid.id: true], today: "2026-10-13", providerID: "ollama-cloud")
    let reoffered = catalog.applyingCatalog(to: merged.models[0], providerID: "ollama-cloud", kind: .openAICompatible)
    guard reoffered.eol != true, reoffered.eolDate == nil,
          reoffered.isSelectable, merged.enabled[paid.id] == true else {
        throw CheckFailure.message("Re-offered model lost local eol corrections on canonical overlay")
    }
    let custom = ProviderSettings(id: "custom", baseURL: endpoint, models: [saved])
    let wrongKind = ProviderSettings(id: "chatgpt", baseURL: endpoint, models: [saved])
    guard catalog.registeredModelSettings(for: custom) == [saved],
          catalog.registeredModelSettings(for: wrongKind) == [saved] else {
        throw CheckFailure.message("Catalog inferred canonical metadata for a custom provider or wrong kind")
    }
    let old = try JSONDecoder().decode(ProviderModelSettings.self, from: Data(#"{"id":"old","label":"Saved","purposes":["llm"],"requiresSubscription":true}"#.utf8))
    // The paid-plan-only label was dropped (2026-12-05): an old saved flag decodes and shows no label.
    guard old.label == "Saved", old.modelFold == nil, old.isSelectable, !old.resolvedLabels.map(\.id).contains("subscription"),
          try JSONDecoder().decode(ProviderModelSettings.self, from: JSONEncoder().encode(reoffered)) == reoffered else {
        throw CheckFailure.message("Old settings compatibility or persistent access corrections failed")
    }
    let cleared = try JSONDecoder().decode(ProviderModelSettings.self, from: Data(#"{"id":"local","purposes":[]}"#.utf8))
    var draft = ProviderModelsDraft(models: [cleared, old], enabled: [:])
    draft.setVisible(models: draft.models, enabled: true)
    guard draft.enabledCount == 2, cleared.isPublishable,
          !String(decoding: try JSONEncoder().encode(old), as: UTF8.self).contains("purposes") else {
        throw CheckFailure.message("Legacy purposes restricted publication or survived a save")
    }
    let chosen = ProviderModelSettings(id: "gpt-4")
    var storedRecord = chosen.coreCatalogRecord
    storedRecord["unsupported_purposes"] = ["vision"]
    storedRecord["allowed_unsupported_purposes"] = ["vision"]
    let keptRows = try ProviderCoreSettings.call("normalize_models", ["models": [storedRecord]])["models"] as? [[String: Any]] ?? []
    guard let keptRow = keptRows.first else { throw CheckFailure.message("Missing normalized model") }
    let kept = try ProviderCoreSettings.model(keptRow)
    let keptProvider = ProviderSettings(id: "openai", kind: .openAICompatible, baseURL: endpoint, models: [kept])
    guard keptRow["unsupported_purposes"] == nil, keptRow["allowed_unsupported_purposes"] == nil,
          catalog.applyingCatalog(to: kept, providerID: "openai", kind: .openAICompatible) == kept,
          SettingsModel.registeredModels(for: keptProvider, purpose: "vision").map(\.id) == ["gpt-4"],
          SettingsModel.isRegisteredModelAvailable("openai:gpt-4", purpose: "vision", settings: HostSettings(providers: [keptProvider]), facts: .init(keys: ["openai": true])),
          try JSONDecoder().decode(ProviderModelSettings.self, from: JSONEncoder().encode(kept)) == kept else {
        throw CheckFailure.message("A stored unsupported_purposes was kept, or the purposes were changed by normalization")
    }
    // The Web displays three tiers while retaining the measured five-step ordering.
    guard [1, 2, 3, 4, 5].map({ ModelGuidance.recommendationTier($0) }) == [1, 1, 2, 3, 3],
          ModelGuidance.recommendation(4) == "★★★ (3/3)",
          ModelGuidance.recommendation(nil) == "N/A" else {
        throw CheckFailure.message("Model recommendations diverged from the Web three-tier presentation")
    }
    let measured = ProviderModelSettings(id: "measured",
        speedLLMSeconds: 12.34, costUSDLLM: 0)
    guard ModelMetadataPresentation.speed(measured, language: "ja") == "平均 12.3秒（参考値）",
          ModelMetadataPresentation.speed(measured, language: "en") == "mean 12.3 s (reference)",
          ModelMetadataPresentation.speed(measured, hidden: true, language: "en") == "—",
          ModelMetadataPresentation.cost(measured, language: "en") == "$0.00 per drawing",
          ModelMetadataPresentation.cost(.init(id: "unknown"), language: "en") == "N/A",
          ModelMetadataPresentation.cost(.init(id: "unknown"), language: "ja") == "N/A",
          ModelMetadataPresentation.cost(.init(id: "cents", costUSDLLM: 0.0102), language: "en")
            == "$0.01 per drawing",
          ModelMetadataPresentation.cost(.init(id: "cents", costUSDLLM: 0.0102), language: "ja")
            == "$0.01（描画1回）",
          ModelMetadataPresentation.cost(.init(id: "half-up", costUSDLLM: 1.125), language: "en")
            == "$1.13 per drawing",
          ModelMetadataPresentation.cost(.init(id: "subcent", costUSDLLM: 0.004), language: "ja")
            == "$0.00（描画1回）",
          ModelMetadataPresentation.cost(.init(id: "free", costUSDLLM: 0, costFree: true), language: "en") == "Free",
          ModelMetadataPresentation.cost(.init(id: "free", costUSDLLM: 0, costFree: true), language: "ja") == "無償" else {
        throw CheckFailure.message("Model metadata lost free or cent costs, missing values or mean/reference units")
    }
    // The core's list gives a cost_free provider's models 0 after their labels (the author, 2026-12-08).
    // Swift works the labels out again from its record and saves that record, so the given 0 must not
    // turn the row Measured there, nor be stored.
    guard let costCases = fixture["cost_cases"] as? [[String: Any]], !costCases.isEmpty else {
        throw CheckFailure.message("Shared model cost cases unavailable")
    }
    for item in costCases {
        guard let providerID = item["provider"] as? String, let record = item["model"] as? [String: Any],
              let expectedLabels = item["labels"] as? [String] else {
            throw CheckFailure.message("Shared model cost case malformed")
        }
        let stored = try ProviderCoreSettings.model(record)
        let provider = ProviderSettings(id: providerID, baseURL: endpoint, models: [stored])
        let shown = ProviderCoreSettings.catalogModels(provider, includeDisabled: true).first
        let saved = try (shown.map { try ProviderCoreSettings.call("normalize_models", ["models": [$0.coreCatalogRecord]]) }?["models"]
            as? [[String: Any]])?.first.map(ProviderCoreSettings.model)
        guard let shown, let saved,
              shown.costUSDLLM == (item["cost_usd_llm"] as? NSNumber)?.doubleValue,
              shown.resolvedLabels.map(\.id) == expectedLabels,
              saved.resolvedLabels.map(\.id) == expectedLabels else {
            throw CheckFailure.message("Model cost disagrees: \(item["name"] as? String ?? "unnamed")")
        }
        if providerID == "ollama", ModelMetadataPresentation.cost(shown, language: "en") != "Free" {
            throw CheckFailure.message("A free provider's model shows \(ModelMetadataPresentation.cost(shown, language: "en"))")
        }
    }
    let noRegisteredModels = ProviderSettings(id: "anthropic", kind: .anthropic, baseURL: endpoint, models: [])
    let historicalNaming = ModelNaming(providers: [noRegisteredModels])
    // The core resolves from the passed active models only; removed models and
    // the separate ChatGPT plan are no longer filled from a global snapshot.
    guard historicalNaming.resolve("claude-haiku-5-5").provider == "nvidia",
          historicalNaming.modelShortName("claude-haiku-5-5") == "claude-haiku-5-5",
          historicalNaming.modelShortName("chatgpt:gpt-6-astra") == "gpt-6-astra",
          SettingsModel.batchModels(for: noRegisteredModels).isEmpty,
          ModelNaming(providers: [plan]).modelShortName("chatgpt:\(saved.id)") == saved.id else {
        throw CheckFailure.message("Historical naming: \(historicalNaming.resolve("claude-haiku-5-5")); \(historicalNaming.modelShortName("claude-haiku-5-5")); \(historicalNaming.modelShortName("chatgpt:gpt-6-astra")); batch \(SettingsModel.batchModels(for: noRegisteredModels).count); plan \(ModelNaming(providers: [plan]).modelShortName("chatgpt:\(saved.id)")); id \(saved.id)")
    }
    print("Model catalog passed: shared \(cases.count) label, \(selectionCases.count) selection and \(sortCases.count) sort cases through real core; canonical catalog and label table; measurement key presence; ChatGPT evaluations, saved settings and account/re-offer corrections. Zero provider calls.")
}
