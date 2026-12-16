import Foundation

public enum SaijikiEdition {
    public static let current = "inku.saijiki.v5"
}
import InkuPersistence
import InkuCore

public struct HostError: Error, LocalizedError, Sendable, Equatable {
    public let code: String
    public let svgLimitMiB: Int?
    public internal(set) var workIDBeforeCompletion: String?
    public var savedBeforeCompletion: Bool { workIDBeforeCompletion != nil }
    /// The core's refusal as `code/reason` when the host could only report a generic code. Not part of equality.
    public let detail: String?
    public init(_ code: String, svgLimitMiB: Int? = nil, detail: String? = nil) { self.code = code; self.svgLimitMiB = svgLimitMiB; self.detail = detail }
    public static func == (lhs: HostError, rhs: HostError) -> Bool { lhs.code == rhs.code && lhs.svgLimitMiB == rhs.svgLimitMiB }
    public var errorDescription: String? {
        if code == "saijiki_migration_required" {
            return "この作品は旧い歳時記の語で保存されていて、移行が済むまで開けません。"
        }
        return code
    }
}

public enum SketchRequest: Codable, Sendable {
    case off, on, supplied(String)
    var json: ExactJSON {
        switch self {
        case .off: .object(["mode": .string("off")])
        case .on: .object(["mode": .string("on")])
        case .supplied(let text): .object(["mode": .string("supplied"), "text": .string(text)])
        }
    }
}

public enum GenerationAuthoring: Codable, Sendable {
    case directDDL(String)
    case description(String, autoCatalog: Bool, sketch: SketchRequest = .off)
    case image(input: Data, autoCatalog: Bool)
    var json: ExactJSON {
        switch self {
        case .directDDL(let source): .object(["tag": .string("direct_ddl"), "source": .string(source)])
        case .description(let text, let auto, let sketch):
            .object(["tag": .string("description"), "description": .string(text), "auto_catalog": .bool(auto), "sketch": sketch.json])
        case .image(let input, let auto):
            .object(["tag": .string("image"), "image": (try? ExactJSON(data: input)) ?? .null, "auto_catalog": .bool(auto)])
        }
    }
    public var isDirect: Bool { if case .directDDL = self { true } else { false } }
}

public struct ModelSelection: Codable, Sendable, Equatable {
    public var stage1Model: String
    public var stage2Model: String
    public var stage1MaxTokens: Int
    public var holeMaxTokens: Int
    /// "Show thinking" (`includeThinking`) is gone (the author, 2026-11-28, with Web, Server, CLI and Android). A saved
    /// selection that still carries it decodes as before; the key is ignored.
    public init(stage1Model: String = "", stage2Model: String = "",
                stage1MaxTokens: Int = Int(PipelineDefaults.value["answer_tokens"]["stage1_max_tokens"].number!)!,
                holeMaxTokens: Int = Int(PipelineDefaults.value["answer_tokens"]["max_tokens"].number!)!) {
        self.stage1Model = stage1Model; self.stage2Model = stage2Model
        self.stage1MaxTokens = stage1MaxTokens; self.holeMaxTokens = holeMaxTokens
    }

    /// Current Server: Stage 1 wins for a description; a DDL-only entry names Stage 2.
    /// This applies to a new execution, never to a historical execution snapshot.
    public func normalizedForNewWork(stage2Only: Bool = false) -> Self {
        var result = self
        let model = stage2Only ? (stage2Model.isEmpty ? stage1Model : stage2Model)
            : (stage1Model.isEmpty ? stage2Model : stage1Model)
        result.stage1Model = model; result.stage2Model = model
        return result
    }
}

public struct GenerationProvenance: Codable, Sendable {
    public var ddlVersion: String?
    public var ddlEngineVersion: String?
    public var build: String?
    public var referenceBuild: String?
    public var uiLanguage: String?
    public var batchRunID: String?
    public var batchLineNumber: Int?
    public var displayLabel: String?
    public init(ddlVersion: String? = nil, ddlEngineVersion: String? = nil, build: String? = nil,
                referenceBuild: String? = nil, uiLanguage: String? = nil, batchRunID: String? = nil,
                batchLineNumber: Int? = nil, displayLabel: String? = nil) {
        self.ddlVersion = ddlVersion; self.ddlEngineVersion = ddlEngineVersion
        self.build = build; self.referenceBuild = referenceBuild; self.uiLanguage = uiLanguage
        self.batchRunID = batchRunID; self.batchLineNumber = batchLineNumber
        self.displayLabel = displayLabel
    }
}

