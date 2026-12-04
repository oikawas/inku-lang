import Foundation
@testable import InkuHost

enum AuxiliaryWire {
    static func request(prompt: AuxiliaryPrompt, provider: ProviderSettings, model: String, key: String?) throws -> URLRequest {
        var request = try ProviderWire.prepareText(prompt: prompt, provider: provider, model: model, key: key).request
        request.timeoutInterval = prompt.timeoutSeconds
        return request
    }
    static func responseText(_ data: Data, kind: ProviderKind, purpose: AuxiliaryPrompt.Purpose = .vision) throws -> String {
        try ProviderWire.answer(ProviderWire.readResponse(data, format: ProviderWire.format(kind), text: true))
    }
}
