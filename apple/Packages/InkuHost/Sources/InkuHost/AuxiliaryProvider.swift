import CryptoKit
import Foundation
import InkuCore
import InkuPersistence

public struct AuxiliaryPrompt: Sendable, Equatable {
    public enum Purpose: Sendable { case demo, vision, okugaki }
    public let system: String
    public let message: String
    public let images: [String]
    public let temperature: Double
    public let maximumTokens: Int
    public let timeoutSeconds: Double
    public let purpose: Purpose

    public init(system: String, message: String, images: [String] = [], temperature: Double,
                maximumTokens: Int, timeoutSeconds: Double = 180, purpose: Purpose = .vision) {
        self.system = system; self.message = message; self.images = images
        self.temperature = temperature; self.maximumTokens = maximumTokens
        self.timeoutSeconds = timeoutSeconds; self.purpose = purpose
    }
}

/// What one Vision operation (one piece of advice, one colophon) reads with, fixed before its first request. Ordinary
/// providers fix nothing; the ChatGPT plan fixes the profile and generation (Server api_core/vision.prepare_vision_settings).
public struct AuxiliaryRun: Sendable, Equatable {
    public let chatGPTSession: ChatGPTPlanSession?
    public init(chatGPTSession: ChatGPTPlanSession? = nil) { self.chatGPTSession = chatGPTSession }
    public static let unpinned = AuxiliaryRun()
}

public protocol AuxiliaryTransport: Sendable {
    func performAuxiliary(prompt: AuxiliaryPrompt, modelReference: String, settings: HostSettings,
                          credentials: any CredentialStore,
                          onBytes: @escaping @Sendable (Int) -> Void) async throws -> String
    func beginAuxiliaryRun(modelReference: String, settings: HostSettings) async throws -> AuxiliaryRun
    func performAuxiliary(prompt: AuxiliaryPrompt, modelReference: String, settings: HostSettings,
                          credentials: any CredentialStore, run: AuxiliaryRun,
                          onBytes: @escaping @Sendable (Int) -> Void) async throws -> String
    /// Before a cached reading is reused: the run may still read with this model.
    func checkAuxiliaryRun(_ run: AuxiliaryRun, modelReference: String, settings: HostSettings) async throws
}