public struct PluginDiagnosticName: Codable, Sendable {
    public var name: String
    public var qualifiedName: String
    public var enabled: Bool

    enum CodingKeys: String, CodingKey { case name, qualifiedName = "qualified_name", enabled }
    public init(name: String, qualifiedName: String, enabled: Bool) {
        self.name = name; self.qualifiedName = qualifiedName; self.enabled = enabled
    }
    var json: ExactJSON {
        .object(["name": .string(name), "qualified_name": .string(qualifiedName), "enabled": .bool(enabled)])
    }
}

public struct GenerationRequest: Codable, Sendable {
    public var authoring: GenerationAuthoring
    /// Absent for the original stages route and older saved executions.
    public var drawRoute: String?
    public var descriptionComposition: Bool?
    /// The process words (P9, 2026-12-06): the tab's default for a new work, the parent's record for a child.
    /// Read only with `read_and_draw`; nil is off. Bootstrap puts it in the manifest; the host records it.
    public var kotei: Bool?
    /// Server `composition_form`: one of `CompositionForm.all`, only with `read_and_draw` and composition on (the
    /// composition-form refinement). Sent as `authoring.composition.form`; a saved child does not inherit it.
    public var descriptionCompositionForm: String?
    public var descriptionCompositionMainLaw: String?
    public var descriptionCompositionThesis: String?
    public var compositionThesisSource: String?
    public var compositionThesisPromptDigest: String?
    /// Core metadata inputs, checked again against the actual candidate at adoption.
    public var compositionRuleSettings: Data?
    /// A local-only preview must never begin a provider effect, even if its DDL needs completion.
    public var noProviderEffects: Bool?
    public var descriptionReview: Bool?
    public var catalogMode: String?
    /// Only a new description or text-batch input records the four draw options.
    public var recordsDrawOptions: Bool?
    public var configuration: Data
    public var renderOptions: Data
    public var clipPolicy: Data
    public var models: ModelSelection
    public var providers: [ProviderSettings]
    public var renderColorMaps: [String: Data]
    public var description: String
    public var parentWorkID: String?
    public var derivationKind: String
    public var derivationMetadata: Data?
    public var interpretationSeed: String?
    public var saveHistory: Bool
    public var historyVisibility: String
    public var retainedDocument: Data?
    public var retainedAuthority: Data?
    public var chatGPTSession: ChatGPTPlanSession?
    /// Independent developer opt-in. Missing and false preserve ordinary requests.
    public var captureProviderIO: Bool?
    public var disabledPluginNames: [String]?
    public var enabledPluginNames: [String]?
    public var pluginNames: [PluginDiagnosticName]?
    public var provenance: GenerationProvenance?
    public var imageProvenance: String?
    public var inheritedImageDDL: Data?
    /// The parent work's completion range record (`inku.completion-ranges.v1`), carried into a child drawn from it.
    public var completionRanges: Data?
    public var placementRecord: Data? = nil
    public var migrationPlacement: Data? = nil
    /// The parent work's laws records (`laws_layers`, `laws_basis`), carried into a child drawn from it.
    public var lawsRecords: Data?
    /// Only a parentless direct DDL asks core to record the paper it is authored for.
    public var reposition: [Int]?
    public var allowPlacement: Bool?
    public var declareCanvas: Bool?
    /// The author's "title new works automatically" setting. Only a new description that is saved asks the core to
    /// name it first (Web `current-work.ts`); a refinement takes its parent's title instead.
    public var autoTitle: Bool?
    /// Server `pipeline_api.py:680`: a description, no parent, kept in history, and the setting on. The core omits a false.
    public var asksForAutoTitle: Bool {
        if case .description = authoring, autoTitle == true, parentWorkID == nil, saveHistory { return true }
        return false
    }
    public init(authoring: GenerationAuthoring, configuration: Data, renderOptions: Data, clipPolicy: Data,
                models: ModelSelection = .init(), providers: [ProviderSettings] = [],
                renderColorMaps: [String: Data] = [:],
                description: String = "", parentWorkID: String? = nil, derivationKind: String = "new",
                saveHistory: Bool = true, historyVisibility: String = "normal",
                retainedDocument: Data? = nil, retainedAuthority: Data? = nil, chatGPTSession: ChatGPTPlanSession? = nil,
                derivationMetadata: Data? = nil, interpretationSeed: String? = nil, captureProviderIO: Bool? = nil,
                disabledPluginNames: [String]? = nil, enabledPluginNames: [String]? = nil,
                pluginNames: [PluginDiagnosticName]? = nil, provenance: GenerationProvenance? = nil, declareCanvas: Bool? = nil) {
        self.authoring = authoring; self.configuration = configuration; self.renderOptions = renderOptions
        self.clipPolicy = clipPolicy; self.models = models; self.providers = providers
        self.renderColorMaps = renderColorMaps
        if case .description(let text, _, _) = authoring { self.description = description.isEmpty ? text : description }
        else { self.description = description }
        self.parentWorkID = parentWorkID; self.derivationKind = derivationKind
        self.derivationMetadata = derivationMetadata; self.interpretationSeed = interpretationSeed
        self.saveHistory = saveHistory; self.historyVisibility = historyVisibility
        self.retainedDocument = retainedDocument; self.retainedAuthority = retainedAuthority
        self.chatGPTSession = chatGPTSession
        self.captureProviderIO = captureProviderIO
        self.disabledPluginNames = disabledPluginNames
        self.enabledPluginNames = enabledPluginNames; self.pluginNames = pluginNames
        self.provenance = provenance
        self.declareCanvas = declareCanvas
    }
}

