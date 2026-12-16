import Foundation

/// The pinned method is additive; existing ordinary provider transports remain source compatible.
public protocol ChatGPTPlanEffectTransport: ProviderTransport {
    func performPersonalPlan(action: Data, models: ModelSelection, providers: [ProviderSettings],
                             session: ChatGPTPlanSession?, argumentLimit: Int, credentials: any CredentialStore,
                             onBytes: @escaping @Sendable (Int) -> Void,
                             onDiagnostic: @escaping @Sendable (ChatGPTPlanDiagnostic) async -> Void) async throws -> Data
}

public final class PersonalPlanRoutingTransport: ObservedProviderTransport, ObservedChatGPTPlanEffectTransport, AuxiliaryTransport, Sendable {
    private let ordinary: any ProviderTransport
    var observesOrdinary: Bool { ordinary is any ObservedProviderTransport || ordinary is any ParsedProviderTransport }
    public let runtime: ChatGPTPlanRuntime
    public init(ordinary: any ProviderTransport, runtime: ChatGPTPlanRuntime) { self.ordinary = ordinary; self.runtime = runtime }

    public static func isPersonal(_ reference: String, providers: [ProviderSettings], defaultProvider: String = ProviderModelReference.stageDefaultProviderID) -> Bool {
        if reference == "chatgpt" || reference.hasPrefix("chatgpt:") { return true }
        return (try? personalModel(reference, providers: providers, defaultProvider: defaultProvider)) != nil
    }
    /// Resolves bare references using the configured Stage 1 provider, as model settings do.
    public static func personalModel(_ reference: String, providers: [ProviderSettings], defaultProvider: String = ProviderModelReference.stageDefaultProviderID) throws -> String? {
        let defaults = ModelSelection(stage1Model: defaultProvider + ":" + reference, stage2Model: defaultProvider + ":" + reference)
        return try personalModel(reference, providers: providers, models: defaults)
    }
    public static func personalModel(_ reference: String, providers: [ProviderSettings], models: ModelSelection,
                                     stage: String = "stage1", operation: String = "pipeline",
                                     effect: String = "generate_normalized_ddl") throws -> String? {
        let target = try ProviderModelReference.target(reference, providers: providers, models: models,
                                                       stage: stage, operation: operation, effect: effect)
        let id = target["provider"] as? String ?? "", model = target["model"] as? String ?? ""
        guard id == "chatgpt" || providers.contains(where: { $0.id == id && $0.kind == .chatGPTPlan }) else { return nil }
        guard let provider = providers.first(where: { $0.id == id && $0.kind == .chatGPTPlan }), !model.isEmpty else { throw HostError("chatgpt_provider_selection_required") }
        if target["reason"] as? String == "chatgpt_operation_not_supported" { throw HostError("chatgpt_operation_not_supported") }
        try provider.validate(); return model
    }
    /// Check the actual effect before recording an attempt. Never substitute a new account for the pinned one.
    func validateDirectSend(tag: String, models: ModelSelection, providers: [ProviderSettings],
                            session: ChatGPTPlanSession?, credentials: any CredentialStore) async throws {
        let reference = ProviderWire.modelReference(tag: tag, models: models)
        guard !reference.isEmpty else { throw HostError("provider_selection_required") }
        let stage = ProviderWire.effectInfo(tag: tag)?["stage"].string == "stage2" ? "stage2" : "stage1"
        let target = try ProviderModelReference.target(reference, providers: providers, models: models, stage: stage, effect: tag)
        let id = target["provider"] as? String ?? ""
        var checked = target
        if try Self.personalModel(reference, providers: providers, models: models, stage: stage, effect: tag) != nil {
            guard let session else { throw HostError("chatgpt_not_connected") }
            let plan = try await runtime.routingPlan(session: session)
            checked = try ProviderModelReference.target(reference, providers: providers, models: models, stage: stage,
                effect: tag, signIn: ProviderRoutingFacts(plan: plan).signIn)
        } else if target["reason"] as? String == "api_key_missing",
                  let provider = providers.first(where: { $0.id == id }) {
            let configured: Bool
            if let store = credentials as? any ProviderCredentialStore {
                configured = try await store.isConfigured(for: provider.credentialID)
            } else {
                configured = try await credentials.key(for: provider.credentialID)?.isEmpty == false
            }
            checked = try ProviderModelReference.target(reference, providers: providers, models: models, stage: stage,
                effect: tag, keys: [id: configured])
        }
        guard checked["available"] as? Bool == true else { throw HostError(checked["reason"] as? String ?? "provider_selection_required") }
    }

