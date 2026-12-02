import Foundation

/// Nonsecret facts read from the host's credential and sign-in stores.
public struct ProviderRoutingFacts: Sendable, Equatable {
    public struct Plan: Sendable, Equatable {
        public let session: ChatGPTPlanSession
        public let activeSession: ChatGPTPlanSession
        public let models: [ChatGPTPlanModel]
        public let published: Set<String>
        public let purposes: [String: [String]]
        public init(session: ChatGPTPlanSession, activeSession: ChatGPTPlanSession, publication: ChatGPTPlanPublication) {
            self.session = session; self.activeSession = activeSession; self.models = publication.models
            self.published = publication.published
            self.purposes = Dictionary(publication.models.map { ($0.id, publication.purposes(of: $0.id)) }, uniquingKeysWith: { first, _ in first })
        }
        var core: [String: Any] {
            ["connected": true, "eligible": true, "owner": "local", "active_owner": "local",
             "profile_id": session.profileID, "generation": session.generation,
             "active_profile_id": activeSession.profileID, "active_generation": activeSession.generation,
             "models": models.map { ["id": $0.id, "enabled": published.contains($0.id), "purposes": purposes[$0.id] ?? []] as [String: Any] }]
        }
    }
    public var keys: [String: Bool]
    public var plan: Plan?
    public init(keys: [String: Bool] = [:], plan: Plan? = nil) { self.keys = keys; self.plan = plan }
    public var signIn: [String: Any] { plan?.core ?? [:] }
}

/// Adapter for core model-routing actions; credentials and sign-in state remain in the host.
private final class ProviderReferenceCache: @unchecked Sendable {
    struct SplitAnswer { let value: (providerID: String, model: String)? }
    struct Entry {
        let providers: [ProviderSettings]
        let reference: [String: Any]
        let routing: [String: Any]
        var splits: [String: SplitAnswer] = [:]
    }
    private let lock = NSLock()
    private var entry: Entry?

    func records(_ providers: [ProviderSettings], make: () -> Entry) -> Entry {
        if let cached = lock.withLock({ entry?.providers == providers ? entry : nil }) { return cached }
        let next = make()
        return lock.withLock {
            if let entry, entry.providers == providers { return entry }
            entry = next
            return next
        }
    }
    func split(_ reference: String, providers: [ProviderSettings]) -> SplitAnswer? {
        lock.withLock { entry?.providers == providers ? entry?.splits[reference] : nil }
    }
    func store(_ answer: SplitAnswer, reference: String, providers: [ProviderSettings]) {
        lock.withLock {
            guard entry?.providers == providers else { return }
            entry?.splits[reference] = answer
        }
    }
}

public enum ProviderModelReference {
    private static let cache = ProviderReferenceCache()
    public static let retiredProviderIDs: Set<String> = Set(((try? ProviderCoreSettings.call("retired_providers"))?["providers"] as? [[String: Any]] ?? []).compactMap { $0["id"] as? String })
    public static var stageDefaultProviderID: String {
        ((try? ProviderCoreSettings.call("user_defaults"))?["settings"] as? [String: Any])?["stage1_provider"] as? String ?? ""
    }

    public static func routingProviders(_ providers: [ProviderSettings]) -> [String: Any] {
        records(providers).routing
    }

    private static func makeRoutingProviders(_ providers: [ProviderSettings]) -> [String: Any] {
        Dictionary(providers.filter { $0.kind != .chatGPTPlan }.map { provider in
            (provider.id, ProviderCoreSettings.providerRecord(provider))
        }, uniquingKeysWith: { first, _ in first })
    }