public enum PipelineCommand: Sendable {
    case commitUserDDL(expectedRevision: String, source: String)
    case generateFromDescription(expectedRevision: String, description: String, autoCatalog: Bool, sketch: SketchRequest = .off)
    case completeHoles(expectedRevision: String, holeIDs: [String])
    case approvePatch(expectedRevision: String, proposalDigest: String)
    case declinePatch(proposalDigest: String)
    case cancel
    func payload() throws -> ExactJSON {
        switch self {
        case .commitUserDDL(let revision, let source):
            return .object(["tag": .string("commit_user_ddl"), "expected_revision": .string(revision), "source": .string(source)])
        case .generateFromDescription(let revision, let text, let auto, let sketch):
            return .object(["tag": .string("generate_from_description"), "expected_revision": .string(revision), "description": .string(text), "auto_catalog": .bool(auto), "sketch": sketch.json])
        case .completeHoles(let revision, let holes):
            return .object(["tag": .string("complete_holes"), "expected_revision": .string(revision), "hole_ids": .array(holes.map(ExactJSON.string))])
        case .approvePatch(let revision, let digest):
            return .object(["tag": .string("approve_patch"), "expected_revision": .string(revision), "proposal_digest": .string(digest)])
        case .declinePatch(let digest): return .object(["tag": .string("decline_patch"), "proposal_digest": .string(digest)])
        case .cancel: return .object(["tag": .string("cancel")])
        }
    }
}