    public func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                        onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let parsed = try ParsedProviderAction(action)
        let effect = parsed.effect
        let reference = ProviderWire.modelReference(tag: effect["tag"].string ?? "", models: models)
        let tag = effect["tag"].string ?? ""
        let stage = ProviderWire.effectInfo(tag: tag)?["stage"].string == "stage2" ? "stage2" : "stage1"
        guard try Self.personalModel(reference, providers: providers, models: models, stage: stage, effect: tag) == nil else {
            throw HostError("chatgpt_session_pin_required")
        }
        if let fast = ordinary as? any ParsedProviderTransport {
            return try await fast.perform(parsed: parsed, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
        }
        return try await ordinary.perform(action: action, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
    }
    public func performObserved(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                                observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                                didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let parsed = try ParsedProviderAction(action)
        let effect = parsed.effect
        let reference = ProviderWire.modelReference(tag: effect["tag"].string ?? "", models: models)
        let tag = effect["tag"].string ?? ""
        let stage = ProviderWire.effectInfo(tag: tag)?["stage"].string == "stage2" ? "stage2" : "stage1"
        guard try Self.personalModel(reference, providers: providers, models: models, stage: stage, effect: tag) == nil else { throw HostError("chatgpt_session_pin_required") }
        if let fast = ordinary as? any ParsedProviderTransport {
            return try await fast.performObserved(parsed: parsed, models: models, providers: providers, credentials: credentials,
                observation: observation, willSend: willSend, didFinish: didFinish, onBytes: onBytes)
        }
        if let observed = ordinary as? any ObservedProviderTransport {
            return try await observed.performObserved(action: action, models: models, providers: providers, credentials: credentials,
                observation: observation, willSend: willSend, didFinish: didFinish, onBytes: onBytes)
        }
        guard !observation.captureRaw else { throw ProviderObservationFailure.unsupportedTransport }
        return try await ordinary.perform(action: action, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
    }
    public func performPersonalPlan(action: Data, models: ModelSelection, providers: [ProviderSettings], session: ChatGPTPlanSession?,
                                    argumentLimit: Int, credentials: any CredentialStore,
                                    onBytes: @escaping @Sendable (Int) -> Void,
                                    onDiagnostic: @escaping @Sendable (ChatGPTPlanDiagnostic) async -> Void) async throws -> Data {
        try await performPersonalAttempt(action: action, models: models, providers: providers, session: session,
            argumentLimit: argumentLimit, credentials: credentials, observation: nil, willSend: { _ in }, didFinish: { _ in },
            onBytes: onBytes, onDiagnostic: onDiagnostic)
    }
    public func performPersonalPlanObserved(action: Data, models: ModelSelection, providers: [ProviderSettings],
                                            session: ChatGPTPlanSession?, argumentLimit: Int, credentials: any CredentialStore,
                                            observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                                            didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void,
                                            onDiagnostic: @escaping @Sendable (ChatGPTPlanDiagnostic) async -> Void) async throws -> Data {
        try await performPersonalAttempt(action: action, models: models, providers: providers, session: session,
            argumentLimit: argumentLimit, credentials: credentials, observation: observation, willSend: willSend, didFinish: didFinish,
            onBytes: onBytes, onDiagnostic: onDiagnostic)
    }
    private func performPersonalAttempt(action: Data, models: ModelSelection, providers: [ProviderSettings], session: ChatGPTPlanSession?,
                                        argumentLimit: Int, credentials: any CredentialStore, observation: ProviderObservationOptions?,
                                        willSend: @escaping ProviderObservationHandler, didFinish: @escaping ProviderObservationHandler,
                                        onBytes: @escaping @Sendable (Int) -> Void,
                                        onDiagnostic: @escaping @Sendable (ChatGPTPlanDiagnostic) async -> Void) async throws -> Data {
        let parsed = try ParsedProviderAction(action)
        let effect = parsed.effect
        let reference = ProviderWire.modelReference(tag: effect["tag"].string ?? "", models: models)
        let tag = effect["tag"].string ?? ""
        let stage = ProviderWire.effectInfo(tag: tag)?["stage"].string == "stage2" ? "stage2" : "stage1"
        guard let model = try Self.personalModel(reference, providers: providers, models: models, stage: stage, effect: tag) else {
            if let observation {
                if let fast = ordinary as? any ParsedProviderTransport {
                    return try await fast.performObserved(parsed: parsed, models: models, providers: providers, credentials: credentials,
                        observation: observation, willSend: willSend, didFinish: didFinish, onBytes: onBytes)
                }
                if let observed = ordinary as? any ObservedProviderTransport {
                    return try await observed.performObserved(action: action, models: models, providers: providers, credentials: credentials,
                        observation: observation, willSend: willSend, didFinish: didFinish, onBytes: onBytes)
                }
                guard !observation.captureRaw else { throw ProviderObservationFailure.unsupportedTransport }
            }
            if let fast = ordinary as? any ParsedProviderTransport {
                return try await fast.perform(parsed: parsed, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
            }
            return try await ordinary.perform(action: action, models: models, providers: providers, credentials: credentials, onBytes: onBytes)
        }
        guard let session else {
            throw HostError("chatgpt_session_pin_required")
        }
        let began = Date()
        var result: ExactJSON = .object(["identity": try effect.requiredObject("identity")])
        guard let resultTag = ProviderWire.effectInfo(tag: try effect.requiredString("tag"))?["result_tag"].string else { throw HostError("chatgpt_operation_not_supported") }
        let recorder = try observation.map { try ProviderAttemptRecorder(effect: effect, reference: reference, options: $0) }
        var failure: String?
        var failureDiagnostic: ChatGPTPlanDiagnostic?
        do {
            let plan = try await runtime.routingPlan(session: session)
            let checked = try ProviderModelReference.target(reference, providers: providers, models: models, stage: stage,
                                                           effect: tag, signIn: ProviderRoutingFacts(plan: plan).signIn)
            guard checked["available"] as? Bool == true else { throw HostError(checked["reason"] as? String ?? "chatgpt_model_not_offered") }
            let answer: String
            if let recorder {
                let providerID = (try ProviderModelReference.target(reference, providers: providers, models: models, stage: stage, effect: tag)["provider"] as? String) ?? "chatgpt"
                answer = try await runtime.performObserved(parsed: parsed, session: session, model: model, providerID: providerID,
                    argumentLimit: argumentLimit, recorder: recorder, willSend: willSend, onBytes: onBytes)
            } else { answer = try await runtime.perform(parsed: parsed, session: session, model: model, argumentLimit: argumentLimit, onBytes: onBytes) }
            result["tag"] = .string(resultTag); result["response"] = .string(answer)
        } catch let error as ProviderObservationFailure { throw error }
        catch is CancellationError {
            try await recorder?.finish(failure: nil, cancelled: true, callback: didFinish)
            throw CancellationError()
        }
        catch {
            if Task.isCancelled {
                try await recorder?.finish(failure: nil, cancelled: true, callback: didFinish)
                throw CancellationError()
            }
            let diagnostic = ChatGPTPlanRuntime.diagnostic(error)
            await onDiagnostic(diagnostic)
            failureDiagnostic = diagnostic
            failure = diagnostic.pipelineFailure
            result["tag"] = .string("provider_failed"); result["failure"] = .string(diagnostic.pipelineFailure)
        }
        result["elapsed_ms"] = .string(String(max(0, Int64(Date().timeIntervalSince(began) * 1000))))
        try await recorder?.finish(failure: failure, chatGPTDiagnostic: failureDiagnostic, callback: didFinish)
        return result.data
    }
    public func performAuxiliary(prompt: AuxiliaryPrompt, modelReference: String, settings: HostSettings, credentials: any CredentialStore,
                                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> String {
        try await performAuxiliary(prompt: prompt, modelReference: modelReference, settings: settings, credentials: credentials,
                                   run: .unpinned, onBytes: onBytes)
    }
    /// A Vision operation on the plan fixes the active profile once and checks that it publishes the model for Vision
    /// before any image is read (Server prepare_vision_settings); a later profile switch does not move the operation.
    public func beginAuxiliaryRun(modelReference: String, settings: HostSettings) async throws -> AuxiliaryRun {
        guard let model = try Self.personalModel(modelReference, providers: settings.providers, models: settings.models, stage: "vision", operation: "vision_advice") else {
            guard let auxiliary = ordinary as? any AuxiliaryTransport else { return .unpinned }
            return try await auxiliary.beginAuxiliaryRun(modelReference: modelReference, settings: settings)
        }
        let session = try await runtime.pin()
        try await runtime.checkVisionAccess(session: session, model: model)
        return AuxiliaryRun(chatGPTSession: session)
    }
    public func performAuxiliary(prompt: AuxiliaryPrompt, modelReference: String, settings: HostSettings, credentials: any CredentialStore,
                                 run: AuxiliaryRun, onBytes: @escaping @Sendable (Int) -> Void) async throws -> String {
        let operation = prompt.purpose == .demo ? "demo" : prompt.purpose == .okugaki ? "okugaki" : "vision_advice"
        if let model = try Self.personalModel(modelReference, providers: settings.providers, models: settings.models,
                                              stage: operation == "demo" ? "stage1" : "vision", operation: operation) {
            let pinned: ChatGPTPlanSession
            if let fixed = run.chatGPTSession { pinned = fixed } else { pinned = try await runtime.pin() }
            let plan = try await runtime.routingPlan(session: pinned)
            let checked = try ProviderModelReference.target(modelReference, providers: settings.providers, models: settings.models,
                stage: operation == "demo" ? "stage1" : "vision", operation: operation, signIn: ProviderRoutingFacts(plan: plan).signIn)
            guard checked["available"] as? Bool == true else { throw HostError(checked["reason"] as? String ?? "chatgpt_model_not_offered") }
            return try await runtime.visionText(session: pinned, model: model, system: prompt.system, message: prompt.message,
                                                images: prompt.images, timeoutSeconds: prompt.timeoutSeconds, onBytes: onBytes)
        }
        guard let auxiliary = ordinary as? any AuxiliaryTransport else { throw HostError("auxiliary_transport_unavailable") }
        return try await auxiliary.performAuxiliary(prompt: prompt, modelReference: modelReference, settings: settings,
                                                    credentials: credentials, run: run, onBytes: onBytes)
    }
    public func checkAuxiliaryRun(_ run: AuxiliaryRun, modelReference: String, settings: HostSettings) async throws {
        guard let model = try Self.personalModel(modelReference, providers: settings.providers, models: settings.models, stage: "vision", operation: "vision_advice") else {
            try await (ordinary as? any AuxiliaryTransport)?.checkAuxiliaryRun(run, modelReference: modelReference, settings: settings)
            return
        }
        guard let session = run.chatGPTSession else { throw HostError("chatgpt_session_pin_required") }
        try await runtime.checkVisionAccess(session: session, model: model)
    }
}
