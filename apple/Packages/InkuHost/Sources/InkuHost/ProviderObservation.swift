import CryptoKit
import Foundation

public enum ProviderObservationPolicy {
    public static let maximumRawBytes = 16 * 1_024 * 1_024
    public static let developerModeKey = "inku.developerModeEnabled"
    public static func effectiveDeveloperMode(environment: String?, stored: Bool) -> Bool {
        stored || ["1", "true", "yes", "on"].contains((environment ?? "")
            .trimmingCharacters(in: .whitespacesAndNewlines).lowercased())
    }
    public static var environmentEnabled: Bool {
        effectiveDeveloperMode(environment: ProcessInfo.processInfo.environment["INKU_DEVELOPER_MODE"], stored: false)
    }
    public static var developerModeEnabled: Bool {
        effectiveDeveloperMode(environment: ProcessInfo.processInfo.environment["INKU_DEVELOPER_MODE"],
                               stored: UserDefaults.standard.bool(forKey: developerModeKey))
    }
}

public struct ProviderActionIdentity: Codable, Sendable, Hashable {
    public let actionID: String
    public let attempt: UInt32
    public let requestDigest: String
    public init(actionID: String, attempt: UInt32, requestDigest: String) {
        self.actionID = actionID; self.attempt = attempt; self.requestDigest = requestDigest
    }
    public init(action: Data) throws {
        try self.init(effect: ExactJSON(data: action))
    }
    init(effect: ExactJSON) throws {
        let identity = try effect.requiredObject("identity")
        guard let attempt = identity["attempt"].number.flatMap(UInt32.init), attempt > 0 else {
            throw HostError("pipeline_schema_violation")
        }
        self.init(actionID: try identity.requiredString("action_id"), attempt: attempt,
                  requestDigest: try identity.requiredString("request_digest"))
    }
}

public enum ProviderObservationStage: String, Codable, Sendable {
    // Server `provider_stage_record`: the reading, the laws and the colors use Stage 1's model and are timed apart from it.
    case stage1, sketch, catalog, title, composition, laws, colors, placement, stage2, image, read_and_draw
    public init?(action: String) {
        guard let stage = ProviderWire.effectInfo(tag: action)?["stage"].string else { return nil }
        self.init(rawValue: stage)
    }
}

public struct ProviderUsage: Codable, Sendable, Equatable {
    public let inputTokens: UInt64?
    public let outputTokens: UInt64?
    /// Kept by records written before 2026-12-07 (I-761); the core's reading names no total.
    public let totalTokens: UInt64?
    /// Cached input, as the core reads it (2026-12-07, I-761). Absent in older records.
    public let cachedInputTokens: UInt64?
    public init(inputTokens: UInt64? = nil, outputTokens: UInt64? = nil, totalTokens: UInt64? = nil,
                cachedInputTokens: UInt64? = nil) {
        self.inputTokens = inputTokens; self.outputTokens = outputTokens; self.totalTokens = totalTokens
        self.cachedInputTokens = cachedInputTokens
    }
    /// One send's tokens, read by the core's `usage` in the send's `format` as the Server reads them
    /// (2026-12-07, I-761): input counts cache reads and writes, output counts thinking. Nil when the
    /// response reports none. Records written before keep the counts this host read itself.
    static func reported(in value: ExactJSON, format: String) -> ProviderUsage? {
        guard let answer = try? ProviderWire.evaluate(ExactJSON.object(["action": .string("usage"),
                  "format": .string(format), "body": .string(value.text)]).data),
              answer["usage"].object != nil else { return nil }
        func count(_ key: String) -> UInt64? { answer["usage"][key].number.flatMap(UInt64.init) }
        return ProviderUsage(inputTokens: count("input_tokens"), outputTokens: count("output_tokens"),
                             cachedInputTokens: count("cached_input_tokens"))
    }
    /// The `used` member of the core's `usage_add`.
    var used: ExactJSON {
        func count(_ value: UInt64?) -> ExactJSON { value.map { .integer($0) } ?? .null }
        return .object(["input_tokens": count(inputTokens), "output_tokens": count(outputTokens),
                        "cached_input_tokens": count(cachedInputTokens)])
    }
}