public struct PipelineView: Sendable {
    public let executionID: String
    public let variationID: String
    public let sequence: String
    public let revision: String
    public let phase: String
    public let authority: String
    public let origin: String
    public let visibleDDL: String?
    public let scoreJSON: Data?
    public let renderedJSON: Data?
    public let svg: String?
    public let savedWorkID: String?
    public let patchProposalJSON: Data?
    public let eventsJSON: Data
    public let busy: Bool
    public let interruptedProvider: Bool
    public let description: String
    public let configurationJSON: Data
    public let documentJSON: Data?
    public let deliveryJSON: Data?
    public let promptJSON: Data?
    public let holeIDs: [String]
    public let candidateWork: SavedWork?
    public let providerMetrics: [ProviderAttemptMetric]
    /// The execution's completion range record, when a completion it approved wrote ranges.
    public var placementRecordJSON: Data? = nil
    public var placementContextJSON: Data? = nil
    public var completionRangesJSON: Data?
    /// Holes the completion left uncompleted, shown when the author must decide or edit (Web holeCompletionIssues).
    public var completionIssues: [HoleCompletionIssue] = []
    public var actionTag: String? = nil
    public var phaseReason: String? = nil
    /// Core's presentation decisions, including stop reason and cancellation availability.
    public var projectionJSON: Data? = nil
    public var renderInvalidated: Bool = false
    /// Decoded process material for the iPhone wait page. Never includes provider IO.
    public var phoneProcessJSON: Data? = nil
    /// Optional preview request derived from the final Score before saving the work.
    public var phoneAssemblyRequest: Data? = nil
}

/// One range a completion wrote, as the author has since left it (core `completion_range_states`).
public struct CompletionRangeState: Sendable, Equatable {
    public enum State: String, Sendable { case completed, numbersChanged = "numbers_changed", wordsChanged = "words_changed" }
    public let utf16Start: Int
    public let utf16End: Int
    public let state: State
    public init(utf16Start: Int, utf16End: Int, state: State) { self.utf16Start = utf16Start; self.utf16End = utf16End; self.state = state }

    /// Empty without a record, and for a response that is not `inku.completion-range-states.v1`.
    public static func states(configuration: Data, source: String, record: Data?) -> [CompletionRangeState] {
        guard let record, let config = try? ExactJSON(data: configuration), let ranges = try? ExactJSON(data: record) else { return [] }
        let input: ExactJSON = .object(["config": config, "source": .string(source), "completion_ranges": ranges])
        guard let output = try? ExactJSON(data: InkuCore.completionRangeStates(input.data)),
              output["schema"].string == "inku.completion-range-states.v1" else { return [] }
        let length = source.utf16.count
        return (output["ranges"].array ?? []).compactMap { range in
            guard let start = range["utf16_start"].number.flatMap(Int.init), let end = range["utf16_end"].number.flatMap(Int.init),
                  let state = range["state"].string.flatMap(State.init), start >= 0, start < end, end <= length else { return nil }
            return CompletionRangeState(utf16Start: start, utf16End: end, state: state)
        }
    }
}

/// One hole the completion check refused or left unresolved: the author's sentence and the check's reason code.
public struct HoleCompletionIssue: Sendable, Equatable, Identifiable {
    public let holeID: String
    public let source: String
    public let reason: String
    public var id: String { holeID }
    public init(holeID: String, source: String, reason: String) { self.holeID = holeID; self.source = source; self.reason = reason }

    public static func issues(view: ExactJSON) -> [HoleCompletionIssue] {
        (view["hole_completion_issues"].array ?? []).compactMap { item in
            guard let hole = item["hole_id"].string, let source = item["source"].string,
                  let reason = item["reason"].string else { return nil }
            return HoleCompletionIssue(holeID: hole, source: source, reason: reason)
        }
    }

}

public struct PreparedCandidate: Identifiable, Sendable {
    public let executionID: String
    public let work: SavedWork
    public let authority: String
    public let providerMetrics: [ProviderAttemptMetric]
    public let composition: ExactJSON?
    public var id: String { executionID }
    public init(executionID: String, work: SavedWork, authority: String, providerMetrics: [ProviderAttemptMetric] = [], composition: ExactJSON? = nil) {
        self.executionID = executionID; self.work = work; self.authority = authority
        self.providerMetrics = providerMetrics
        self.composition = composition
    }
}

/// A read-only comparison of the saved SVG and the same Score rendered by the current engine.
public struct ReplayComparisonSnapshot: Sendable {
    public let workID: String
    public let originalSVG: String
    public let replayedSVG: String
    public let recordedVersion: String?
    public let currentVersion: String
    public let provisionalSeed: String?
    public let providerMetrics: [ProviderAttemptMetric]
    public init(workID: String, originalSVG: String, replayedSVG: String, recordedVersion: String?,
                currentVersion: String, provisionalSeed: String?, providerMetrics: [ProviderAttemptMetric] = []) {
        self.workID = workID; self.originalSVG = originalSVG; self.replayedSVG = replayedSVG
        self.recordedVersion = recordedVersion; self.currentVersion = currentVersion
        self.provisionalSeed = provisionalSeed
        self.providerMetrics = providerMetrics
    }
}

