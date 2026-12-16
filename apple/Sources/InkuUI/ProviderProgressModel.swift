import Foundation
import InkuHost

/// Presentation facts from one provider stage. Usage stays absent until a host reports it.
public struct ProviderProgressSnapshot: Sendable, Equatable {
    public enum Outcome: Sendable, Equatable { case running, succeeded, failed, cancelled, awaitingReview }
    public enum Stage: Sendable, Equatable {
        case sketch, catalog, interpretation, composition, laws, colors, placement, completion, imageCatalog, imageWriting, imageReview, descriptionReading, descriptionComposition, descriptionWriting, descriptionReview
        init?(action: String) {
            switch action {
            case "read_description": self = .descriptionReading
            case "compose_description": self = .descriptionComposition
            case "write_description_ddl": self = .descriptionWriting
            case "review_description_ddl": self = .descriptionReview
            case "generate_sketch": self = .sketch
            case "select_description_catalog": self = .catalog
            case "generate_normalized_ddl": self = .interpretation
            case "read_composition": self = .composition
            case "choose_laws": self = .laws
            case "place_words": self = .placement
            case "choose_colors": self = .colors
            case "complete_visible_ddl_holes": self = .completion
            case "select_image_catalog": self = .imageCatalog
            case "write_image_ddl": self = .imageWriting
            case "review_image_ddl": self = .imageReview
            default: return nil
            }
        }
        var titleKey: String {
            switch self {
            case .descriptionReading: "読んでいます"
            case .descriptionComposition: "構図と法則を決めています"
            case .descriptionWriting: "書いています"
            case .descriptionReview: "見て直しています"
            case .sketch: "写生"
            case .catalog: "色カタログの選択"
            case .interpretation: "解釈"
            case .composition: "構図の読み"
            case .laws: "法則の選択"
            case .placement: "置き手"
            case .colors: "配色の選択"
            case .completion: "指示書の補完"
            case .imageCatalog: "画像から色カタログを選んでいます…"
            case .imageWriting: "画像から指示書を書いています…"
            case .imageReview: "画像と描いた画を見比べています…"
            }
        }
    }
    public let executionID: String
    public let action: String
    public let stage: Stage?
    public let attempt: Int
    public let maxAttempts: Int
    public let modelReference: String?
    public let comparison: Bool
    public let stageBeganAt: Date
    public let attemptBeganAt: Date
    public let deadline: Date
    public private(set) var attemptEndedAt: Date?
    public private(set) var stageEndedAt: Date?
    public private(set) var outcome: Outcome = .running
    public private(set) var awaitingReply = true
    /// A completion proposal the check refused is being asked for again with its reasons (core `asked_again`).
    public private(set) var askedAgain = false
    public private(set) var receivedBytes: Int?
    public private(set) var tokensIn: UInt64?
    public private(set) var tokensOut: UInt64?
    public private(set) var providerElapsedMS: UInt64?
    public private(set) var actionIdentity: ProviderActionIdentity?

    public var stageTitleKey: String { stage?.titleKey ?? "モデルの応答" }
    @MainActor func displayTitle(_ display: DisplaySettings) -> String {
        switch stage {
        case .descriptionReading: return display.webCopy("readDrawReading", "記述を読んでいます…")
        case .descriptionComposition: return display.webCopy(askedAgain ? "readDrawRecomposing" : "readDrawComposing", askedAgain ? "構図と法則を決め直しています…" : "構図と法則を決めています…")
        case .descriptionWriting: return display.webCopy(askedAgain ? "readDrawRevising" : "readDrawWriting", askedAgain ? "指示書を直しています…" : "指示書を書いています…")
        case .descriptionReview: return display.webCopy(askedAgain ? "readDrawRevising" : "readDrawReviewing", askedAgain ? "指示書を直しています…" : "描いた画を見て直しています…")
        default: return display.localized(stageTitleKey)
        }
    }
    public var clockRunning: Bool { outcome == .running && stageEndedAt == nil }
    public func stageElapsed(at date: Date) -> TimeInterval {
        max(0, (stageEndedAt ?? date).timeIntervalSince(stageBeganAt))
    }
    public func attemptElapsed(at date: Date) -> TimeInterval {
        max(0, (attemptEndedAt ?? date).timeIntervalSince(attemptBeganAt))
    }

    public static func start(executionID: String, report: Data, beganAt: Date, deadline: Date,
                      models: ModelSelection?, comparison: Bool, previous: Self?) -> Self? {
        guard let report = try? ExactJSON(data: report), let action = report["provider_attempt"]["action"].string,
              let attempt = report["provider_attempt"]["attempt"].number.flatMap(Int.init), attempt > 0,
              let maximum = report["provider_attempt"]["max_attempts"].number.flatMap(Int.init), maximum >= attempt else { return nil }
        let sameStage = previous?.executionID == executionID && previous?.action == action
        if sameStage, let previous,
           beganAt < previous.attemptBeganAt || (attempt == previous.attempt && previous.outcome != .running) { return nil }
        let stage = Stage(action: action)
        let reference: String?
        switch stage {
        case .some(.completion): reference = models?.stage2Model
        case .some(.placement), .some(.sketch), .some(.catalog), .some(.interpretation), .some(.composition), .some(.laws), .some(.colors), .some(.imageCatalog), .some(.imageWriting), .some(.imageReview), .some(.descriptionReading), .some(.descriptionComposition), .some(.descriptionWriting), .some(.descriptionReview):
            reference = models?.stage1Model
        case .none: reference = nil
        }
        var snapshot = Self(executionID: executionID, action: action, stage: stage, attempt: attempt, maxAttempts: maximum,
            modelReference: reference.flatMap { $0.isEmpty ? nil : $0 }, comparison: comparison,
            stageBeganAt: sameStage ? previous!.stageBeganAt : beganAt, attemptBeganAt: beganAt, deadline: deadline)
        snapshot.askedAgain = report["provider_attempt"]["asked_again"].bool == true
        return snapshot
    }

    mutating func receive(bytes: Int) {
        guard outcome == .running, awaitingReply, bytes >= 0 else { return }
        receivedBytes = bytes
    }
    mutating func receive(metric: ProviderAttemptMetric) {
        guard outcome == .running, metric.action == action, Int(metric.identity.attempt) == attempt,
              actionIdentity == nil || actionIdentity == metric.identity else { return }
        actionIdentity = metric.identity
        tokensIn = metric.usage?.inputTokens
        tokensOut = metric.usage?.outputTokens
        providerElapsedMS = metric.elapsedMS
    }
    mutating func changed(phase: String, at date: Date) {
        guard outcome == .running else { return }
        awaitingReply = false
        if attemptEndedAt == nil { attemptEndedAt = date }
        if phase != "awaiting_llm", stageEndedAt == nil { stageEndedAt = date }
        switch phase {
        case "completed": finish(.succeeded, at: date)
        case "failed": finish(.failed, at: date)
        case "cancelled": finish(.cancelled, at: date)
        case "needs_user_edit", "awaiting_patch_approval": finish(.awaitingReview, at: date)
        default: break
        }
    }
    mutating func finish(_ outcome: Outcome, at date: Date) {
        self.outcome = outcome; awaitingReply = false
        if attemptEndedAt == nil { attemptEndedAt = date }
        if stageEndedAt == nil { stageEndedAt = date }
    }
}