/// The thinking settings the core wrote into one send's body, as its answer named them (`thinking_sent`:
/// `{"fields": [{"param", "value"}], "default"}`, I-757), kept as the answer gave it (2026-12-07, I-761).
public struct ProviderThinkingSent: Codable, Sendable, Equatable {
    public let json: ExactJSON
    public init(_ json: ExactJSON) { self.json = json }
    public init(from decoder: any Decoder) throws { json = try Node(from: decoder).value }
    public func encode(to encoder: any Encoder) throws { try Node(value: json).encode(to: encoder) }

    private struct Node: Codable {
        let value: ExactJSON
        init(value: ExactJSON) { self.value = value }
        init(from decoder: any Decoder) throws {
            let container = try decoder.singleValueContainer()
            if container.decodeNil() { value = .null }
            else if let flag = try? container.decode(Bool.self) { value = .bool(flag) }
            else if let number = try? container.decode(Int64.self) { value = .integer(number) }
            else if let number = try? container.decode(Decimal.self) { value = .number("\(number)") }
            else if let text = try? container.decode(String.self) { value = .string(text) }
            else if let items = try? container.decode([Node].self) { value = .array(items.map(\.value)) }
            else { value = .object(try container.decode([String: Node].self).mapValues(\.value)) }
        }
        func encode(to encoder: any Encoder) throws {
            var container = encoder.singleValueContainer()
            switch value {
            case .null: try container.encodeNil()
            case .bool(let flag): try container.encode(flag)
            case .string(let text): try container.encode(text)
            case .number(let lexeme):
                if let number = Int64(lexeme) { try container.encode(number) }
                else if let number = Decimal(string: lexeme, locale: Locale(identifier: "en_US_POSIX")) { try container.encode(number) }
                else { throw EncodingError.invalidValue(lexeme, .init(codingPath: encoder.codingPath, debugDescription: "number")) }
            case .array(let items): try container.encode(items.map(Node.init(value:)))
            case .object(let fields): try container.encode(fields.mapValues(Node.init(value:)))
            }
        }
    }
}

/// A work's `provider_usage` by stage, made as the Server makes it (2026-12-07, I-761): every finished send
/// in order through the core's `usage_add`, under the stage it is timed under and, within it, under its
/// action (2026-12-10). A cancelled send has no answer and is not counted, as on the Server; one that
/// reported no usage counts apart.
public enum ProviderUsageRecord {
    static func record(_ metrics: [ProviderAttemptMetric]) throws -> ExactJSON {
        var usage: ExactJSON = .object([:])
        for metric in metrics where metric.outcome == .completed || metric.outcome == .failed {
            let answer = try SavedPerformance.core(.object(["action": .string("usage_add"), "provider_usage": usage,
                "stage": .string(metric.stage.rawValue), "used": metric.usage?.used ?? .null,
                "cut": .bool(metric.outputLimitCut == true), "reduced": .bool(metric.thinking == "reduced"),
                "thinking_sent": metric.thinkingSent?.json ?? .null, "send_action": .string(metric.action)]))
            guard answer["provider_usage"].object != nil else { throw HostError("saved_work_invalid_response") }
            usage = answer["provider_usage"]
        }
        return usage
    }

    /// The work's total tokens in and out from its record, by the core's `usage_totals` (null when no
    /// send reported the count, 0 when nothing was sent), as the Server's row keeps them.
    public static func totals(_ usage: ExactJSON) throws -> (input: UInt64?, output: UInt64?) {
        let answer = try SavedPerformance.core(.object(["action": .string("usage_totals"), "provider_usage": usage]))
        return (answer["tokens_in"].number.flatMap(UInt64.init), answer["tokens_out"].number.flatMap(UInt64.init))
    }
}

public enum ProviderAttemptOutcome: String, Codable, Sendable { case requestSaved, completed, failed, cancelled }

