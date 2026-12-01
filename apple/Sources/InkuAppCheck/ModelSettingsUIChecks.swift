import Foundation
import InkuHost
import InkuUI

/// One local fixture checks the settings affected by the Web-aligned editor.
@MainActor
func runModelSettingsUIChecks() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent("inku-model-settings-ui-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let databaseURL = directory.appendingPathComponent("works.sqlite")
    let settingsURL = directory.appendingPathComponent("providers.json")
    let transport = ModelSettingsNoCallTransport()
    let credentials = ModelSettingsNoSecretStore()
    let app = AppModel(databaseURL: databaseURL, transport: transport)
    await app.initialize()
    guard app.errorText == nil else { throw CheckFailure.message("Model settings fixture could not initialize") }
    let first = ProviderSettings(id: "model-ui-a", baseURL: URL(string: "http://127.0.0.1:1/v1")!,
        apiProfile: "mlx", requiresAPIKey: false, credentialID: "fixture-a", label: "Service A")
    let second = ProviderSettings(id: "model-ui-b", baseURL: URL(string: "http://127.0.0.1:2/v1")!,
        requiresAPIKey: false, credentialID: "fixture-b", label: "Service B")
    let original = HostSettings(providers: [first, second, .personalPlan],
        models: .init(stage1Model: "model-ui-a:ready", stage2Model: "model-ui-a:ready", stage1MaxTokens: 4096, holeMaxTokens: 1024),
        plugins: .init(disabledPackageIDs: ["fixture-package"]),
        drawingLimits: try app.drawingLimits(), providerDefaultsInstalled: true, svgLimitMiB: SVGGenerationLimit.recommendedMiB)
    try await app.updateHostSettings(original)
    // Core fills model arrays, switches and rate defaults in the saved representation.
    let normalizedOriginal = await app.hostSettings()
    guard try JSONDecoder().decode(HostSettings.self, from: Data(contentsOf: settingsURL)) == normalizedOriginal else {
        throw CheckFailure.message("Normalized connections did not round-trip")
    }
    let editor = SettingsModel(credentials: credentials)
    await editor.load(model: app)
    var expected = await app.hostSettings()
    // Sign in with ChatGPT step 1: core `provider_groups` keeps the connection first, the services in their order.
    guard expected.providers.map(\.id) == ["chatgpt", first.id, second.id] else {
        throw CheckFailure.message("Saved services are not in the core sign-in order: \(expected.providers.map(\.id))")
    }
    let serviceA = 1  // Service A, after the sign-in connection
    @MainActor func expectSettings(_ message: String) async throws {
        guard await app.hostSettings() == expected,
              try JSONDecoder().decode(HostSettings.self, from: Data(contentsOf: settingsURL)) == expected else {
            throw CheckFailure.message(message)
        }
    }

    try await editor.saveProviderLabel(providerID: first.id, label: "Renamed A", model: app)
    expected.providers[serviceA].label = "Renamed A"
    try await expectSettings("Name save changed unrelated settings")
    try await editor.saveProviderMemo(providerID: first.id, memo: "Author memo", model: app)
    expected.providers[serviceA].memo = "Author memo"
    try await expectSettings("Memo save changed unrelated settings")
    try await editor.saveProviderURL(providerID: first.id, value: "http://127.0.0.1:3/v1", model: app)
    expected.providers[serviceA].baseURL = URL(string: "http://127.0.0.1:3/v1")!
    try await expectSettings("URL save changed unrelated settings")
    let rates = ProviderRateLimits(requestsPerMinute: 7, tokensPerMinute: 9000, requestsPerDay: 19)
    try await editor.saveProviderRateLimits(providerID: first.id, limits: rates, model: app)
    expected.providers[serviceA].rateLimits = rates
    try await expectSettings("Rate save changed unrelated settings")
    // Core rejects URL queries, including those that could carry a credential.
    do {
        try await editor.saveProviderURL(providerID: first.id, value: "https://example.invalid/v1?credential=fixture", model: app)
        throw CheckFailure.message("URL query was accepted")
    } catch let error as HostError where error.code == "provider_base_url_invalid" { }
    try await expectSettings("Rejected URL changed settings")

    let catalog: [ProviderModelSettings] = [
        .init(id: "ready", label: "Ready", purposes: ["llm"], recommendationLevel: 3),
        .init(id: "hidden", label: "Hidden", purposes: ["llm"]),
        .init(id: "vision:local", label: "Vision", purposes: ["vision"]),
        .init(id: "retired", label: "Retired", purposes: ["llm"], eol: true),
        .init(id: "plan-only", label: "Plan only", purposes: ["llm"], requiresSubscription: true),
    ]
    let initialDraft = ProviderModelsDraft(models: catalog, enabled: ["hidden": false])
    guard initialDraft.filteredModels(search: "vision", filter: .all).map(\.id) == ["vision:local"],
          initialDraft.filteredModels(search: "", filter: .vision).map(\.id) == ["vision:local"],
          !initialDraft.isDirty else { throw CheckFailure.message("Searching or filtering mutated the draft") }
    let lexical = ["gemma-3-1b-it", "gemma-3-4b-it", "gemma-3-12b-it", "gemma-3-27b-it"]
        .map { ProviderModelSettings(id: $0, recommendationLLM: 3) }
    let ordered = ProviderModelsDraft(models: lexical, enabled: [:]).filteredModels(search: "", filter: .all).map(\.id)
    guard ordered == ["gemma-3-12b-it", "gemma-3-1b-it", "gemma-3-27b-it", "gemma-3-4b-it"] else {
        throw CheckFailure.message("Model settings did not use the core lexical order: \(ordered)")
    }
    let picker = [ProviderModelSettings(id: "weak", purposes: ["llm", "vision"], recommendationVision: 5,
                                        recommendationStage1: 4, recommendationStage2: 2),
                  ProviderModelSettings(id: "strong", purposes: ["llm", "vision"], recommendationVision: 1,
                                        recommendationStage1: 3, recommendationStage2: 3)]
    guard ProviderModelOrdering.picker(picker, purpose: "llm", chatGPT: false).map(\.id) == ["strong", "weak"],
          ProviderModelOrdering.picker(picker, purpose: "vision", chatGPT: false).map(\.id) == ["weak", "strong"],
          ProviderModelOrdering.picker(picker, purpose: "llm", chatGPT: true).map(\.id) == ["weak", "strong"] else {
        throw CheckFailure.message("Drawing picker order or ChatGPT publication order changed")
    }
    var discarded = initialDraft
    discarded.setEnabled(modelID: "ready", enabled: false)
    discarded.togglePurpose(modelID: "ready", purpose: "vision")
    guard discarded.isDirty, initialDraft == ProviderModelsDraft(models: catalog, enabled: ["hidden": false]) else {
        throw CheckFailure.message("A discarded draft changed its source")
    }
    try await expectSettings("Editing without saving changed persistent settings")
    var saved = initialDraft
    saved.setVisible(models: catalog, enabled: true)
    saved.setEnabled(modelID: "hidden", enabled: false)
    saved.togglePurpose(modelID: "ready", purpose: "vision")
    var evaluated = saved.model(modelID: "ready")!
    evaluated.recommendationLevel = 5
    evaluated.commentJA = "確認済み"
    evaluated.commentEN = "Checked"
    evaluated.speedClass = "author-defined"
    evaluated.speedLabel = "local measurement"
    saved.updateModel(evaluated)
    guard !saved.isEnabled(modelID: "retired"), !saved.isEnabled(modelID: "plan-only") else {
        throw CheckFailure.message("Bulk selection enabled a blocked model")
    }
    try await editor.saveProviderModels(providerID: first.id, models: saved.models, enabled: saved.enabled, model: app)
    let normalizedModels = await app.hostSettings()
    guard let firstNormalized = normalizedModels.providers.first(where: { $0.id == first.id }),
          firstNormalized.models?.first(where: { $0.id == "ready" })?.commentEN == "Checked",
          firstNormalized.enabledModels?["hidden"] == false, firstNormalized.enabledModels?["ready"] == true else {
        throw CheckFailure.message("Core model normalization lost the saved values")
    }
    expected.providers[serviceA] = firstNormalized
    try await expectSettings("Model save changed unrelated settings")
    app.selectNextDrawingModel("model-ui-a:ready")
    guard editor.publishedModels(for: expected.providers[serviceA], purpose: "llm").map(\.id) == ["ready"],
          !editor.isModelAvailable("model-ui-a:vision:local"), !editor.isModelAvailable("model-ui-a:retired"),
          !editor.isModelAvailable("model-ui-a:plan-only"), !editor.isModelAvailable("model-ui-a:hidden"),
          app.nextDrawingModelReference == "model-ui-a:ready" else {
        throw CheckFailure.message("Drawing candidates ignored usage, purpose or blocked status")
    }
    saved.setEnabled(modelID: "ready", enabled: false)
    try await editor.saveProviderModels(providerID: first.id, models: saved.models, enabled: saved.enabled, model: app)
    let disabledSettings = await app.hostSettings()
    guard let disabledProvider = disabledSettings.providers.first(where: { $0.id == first.id }),
          disabledProvider.enabledModels?["ready"] == false else { throw CheckFailure.message("Core did not disable the model") }
    expected.providers[serviceA] = disabledProvider
    app.inputMode = "description"
    app.descriptionText = "a green square"
    app.selectNextDrawingModel("model-ui-a:vision:local")
    guard app.nextDrawingModelReference == "model-ui-a:ready", !app.hasAvailableNextDrawingModel, !app.canGenerate,
          editor.availableModels(for: expected.providers[serviceA]).contains(where: { $0.id == "model-ui-a:ready" }) else {
        throw CheckFailure.message("Disabling a model erased its saved reference or allowed new drawing")
    }
    do {
        _ = try app.requestForCurrentInput()
        throw CheckFailure.message("Request construction accepted a disabled drawing model")
    } catch let error as HostError {
        guard error.code == "drawing_model_not_available" else { throw error }
    }
    app.inputMode = "ddl"
    app.ddlText = "place one green square at center."
    app.seedText = "42"
    guard app.canGenerate else { throw CheckFailure.message("Model usage unexpectedly blocked direct DDL") }

    try await editor.addProvider(id: "custom-ui", label: "Custom", kind: .openAICompatible,
        baseURL: "http://127.0.0.1:4/v1", model: app)
    let afterAdd = await app.hostSettings()
    guard let added = afterAdd.providers.first(where: { $0.id == "custom-ui" }), added.label == "Custom", !added.requiresAPIKey else {
        throw CheckFailure.message("Keyless custom service not added")
    }
    expected.providers.append(added)
    try await expectSettings("Keyless custom service changed another connection")
    try await editor.deleteProvider(providerID: "custom-ui", model: app)
    expected.providers.removeAll { $0.id == "custom-ui" }
    try await expectSettings("Unrelated service deletion changed drawing defaults")

    // Failure: the ChatGPT plan's published models were not offered to the drawing pickers, an unpublished one was,
    // or copying them changed another connection. Server lists only the active profile's published models.
    let planCatalog = [ChatGPTPlanModel(id: "plan-a", label: "Plan A"), ChatGPTPlanModel(id: "plan-b", label: "Plan B"),
                   ChatGPTPlanModel(id: "plan-c", label: "Plan C")]
    let publication = ChatGPTPlanPublication(profileID: UUID().uuidString, generation: 1, models: planCatalog, published: ["plan-c", "plan-a"],
                                             purposes: ["plan-a": ["vision"]])
    await app.synchronizePersonalPlanModels(publication)
    guard let planIndex = expected.providers.firstIndex(where: { $0.kind == .chatGPTPlan }) else {
        throw CheckFailure.message("Fixture lost the ChatGPT plan provider")
    }
    expected.providers[planIndex].models = [.init(id: "plan-a", label: "Plan A", purposes: ["vision"]),
                                            .init(id: "plan-c", label: "Plan C", purposes: ["llm", "vision"])]
    try await expectSettings("Copying the ChatGPT publication changed another setting")
    var mirrored = await app.hostSettings()
    let session = ChatGPTPlanSession(profileID: publication.profileID, generation: publication.generation)
    let planFacts = ProviderRoutingFacts(plan: .init(session: session, activeSession: session, publication: publication))
    // plan-a is published for Vision only, plan-c for both, plan-b not at all.
    guard !SettingsModel.isBatchModelAvailable("chatgpt:plan-a", settings: mirrored, facts: planFacts),
          SettingsModel.isBatchModelAvailable("chatgpt:plan-c", settings: mirrored, facts: planFacts),
          !SettingsModel.isBatchModelAvailable("chatgpt:plan-b", settings: mirrored, facts: planFacts),
          SettingsModel.isModelAvailable("chatgpt:plan-c", settings: mirrored, facts: planFacts),
          SettingsModel.isRegisteredModelAvailable("chatgpt:plan-a", purpose: "vision", settings: mirrored, facts: planFacts),
          SettingsModel.isRegisteredModelAvailable("chatgpt:plan-c", purpose: "vision", settings: mirrored, facts: planFacts),
          !SettingsModel.isRegisteredModelAvailable("chatgpt:plan-b", purpose: "vision", settings: mirrored, facts: planFacts) else {
        throw CheckFailure.message("Drawing and Vision pickers did not offer exactly the published ChatGPT models for their purposes")
    }
    await editor.load(model: app)
    guard !editor.orderedProviders.contains(where: { $0.kind == .chatGPTPlan }) else {
        throw CheckFailure.message("The ChatGPT plan became an ordinary API-key service")
    }
    await app.synchronizePersonalPlanModels(nil)
    expected.providers[planIndex].models = []
    try await expectSettings("A disconnected ChatGPT plan kept its models or changed another setting")
    mirrored = await app.hostSettings()
    guard !SettingsModel.isBatchModelAvailable("chatgpt:plan-c", settings: mirrored),
          !SettingsModel.isRegisteredModelAvailable("chatgpt:plan-a", purpose: "vision", settings: mirrored) else {
        throw CheckFailure.message("A disconnected ChatGPT plan still offered a drawing model")
    }

    let reopened = AppModel(databaseURL: databaseURL, transport: transport)
    await reopened.initialize()
    guard reopened.errorText == nil, await reopened.hostSettings() == expected, reopened.works.isEmpty,
          expected.providers[serviceA].models?.first?.commentEN == "Checked" else {
        throw CheckFailure.message("Restart lost model settings or changed works")
    }
    try await editor.deleteProvider(providerID: first.id, model: app)
    expected.providers.remove(at: serviceA)
    expected.models.stage1Model = ""
    expected.models.stage2Model = ""
    try await expectSettings("Deleting the selected service failed to clear only its model references")
    guard await credentials.reads == 0, await credentials.writes == 0, await transport.calls == 0 else {
        throw CheckFailure.message("Settings-only checks touched a secret or called a provider")
    }
    print("Model settings UI passed: scoped saves and shared URL validation; normalized settings; draft discard, filter and bulk selection; persisted purposes/evaluation/usage; disabled/Vision/EOL/subscription drawing guards with saved references retained; keyless add/delete; ChatGPT plan published models and disconnection; restart. Temporary settings/SQLite only, zero secret reads/writes and provider calls.")
}

private actor ModelSettingsNoSecretStore: ProviderCredentialStore {
    private(set) var reads = 0
    private(set) var writes = 0
    func isConfigured(for credentialID: String) -> Bool { false }
    func key(for credentialID: String) throws -> String? {
        reads += 1
        throw HostError("model_settings_check_must_not_read_secret")
    }
    func setKey(_ key: String?, for credentialID: String) throws {
        writes += 1
        throw HostError("model_settings_check_must_not_write_secret")
    }
}

private actor ModelSettingsNoCallTransport: ProviderTransport {
    private(set) var calls = 0
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        calls += 1
        throw HostError("model_settings_check_must_not_call_provider")
    }
}
