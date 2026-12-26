import Foundation
import InkuPersistence

public protocol ProviderTransport: Sendable {
    /// Performs one attempt. Retries and schema validation belong to the shared core.
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings],
                 credentials: any CredentialStore, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data
}

struct ParsedProviderAction: Sendable {
    let bytes: Data
    let effect: ExactJSON
    init(_ bytes: Data) throws { self.bytes = bytes; self.effect = try ExactJSON(data: bytes) }
}

protocol ParsedProviderTransport: ProviderTransport {
    func perform(parsed: ParsedProviderAction, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data
    func performObserved(parsed: ParsedProviderAction, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                         observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                         didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data
}

public final class URLSessionProviderTransport: ObservedProviderTransport, ParsedProviderTransport, Sendable {
    private let budget: ProviderRateBudget
    private let http: (any ProviderHTTPClient)?
    public let maximumResponseBytes: Int
    public convenience init(database: InkuDatabase, maximumResponseBytes: Int = 1_048_576) {
        self.init(maximumResponseBytes: maximumResponseBytes, http: nil, database: database)
    }
    init(maximumResponseBytes: Int = 1_048_576, http: (any ProviderHTTPClient)?,
         database: InkuDatabase, environment: ProviderRateEnvironment = .live) {
        self.maximumResponseBytes = max(1, maximumResponseBytes)
        self.budget = ProviderRateBudget(database: database, environment: environment)
        self.http = http
    }
    private static func makeSession() -> URLSession {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.urlCache = nil; configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.httpCookieStorage = nil; configuration.httpShouldSetCookies = false
        return URLSession(configuration: configuration, delegate: RejectRedirects(), delegateQueue: nil)
    }
    public func withRateDatabase(_ database: InkuDatabase) -> URLSessionProviderTransport {
        URLSessionProviderTransport(maximumResponseBytes: maximumResponseBytes,
                                    http: http, database: database, environment: budget.environment)
    }

    public func perform(action: Data, models: ModelSelection, providers: [ProviderSettings],
                        credentials: any CredentialStore, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        try await perform(parsed: ParsedProviderAction(action), models: models, providers: providers, credentials: credentials, onBytes: onBytes)
    }
    func perform(parsed: ParsedProviderAction, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        try await performAttempt(parsed: parsed, models: models, providers: providers, credentials: credentials,
                                 recorder: nil, willSend: { _ in }, didFinish: { _ in }, onBytes: onBytes)
    }
    public func performObserved(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                                observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                                didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        try await performObserved(parsed: ParsedProviderAction(action), models: models, providers: providers, credentials: credentials,
                                  observation: observation, willSend: willSend, didFinish: didFinish, onBytes: onBytes)
    }
    func performObserved(parsed: ParsedProviderAction, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                         observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                         didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let effect = parsed.effect
        let reference = ProviderWire.modelReference(tag: effect["tag"].string ?? "", models: models)
        let recorder = try ProviderAttemptRecorder(effect: effect, reference: reference, options: observation)
        return try await performAttempt(parsed: parsed, models: models, providers: providers, credentials: credentials,
                                        recorder: recorder, willSend: willSend, didFinish: didFinish, onBytes: onBytes)
    }
    private func performAttempt(parsed: ParsedProviderAction, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                                recorder: ProviderAttemptRecorder?, willSend: @escaping ProviderObservationHandler,
                                didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let effect = parsed.effect
        let identity = try effect.requiredObject("identity")
        let tag = try effect.requiredString("tag")
        guard let resultTag = ProviderWire.effectInfo(tag: tag)?["result_tag"].string,
              let timeoutMS = UInt64(try effect.requiredString("timeout_ms")),
              timeoutMS <= UInt64.max / 1_000_000 else { throw HostError("pipeline_schema_violation") }
        let began = ContinuousClock.now
        let deadline = budget.now().addingTimeInterval(Double(timeoutMS) / 1000)
        let modelReference = ProviderWire.modelReference(tag: tag, models: models)
        // The core names each effect's answer class and the written DDL's budget;
        // Stage 1 and hole completion keep this host's settings, as the server's
        // manifest does (2026-11-27).
        let answerBudget = try ProviderWire.answerBudget(tag: tag)
        let maxTokens = answerBudget.budgetClass == "stage2" ? models.holeMaxTokens
            : answerBudget.budgetClass == "written_ddl" ? answerBudget.maxTokens : models.stage1MaxTokens
        var failure: String?
        var response: String?
        var failureFormat = "openai_chat"
        // The core's reading of an answer cut at the output limit, relayed back
        // to the core with the failure (2026-11-27).
        var cutRead: ExactJSON?
        // An HTTP refusal's status and the provider's own reason, as Server's
        // pipeline_provider passes them to the core (I-759, 2026-12-09).
        var httpStatus: Int?
        var httpMessage: String?
        var sentSecrets: [String] = []
        let rateWait = ProviderRateWait()
        recorder?.setOperation(.preparation)
        do {
            // Server raises TimeoutError for a non-positive attempt timeout.
            guard timeoutMS > 0 else { throw HostError("transport_timeout") }
            let stage = ProviderWire.effectInfo(tag: tag)?["stage"].string == "stage2" ? "stage2" : "stage1"
            let target = try ProviderModelReference.target(modelReference, providers: providers, models: models, stage: stage, effect: tag)
            guard let providerID = target["provider"] as? String, let model = target["model"] as? String,
                  !model.isEmpty, let configured = providers.first(where: { $0.id == providerID }) else { throw HostError("provider_selection_required") }
            let provider = try ProviderCoreSettings.connection(configured, target: target)
            recorder?.setEndpoint(provider.baseURL)
            let key = try await credentials.key(for: provider.credentialID)
            let checked = try ProviderModelReference.target(modelReference, providers: providers, models: models, stage: stage,
                effect: tag, keys: [providerID: key?.isEmpty == false])
            guard checked["available"] as? Bool == true else { throw HostError(checked["reason"] as? String ?? "drawing_model_not_available") }
            recorder?.addSecrets(key.map { [$0] } ?? [])
            sentSecrets = key.map { [$0] } ?? []
            let wire = try ProviderWire.prepare(parsed: parsed, provider: provider, model: model, maxTokens: maxTokens, key: key)
            failureFormat = wire.format
            var request = wire.request
            request.timeoutInterval = Double(timeoutMS) / 1000
            let boundedRequest = request
            var tokenRequest = wire.countTokens
            tokenRequest?.timeoutInterval = request.timeoutInterval
            let boundedTokenRequest = tokenRequest
            if let recorder {
                recorder.prepare(body: boundedRequest.httpBody ?? Data(), providerID: provider.id, model: model, secrets: key.map { [$0] } ?? [],
                                 format: wire.format, thinkingSent: wire.thinkingSent)
                // This gate precedes inference and Gemini's optional token-count HTTP call.
                if tag != "place_words" { try await recorder.saveRequest(willSend) }
            }
            let remaining = deadline.timeIntervalSince(budget.now())
            guard remaining > 0 else { throw HostError("transport_timeout") }
            // One HTTP client per core-owned attempt, shared only by token count and generation.
            // Structured concurrency drains the cancelled task group before this session closes.
            let attemptSession = http == nil ? Self.makeSession() : nil
            defer { attemptSession?.invalidateAndCancel() }
            let read = try await withThrowingTaskGroup(of: ExactJSON.self) { group in
                // The provider slot is held for the whole attempt, inside its deadline (provider_limits.py).
                group.addTask { [self] in try await ProviderConcurrencySlots.shared.holding(provider.id) {
                    let limits = provider.effectiveRateLimits
                    var estimate = try ProviderAdmission.estimate(kind: provider.kind, tpm: limits.tokensPerMinute,
                                                                  bodyBytes: boundedRequest.httpBody?.count ?? 0)
                    // Gemini token accounting asks the provider for the same exact request.
                    let countFirst = estimate["decision"].string == "need_count"
                    if countFirst {
                        recorder?.setOperation(.admission)
                        try await self.budget.prepare(provider: provider)
                        recorder?.setOperation(.tokenCount)
                        do {
                            guard let boundedTokenRequest else { throw HostError("pipeline_schema_violation") }
                            try Task.checkCancellation()
                            if tag == "place_words" { try await recorder?.saveRequest(willSend) }
                            estimate = try await self.countGeminiTokens(boundedTokenRequest, tpm: limits.tokensPerMinute, session: attemptSession)
                        }
                        catch {
                            if let status = error as? HTTPFailure, status.status == 429 {
                                recorder?.setOperation(.admission)
                                try await self.budget.coolDown(providerID: provider.id, seconds: status.retryAfter)
                                recorder?.setOperation(.tokenCount)
                            }
                            throw error
                        }
                    }
                    guard estimate["decision"].string == "estimate" else { throw HostError("rate_limited") }
                    let exactTokens = estimate["input_tokens"]
                    let alone = try ProviderAdmission.preflight(exactTokens, limits: limits)
                    guard let inputTokens = exactTokens.number.flatMap(Int.init), inputTokens >= 0 else { throw HostError("rate_limited") }
                    recorder?.setOperation(.admission)
                    rateWait.set(true)
                    let reservation = try await self.budget.reserve(provider: provider, inputTokens: inputTokens, deadline: deadline)
                    rateWait.set(false)
                    var bytes: Data?, parsedResponse: ExactJSON?, used: Int?, attemptError: (any Error)?
                    recorder?.setOperation(.generation)
                    do {
                        try Task.checkCancellation()
                        guard self.budget.now() < deadline else { throw HostError("rate_limited") }
                        // A stopped admission wait must not spend the parent's one-time placement.
                        if tag == "place_words", !countFirst { try await recorder?.saveRequest(willSend) }
                        bytes = try await self.readObserved(boundedRequest, session: attemptSession,
                            maximum: self.maximumResponseBytes, onBytes: onBytes,
                            onResponse: { recorder?.receive($0) })
                        if let value = try? ExactJSON(data: bytes!) { recorder?.report(value) }
                        let read = try ProviderWire.readResponse(bytes!, format: wire.format)
                        parsedResponse = read
                        used = read["input_tokens"].number.flatMap(Int.init)
                    } catch { attemptError = error }
                    recorder?.setOperation(.admission)
                    if var status = attemptError as? HTTPFailure, status.status == 429 {
                        status.alone = alone
                        attemptError = status
                        try await self.budget.coolDown(providerID: provider.id, seconds: status.retryAfter)
                    }
                    // Unknown TPM retains its reservation and closes admission for 62 seconds.
                    try await self.budget.settle(providerID: provider.id, reservation: reservation,
                                                used: used ?? (limits.tokensPerMinute == 0 ? 0 : nil))
                    recorder?.setOperation(.generation)
                    if let attemptError { throw attemptError }
                    return parsedResponse!
                } }
                group.addTask {
                    try await Task.sleep(for: .seconds(remaining))
                    throw ProviderAttemptDeadline()
                }
                defer { group.cancelAll() }
                guard let result = try await group.next() else { throw HostError("transport_unavailable") }
                return result
            }
            // Server pipeline_provider logs what a cut-off answer spent before refusing it.
            ProviderOutputLimit.log(read, outputBudget: wire.outputBudget, provider: provider.id, model: model, action: tag)
            if read["outcome"].string == "cut" { cutRead = read; recorder?.markOutputLimitCut() }
            response = try ProviderWire.answer(read)
        } catch let error as ProviderObservationFailure { throw error }
        catch is CancellationError {
            guard try ProviderWire.classifyAttemptFailure(.object(["kind": .string("cancelled")])) == nil else {
                throw HostError("pipeline_schema_violation")
            }
            try await recorder?.finish(failure: nil, cancelled: true, callback: didFinish)
            throw CancellationError()
        }
        catch is ProviderAttemptDeadline {
            // The whole-attempt deadline can expire while a child is draining.
            // Do not attribute it to whichever HTTP operation finished cancellation last.
            // A deadline reached while waiting for admission is Server's rate_limit_wait.
            let waiting = rateWait.value
            recorder?.setOperation(waiting ? .admission : nil)
            failure = try ProviderWire.classifyAttemptFailure(.object(["kind": .string("deadline"), "rate_wait": .bool(waiting)]))
            recorder?.recordFailure(HostError(failure!))
        }
        catch let error as HTTPFailure {
            recorder?.recordFailure(error, httpStatus: error.status, httpBody: error.body)
            failure = try ProviderWire.classifyAttemptFailure(.object(["kind": .string("http"), "status": .integer(error.status),
                "format": .string(failureFormat), "body": .string(String(decoding: error.body ?? Data(), as: UTF8.self)), "alone": .bool(error.alone)]))
            httpStatus = error.status
            // An image send's refusal may echo the image, so only text sends carry one.
            // Without the core's list the send counts as an image one: the refusal
            // still reaches the core as provider_failed, with its status only.
            let imageEffects = (try? ChatGPTPolicy.call("sign_in_auth_constants"))?["image_effects"].array?.compactMap(\.string)
            httpMessage = imageEffects.map { $0.contains(tag) } == false
                ? ProviderHTTPFailureMessage.message(String(decoding: error.body ?? Data(), as: UTF8.self), secrets: sentSecrets) : nil
        } catch let error as URLError {
            if error.code == .cancelled && Task.isCancelled {
                guard try ProviderWire.classifyAttemptFailure(.object(["kind": .string("cancelled")])) == nil else {
                    throw HostError("pipeline_schema_violation")
                }
                try await recorder?.finish(failure: nil, cancelled: true, callback: didFinish)
                throw CancellationError()
            }
            recorder?.recordFailure(error)
            failure = try ProviderWire.classifyAttemptFailure(.object(["kind": .string(error.code == .timedOut ? "timeout" : "transport")]))
        } catch let error as HostError {
            recorder?.recordFailure(error)
            let event: ExactJSON
            switch error.code {
            case "transport_timeout", "rate_limited", "transport_unavailable":
                event = .object(["kind": .string("classified"), "failure": .string(error.code)])
            case "malformed_payload", "invalid_json", "duplicate_json_key": event = .object(["kind": .string("malformed")])
            default: event = .object(["kind": .string("configuration")])
            }
            failure = try ProviderWire.classifyAttemptFailure(event)
        } catch {
            // What remains are rate-ledger failures (database, legacy import), which Server reports as
            // RateAccountingUnavailable -> transport_unavailable.
            recorder?.recordFailure(error)
            failure = try ProviderWire.classifyAttemptFailure(.object(["kind": .string("unexpected")]))
        }
        let elapsed = began.duration(to: .now)
        let parts = elapsed.components
        let milliseconds = max(0, parts.seconds * 1000 + parts.attoseconds / 1_000_000_000_000_000)
        try await recorder?.finish(failure: failure, callback: didFinish)
        var result: ExactJSON = .object(["tag": .string(failure == nil ? resultTag : "provider_failed"), "identity": identity,
                                        "elapsed_ms": .string(String(milliseconds))])
        if let failure {
            result["failure"] = .string(failure)
            if let httpStatus, !(200...299).contains(httpStatus), (100...599).contains(httpStatus) {
                result["http_status"] = .integer(httpStatus)
                if let httpMessage, !httpMessage.isEmpty { result["http_message"] = .string(httpMessage) }
            }
            if failure == "malformed_payload", let cutRead { result["read"] = cutRead }
        } else { result["response"] = .string(response!) }
        return result.data
    }

    private func readObserved(_ request: URLRequest, session: URLSession?, maximum: Int, onBytes: @escaping @Sendable (Int) -> Void,
                              onResponse: @escaping ProviderHTTPReadHandler) async throws -> Data {
        if let http {
            // Calling a client does not prove it connected or sent a request.
            onResponse(ProviderHTTPRead(status: nil, data: nil, sent: false, complete: false, truncated: false))
            let response = try await http.send(request, maximumBytes: maximum, onBytes: onBytes, onResponse: onResponse)
            guard (200...299).contains(response.status) else {
                throw HTTPFailure(status: response.status,
                    retryAfter: ProviderRateBudget.retryAfter(String(response.retryAfter), raw: response.data, now: budget.now()), body: response.data)
            }
            return response.data
        }
        guard let session else { throw HostError("transport_unavailable") }
        var data = Data(), status: Int?, complete = false, truncated = false
        // An HTTP response proves a send; a connection error before response headers does not.
        defer { onResponse(ProviderHTTPRead(status: status, data: data, sent: status != nil, complete: complete, truncated: truncated)) }
        let (bytes, response) = try await session.bytes(for: request)
        defer { bytes.task.cancel() }
        guard let response = response as? HTTPURLResponse else { throw HostError("transport_unavailable") }
        status = response.statusCode
        let success = (200...299).contains(response.statusCode)
        let limit = success ? maximum : min(maximum, 65_536)
        // Keep the received prefix and status even when the server advertises an oversized body.
        do {
            for try await byte in bytes {
                try Task.checkCancellation()
                guard data.count < limit else { truncated = true; break }
                data.append(byte)
                if data.count % 4096 == 0 { onBytes(data.count) }
            }
        } catch {
            if !success && !Task.isCancelled {
                throw HTTPFailure(status: response.statusCode,
                    retryAfter: ProviderRateBudget.retryAfter(response.value(forHTTPHeaderField: "Retry-After"), raw: data, now: budget.now()), body: data)
            }
            throw error
        }
        onBytes(data.count)
        complete = !truncated
        if !success {
            throw HTTPFailure(status: response.statusCode,
                retryAfter: ProviderRateBudget.retryAfter(response.value(forHTTPHeaderField: "Retry-After"), raw: data, now: budget.now()), body: data)
        }
        // Server raises ValueError for an oversized answer: provider_rejected, which the core does not retry.
        guard !truncated else { throw HostError("provider_response_too_large") }
        return data
    }

    private func resolve(_ reference: String, settings: HostSettings, operation: String) throws -> (ProviderSettings, String) {
        let result = try ProviderModelReference.target(reference, providers: settings.providers, models: settings.models,
            stage: operation == "demo" ? "stage1" : "vision", operation: operation)
        let providerID = result["provider"] as? String ?? "", model = result["model"] as? String ?? ""
        let providers = settings.providers
        guard !model.isEmpty, let provider = providers.first(where: { $0.id == providerID }) else { throw HostError("provider_selection_required") }
        return (try ProviderCoreSettings.connection(provider, target: result), model)
    }

    /// Vision and other text routes share the provider's durable admission budget.
    public func performAuxiliary(prompt: AuxiliaryPrompt, modelReference: String, settings: HostSettings,
                                 credentials: any CredentialStore,
                                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> String {
        let operation = prompt.purpose == .demo ? "demo" : prompt.purpose == .okugaki ? "okugaki" : "vision_advice"
        let (provider, model) = try resolve(modelReference, settings: settings, operation: operation)
        let key = try await credentials.key(for: provider.credentialID)
        let target = try ProviderModelReference.target(modelReference, providers: settings.providers, models: settings.models,
            stage: operation == "demo" ? "stage1" : "vision", operation: operation, keys: [provider.id: key?.isEmpty == false])
        guard target["available"] as? Bool == true else { throw HostError(target["reason"] as? String ?? "provider_selection_required") }
        let wire = try ProviderWire.prepareText(prompt: prompt, provider: provider, model: model, key: key)
        var request = wire.request; request.timeoutInterval = prompt.timeoutSeconds
        var tokenRequest = wire.countTokens; tokenRequest?.timeoutInterval = prompt.timeoutSeconds
        let countRequest = tokenRequest
        let deadline = budget.now().addingTimeInterval(prompt.timeoutSeconds)
        let rateWait = ProviderRateWait()
        do {
            let boundedRequest = request
            let read = try await withThrowingTaskGroup(of: ExactJSON.self) { group in
                group.addTask { [self] in
                    let session = self.http == nil ? Self.makeSession() : nil
                    defer { session?.invalidateAndCancel() }
                    let limits = provider.effectiveRateLimits
                    var estimate = try ProviderAdmission.estimate(kind: provider.kind, tpm: limits.tokensPerMinute,
                                                                  bodyBytes: boundedRequest.httpBody?.count ?? 0)
                    if estimate["decision"].string == "need_count" {
                        try await self.budget.prepare(provider: provider)
                        do {
                            guard let countRequest else { throw HostError("pipeline_schema_violation") }
                            estimate = try await self.countGeminiTokens(countRequest, tpm: limits.tokensPerMinute, session: session)
                        } catch {
                            if let status = error as? HTTPFailure, status.status == 429 {
                                try await self.budget.coolDown(providerID: provider.id, seconds: status.retryAfter)
                            }
                            throw error
                        }
                    }
                    guard estimate["decision"].string == "estimate" else { throw HostError("rate_limited") }
                    let exactTokens = estimate["input_tokens"]
                    try ProviderAdmission.preflight(exactTokens, limits: limits)
                    guard let inputTokens = exactTokens.number.flatMap(Int.init), inputTokens >= 0 else { throw HostError("rate_limited") }
                    rateWait.set(true)
                    let reservation = try await self.budget.reserve(provider: provider, inputTokens: inputTokens, deadline: deadline)
                    rateWait.set(false)
                    var result: ExactJSON?, used: Int?, attemptError: (any Error)?
                    do {
                        try Task.checkCancellation()
                        guard self.budget.now() < deadline else { throw HostError("rate_limited") }
                        let raw = try await self.readObserved(boundedRequest, session: session, maximum: self.maximumResponseBytes,
                                                              onBytes: onBytes, onResponse: { _ in })
                        result = try ProviderWire.readResponse(raw, format: wire.format, text: true, includeUsage: true)
                        used = result?["input_tokens"].number.flatMap(Int.init)
                    } catch { attemptError = error }
                    if let status = attemptError as? HTTPFailure, status.status == 429 {
                        try await self.budget.coolDown(providerID: provider.id, seconds: status.retryAfter)
                    }
                    try await self.budget.settle(providerID: provider.id, reservation: reservation,
                                                 used: used ?? (limits.tokensPerMinute == 0 ? 0 : nil))
                    if let attemptError { throw attemptError }
                    guard let result else { throw HostError("malformed_payload") }
                    return result
                }
                group.addTask {
                    try await Task.sleep(for: .seconds(prompt.timeoutSeconds))
                    throw ProviderAttemptDeadline()
                }
                defer { group.cancelAll() }
                guard let result = try await group.next() else { throw HostError("transport_unavailable") }
                return result
            }
            try Task.checkCancellation()
            if prompt.purpose != .demo {
                ProviderOutputLimit.log(read, outputBudget: wire.outputBudget, provider: provider.id, model: model, action: "vision")
            }
            return try ProviderWire.answer(read)
        } catch is CancellationError { throw CancellationError() }
        catch is ProviderAttemptDeadline { throw HostError(rateWait.value ? "rate_limited" : "transport_timeout") }
        catch let error as HostError where error.code == "provider_response_too_large" { throw HostError("malformed_payload") }
        catch let error as HTTPFailure {
            let read = try ProviderWire.readResponse(error.body ?? Data(), format: wire.format, status: error.status, text: true)
            throw HostError(try read.requiredString("failure"))
        } catch let error as URLError {
            if error.code == .cancelled && Task.isCancelled { throw CancellationError() }
            throw HostError(error.code == .timedOut ? "transport_timeout" : "transport_unavailable")
        }
    }

    private func countGeminiTokens(_ request: URLRequest, tpm: Int, session: URLSession?) async throws -> ExactJSON {
        let value = try ExactJSON(data: await readObserved(request, session: session, maximum: min(16384, maximumResponseBytes),
            onBytes: { _ in }, onResponse: { _ in }))
        let answer = try ProviderAdmission.estimate(kind: .gemini, tpm: tpm, bodyBytes: 0, countResponse: value)
        if answer["decision"].string == "invalid_response" { throw HostError("malformed_payload") }
        guard answer["decision"].string == "estimate" else { throw HostError("rate_limited") }
        return answer
    }


}

private struct ProviderAttemptDeadline: Error {}

/// Share core's per-provider concurrency limits across pipeline requests.
actor ProviderConcurrencySlots {
    static let shared = ProviderConcurrencySlots()
    private var limits: [String: Int] = [:]
    func limit(providerID: String) -> Int {
        if let saved = limits[providerID] { return saved }
        let value = max(0, (try? ProviderCoreSettings.call("provider_concurrency", ["provider": providerID])["limit"] as? Int) ?? 0)
        limits[providerID] = value
        return value
    }
    private var active: [String: Int] = [:]
    private var waiters: [String: [(id: UUID, continuation: CheckedContinuation<Void, any Error>)]] = [:]

    nonisolated func holding<T: Sendable>(_ providerID: String, _ operation: @Sendable () async throws -> T) async throws -> T {
        let limit = await self.limit(providerID: providerID)
        guard limit > 0 else { return try await operation() }
        try await acquire(providerID, limit: limit)
        do {
            let value = try await operation()
            await release(providerID)
            return value
        } catch {
            await release(providerID)
            throw error
        }
    }
    private func acquire(_ providerID: String, limit: Int) async throws {
        try Task.checkCancellation()
        if active[providerID, default: 0] < limit { active[providerID, default: 0] += 1; return }
        let id = UUID()
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                waiters[providerID, default: []].append((id, continuation))
            }
        } onCancel: { Task { await self.abandon(providerID, id) } }
    }
    private func abandon(_ providerID: String, _ id: UUID) {
        guard let index = waiters[providerID]?.firstIndex(where: { $0.id == id }) else { return }
        waiters[providerID]!.remove(at: index).continuation.resume(throwing: CancellationError())
    }
    private func release(_ providerID: String) {
        // A waiting request takes the released slot directly.
        if let next = waiters[providerID]?.first {
            waiters[providerID]!.removeFirst(); next.continuation.resume()
        } else { active[providerID, default: 1] -= 1 }
    }
}
/// Set while an attempt waits for rate admission, read after its task group has drained.
private final class ProviderRateWait: @unchecked Sendable {
    private let lock = NSLock()
    private var waiting = false
    var value: Bool { lock.withLock { waiting } }
    func set(_ value: Bool) { lock.withLock { waiting = value } }
}
/// The provider's own reason for an HTTP refusal, safe to record: Server's
/// `http_failure_message`. A JSON `error.message` is used when there is one, else
/// the body text. The keys this send used, anything shaped like a key, a key in a
/// query and an Authorization value become `***` before the text is cut to 1,000
/// Unicode scalars (the core's `chars().take(1000)`). Observation diagnostics keep
/// their own redaction (`ProviderSecretRedactor`, `ProviderDiagnosticSanitizer`).
enum ProviderHTTPFailureMessage {
    static let maximumScalars = 1000
    private static let bearer = try! NSRegularExpression(pattern: #"\b(Bearer|Basic)\s+[-._~+/A-Za-z0-9=]+"#, options: [.caseInsensitive])
    private static let keyQuery = try! NSRegularExpression(pattern: #"([?&](?:key|api_key|apikey|access_token)=)[^\s&"']+"#, options: [.caseInsensitive])
    private static let keyLike = try! NSRegularExpression(pattern: #"\b(?:sk|key|AIza)[-_A-Za-z0-9*]{6,}"#)

    static func message(_ body: String, secrets: [String] = []) -> String {
        var text = body
        if let data = body.data(using: .utf8),
           let document = try? JSONSerialization.jsonObject(with: data, options: [.fragmentsAllowed]) as? [String: Any] {
            let message: Any?
            switch document["error"] {
            case let error as [String: Any]: message = error["message"]
            case let error as String: message = error
            default: message = document["message"]
            }
            if let message = message as? String, !message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { text = message }
        }
        for secret in Set(secrets.filter { !$0.isEmpty }).sorted(by: { $0.count > $1.count }) {
            text = text.replacingOccurrences(of: secret, with: "***", options: .literal)
        }
        text = replace(bearer, in: text, with: "$1 ***")
        text = replace(keyQuery, in: text, with: "$1***")
        text = replace(keyLike, in: text, with: "***")
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return String(String.UnicodeScalarView(trimmed.unicodeScalars.prefix(maximumScalars)))
    }
    private static func replace(_ pattern: NSRegularExpression, in text: String, with template: String) -> String {
        pattern.stringByReplacingMatches(in: text, range: NSRange(text.startIndex..., in: text), withTemplate: template)
    }
}

struct HTTPFailure: Error {
    let status: Int; let retryAfter: Double; var body: Data? = nil
    /// The request was over the input budget and sent by itself (I-797).
    var alone = false
}
private final class RejectRedirects: NSObject, URLSessionTaskDelegate, Sendable {
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void) { completionHandler(nil) }
}