/// Ordinary generation information. This type cannot contain provider bodies or secrets.
public struct ProviderAttemptMetric: Codable, Sendable, Equatable {
    public let identity: ProviderActionIdentity
    public let action: String
    public let stage: ProviderObservationStage
    public var displayStage: ProviderObservationStage {
        stage == .stage1 ? (ProviderObservationStage(action: action) ?? stage) : stage
    }
    public let requestedModelReference: String
    public var providerID: String?
    public var model: String?
    public var responseModel: String?
    public let timeoutMS: UInt64
    public var elapsedMS: UInt64?
    public var usage: ProviderUsage?
    public var httpStatus: Int?
    public var outcome: ProviderAttemptOutcome
    public var failure: String?
    public var sent: Bool
    public var diagnostic: ProviderAttemptDiagnostic?
    /// The answer was cut at the output limit, as the core read it (2026-11-27). Absent before.
    public var outputLimitCut: Bool?
    /// The core's thinking mark of this send (`reduced` on a retry after a cut). Absent when none.
    public var thinking: String?
    /// The thinking settings the core wrote into this send's body (2026-12-07, I-761). Absent before,
    /// and for a send refused before its body was made.
    public var thinkingSent: ProviderThinkingSent?
    public init(identity: ProviderActionIdentity, action: String, stage: ProviderObservationStage,
                requestedModelReference: String, providerID: String? = nil, model: String? = nil,
                responseModel: String? = nil, timeoutMS: UInt64, elapsedMS: UInt64? = nil,
                usage: ProviderUsage? = nil, httpStatus: Int? = nil, outcome: ProviderAttemptOutcome = .requestSaved,
                failure: String? = nil, sent: Bool = false, diagnostic: ProviderAttemptDiagnostic? = nil) {
        self.identity = identity; self.action = action; self.stage = stage; self.requestedModelReference = requestedModelReference
        self.providerID = providerID; self.model = model; self.responseModel = responseModel; self.timeoutMS = timeoutMS
        self.elapsedMS = elapsedMS; self.usage = usage; self.httpStatus = httpStatus; self.outcome = outcome
        self.failure = failure; self.sent = sent; self.diagnostic = diagnostic
    }
}

public struct ProviderRawObservation: Codable, Sendable, Equatable {
    public var requestBody: String?
    public var responseBody: String?
    public var requestTruncated: Bool
    public var responseTruncated: Bool
    public var responseIncomplete: Bool
    public var captureComplete: Bool
    public init(requestBody: String? = nil, responseBody: String? = nil, requestTruncated: Bool = false,
                responseTruncated: Bool = false, responseIncomplete: Bool = true, captureComplete: Bool = false) {
        self.requestBody = requestBody; self.responseBody = responseBody; self.requestTruncated = requestTruncated
        self.responseTruncated = responseTruncated; self.responseIncomplete = responseIncomplete; self.captureComplete = captureComplete
    }
}

/// Private execution storage only; callers of the ordinary metric API receive `metric`.
public struct ProviderAttemptObservation: Codable, Sendable, Equatable {
    public var metric: ProviderAttemptMetric
    public var raw: ProviderRawObservation?
    public init(metric: ProviderAttemptMetric, raw: ProviderRawObservation? = nil) { self.metric = metric; self.raw = raw }
}

public struct ProviderObservationOptions: Sendable {
    public let captureRaw: Bool
    public let maximumRawBytes: Int
    public init(captureRaw: Bool = false, maximumRawBytes: Int = ProviderObservationPolicy.maximumRawBytes) {
        self.captureRaw = captureRaw
        self.maximumRawBytes = max(1, min(maximumRawBytes, ProviderObservationPolicy.maximumRawBytes))
    }
}

/// A persistence failure must escape transport retry classification.
public enum ProviderObservationFailure: Error, Sendable, Equatable {
    case requestSaveFailed, outcomeSaveFailed, unsupportedTransport
}
public typealias ProviderObservationHandler = @Sendable (ProviderAttemptObservation) async throws -> Void