    public static func target(_ reference: String, providers: [ProviderSettings], models: ModelSelection,
                              stage: String = "stage1", operation: String = "pipeline",
                              effect: String = "generate_normalized_ddl", keys: [String: Bool] = [:],
                              signIn: [String: Any] = [:], inspectionKind: String? = nil) throws -> [String: Any] {
        var defaults: [String: Any] = ["stage1_model": models.stage1Model, "stage2_model": models.stage2Model]
        if let p = split(models.stage1Model, providers: providers)?.providerID { defaults["stage1_provider"] = p }
        if let p = split(models.stage2Model, providers: providers)?.providerID { defaults["stage2_provider"] = p }
        var input: [String: Any] = ["host": "swift", "operation": operation, "stage": stage, "ref": reference,
            "providers": routingProviders(providers), "keys": keys, "sign_in": signIn, "user_settings": defaults]
        if operation == "pipeline" { input["effect"] = effect }
        if let inspectionKind { input["inspection_kind"] = inspectionKind }
        let answer = try ProviderCoreSettings.call("send_target", input)
        guard answer["outcome"] as? String == "ok" else { throw HostError(answer["reason"] as? String ?? "provider_core_invalid") }
        return answer
    }

    public static func choices(providers: [ProviderSettings], models: ModelSelection, purpose: String,
                               facts: ProviderRoutingFacts = .init(), language: String = "en") throws -> [String: Any] {
        let vision = purpose == "vision"
        let defaults: [String: Any] = ["stage1_model": models.stage1Model, "stage2_model": models.stage2Model]
        let answer = try ProviderCoreSettings.call("model_choices", ["host": "swift", "operation": "pipeline",
            "effect": vision ? "write_image_ddl" : "generate_normalized_ddl", "stage": vision ? "vision" : "stage1",
            "providers": routingProviders(providers), "keys": facts.keys, "sign_in": facts.signIn,
            "user_settings": defaults, "language": language == "ja" ? "ja" : "en"])
        guard answer["outcome"] as? String == "ok" else { throw HostError(answer["reason"] as? String ?? "provider_core_invalid") }
        return answer
    }

    public static func split(_ reference: String, providers: [ProviderSettings]) -> (providerID: String, model: String)? {
        let records = records(providers)
        if let cached = cache.split(reference, providers: providers) { return cached.value }
        guard let result = try? ProviderCoreSettings.call("split_ref", ["ref": reference, "providers": records.reference]) else { return nil }
        let answer: (providerID: String, model: String)?
        if let id = result["provider"] as? String, let model = result["model"] as? String { answer = (id, model) }
        else { answer = nil }
        cache.store(.init(value: answer), reference: reference, providers: providers)
        return answer
    }

    public static func resolve(_ reference: String, providers: [ProviderSettings], defaultProvider: String = stageDefaultProviderID) -> (providerID: String, model: String) {
        let referenceDefault = defaultProvider.isEmpty ? "" : defaultProvider + ":" + reference
        let models = ModelSelection(stage1Model: referenceDefault, stage2Model: referenceDefault)
        let result = try? target(reference, providers: providers, models: models)
        return (result?["provider"] as? String ?? defaultProvider, result?["model"] as? String ?? reference)
    }
    public static func referenceProviders(_ providers: [ProviderSettings]) -> [String: Any] {
        records(providers).reference
    }

    private static func records(_ providers: [ProviderSettings]) -> ProviderReferenceCache.Entry {
        cache.records(providers) {
            .init(providers: providers, reference: makeReferenceProviders(providers), routing: makeRoutingProviders(providers))
        }
    }

    private static func makeReferenceProviders(_ providers: [ProviderSettings]) -> [String: Any] {
        var result = Dictionary(providers.filter { $0.kind != .chatGPTPlan }.map { provider in
            (provider.id, ["id": provider.id, "label": provider.label ?? provider.id, "active": true,
                           "models": (provider.models ?? []).map(\.coreCatalogRecord)] as [String: Any])
        }, uniquingKeysWith: { first, _ in first })
        // Removed built-ins still exist as inactive rows in the core. They do
        // not own bare models, but remain recognizable as explicit prefixes.
        for definition in ProviderCoreSettings.definitions {
            guard let id = definition["id"] as? String, result[id] == nil else { continue }
            result[id] = ["id": id, "label": definition["label"] as? String ?? id, "active": false, "models": []] as [String: Any]
        }
        return result
    }
}