/// An owned saved-Score snapshot. Only the host constructs or interprets its payload.
public struct SavedScoreReplayPlan: Sendable {
    let work: SavedWork
    let parentNode: LineageNode
    let context: Data
    let renderRequest: Data
    let derivationKind: String
    let derivationMetadata: Data?
    var retouchedSource: String? = nil
}

/// Owned saved input data. Export and derivation never receive a mutable database handle.
public enum AuthoringOrigin: String, Sendable {
    case stage1Generated = "stage1_generated"
    case userAuthoredDDL = "user_authored_ddl"
}

public struct SavedAuthoringContext: Sendable {
    public let configuration: Data
    public let renderOptions: Data
    public let clipPolicy: Data
    public let document: Data?
    public let authority: String
    public let origin: String
    public let revision: String
    public let authorityJSON: Data
    /// The completion range record saved with the work (absent for works without one or saved earlier).
    public var completionRanges: Data?
    public var placementRecord: Data? = nil
    public var migrationPlacement: Data? = nil
    /// The laws records saved with the work, as one object (absent for a work without laws).
    public var lawsRecords: Data?
    public var imageDDL: Data?
    public var imageProvenance: String?
    public var drawRoute: String?
    public var descriptionDDL: Data?
    public var catalogReading: Data?
    public var originKind: AuthoringOrigin? { AuthoringOrigin(rawValue: origin) }
}

/// Server `LAWS_RECORD_KEYS`: what a run that applies its laws keeps with the work (2026-10-20). The laws stage
/// records the layers it placed and what its laws were applied to; a child drawn from the work carries them.
public enum LawsRecords {
    public static let keys = ["laws_layers", "laws_basis"]
    /// The records `value` holds, as one object, or nil when it holds none.
    public static func of(_ value: ExactJSON) -> ExactJSON? {
        let fields = keys.reduce(into: [String: ExactJSON]()) { fields, key in
            if value[key].object != nil { fields[key] = value[key] }
        }
        return fields.isEmpty ? nil : .object(fields)
    }
    /// `target` with the records of `records` written over its own.
    public static func write(_ records: Data?, into target: inout ExactJSON) throws {
        guard let records else { return }
        let value = try ExactJSON(data: records)
        for key in keys where value[key].object != nil { target[key] = value[key] }
    }
}

public struct ReplayOptions: Sendable {
    public let catalogID: String
    public let colorMap: Data
    public let canvasID: String
    public let widthRatio: UInt32
    public let heightRatio: UInt32
    public let canvasWidth: Double
    public let canvasHeight: Double
    public init(catalogID: String, colorMap: Data, canvasID: String, widthRatio: UInt32, heightRatio: UInt32,
                canvasWidth: Double, canvasHeight: Double) {
        self.catalogID = catalogID; self.colorMap = colorMap; self.canvasID = canvasID
        self.widthRatio = widthRatio; self.heightRatio = heightRatio
        self.canvasWidth = canvasWidth; self.canvasHeight = canvasHeight
    }
}

public enum PipelineProgress: Sendable {
    case changed(PipelineView)
    case runProgress(executionID: String, report: Data)
    case providerAttempt(executionID: String, report: Data, beganAt: Date, deadline: Date)
    case transportBytes(executionID: String, count: Int)
    /// `connection` is the core's `sign_in_auth_failure_scope` answer: whether this failure also belongs to the app-wide
    /// connection state. The run's own screen always shows the failure.
    case providerDiagnostic(executionID: String, diagnostic: ChatGPTPlanDiagnostic, connection: Bool)
    /// Actual transport facts only; the public progress path never contains raw IO.
    case providerMetric(executionID: String, metric: ProviderAttemptMetric)
    case saved(executionID: String, workID: String)
}

public typealias PipelineProgressHandler = @Sendable (PipelineProgress) -> Void