public protocol ObservedProviderTransport: ProviderTransport {
    func performObserved(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                         observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                         didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data
}

public protocol ObservedChatGPTPlanEffectTransport: ChatGPTPlanEffectTransport {
    func performPersonalPlanObserved(action: Data, models: ModelSelection, providers: [ProviderSettings],
                                    session: ChatGPTPlanSession?, argumentLimit: Int, credentials: any CredentialStore,
                                    observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                                    didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void,
                                    onDiagnostic: @escaping @Sendable (ChatGPTPlanDiagnostic) async -> Void) async throws -> Data
}

/// Only response facts cross this boundary, never request URLs or headers.
struct ProviderHTTPRead: Sendable {
    let status: Int?
    let data: Data?
    let sent: Bool
    let complete: Bool
    let truncated: Bool
}
typealias ProviderHTTPReadHandler = @Sendable (ProviderHTTPRead) -> Void

struct ProviderHTTPResponse: Sendable {
    let status: Int
    let data: Data
    var retryAfter: Double = 60
}
protocol ProviderHTTPClient: Sendable {
    func send(_ request: URLRequest, maximumBytes: Int, onBytes: @escaping @Sendable (Int) -> Void,
              onResponse: @escaping ProviderHTTPReadHandler) async throws -> ProviderHTTPResponse
}

/// Synchronous byte callbacks can arrive from a task being cancelled by its deadline.
/// The final snapshot is read only after that task has drained.
final class ProviderAttemptRecorder: @unchecked Sendable {
    private let lock = NSLock()
    private let began = ContinuousClock.now
    private let options: ProviderObservationOptions
    private let digestBodies: Bool
    private var value: ProviderAttemptObservation
    private var secrets: [String] = []
    private var received: ProviderHTTPRead?
    private var endpoint: URL?
    private var operation: ProviderAttemptDiagnosticOperation?
    /// The dialect the core reads this send's usage in (`openai_responses` for the ChatGPT plan).
    private var format: String?

    convenience init(action: Data, reference: String, options: ProviderObservationOptions) throws {
        try self.init(effect: ExactJSON(data: action), reference: reference, options: options)
    }
    init(effect: ExactJSON, reference: String, options: ProviderObservationOptions) throws {
        let tag = try effect.requiredString("tag")
        guard let stage = ProviderObservationStage(action: tag),
              let timeout = UInt64(try effect.requiredString("timeout_ms")) else {
            throw HostError("pipeline_schema_violation")
        }
        self.options = options
        // Server records only the digest and size of both bodies for an image effect:
        // a provider can echo the input image even in an error response.
        digestBodies = stage == .image || tag == "review_description_ddl" || effect["_transient_images"] != .null
        value = ProviderAttemptObservation(metric: ProviderAttemptMetric(identity: try ProviderActionIdentity(effect: effect),
            action: tag, stage: stage, requestedModelReference: reference, timeoutMS: timeout),
            raw: options.captureRaw ? ProviderRawObservation() : nil)
        value.metric.thinking = effect["thinking"].string
    }
    /// The core read this attempt's answer as cut at the output limit.
    func markOutputLimitCut() { lock.withLock { value.metric.outputLimitCut = true } }
    func prepare(body: Data, providerID: String, model: String, secrets: [String], format: String, thinkingSent: ExactJSON) {
        lock.withLock {
            self.format = format
            if thinkingSent.object != nil { value.metric.thinkingSent = ProviderThinkingSent(thinkingSent) }
            self.secrets += secrets.filter { !$0.isEmpty }
            value.metric.providerID = ProviderSecretRedactor.redact(providerID, secrets: self.secrets)
            value.metric.model = ProviderSecretRedactor.redact(model, secrets: self.secrets)
            if options.captureRaw {
                let (text, truncated) = bounded(body)
                value.raw?.requestBody = text; value.raw?.requestTruncated = truncated
            }
        }
    }
    func addSecrets(_ secrets: [String]) { lock.withLock { self.secrets += secrets.filter { !$0.isEmpty } } }
    func setEndpoint(_ endpoint: URL) { lock.withLock { self.endpoint = endpoint } }
    func setOperation(_ operation: ProviderAttemptDiagnosticOperation?) { lock.withLock { self.operation = operation } }
    func recordFailure(_ error: any Error, httpStatus: Int? = nil, httpBody: Data? = nil) {
        lock.withLock {
            value.metric.diagnostic = ProviderDiagnosticSanitizer.diagnostic(error: error, endpoint: endpoint,
                secrets: secrets, httpStatus: httpStatus, httpBody: digestBodies ? nil : httpBody, operation: operation)
        }
    }
    func receive(_ response: ProviderHTTPRead) {
        lock.withLock {
            received = response
            if let data = response.data {
                for facts in ProviderResponseFacts.reported(in: data) { reportLocked(facts) }
            }
        }
    }
    func report(_ response: ExactJSON) {
        lock.withLock { reportLocked(response) }
    }
    private func reportLocked(_ response: ExactJSON) {
        if let format, let usage = ProviderUsage.reported(in: response, format: format) { value.metric.usage = usage }
        if let model = response["model"].string, model.utf8.count <= 4_096 {
            value.metric.responseModel = ProviderSecretRedactor.redact(model, secrets: secrets)
        }
    }
    func saveRequest(_ callback: ProviderObservationHandler) async throws {
        let snapshot = lock.withLock { value }
        do { try await callback(snapshot) } catch { throw ProviderObservationFailure.requestSaveFailed }
    }
    func finish(failure: String?, cancelled: Bool = false, chatGPTDiagnostic: ChatGPTPlanDiagnostic? = nil,
                callback: ProviderObservationHandler) async throws {
        let snapshot = lock.withLock {
            let parts = began.duration(to: .now).components
            value.metric.elapsedMS = UInt64(max(0, parts.seconds * 1_000 + parts.attoseconds / 1_000_000_000_000_000))
            value.metric.failure = failure
            value.metric.outcome = cancelled ? .cancelled : (failure == nil ? .completed : .failed)
            if let chatGPTDiagnostic { value.metric.diagnostic = chatGPTAttemptDiagnostic(chatGPTDiagnostic) }
            if let received {
                value.metric.sent = received.sent; value.metric.httpStatus = received.status
                if options.captureRaw {
                    let captured = received.data.map { bounded($0, incomplete: !received.complete || received.truncated) }
                    let truncated = captured?.1 ?? false
                    value.raw?.responseBody = captured?.0
                    value.raw?.responseTruncated = truncated || received.truncated
                    value.raw?.responseIncomplete = !received.complete || cancelled
                    let requestTruncated = value.raw?.requestTruncated ?? true
                    value.raw?.captureComplete = failure == nil && !cancelled && received.complete && !received.truncated
                        && !truncated && !requestTruncated
                }
            }
            return value
        }
        do { try await callback(snapshot) } catch { throw ProviderObservationFailure.outcomeSaveFailed }
    }

