import Foundation
import InkuCore

struct PreparedProviderRequest: Sendable {
    let request: URLRequest
    let format: String
    let outputBudget: ExactJSON
    let countTokens: URLRequest?
    /// The thinking settings the core wrote into the body (`thinking_sent`, I-757), for the send's record.
    let thinkingSent: ExactJSON
}

/// The core owns wire rules; the host attaches credentials and sends its unchanged bytes.
public enum ProviderWire {
    public static let responseName = "submit_pipeline_response"

    public static func evaluate(_ input: Data) throws -> ExactJSON {
        let value = try ExactJSON(data: InkuCore.providerWire(input))
        guard value["schema"].string == "inku.provider-wire.v1" else { throw HostError("pipeline_schema_violation") }
        return value
    }

    static func classifyAttemptFailure(_ event: ExactJSON) throws -> String? {
        let result = try evaluate(ExactJSON.object(["action": .string("classify_attempt_failure"), "event": event]).data)
        if result["outcome"].string == "cancelled" { return nil }
        guard result["outcome"].string == "failure", let failure = result["failure"].string else {
            throw HostError("pipeline_schema_violation")
        }
        return failure
    }

    public static func effectInfo(tag: String, promptID: String? = nil) -> ExactJSON? {
        var input: ExactJSON = .object(["action": .string("effect_info"), "tag": .string(tag)])
        if let promptID { input["prompt_id"] = .string(promptID) }
        guard let answer = try? evaluate(input.data), answer["outcome"].string == "ok" else { return nil }
        return answer
    }

    static func modelReference(tag: String, models: ModelSelection) -> String {
        effectInfo(tag: tag)?["stage"].string == "stage2" ? models.stage2Model : models.stage1Model
    }

    static let providerEffectTags: Set<String> = {
        guard let answer = try? evaluate(ExactJSON.object(["action": .string("effect_list")]).data) else { return [] }
        return Set((answer["effects"].array ?? []).filter { $0["kind"].string == "provider" }.compactMap { $0["tag"].string })
    }()

    /// The core's answer class of a pipeline effect (`stage1`, `stage2` or
    /// `written_ddl`) and its `max_tokens` (2026-11-27; each host chose the
    /// number itself before, and the copies drifted).
    public static func answerBudget(tag: String) throws -> (budgetClass: String, maxTokens: Int) {
        let answer = try evaluate(Data(ExactJSON.object(["action": .string("answer_budget"), "tag": .string(tag)]).text.utf8))
        guard answer["outcome"].string == "ok", let budgetClass = answer["class"].string,
              let tokens = answer["max_tokens"].number.flatMap(Int.init), tokens > 0 else {
            throw HostError("pipeline_schema_violation")
        }
        return (budgetClass, tokens)
    }

    static func connection(_ provider: ProviderSettings) -> ExactJSON {
        .object(["id": .string(provider.id), "kind": .string(provider.kind.rawValue),
            "api_profile": .string(provider.apiProfile ?? ""), "base_url": .string(provider.baseURL.absoluteString)])
    }

    static func prepare(action: Data, provider: ProviderSettings, model: String, maxTokens: Int, key: String?) throws -> PreparedProviderRequest {
        try prepare(parsed: ParsedProviderAction(action), provider: provider, model: model, maxTokens: maxTokens, key: key)
    }

    static func prepare(parsed: ParsedProviderAction, provider: ProviderSettings, model: String, maxTokens: Int, key: String?) throws -> PreparedProviderRequest {
        let action = parsed.bytes
        try provider.validate()
        guard provider.kind != .chatGPTPlan else { throw HostError("chatgpt_session_pin_required") }
        guard !model.isEmpty, maxTokens > 0 else { throw HostError("provider_selection_required") }
        let payload = try ExactJSON.rawMemberValidated("payload", in: action)
        let prompt = try ExactJSON.rawMemberValidated("prompt", in: payload)
        let envelope: ExactJSON = .object(["action": .string("pipeline_request"), "connection": connection(provider),
            "model": .string(model), "max_tokens": .integer(maxTokens)])
        // Passing the original prompt preserves variant member order as well as propertyOrdering.
        let transient = parsed.effect["_transient_images"]
        let images = transient.array == nil ? "" : ",\"images\":" + transient.text
        // The action's thinking mark as the core set it (`reduced` on a retry after
        // an answer cut at the output limit, 2026-11-27), relayed unread.
        let mark = parsed.effect["thinking"]
        let thinking = mark.string == nil ? "" : ",\"thinking\":" + mark.text
        let input = Data((String(envelope.text.dropLast()) + ",\"prompt\":" + String(decoding: prompt, as: UTF8.self) + images + thinking + "}").utf8)
        return try prepared(evaluate(input), provider: provider, key: key)
    }

