import Foundation

/// What the iPhone draws with: the words of the drawing field, or the photo of the camera.
enum PhoneDrawPurpose: String, Sendable {
    /// `describe` stage 1 of the drawing defaults.
    case describe
    /// `image` vision of the drawing defaults.
    case camera
}

/// The iPhone's "描く準備" (author 2026-11-28: "ユーザーがトラブルシュートする気になる遷移、ガイドを考えて"). Instead of one
/// line naming no model and opening the whole connection settings, it names the model the iPhone draws with, shows each
/// step that model needs as done or not, and offers the nearest way to draw: a model the iPhone can draw with now.
struct PhoneDrawGuide: Equatable, Sendable {
    struct Step: Equatable, Sendable {
        enum Kind: Equatable, Sendable {
            /// A model is chosen for this purpose.
            case chosen
            /// The model's connection is registered.
            case connection
            /// The connection's API key is in the Keychain.
            case key
            /// ChatGPT is signed in.
            case signIn
            /// The model is offered, enabled and (for ChatGPT) published for this purpose.
            case model
        }
        let kind: Kind
        let done: Bool
    }

    /// The facts the steps are read from (`AppModel.phoneDrawGuide(purpose:)`).
    struct Facts: Equatable, Sendable {
        var reference = ""
        var modelName = ""
        var providerID: String?
        var providerName = ""
        var providerRegistered = false
        var requiresKey = false
        var keyConfigured = false
        var chatGPT = false
        var signedIn = false
        var modelAvailable = false
        var readinessState: String?
    }

    /// A model this iPhone can draw with now, and whether choosing it also publishes it to the ChatGPT connection.
    struct Shortcut: Equatable, Sendable {
        let reference: String
        let modelName: String
        let publishes: Bool
        /// The saved catalog is empty: fetch it again first, then pick the model.
        var fetchesCatalog = false
    }

    let purpose: PhoneDrawPurpose
    let facts: Facts
    let steps: [Step]
    /// Only while the chosen model cannot draw; never the model already chosen.
    let shortcut: Shortcut?

    init(purpose: PhoneDrawPurpose, facts: Facts, shortcut: Shortcut?) {
        self.purpose = purpose
        self.facts = facts
        var steps = [Step(kind: .chosen, done: !facts.reference.isEmpty)]
        if !facts.reference.isEmpty {
            steps.append(Step(kind: .connection, done: facts.providerRegistered))
            if facts.providerRegistered {
                if facts.chatGPT { steps.append(Step(kind: .signIn, done: facts.signedIn)) }
                else if facts.requiresKey { steps.append(Step(kind: .key, done: facts.keyConfigured)) }
                steps.append(Step(kind: .model, done: facts.modelAvailable))
            }
        }
        if let state = facts.readinessState {
            let problem: Step.Kind?
            switch state {
            case "ready": problem = nil
            case "chatgpt_unavailable": problem = .signIn
            case "api_key_missing": problem = .key
            case "no_models" where facts.reference.isEmpty: problem = .chosen
            case "not_offered" where facts.reference.isEmpty: problem = .chosen
            case "not_offered" where !facts.providerRegistered: problem = .connection
            default: problem = .model
            }
            if let problem, !steps.contains(where: { $0.kind == problem }) { steps.append(Step(kind: problem, done: false)) }
            steps = steps.map { Step(kind: $0.kind, done: $0.kind != problem) }
        }
        self.steps = steps
        let ready = steps.allSatisfy(\.done)
        // The chosen model itself is a shortcut only when publishing it is what it lacks.
        let sameAsChosen = shortcut?.reference == facts.reference && shortcut?.publishes != true
        self.shortcut = ready || sameAsChosen ? nil : shortcut
    }

    var ready: Bool { steps.allSatisfy(\.done) }
    /// The first step not done: the one the drawing field names.
    var problem: Step? { steps.first { !$0.done } }
}