    /// Called while holding the recorder lock, with the credential set from this attempt.
    private func chatGPTAttemptDiagnostic(_ diagnostic: ChatGPTPlanDiagnostic) -> ProviderAttemptDiagnostic {
        func identifier(_ value: String?) -> String? {
            ChatGPTPlanDiagnostic.safe(value).map { ProviderSecretRedactor.redact($0, secrets: secrets) }
        }
        let status = diagnostic.status.flatMap { (100...599).contains($0) ? $0 : nil }
        return ProviderAttemptDiagnostic(
            kind: (status ?? 0) >= 400 ? .http : .host, reason: "The ChatGPT request could not be completed.",
            hostCode: identifier(diagnostic.code), httpStatus: status, providerCode: identifier(diagnostic.reportedCode),
            providerParameter: identifier(diagnostic.parameter), operation: .generation,
            requestID: identifier(diagnostic.requestID), eventCount: diagnostic.eventCount, lastEvent: identifier(diagnostic.lastEvent),
            toolShapes: diagnostic.toolShapes?.map {
                .init(type: identifier($0.type), name: identifier($0.name), namespace: identifier($0.namespace))
            }, streamedCalls: diagnostic.streamedCalls, finalizedCalls: diagnostic.finalizedCalls)
    }
    private func bounded(_ data: Data, incomplete: Bool = false) -> (String, Bool) {
        let recorded: Data
        if digestBodies {
            let sha = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
            let record: ExactJSON = .object(["capture": .string("digest_only"), "sha256": .string(sha),
                                             "byte_len": .integer(data.count)])
            recorded = record.data
        } else {
            // Mask before slicing: a credential crossing the byte limit must not leak a prefix.
            recorded = Data(ProviderSecretRedactor.redact(String(decoding: data, as: UTF8.self),
                                                          secrets: secrets, incomplete: incomplete).utf8)
        }
        var end = min(recorded.count, options.maximumRawBytes)
        if end < recorded.count {
            while end > 0 && (recorded[end] & 0xc0) == 0x80 { end -= 1 }
        }
        return (String(decoding: recorded.prefix(end), as: UTF8.self), recorded.count > options.maximumRawBytes)
    }
}

enum ProviderSecretRedactor {
    static func redact(_ text: String, secrets: [String], incomplete: Bool = false) -> String {
        let secrets = Array(Set(secrets.filter { !$0.isEmpty })).sorted { $0.count > $1.count }
        guard !secrets.isEmpty else { return text }
        func mask(_ value: String) -> String {
            secrets.reduce(value) { $0.replacingOccurrences(of: $1, with: "[redacted]") }
        }
        // Decode individual JSON strings to catch escaped quotes, backslashes and Unicode
        // escapes without re-encoding the surrounding JSON or SSE frames.
        let bytes = Array(text.utf8)
        var output = Data(), index = 0
        while index < bytes.count {
            guard bytes[index] == 34 else { output.append(bytes[index]); index += 1; continue }
            let start = index; index += 1
            var escaped = false
            while index < bytes.count {
                let byte = bytes[index]; index += 1
                if escaped { escaped = false }
                else if byte == 92 { escaped = true }
                else if byte == 34 { break }
            }
            let token = Data(bytes[start..<index])
            if let decoded = try? JSONDecoder().decode(String.self, from: token), mask(decoded) != decoded {
                output.append(ExactJSON.string(mask(decoded)).data)
            } else { output.append(token) }
        }
        var result = mask(String(decoding: output, as: UTF8.self))
        if incomplete {
            // A failed read can end inside a literal or JSON-escaped credential.
            for secret in secrets {
                let escaped = String(ExactJSON.string(secret).text.dropFirst().dropLast())
                let unicode = secret.utf16.map { String(format: "\\u%04x", $0) }.joined()
                for variant in Set([secret, escaped, escaped.replacingOccurrences(of: "/", with: "\\/"), unicode, unicode.uppercased().replacingOccurrences(of: "\\U", with: "\\u")]) {
                    result = maskPartialTail(result, pattern: Array(variant.utf8))
                }
            }
        }
        return result
    }
    private static func maskPartialTail(_ text: String, pattern: [UInt8]) -> String {
        guard pattern.count > 1 else { return text }
        // Linear prefix matching keeps the maximum-size OAuth token bounded too.
        var prefix = [Int](repeating: 0, count: pattern.count)
        for index in 1..<pattern.count {
            var matched = prefix[index - 1]
            while matched > 0 && pattern[index] != pattern[matched] { matched = prefix[matched - 1] }
            if pattern[index] == pattern[matched] { matched += 1 }
            prefix[index] = matched
        }
        let bytes = Array(text.utf8)
        var matched = 0
        for byte in bytes.suffix(pattern.count - 1) {
            while matched > 0 && byte != pattern[matched] { matched = prefix[matched - 1] }
            if byte == pattern[matched] { matched += 1 }
        }
        guard matched > 0 else { return text }
        return String(decoding: bytes.dropLast(matched), as: UTF8.self) + "[redacted]"
    }
}

private enum ProviderResponseFacts {
    static func reported(in data: Data) -> [ExactJSON] {
        if let value = try? ExactJSON(data: data), value.object != nil { return [value] }
        // Read metadata only from complete SSE frames, never from partial tool arguments.
        let text = String(decoding: data, as: UTF8.self).replacingOccurrences(of: "\r\n", with: "\n")
        let frames = text.components(separatedBy: "\n\n").dropLast()
        return frames.compactMap { frame in
            let payload = frame.components(separatedBy: "\n").filter { $0.hasPrefix("data:") }
                .map { String($0.dropFirst(5)).trimmingCharacters(in: .whitespaces) }.joined(separator: "\n")
            guard let event = try? ExactJSON(data: Data(payload.utf8)),
                  ["response.completed", "response.failed", "response.incomplete"].contains(event["type"].string ?? ""),
                  event["response"].object != nil else { return nil }
            return event["response"]
        }
    }
}