extension AuxiliaryTransport {
    public func beginAuxiliaryRun(modelReference: String, settings: HostSettings) async throws -> AuxiliaryRun { .unpinned }
    public func performAuxiliary(prompt: AuxiliaryPrompt, modelReference: String, settings: HostSettings,
                                 credentials: any CredentialStore, run: AuxiliaryRun,
                                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> String {
        try await performAuxiliary(prompt: prompt, modelReference: modelReference, settings: settings,
                                   credentials: credentials, onBytes: onBytes)
    }
    public func checkAuxiliaryRun(_ run: AuxiliaryRun, modelReference: String, settings: HostSettings) async throws {}
}

extension URLSessionProviderTransport: AuxiliaryTransport {}

public typealias ColophonDraft = ColophonRecord

/// The auxiliary reader never mutates a work or selects a preferred generation.
public actor AuxiliaryProvider {
    private let transport: any AuxiliaryTransport
    private let credentials: any CredentialStore
    private struct CacheKey: Hashable {
        let model: String
        let language: String
        let system: String
        let message: String
        let images: [Data]
        let providers: [String]
        let profileID: String?
        let generation: Int64?
    }
    private struct CacheValue { let at: Date; let response: String }
    private var observationsCache: [CacheKey: CacheValue] = [:]

    public init(transport: any AuxiliaryTransport,
                credentials: any CredentialStore = KeychainCredentialStore()) {
        self.transport = transport; self.credentials = credentials
    }

    public func demoInstruction(seedPhrase: String, modelReference: String? = nil, language: String,
                                settings: HostSettings) async throws -> String {
        guard !seedPhrase.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { throw HostError("empty_demo_seed") }
        let model = try Self.model(modelReference, settings: settings)
        let prompt = AuxiliaryPrompt(system: Self.demoSystem(language), message: seedPhrase, temperature: 0.9,
                                     maximumTokens: 180, timeoutSeconds: 120, purpose: .demo)
        let raw = try await transport.performAuxiliary(prompt: prompt, modelReference: model,
                                                      settings: settings, credentials: credentials, onBytes: { _ in })
        try Task.checkCancellation()
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
            .trimmingCharacters(in: CharacterSet(charactersIn: "\"'“”‘’"))
        guard !text.isEmpty else { throw HostError("empty_demo_instruction") }
        return text
    }

    /// Reads each prefix before the next one exists in a prompt, including deleted nodes.
    public func colophon(branch: LineageGraph, modelReference: String? = nil, language: String,
                         settings: HostSettings,
                         png: @escaping @Sendable ([String]) async throws -> Data?) async throws -> ColophonDraft {
        guard branch.pathOnly, let target = branch.nodes.last, target.id == branch.focusNodeID,
              !branch.nodes.isEmpty else { throw HostError("colophon_requires_root_path") }
        let model = try Self.model(modelReference, settings: settings)
        let run = try await transport.beginAuxiliaryRun(modelReference: model, settings: settings)
        let at = Int64(Date().timeIntervalSince1970 * 1000)
        let facts = try Self.factSheet(branch)
        var observations: [String] = []
        for (index, node) in branch.nodes.enumerated() {
            try Task.checkCancellation()
            let request = try Self.core(.object(["action": .string("colophon_request"), "fact_sheet": facts,
                "index": .integer(index), "prior_observations": .array(observations.map(ExactJSON.string))]))["request"]
            var svgs: [String] = []
            if index > 0, let previous = branch.nodes[index - 1].work?.svg, !previous.isEmpty { svgs.append(previous) }
            if let current = node.work?.svg, !current.isEmpty { svgs.append(current) }
            let image = try await png(svgs)
            try Task.checkCancellation()
            let images = image.map { [Self.imageURL($0)] } ?? []
            let message = Self.generationMessage(request, language: language, hasImage: !images.isEmpty)
            let observation = try await cachedRead(prompt: AuxiliaryPrompt(system: Self.colophonSystem(language),
                message: message, images: images, temperature: 0.35, maximumTokens: 260, purpose: .okugaki),
                model: model, language: language, settings: settings, run: run)
            try Task.checkCancellation()
            observations.append(try Self.core(.object(["action": .string("colophon_first_person"), "text": .string(observation), "language": .string(language)])).requiredString("text"))
        }
        let invariantPrompt = Self.invariantMessage(facts["invariants"], language: language)
        let conclusion = try await cachedRead(prompt: AuxiliaryPrompt(system: Self.colophonSystem(language),
            message: invariantPrompt, temperature: 0.35, maximumTokens: 260, purpose: .okugaki), model: model,
            language: language, settings: settings, run: run)
        try Task.checkCancellation()
        let formatter = DateFormatter(); formatter.dateFormat = "yyyy-MM-dd"
        formatter.locale = Locale(identifier: "en_US_POSIX"); formatter.timeZone = .current
        let date = formatter.string(from: Date(timeIntervalSince1970: Double(at) / 1000))
        let signature = language == "en" ? "Reader: \(model) / \(date)" : "読み手: \(model) / \(date)"
        let reading = try Self.core(.object(["action": .string("colophon_first_person"), "text": .string(conclusion), "language": .string(language)])).requiredString("text")
        let body = (observations + [reading, signature]).joined(separator: "\n\n")
        return ColophonDraft(id: UUID().uuidString, targetNodeID: target.id, branchSnapshot: branch.nodes.map(\.id),
            model: model, at: at, language: language, generatedBody: body, adoptedBody: nil,
            signature: signature, warnings: Self.evaluationWarnings(body, language: language), factSheetJSON: facts.text)
    }

    private func cachedRead(prompt: AuxiliaryPrompt, model: String, language: String, settings: HostSettings,
                            run: AuxiliaryRun) async throws -> String {
        // Requests include only public configuration, never a key or another branch's future. A pinned ChatGPT
        // profile keeps its readings apart (Server okugaki._vision_cache_key).
        let key = CacheKey(model: model, language: language, system: prompt.system, message: prompt.message,
                           images: prompt.images.map { Data(SHA256.hash(data: Data($0.utf8))) },
                           providers: settings.providers.map { $0.id + ":" + $0.baseURL.absoluteString },
                           profileID: run.chatGPTSession?.profileID, generation: run.chatGPTSession?.generation)
        observationsCache = observationsCache.filter { Date().timeIntervalSince($0.value.at) <= 1800 }
        if let cached = observationsCache[key] {
            try await transport.checkAuxiliaryRun(run, modelReference: model, settings: settings)
            return cached.response
        }
        let response: String
        do {
            response = try await transport.performAuxiliary(prompt: prompt, modelReference: model,
                settings: settings, credentials: credentials, run: run, onBytes: { _ in })
        } catch let error as HostError where error.code == "provider_rejected" && !prompt.images.isEmpty && run.chatGPTSession == nil {
            throw HostError("colophon_image_rejected")
        }
        try Task.checkCancellation()
        if !response.isEmpty {
            observationsCache[key] = CacheValue(at: Date(), response: response)
            if observationsCache.count > 256, let oldest = observationsCache.min(by: { $0.value.at < $1.value.at })?.key {
                observationsCache.removeValue(forKey: oldest)
            }
        }
        return response
    }

    private static func model(_ explicit: String?, settings: HostSettings) throws -> String {
        let model = (explicit ?? "").isEmpty ? settings.models.stage1Model : explicit!
        guard !model.isEmpty else { throw HostError("provider_selection_required") }
        return model
    }
    private static func imageURL(_ png: Data) -> String { "data:image/png;base64," + png.base64EncodedString() }

    public static func demoSystem(_ language: String) -> String {
        language == "en"
            ? "Generate one short, concrete visual prompt for inku. Return only the prompt text. Keep it under 40 words. Use sensory detail and a clear scene, but do not explain."
            : "inkuのデモ描画に使う短い指示文を1つ生成してください。返答は指示文のみ。40語以内。情景、質感、動きが感じられる具体的な文章にし、説明は不要です。"
    }

    public static func colophonSystem(_ language: String) -> String {
        language == "en"
            ? "You are a first-person reader of an artwork lineage. Describe only visible, observable changes. Use 'I see' or 'it appears to me'. Never score, rank, recommend, praise, condemn, infer authorial intent or emotion, or describe this generation as progress toward a later result. Captions are context only: never quote, paraphrase, or narrate them. Name concrete shapes, colors, positions, density, and movement. Return one short paragraph only."
            : "あなたは作品系譜を読む一人称の鑑賞者です。見える物理と観察できる変化だけを、「私には〜と見える」「私は〜と読んだ」の形で述べてください。評価、点数、順位、推薦、作者の意図や感情の断定、後の完成へ向かう目的論を含めないでください。詞書は補助情報に限り、引用・言い換え・物語化をせず、形、色、位置、密度、動きの見える差を具体的に述べ、短い一段落だけを返してください。"
    }

    static func generationMessage(_ request: ExactJSON, language: String, hasImage: Bool) -> String {
        let paired = hasImage && (request["generation_index"].number.flatMap(Int.init) ?? 0) > 0
        if language == "en" {
            return (paired ? "The image places the previous generation on the left and the current generation on the right. Describe their visible difference."
                    : "The image is the current generation. Describe only its visible physical features.")
                + "\nFacts available up to this generation:\n" + request.pythonText
        }
        return (paired ? "画像は左が前世代、右が現世代です。両者の見える差を読んでください。"
                : "画像は現世代です。見える物理だけを読んでください。") + "\n現在までに知り得る事実:\n" + request.pythonText
    }

    static func invariantMessage(_ invariants: ExactJSON, language: String) -> String {
        (language == "en"
         ? "In one first-person paragraph, verbalize only the following mechanically computed invariants. Do not add causality, intent, evaluation, scores, or a story of progress. Facts:\n"
         : "次の機械抽出された不変量だけを、一人称の短い結びとして言語化してください。因果、意図、評価、点数、進歩の物語を加えないでください。\n") + invariants.pythonText
    }

    static func core(_ request: ExactJSON) throws -> ExactJSON {
        let answer = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard answer["outcome"].string == "ok" else { throw HostError(answer["code"].string ?? "colophon_invalid") }
        return answer
    }

    public static func evaluationWarnings(_ body: String, language: String) -> [String] {
        let answer = try? core(.object(["action": .string("colophon_warnings"), "body": .string(body), "language": .string(language)]))
        return answer?["warnings"].array?.compactMap(\.string) ?? []
    }

    public static func factSheet(_ branch: LineageGraph) throws -> ExactJSON {
        let nodes: [ExactJSON] = try branch.nodes.map { item in
            let work = item.work
            return .object(["id": .string(item.id), "state": .string(item.node.state), "at": .integer(item.node.at),
                "child_count": .integer(item.childCount), "source_text": .optional(work?.sourceText),
                "input": .optional(work?.input), "score": try work.map { try ExactJSON(data: Data($0.score.utf8)) } ?? .null])
        }
        var edges: [ExactJSON] = []
        for node in branch.nodes.dropFirst() {
            guard let edge = branch.edges.first(where: { $0.childNodeID == node.id }) else { throw HostError("colophon_lineage_edge_missing") }
            edges.append(.object(["derivation_kind": .string(edge.derivationKind), "metadata": try ExactJSON(data: Data(edge.metadataJSON.utf8))]))
        }
        return try core(.object(["action": .string("colophon_fact_sheet"), "nodes": .array(nodes), "edges": .array(edges)]))["fact_sheet"]
    }
}
