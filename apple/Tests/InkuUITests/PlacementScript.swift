import Foundation
@testable import InkuHost

actor PlacementScript: ObservedProviderTransport {
    enum Stop { case before, after, rejected }
    let stop: Stop?
    init(stop: Stop? = nil) { self.stop = stop }
    private(set) var actions: [String] = []
    private(set) var modelReferences: [String] = []
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        throw HostError("unobserved_send")
    }
    func performObserved(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                         observation: ProviderObservationOptions, willSend: @escaping ProviderObservationHandler,
                         didFinish: @escaping ProviderObservationHandler, onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let a = try ExactJSON(data: action)
        let prompt = a["payload"]["prompt"]
        guard a["tag"].string == "place_words", prompt["prompt_id"].string == "inku.placement-prompt.v1",
              let body = prompt["message"].string, let message = try? ExactJSON(data: Data(body.utf8)),
              let words = message["targets"].array?.first?["words"].string,
              message["description"] == .null, a["_transient_images"] == .null else { throw HostError("unexpected_effect") }
        let recorder = try ProviderAttemptRecorder(action: action, reference: models.stage1Model, options: observation)
        if stop == .before { throw CancellationError() }
        try await recorder.saveRequest(willSend)
        actions.append(words)
        modelReferences.append(models.stage1Model)
        if stop == .after { throw CancellationError() }
        let response: String
        if stop == .rejected { response = #"{"placements":[]}"# }
        else if ["the top left", "the bottom right"].contains(words) {
            response = #"{"placements":[{"id":1,"kind":"range","numbers":[0,0.3,0,0.3],"refs":[]}]}"#
        } else { response = #"{"placements":[{"id":1,"kind":"point","numbers":[0.25,0.3],"refs":[]}]}"# }
        try await recorder.finish(failure: nil, callback: didFinish)
        return ExactJSON.object(["identity": a["identity"], "tag": .string("words_placed"),
                                 "elapsed_ms": .string("1"), "response": .string(response)]).data
    }
}

actor PlacementStages: ProviderTransport {
    var calls = [String]()
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let a = try ExactJSON(data: action)
        let tag = try a.requiredString("tag")
        calls.append(tag)
        let response: String
        let result: String
        switch tag {
        case "generate_normalized_ddl":
            result = "normalized_ddl_generated"
            response = #"""
            {"ground":"paper","background":"white","plugins":[],"layers":[
            {"action":"fill","shape":"square","count":1,"color":"gray","size":{"kind":"side","side":0.36},"tool":"pen","handling":"dense","surface":"flat","bleeding":"unspecified","continuity":"unspecified","motion_amplitude":"unspecified","motion_quality":"unspecified","proportion":"unspecified","thinness":"unspecified"},
            {"action":"place","shape":"circle","count":1,"color":"red","size":{"kind":"diameter","diameter":0.12},"tool":"pen","handling":"dense","surface":"flat","bleeding":"unspecified","continuity":"unspecified","motion_amplitude":"unspecified","motion_quality":"unspecified","proportion":"unspecified","thinness":"unspecified"},
            {"action":"scatter","shape":"point","count":12,"color":"black","size":{"kind":"diameter","diameter":0.09},"tool":"pen","handling":"dense","surface":"empty","bleeding":"unspecified","continuity":"unspecified","motion_amplitude":"unspecified","motion_quality":"unspecified","proportion":"unspecified","thinness":"unspecified","place":{"kind":"range","words":"bottom","numbers":["0","1","2/3","1"]}}]}
            """#
        case "read_composition":
            result = "composition_read"
            response = #"""
            {"thesis":"a lone circle above a floor of dots","roles":["field","focal","scattered"],
             "relations":[{"type":"above","layers":[1,2],"side":"unspecified","toward":"unspecified"}],
             "tension":{"motion":"still","focus":"unspecified","vertical":"unspecified","balance":"unspecified","symmetry":"unspecified","void":"unspecified"},
             "stated_places":[{"layer":2,"words":"at the bottom","place":"bottom"}]}
            """#
        default: throw HostError("unexpected_effect")
        }
        return ExactJSON.object(["tag": .string(result), "identity": a["identity"], "response": .string(response), "elapsed_ms": .string("1")]).data
    }
}