    static func prepareText(prompt: AuxiliaryPrompt, provider: ProviderSettings, model: String, key: String?) throws -> PreparedProviderRequest {
        try provider.validate()
        guard provider.kind != .chatGPTPlan else { throw HostError("chatgpt_operation_not_supported") }
        guard !model.isEmpty, prompt.maximumTokens > 0, prompt.temperature.isFinite,
              prompt.timeoutSeconds > 0, prompt.timeoutSeconds.isFinite else { throw HostError("invalid_auxiliary_request") }
        let input: ExactJSON = .object(["action": .string("text_request_with_count"), "connection": connection(provider),
            "model": .string(model), "system": .string(prompt.system), "text": .string(prompt.message),
            "images": .array(prompt.images.map(ExactJSON.string)),
            "temperature": try ExactJSON(data: JSONEncoder().encode(prompt.temperature)),
            "max_tokens": .integer(prompt.maximumTokens)])
        return try prepared(evaluate(input.data), provider: provider, key: key)
    }

    private static func prepared(_ result: ExactJSON, provider: ProviderSettings, key: String?) throws -> PreparedProviderRequest {
        guard result["outcome"].string == "ok" else { throw HostError(result["reason"].string ?? "provider_rejected") }
        if provider.requiresAPIKey && (key ?? "").isEmpty { throw HostError("credentials_unavailable") }
        var headers = try JSONDecoder().decode([String: String].self, from: result["headers"].data)
        let auth = try result.requiredObject("auth")
        headers[try auth.requiredString("header")] = try auth.requiredString("prefix") +
            ((key ?? "").isEmpty ? auth.requiredString("missing") : key!)
        func request(_ value: ExactJSON) throws -> URLRequest {
            guard let url = URL(string: try value.requiredString("url")) else { throw HostError("provider_base_url_invalid") }
            var request = URLRequest(url: url)
            request.httpMethod = "POST"; request.allHTTPHeaderFields = headers
            request.httpBody = Data(try value.requiredString("body").utf8)
            return request
        }
        return PreparedProviderRequest(request: try request(result), format: try result.requiredString("format"),
            outputBudget: result["output_budget"], countTokens: result["count_tokens"] == .null ? nil : try request(result["count_tokens"]),
            thinkingSent: result["thinking_sent"])
    }

    public static func request(action: Data, provider: ProviderSettings, model: String, maxTokens: Int, key: String?) throws -> URLRequest {
        try prepare(action: action, provider: provider, model: model, maxTokens: maxTokens, key: key).request
    }

    static func readResponse(_ data: Data, format: String, status: Int = 200, text: Bool = false, includeUsage: Bool = false) throws -> ExactJSON {
        let action = text ? (includeUsage ? "text_response_with_usage" : "text_response") : "pipeline_response"
        return try evaluate(ExactJSON.object(["action": .string(action),
            "format": .string(format), "status": .integer(status), "body": .string(String(decoding: data, as: UTF8.self))]).data)
    }

    static func answer(_ result: ExactJSON) throws -> String {
        guard result["outcome"].string == "answer" else {
            throw HostError(result["outcome"].string == "http_error" ? result["failure"].string ?? "provider_rejected" : "malformed_payload")
        }
        return try result.requiredString("text")
    }

    public static func responseText(_ data: Data, format: String) throws -> String {
        try answer(readResponse(data, format: format))
    }

    public static func responseText(_ data: Data, kind: ProviderKind) throws -> String {
        try responseText(data, format: format(kind))
    }

    static func format(_ kind: ProviderKind) throws -> String {
        switch kind {
        case .openAICompatible: "openai_chat"
        case .anthropic: "anthropic"
        case .gemini: "gemini"
        case .chatGPTPlan: throw HostError("chatgpt_operation_not_supported")
        }
    }
}
