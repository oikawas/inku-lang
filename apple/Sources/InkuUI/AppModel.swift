import CoreGraphics
import CryptoKit
import Foundation
import ImageIO
import InkuCore
import InkuHost
import InkuPersistence
import InkuExport
import Observation
import Synchronization
import UniformTypeIdentifiers

/// Availability of the author-facing prompt journal, independent of whether a provider was called.
public enum PromptAvailability: Sendable, Equatable {
    case loading, recorded, notRecorded, unavailable
}

/// Why the iPhone's camera does not open (`AppModel.cameraDrawRefusal`). The model ones carry the default's reference.
public enum CameraDrawRefusal: Sendable, Equatable {
    case busy, previewOpen, needsReview, noModel, modelUnavailable(String), keyMissing(String)
}

public struct OutputSnapshot: Sendable {
    public let prompt: String
    public let promptAvailability: PromptAvailability
    public let events: String
    public let score: String
}

/// A complete, immutable adjustment snapshot. Views display model facts but never interpret its operation.
public struct DrawingAdjustmentPlan: Sendable {
    public let stage1Model: String?
    public let stage2Model: String?
    fileprivate let parent: SavedWork
    fileprivate let request: GenerationRequest
    /// The ranges a layout option chose again (Server `recomposition`); nil for other adjustments.
    public var recomposition: Recomposition?
}

@MainActor
@Observable
public final class AppModel {
    public let maintenance = LocalMaintenance()
    public private(set) var canvasFitQuestion: CanvasFitQuestion?
    @ObservationIgnored public var canvasFitChoiceHandler: (@MainActor (CanvasFitQuestion) async -> CanvasFitChoice)?
    @ObservationIgnored private var canvasFitContinuation: CheckedContinuation<CanvasFitChoice, Never>?
    public var inputMode = "description"
    public var imageInput: PreparedImageInput?
    public var activeDrawTab = "describe"
    public private(set) var drawDefaults = DrawOptionsCore.release {
        didSet {
            if Set(oldValue.values.compactMap { $0.models.stage1 }) != Set(drawDefaults.values.compactMap { $0.models.stage1 }) {
                refreshDrawingAvailability()
            }
        }
    }
    /// The iPhone shows no conditions of the next work: every request reads the draw defaults, never the choices an
    /// opened work left in `drawSelections`. The iPad and the Mac leave this off.
    var usesDrawDefaults = false
    public var phoneDrawText = ""
    /// The example last put in that box: the app's text, not the author's.
    var phoneExampleText = ""
    public private(set) var phoneBackgroundStopped = false
    public private(set) var phoneDrawFailure: String?
    private(set) var phoneDrawingWait: PhoneDrawingWait?
    var phoneProgressIsActive: Bool { phoneDrawingWait?.running == true || hasActiveRun }
    private(set) var phoneCompletionID: String?
    var phoneWorkToView: String?
    /// The series whose tiles the band asked for, and the work it branches from; the screen that opens it clears this.
    var phoneSeriesToView: PhoneViewingOrder.Entry?
    private var phonePendingReview: PipelineView?
    /// The iPhone's windows that any of its screens can ask for: the review, and the one that takes the words.
    var phoneReviewShown = false
    var phoneDrawSheetShown = false
    @ObservationIgnored private var formattedPatch: (bytes: Data, text: String, candidate: String)?
    @ObservationIgnored private var formattedDelivery: (bytes: Data, text: String)?
    private var phoneDefaultsInitialized = false
    public private(set) var drawSelections = DrawOptionsCore.release {
        didSet {
            let before = Set(oldValue.values.compactMap { $0.models.stage1 })
            let after = Set(drawSelections.values.compactMap { $0.models.stage1 })
            if before != after { refreshDrawingAvailability() }
        }
    }
    private struct DrawingAvailability {
        let drawing: Bool
        let batch: Bool
        let vision: Bool
    }
    private var drawingAvailability: [String: DrawingAvailability] = [:]
    struct RecordedOptionsKey: Hashable { let workID: String; let isImage: Bool }
    private var recordedOptionsByWork: [RecordedOptionsKey: [String: Any]] = [:]
    /// The keys whose cached options were made with the saved context's resolved catalog mode (I-730).
    private var recordedOptionsResolved: Set<RecordedOptionsKey> = []

    func cachedRecordedOptions(workID: String, isImage: Bool) -> [String: Any]? {
        recordedOptionsByWork[RecordedOptionsKey(workID: workID, isImage: isImage)]
    }
    @discardableResult func prepareRecordedOptions(_ work: SavedWork, isImage: Bool) throws -> [String: Any] {
        let key = RecordedOptionsKey(workID: work.id, isImage: isImage)
        if let cached = recordedOptionsByWork[key] { return cached }
        let value = try DrawOptionsCore.recorded(work, isImage: isImage)
        recordedOptionsByWork[key] = value
        return value
    }
    /// The options made again with the run's resolved catalog mode, replacing the cached ones: the strip's
    /// task may have cached them before the saved context arrived (I-730).
    @discardableResult func prepareRecordedOptions(_ work: SavedWork, isImage: Bool, resolvedCatalogMode: String?) throws -> [String: Any] {
        let key = RecordedOptionsKey(workID: work.id, isImage: isImage)
        let value = try DrawOptionsCore.recorded(work, isImage: isImage, resolvedCatalogMode: resolvedCatalogMode)
        recordedOptionsByWork[key] = value
        recordedOptionsResolved.insert(key)
        return value
    }
    /// For a work the selection has not opened (a batch's work on the strip): read its saved context once and
    /// mark the catalog when the automatic choice fell back. Only a work that asked for `auto` is read.
    func resolveRecordedCatalog(_ work: SavedWork, isImage: Bool) async {
        let key = RecordedOptionsKey(workID: work.id, isImage: isImage)
        guard work.catalogMode == "auto", !recordedOptionsResolved.contains(key), let host,
              let context = try? await host.savedAuthoringContext(workID: work.id),
              !recordedOptionsResolved.contains(key) else { return }
        _ = try? prepareRecordedOptions(work, isImage: isImage, resolvedCatalogMode: DrawOptionsCore.resolvedCatalogMode(configuration: context.configuration))
    }
    private func refreshDrawingAvailability() {
        let references = Set((Array(drawSelections.values) + Array(drawDefaults.values)).compactMap { $0.models.stage1 })
        drawingAvailability = Dictionary(uniqueKeysWithValues: references.map { reference in
            var visionSettings = settings
            visionSettings.models.stage1Model = reference
            visionSettings.models.stage2Model = reference
            return (reference, DrawingAvailability(
                drawing: SettingsModel.isModelAvailable(reference, settings: settings, facts: routingFacts),
                batch: SettingsModel.isBatchModelAvailable(reference, settings: settings, facts: routingFacts),
                vision: SettingsModel.isRegisteredModelAvailable(reference, purpose: "vision", settings: visionSettings, facts: routingFacts)))
        })
    }
    private var currentDrawOptions: DrawOptions {
        get {
            // The iPhone's settings hold the defaults of the words and of the photo only.
            if usesDrawDefaults { return drawDefaults[["image", "batch_image"].contains(activeDrawTab) ? "image" : "describe"] ?? .empty }
            return drawSelections[activeDrawTab] ?? DrawOptionsCore.release[activeDrawTab] ?? .empty
        }
        set { drawSelections[activeDrawTab] = newValue }
    }
    private var describePlacement: String {
        (usesDrawDefaults ? drawDefaults : drawSelections)["describe"]?.placement ?? "words"
    }
    public private(set) var imageProvenance = ""
    public private(set) var imageProvenanceTyped = false
    public var imageFileName = ""
    public var imageWarningAcknowledged = false
    /// The chosen picture has become a saved work, though another work is on screen.
    private var pictureDrawn = false
    /// What the app last put in the box, or saved from it: anything else there is the author's unsaved writing.
    private(set) var settledDescription = ""
    private(set) var settledProvenance = ""
    public var savedImageDDL: Data?
    public var savedDescriptionDDL: Data?
    public var descriptionText = ""
    public var ddlText = ""
    /// The Web always requests `auto`; an explicit language remains possible for restored inputs.
    public var language = "auto"
    public var catalogID: String {
        get { currentDrawOptions.catalog.id }
        set { currentDrawOptions.catalog.id = newValue }
    }
    public var canvasID: String {
        get { currentDrawOptions.canvasAspect }
        set { currentDrawOptions.canvasAspect = newValue }
    }
    public var seedText = ""
    public var wild: Bool {
        get { currentDrawOptions.wild == "on" }
        set { currentDrawOptions.wild = newValue ? "on" : "off" }
    }
    public var catalogMode: String {
        get { currentDrawOptions.catalog.mode }
        set { currentDrawOptions.catalog.mode = newValue }
    }
    public var sketchMode: String {
        get { currentDrawOptions.sketch }
        set { currentDrawOptions.sketch = newValue }
    }
    private var positionNotation: String {
        activeDrawTab == "batch_text" && !usesDrawDefaults ? drawSelections["batch_text"]?.placement ?? "words" : describePlacement
    }

    public var drawRoute: String {
        get { currentDrawOptions.route }
        set { currentDrawOptions.route = newValue }
    }
    public var descriptionComposition: Bool {
        get { currentDrawOptions.composition == "on" }
        set { currentDrawOptions.composition = newValue ? "on" : "off" }
    }
    public func selectDrawRoute(_ route: String) {
        guard ["read_and_draw", "stages"].contains(route) else { return }
        if route == "read_and_draw", drawRoute != route { sketchMode = "on" }
        drawRoute = route
    }
    public var descriptionCanReview: Bool {
        drawingAvailability[nextDrawingModelReference]?.vision ?? false
    }
    /// A parent's process-words record carried to its child (Server `pipeline_product.py`): "1" on, else off.
    static func koteiRecorded(_ work: SavedWork?) -> Bool { work?.koteiRequested == "1" }
    private func applyDescriptionRoute(_ request: inout GenerationRequest, settings: HostSettings) {
        guard case .description = request.authoring, drawRoute == "read_and_draw" else { return }
        request.drawRoute = "read_and_draw"
        request.descriptionComposition = descriptionComposition
        request.descriptionReview = SettingsModel.isRegisteredModelAvailable(request.models.stage1Model, purpose: "vision", settings: settings, facts: routingFacts)
    }
    public var sketchText = ""
    public private(set) var works: [SavedWork] = []
    public private(set) var restorationRevision: UInt64 = 0
    let placementBox = PlacementDraft()
    public private(set) var selectedWorkID: String? {
        didSet { if oldValue != selectedWorkID { placementBox.reset() } }
    }
    public private(set) var selectedWork: SavedWork?
    public private(set) var previewWork: SavedWork?
    public private(set) var currentSVG = ""
    public private(set) var visibleDDL = ""
    public private(set) var status = "準備中"
    public private(set) var providerProgress: ProviderProgressSnapshot?
    private var progressJournals: [String: RunProgressJournal] = [:]
    private var journalExecutionID: String?
    var runJournal: RunProgressJournal? { journalExecutionID.flatMap { progressJournals[$0] } }
    var runJournalExecutionID: String? { journalExecutionID }
    var runModelReference: String? { journalExecutionID.flatMap { providerModelsByExecution[$0]?.stage1Model } }
    /// Metrics of the displayed saved work, frozen to that work's save identity.
    public private(set) var providerMetrics: [ProviderAttemptMetric] = []
    public private(set) var isBusy = false
    public private(set) var activeSingleInputMode: String?
    public func singleRunStatusVisible(in tab: String) -> Bool {
        let projection = currentView?.executionID == activeExecutionID ? currentView?.projectionJSON : nil
        guard DrawingStopAvailability.visible(running: isBusy, projection: projection) else { return false }
        if tab == "image" { return activeSingleInputMode == "image" }
        return tab == "description" && (activeSingleInputMode == "description" || activeSingleInputMode == "ddl")
    }
    /// Failure of this automation request, independent of errors from concurrent browsing.
    public private(set) var automationFailureMessage: String?
    /// Retained between batch rows so browsing does not clear the last row's progress or failure.
    private var backgroundDrawing = false
    private var demoBrowsingLocked = false
    private var operationBrowsingLocked = false
    private var runFollowed = true
    /// Only the demo holds browsing, including the pauses between its operations.
    public var isBrowsingLocked: Bool { demoBrowsingLocked || operationBrowsingLocked }
    /// Preserve the pre-existing gate for settings and other non-browsing actions.
    var isSettingsInteractionLocked: Bool { isBusy && !backgroundDrawing }
    func setDemoBrowsingLocked(_ locked: Bool) { demoBrowsingLocked = locked }
    func stopFollowingRun() { if isBusy { runFollowed = false } }
    public var errorText: String?
    /// The ChatGPT plan diagnostic each execution reported last, for its failure text.
    @ObservationIgnored private(set) var chatGPTFailureCodes: [String: String] = [:]
    /// Whether that failure also belongs to the app-wide connection state (core `sign_in_auth_failure_scope`, decided by
    /// the host). Written and cleared together with `chatGPTFailureCodes`; a failure without an entry is not the connection's.
    @ObservationIgnored private(set) var chatGPTFailureConnection: [String: Bool] = [:]
    /// Web CanvasPanel `clipboardMessage`: the copy button names the result, 2.5 s after success and 8 s after a failure.
    public private(set) var clipboardMessageKey: String?
    public private(set) var nextDrawingModelReference: String {
        get { currentDrawOptions.models.stage1 ?? "" }
        set { currentDrawOptions.models.stage1 = newValue; currentDrawOptions.models.stage2 = newValue }
    }
    public private(set) var providerSettingsRevision = 0
    public private(set) var catalogs: [ColorCatalogOption] = []
    public private(set) var canvases: [CanvasOption] = []
    public private(set) var saijiki: [SaijikiCategory] = [] {
        didSet {
            saijikiRevision &+= 1; ddlHighlighter = DdlHighlighter(saijiki: saijiki); completionCache = nil
            saijikiWordsByID = Dictionary(saijiki.flatMap(\.words).map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        }
    }
    /// Every built-in word by id (the first of equal ids), built when the vocabulary changes.
    @ObservationIgnored private(set) var saijikiWordsByID: [String: SaijikiWord] = [:]
    public private(set) var pluginWords: [PluginWord] = [] { didSet { completionCache = nil } }
    private(set) var saijikiRevision = 0
    @ObservationIgnored private(set) var ddlHighlighter = DdlHighlighter(saijiki: [])
    @ObservationIgnored private var completionCache: (disabled: [String], uiLanguage: String, language: String, value: DdlCompletions)?
    public private(set) var productReference: ProductReference?
    public private(set) var saijikiBundles: [SaijikiBundle] = []
    public private(set) var drawingLimitDefinition: DrawingLimitDefinition?
    public private(set) var importedMacroNames: [String] = []
    public private(set) var authoringRevision = "0"
    public private(set) var authoringAuthority = ""
    public private(set) var authoringOrigin = ""
    public private(set) var authoringPhase = ""
    public private(set) var diagnosticsJSON = ""
    public private(set) var patchProposalJSON = ""
    public private(set) var patchCandidate = ""
    public private(set) var completionIssues: [HoleCompletionIssue] = []
    /// The creation panel and the editor dismissal share this exact pending execution state.
    public var patchReview: PipelinePatchReview? {
        guard authoringPhase == "awaiting_patch_approval", !patchProposalJSON.isEmpty,
              let executionID = currentExecutionID else { return nil }
        return PipelinePatchReview(executionID: executionID, proposal: patchProposalJSON,
                                   committedDDL: visibleDDL, proposedDDL: patchCandidate)
    }
    public var completionNoticeExecutionID: String? {
        (!completionIssues.isEmpty || patchReview != nil) ? currentExecutionID : nil
    }
    public func shouldReturnToCreation(afterSaving saved: Bool, previousReview: PipelinePatchReview?,
                                       previousIssues: [HoleCompletionIssue], previousNoticeExecutionID: String?) -> Bool {
        saved || (patchReview != nil && patchReview != previousReview)
            || (!completionIssues.isEmpty && (completionIssues != previousIssues || completionNoticeExecutionID != previousNoticeExecutionID))
    }
    /// Web DdlViewer: the displayed work's instructions as the author is editing them in the box. Typing never
    /// draws; "Draw from instructions" draws this text once. Another work starts from its own instructions.
    private(set) var instructionsBox: InstructionsBox?
    /// A word or a discard waiting for the box editor.
    var ddlBoxInsertion: InkuEditorInsertion?
    /// The numeric range an instruction editor's caret or pointer is on, framed over the displayed work.
    public var rangePreview: CompositionRanges.Preview?
    var compositionBoxWorkID: String?
    var compositionBoxSource = ""
    var compositionUnits: [ExactJSON] = []
    var activeCompositionThing: String?
    var compositionQuotes: [String: String] = [:]
    var revealCompositionLine: InkuEditorReveal?
    @ObservationIgnored private var compositionBoxCache: [String: (source: String, units: [ExactJSON])] = [:]
    @ObservationIgnored private var compositionBoxToken = UUID()
    /// The box holds an invalid range or an IME composition, so drawing from it waits.
    public var ddlBoxRangeBlocked = false
    public func ddlBoxText(for work: SavedWork) -> String {
        if let box = instructionsBox, box.workID == work.id { return box.text }
        return work.ddl ?? ""
    }
    public func setDdlBoxText(_ text: String, for work: SavedWork) {
        let saved = work.ddl ?? ""
        if var box = instructionsBox, box.workID == work.id {
            box.text = text
            if text == saved { box.settled = saved }
            instructionsBox = box
        } else if text != saved { instructionsBox = InstructionsBox(workID: work.id, text: text, settled: saved) }
    }
    /// The instructions that belong to no work, while none is shown: drawing them makes a new work without a parent.
    var looseInstructions: InstructionsBox? {
        guard !usesDrawDefaults, displayedWork == nil, let box = instructionsBox, box.workID == nil else { return nil }
        return box
    }
    /// A batch takes the canvas: the author let the unsaved instructions go when starting it.
    func giveUpInstructions() {
        if !usesDrawDefaults, instructionsBox?.holdsWriting == true { instructionsBox = nil }
    }
    func setLooseInstructions(_ text: String) {
        if looseInstructions != nil { instructionsBox?.text = text }
    }
    @discardableResult func drawLooseInstructions() async -> Bool {
        guard let box = looseInstructions, DDLSource.hasBody(box.text) else { return false }
        return await drawNewDDL(box.text, imported: box.imported, presentation: .workspace, writing: .instructions)
    }

    /// A drawing ended without a work and waits for an edit or an answer: its instructions go to the box as an unsaved
    /// edit. Instructions the author wrote there meanwhile, or that this drawing had nothing to do with, are not replaced.
    private func keepUndrawn(_ view: PipelineView, _ boxes: RunBoxes, text: String?) {
        guard !usesDrawDefaults, runFollowed, !backgroundDrawing, !stopping, view.savedWorkID == nil, !boxes.writing.sent.isEmpty,
              ["needs_user_edit", "awaiting_patch_approval"].contains(view.phase) || !view.completionIssues.isEmpty,
              let text, !WritingBox.trimmed(text).isEmpty,
              instructionsBox?.holdsWriting != true || takenNow(boxes).taken.contains(.instructions) else { return }
        // New instructions are no edit of the work shown when they were sent.
        if boxes.writing == .newInstructions, selectedWork != nil {
            displayToken = UUID()
            selectedWork = nil; selectedWorkID = nil; selectedContext = nil
            savedDescriptionDDL = nil; savedImageDDL = nil
            library.clearSelectedAnnotation()
            currentSVG = view.svg ?? ""
        }
        instructionsBox = InstructionsBox(workID: selectedWorkID, text: text, settled: selectedWork?.ddl ?? "")
        // The answer that draws them takes the box as it is now.
        var waiting = boxes
        waiting.instructions = text
        if waiting.source != nil { waiting.source = text }
        awaitingRun = (view.executionID, waiting)
    }

    /// Whether a window that drew `draft` and got no work can close: the creation panel holds the text now. Otherwise the
    /// window keeps it, and says why nothing was drawn.
    func creationHolds(_ draft: String) -> Bool {
        if usesDrawDefaults || WritingBox.trimmed(instructionsBox?.text) == WritingBox.trimmed(draft) { return true }
        if errorText == nil { errorText = status }
        return false
    }

    /// The boxes the run under way was started from, and those of a run that waits for the author's answer.
    @ObservationIgnored private var runBoxes: RunBoxes?
    /// The work shown went to the trash or was deleted; `displayedWorkLeft` settles what the canvas shows.
    @ObservationIgnored private var leftWorkID: String?
    /// The list `displayedWorkLeft` was given while something was drawn: it is settled once that ends.
    @ObservationIgnored private var leftListing: [SavedWork]?
    /// The title being typed, and the work it is for.
    let titleEdit = WorkTitleEdit()
    /// The questions asked over the window, and over an instruction window (`canvasFitConfirmation` shows both).
    let windowConfirmer = InkuConfirmer()
    let editorConfirmer = InkuConfirmer()
    /// Moving things on the canvas of the Mac and the iPad; the iPhone's work page has its own.
    var grab: GrabSession { grabInUse ?? startGrabSession() }
    /// The same, or nil while nothing has asked for it: a question about what would go does not make it.
    @ObservationIgnored private(set) var grabInUse: GrabSession?
    private func startGrabSession() -> GrabSession {
        let session = GrabSession.canvas(self)
        grabInUse = session
        countMoves(of: session)
        return session
    }
    /// Says that things moved could not be kept, once the author had gone on.
    let grabLost = LibraryChangeNotice()
    /// What the end of the app would lose beside the boxes, and whether it was asked about.
    let ending = AppEnding()
    /// The drafts of the instruction windows.
    @ObservationIgnored var ddlDrafts = DdlDraftStore()
    /// The creation screen's own window of new instructions covers the workspace.
    var newInstructionsOpen = false
    @ObservationIgnored private var awaitingRun: (executionID: String, boxes: RunBoxes)?
    /// The boxes other models hold: the batch and the folder (`AutomationModel.connect`), and what a screen adds.
    var writingSources: [WritingField: @MainActor () -> WritingBox?] = [:]

    /// What the author has written, chosen or moved and not saved, in reading order. `countingSent` also counts what a
    /// run is being drawn from: it is lost when the app ends.
    func unfinishedWriting(countingSent: Bool = false) -> [WritingField] {
        let sent = isBusy && runFollowed ? runBoxes?.writing.sent ?? [] : []
        var boxes: [WritingField: WritingBox] = [
            .description: WritingBox(text: descriptionText, settled: settledDescription),
            .instructions: WritingBox(text: instructionsBox?.text, settled: instructionsBox?.settled),
            .sourceNote: WritingBox(text: imageProvenance, settled: settledProvenance),
            // A picture without a file name still counts.
            .picture: WritingBox(text: imageInput == nil || pictureDrawn ? nil : imageFileName.isEmpty ? "/" : imageFileName),
            .title: titleEdit.writing,
        ]
        for field in sent { boxes[field]?.drawing = true }
        for (field, box) in writingSources { boxes[field] = box() }
        if countingSent { for field in boxes.keys { boxes[field]?.drawing = false } }
        return UnfinishedWriting.fields(boxes)
    }

    /// The box's example at the start: the app's text, not the author's.
    func placeExampleDescription(_ text: String) {
        descriptionText = text; settledDescription = text
    }

    private func currentBoxes(_ writing: RunWriting, source: String? = nil) -> RunBoxes {
        RunBoxes(writing: writing, description: descriptionText, instructions: instructionsBox?.text, provenance: imageProvenance,
                 picture: imageInput?.jpeg, source: source)
    }

    /// What a run takes of the boxes now: not one the author has rewritten since it started.
    private func takenNow(_ boxes: RunBoxes) -> RunWriting {
        var rewritten: Set<WritingField> = []
        if descriptionText != boxes.description { rewritten.insert(.description) }
        if instructionsBox?.text != boxes.instructions { rewritten.insert(.instructions) }
        if imageProvenance != boxes.provenance { rewritten.insert(.sourceNote) }
        if imageInput?.jpeg != boxes.picture { rewritten.insert(.picture) }
        return RunWriting(sent: boxes.writing.sent.subtracting(rewritten), given: boxes.writing.given.subtracting(rewritten))
    }

    /// The boxes of the run that waited for the author's answer.
    private func awaitedBoxes(executionID: String) -> RunBoxes {
        guard let awaitingRun, awaitingRun.executionID == executionID else { return currentBoxes(.none) }
        return awaitingRun.boxes
    }

    /// The run's work is saved: what it was drawn from is not unsaved writing any more, also when the work is not shown.
    private func settleSent(_ boxes: RunBoxes) {
        let sent = boxes.writing.sent
        if sent.contains(.description), descriptionText == boxes.description { settledDescription = descriptionText }
        if sent.contains(.sourceNote), imageProvenance == boxes.provenance { settledProvenance = imageProvenance }
        if sent.contains(.picture), imageInput?.jpeg == boxes.picture { pictureDrawn = true }
        if sent.contains(.instructions), let source = boxes.source, instructionsBox?.text == source { instructionsBox?.settled = source }
    }
    private var workActionStates: [String: SavedWorkActionState] = [:]
    /// Why held works are held, up to the root and from the edge to the parent alone (`DescriptionHoldWords.swift`).
    private(set) var descriptionHolds: [String: DescriptionHold.Reason] = [:]
    private(set) var stripDescriptionHolds: [String: DescriptionHold.Reason] = [:]
    @ObservationIgnored private var descriptionHoldReads: Set<String> = []
    public private(set) var imageWorkProvenance: [String: String] = [:]
    public private(set) var savedDisplayLabels: [String: String] = [:]
    /// Web `batch_line_number` of works whose batch run is recorded too: the library card's top-left number.
    public private(set) var savedBatchLineNumbers: [String: Int] = [:]
    @ObservationIgnored private var displayLabelReads: Set<String> = []
    @ObservationIgnored private var workActionReadsInFlight: Set<String> = []
    @ObservationIgnored private var workActionReadWaiters: [CheckedContinuation<Void, Never>] = []
    @ObservationIgnored private var workActionReadToken = UUID()
    @ObservationIgnored private var pluginWorkContexts: [String: Data] = [:]
    public let library = LibraryModel(includeListSVG: false)
    public let display = DisplaySettings()
    /// The examples and their unsaved edits, which stay when the settings close.
    @ObservationIgnored private(set) lazy var examples = ExampleTexts(display: display)
    public let descriptionMeter = DescriptionMeterModel()
    /// The saijiki preview's painter.
    public let renderer = ArtworkRenderer()
    /// The work area's painter (Skia).
    public let displayRenderer = DisplayRenderer()
    /// Owners of runs with their own stop button, for stopping them all when iOS may not keep the app running.
    public let runStops = RunStopRegistry()
    /// The iPhone's refinement of a series; it goes on when its screen closes.
    let phoneSeriesRun = PhoneSeriesRun()
    /// Thumbnails baked to PNG beside the database (I-718).
    public let thumbnails = ArtworkThumbnails()
    @ObservationIgnored public var onSavedWork: (@MainActor (SavedWork) async -> Void)?
    @ObservationIgnored public var onDrawingLog: (@MainActor (DrawingLogRecord) async -> Void)?

    @ObservationIgnored private let databaseURL: URL?
    @ObservationIgnored private let openDatabase: @Sendable (URL) throws -> InkuDatabase
    @ObservationIgnored private let transport: (any ProviderTransport)?
    @ObservationIgnored private var managedTransport: (any ProviderTransport)?
    @ObservationIgnored private var personalRuntime: ChatGPTPlanRuntime?
    @ObservationIgnored private var personalRuntimeOverride: ChatGPTPlanRuntime?
    @ObservationIgnored private let credentials = KeychainCredentialStore()
    @ObservationIgnored private var database: InkuDatabase?
    @ObservationIgnored private var host: PipelineHost?
    @ObservationIgnored private var settingsStore: ProviderSettingsStore?
    @ObservationIgnored private var settings = HostSettings()
    public private(set) var routingFacts = ProviderRoutingFacts()
    @ObservationIgnored private var bootstrap: Bootstrap?
    /// Cancellation targets the active task, independently of the saved work being viewed.
    @ObservationIgnored private var activeExecutionID: String? {
        didSet { journalExecutionID = activeExecutionID }
    }
    @ObservationIgnored private(set) var currentExecutionID: String?
    @ObservationIgnored private var displayToken = UUID()
    @ObservationIgnored private var generationToken: UUID?
    @ObservationIgnored private var activeOperation: Task<Void, Never>?
    @ObservationIgnored private var stopping = false
    @ObservationIgnored private var initialized = false
    @ObservationIgnored private var selectedContext: SavedAuthoringContext? { didSet { refreshPlacementRecordKey() } }
    @ObservationIgnored private var currentView: PipelineView? { didSet { refreshPlacementRecordKey() } }
    /// Invalidate placement queries when the active execution or saved records change.
    public private(set) var placementRecordKey = ""
    private func refreshPlacementRecordKey() {
        let placement = currentView?.placementRecordJSON ?? selectedContext?.placementRecord
        let key = [String(selectedContext?.configuration.hashValue ?? 0), String(placement?.hashValue ?? 0), String(selectedContext?.migrationPlacement?.hashValue ?? 0),
                   String(currentView?.placementContextJSON?.hashValue ?? 0), currentView?.executionID ?? "", String(currentView?.completionRangesJSON?.hashValue ?? 0),
                   selectedWorkID ?? "", String(selectedContext?.completionRanges?.hashValue ?? 0)].joined(separator: "|")
        if key != placementRecordKey { placementRecordKey = key }
    }
    @ObservationIgnored private var importedDDL: DDLPackageImport?
    @ObservationIgnored private var providerModelsByExecution: [String: ModelSelection] = [:]
    /// Set once the saved next-work conditions have been read, so the defaults never overwrite them.
    @ObservationIgnored private var colorArrangementCursors: [String: ColorArrangementCursor] = [:]

    public init(databaseURL: URL? = nil, transport: (any ProviderTransport)? = nil) {
        self.databaseURL = databaseURL
        self.transport = transport
        self.openDatabase = { try InkuDatabase(url: $0) }
    }

    // Allows isolated runtime fixtures without reading the user's Keychain or vault.
    init(databaseURL: URL, transport: (any ProviderTransport)? = nil, personalRuntime: ChatGPTPlanRuntime) {
        self.databaseURL = databaseURL
        self.transport = transport
        self.openDatabase = { try InkuDatabase(url: $0) }
        self.personalRuntimeOverride = personalRuntime
    }

    init(databaseURL: URL, openDatabase: @escaping @Sendable (URL) throws -> InkuDatabase) {
        self.databaseURL = databaseURL
        self.transport = nil
        self.openDatabase = openDatabase
    }

    public var sourceLocked: Bool {
        guard let id = selectedWorkID, let state = workActionStates[id] else { return authoringAuthority == "ddl_authoritative" }
        return state == .lockedDescription || state == .userDDL
    }
    public var developerModeSetting = UserDefaults.standard.bool(forKey: ProviderObservationPolicy.developerModeKey) {
        didSet { UserDefaults.standard.set(developerModeSetting, forKey: ProviderObservationPolicy.developerModeKey) }
    }
    public var developerModeEnabled: Bool {
        ProviderObservationPolicy.environmentEnabled || developerModeSetting
    }

    func savedOnpu(workID: String) async throws -> Data {
        guard canReadSavedWorks, let host else { throw HostError("onpu_unavailable") }
        return try await host.onpu(workID: workID, drawingLimits: settings.drawingLimits)
    }

    func pluginCalls(source: String, workID: String? = nil) async -> [PluginCall] {
        guard let bootstrap else { return [] }
        let language = instructionLanguage(for: source)
        let kind: String
        let stored: Data?
        if workID == nil, currentView != nil, let executionID = currentExecutionID, let host {
            kind = "execution"
            stored = try? await host.pluginExecutionSnapshotBytes(executionID: executionID)
        } else if let id = workID ?? selectedWorkID, let host {
            kind = "saved"
            if let cached = pluginWorkContexts[id] { stored = cached }
            else {
                let token = workActionReadToken
                let loaded = try? await host.pluginSavedContextBytes(workID: id)
                guard token == workActionReadToken, !Task.isCancelled else { return [] }
                if let loaded { pluginWorkContexts[id] = loaded }
                stored = loaded
            }
        } else { kind = "new"; stored = nil }
        guard kind == "new" || stored != nil,
              let context = try? bootstrap.pluginWorkContext(language: language, settings: settings, kind: kind,
                                                              bytes: stored, importedPlugins: importedDDL?.plugins ?? []) else { return [] }
        let request: ExactJSON = .object(["source": .string(source), "language": .string(language),
            "definitions": context["definitions"], "summaries": context["summaries"], "locks": context["locks"],
            "compiler": context["compiler"], "enabled": context["enabled"], "disabled": context["disabled"],
            "plugin_names": context["plugin_names"]])
        let bytes = request.data
        let answer = await Task.detached { InkuCore.pluginCalls(bytes) }.value
        guard !Task.isCancelled, let result = try? ExactJSON(data: answer), result["schema"].string == "inku.plugin-calls.v1" else { return [] }
        let entries = result["entries"].array ?? []
        let pictures = (context["pictures_allowed"].object ?? [:]).compactMapValues(\.bool)
        return (result["calls"].array ?? []).compactMap { PluginCall($0, source: source, entries: entries, picturesAllowed: pictures) }
    }
    /// Whether a saved work can be written out now. Writing one out only reads the database, which does one thing at
    /// a time: a drawing adds other works, and a backup copies. A restore and an import change the works themselves,
    /// so they are busy without `activeOperation`. The iPhone waits for all of them.
    var canReadSavedWorks: Bool { !isBusy || (!usesDrawDefaults && activeOperation != nil) }
    /// Whether "Draw" makes a child of the work shown (Web `nextDrawParentNodeId`, and not where there is no description to draw).
    var nextDrawIsChild: Bool {
        guard !usesDrawDefaults, !isPreview, let work = selectedWork, !work.trashed else { return false }
        return !(sourceLocked && WritingBox.trimmed(descriptionText).isEmpty)
    }
    /// The work shown was drawn from instructions alone: its description is empty, not held (Web InputPanel.svelte).
    var descriptionAbsent: Bool {
        sourceLocked && selectedWork != nil && savedImageDDL == nil && WritingBox.trimmed(descriptionText).isEmpty
    }
    public var displayedWork: SavedWork? { previewWork ?? selectedWork }
    public var isPreview: Bool { previewWork != nil }
    public var hasNextDrawingModel: Bool {
        settings.providers.contains { nextDrawingModelReference.hasPrefix($0.id + ":") && nextDrawingModelReference.count > $0.id.count + 1 }
    }
    public var canCommitDDL: Bool { !isBusy && !isPreview && !ddlText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && (currentExecutionID != nil || selectedContext != nil) }
    public var canEditCurrentDDL: Bool { !isBusy && !isPreview && (currentExecutionID != nil || selectedContext != nil) }
    var hasDrawingConnection: Bool { !settings.providers.isEmpty }
    public var hasAvailableNextDrawingModel: Bool {
        hasNextDrawingModel && (drawingAvailability[nextDrawingModelReference]?.drawing ?? false)
    }
    public var hasAvailableBatchDrawingModel: Bool {
        drawingAvailability[nextDrawingModelReference]?.batch ?? false
    }
    public var nextBatchDrawingModelReference: String {
        hasAvailableBatchDrawingModel ? nextDrawingModelReference : ""
    }
    /// A description is drawable only when something is left once the author's numbers and comments are cut
    /// (Web `canSubmit`, state.svelte.ts:363-364).
    public var canGenerate: Bool {
        if inputMode == "image" {
            return database != nil && !isBusy && !isPreview && imageInput != nil && !imageVisionModel.isEmpty
        }
        return database != nil && !isBusy && !isPreview
            && (inputMode == "ddl" ? !ddlText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                   : DescriptionLabels.hasDrawableText(descriptionText))
            && (inputMode == "ddl" || (hasAvailableNextDrawingModel
                && !(selectedWorkID != nil && sourceLocked)))
    }
    public var imageVisionModel: String {
        let tab = activeDrawTab == "batch_image" ? "batch_image" : "image"
        return drawSelections[tab]?.models.vision ?? ""
    }
    public func selectImageVisionModel(_ reference: String) {
        let tab = activeDrawTab == "batch_image" ? "batch_image" : "image"
        drawSelections[tab]?.models.vision = reference
    }
    public var canGenerateDescription: Bool {
        database != nil && !isBusy && !isPreview && hasAvailableNextDrawingModel
            && DescriptionLabels.hasDrawableText(descriptionText)
            && !(selectedWorkID != nil && sourceLocked)
    }
    /// Web `forkPipelineDescription`: a work its edited DDL holds is drawn from its description only as a new work.
    public var canForkDescription: Bool {
        database != nil && !isBusy && !isPreview && hasAvailableNextDrawingModel
            && DescriptionLabels.hasDrawableText(descriptionText) && selectedWorkID != nil && sourceLocked
    }

    /// Web `forkPipelineDescription` → Server `fork_linked_history`: the held work's own description, unchanged, starts
    /// a child of it (`description_fork`, edge `description_edit`) from its saved configuration and the next conditions.
    /// The edited DDL is not carried over, and the held work itself is untouched.
    public func forkDescription() async {
        guard canForkDescription, let parent = selectedWorkID else { return }
        inputMode = "description"
        await generate(parentWorkID: parent, fork: true)
    }

    /// R6: the next drawing model's service needs an API key and none is stored. Read only when a screen asks,
    /// so checks that build an AppModel never query the Keychain.
    public func drawingModelKeyMissing() async -> Bool {
        guard initialized, hasNextDrawingModel,
              let provider = settings.providers.first(where: { nextDrawingModelReference.hasPrefix($0.id + ":") }),
              provider.requiresAPIKey else { return false }
        return (try? await credentials.isConfigured(for: provider.credentialID)) == false
    }

    public func generateDescription() async {
        guard canGenerateDescription else { return }
        inputMode = "description"
        await generate()
    }

    public func initialize() async {
        guard !initialized else { return }
        initialized = true
        #if os(iOS)
        NativeFilePanels.removeExpiredShareFiles()
        #endif
        do {
            let url = try databaseURL ?? InkuDatabase.applicationSupportURL(hostIdentifier: InkuPlatform.hostIdentifier)
            let directory = url.deletingLastPathComponent()
            let store = ProviderSettingsStore(url: directory.appendingPathComponent("providers.json"))
            let bootstrap = try Bootstrap(pluginDataDirectory: directory)
            let settings = try await store.loadNormalized()
            display.connect(directory: directory)
            self.settings = settings
            self.catalogs = bootstrap.catalogs
            self.canvases = bootstrap.canvases
            restoreNextConditions()
            // Opening validates the existing database before allowing writes and can
            // take significant time. Keep that blocking work off the UI executor.
            let openDatabase = self.openDatabase
            let database = try await Task.detached(priority: .userInitiated) {
                try openDatabase(url)
            }.value
            self.database = database
            // A derived store: without it thumbnails are drawn and kept in memory, and nothing else stops.
            await thumbnails.connect(store: try? ThumbnailStore(url: ThumbnailStore.url(besideDatabase: url)), database: database)
            await thumbnails.synchronize()
            library.thumbnails = thumbnails
            library.prefetchesThumbnails = true
            library.pageCompanions = { [weak self] ids in await self?.loadWorkActionStates(workIDs: ids) }
            displayRenderer.connectFailureLog(directory: url.deletingLastPathComponent())
            let personalRuntime = personalRuntimeOverride ?? ChatGPTPlanRuntime(directory: url.deletingLastPathComponent().appendingPathComponent("personal-chatgpt", isDirectory: true))
            let ordinary: any ProviderTransport
            if let native = transport as? URLSessionProviderTransport { ordinary = native.withRateDatabase(database) }
            else { ordinary = transport ?? URLSessionProviderTransport(database: database) }
            let routed = PersonalPlanRoutingTransport(ordinary: ordinary, runtime: personalRuntime)
            self.personalRuntime = personalRuntime
            // One connection per host (the author, 2026-11-14): the core keeps the chosen registration once at start.
            let tidied = Task { try? await personalRuntime.tidy() }
            self.managedTransport = routed
            let host = PipelineHost(database: database, transport: routed, credentials: credentials,
                                    svgLimitBytes: { try await store.svgLimitBytes() })
            // The search for interrupted runs writes marks, so it finishes before the long background read starts.
            await host.cancelInterruptedExecutionsAtStartup()
            do { try await database.renumberAdoptedSaves() }
            catch { NSLog("Could not look for misnumbered saves: %@", error.localizedDescription) }
            // Runs written after this moment are this process's own; nothing has been drawn or resumed yet.
            let startedAt = Int64(Date().timeIntervalSince1970 * 1000)
            // Startup checked the schema only. Every row is checked here on its own read-only connection in
            // short reads, so drawing and saving are never held up. A finding is shown in the error field.
            // What earlier deletions left goes first: a write can meet one of the check's reads.
            Task.detached(priority: .utility) { [weak self] in
                await database.cleanUpAfterDeletedWorks(before: startedAt)
                do { try await InkuDatabase.verifyInBackground(url: url) }
                catch is CancellationError { return }
                catch { await self?.reportDatabaseVerificationFailure() }
            }
            self.host = host
            self.settingsStore = store
            await refreshRoutingFacts()
            synchronizeNextDrawingModel()
            pruneComparisonModels()
            self.bootstrap = bootstrap
            self.productReference = bootstrap.productReference
            self.saijikiBundles = bootstrap.saijikiBundles
            self.drawingLimitDefinition = bootstrap.drawingLimitDefinition
            // Server `/api/models` reads the active profile's publication on every listing. The pickers read the
            // settings copy, so it is refreshed once at start; before this only the ChatGPT settings screen did it.
            Task { [weak self] in
                await tidied.value
                await self?.synchronizePersonalPlanModels()
            }
            descriptionMeter.connect(directory: url.deletingLastPathComponent())
            self.saijiki = bootstrap.saijiki
            self.pluginWords = bootstrap.pluginWords.filter { settings.plugins?.isEnabled($0.packageID ?? "") ?? true }
            var startupCatalogError: Error?
            do { _ = try bootstrap.macroCatalog(language: instructionLanguage(for: currentInputText), settings: settings) }
            catch { startupCatalogError = error }
            maintenance.connect(app: self)
            library.onPermanentlyDeleted = { [weak self, weak maintenance] ids in
                for id in ids { self?.ddlDrafts.clear(.work(id)) }
                await maintenance?.removeDeletedWorkLogs(ids: ids, database: database)
            }
            library.onMutation = { [weak self] in await self?.refreshWorks() }
            // Web `inku-history-display-mode` and the thumbnail/list tab come back with the library.
            if let layout = display.libraryLayout.flatMap(LibraryLayout.init(rawValue:)) {
                library.layout = layout
            }
            if let grouping = LibraryModel.Grouping(rawValue: display.libraryGrouping) { library.grouping = grouping }
            library.descriptionOrder = display.libraryDescriptionOrder
            await library.connect(database: database)
            try await reloadWorks()
            // Web completeAuthentication opens the first normal history item once at startup.
            if let latest = try await database.libraryPage(limit: 1).items.first?.work, selectedWorkID == nil {
                await selectWork(latest)
            }
            status = startupCatalogError.map { "プラグインのカタログを検証できませんでした: \($0.localizedDescription)" } ?? "準備完了"
            if database.vacuumDeferred {
                status = display.message(status) + " " + display.label("空き容量が足りないためデータベースの整理を次回に延期しました。", "Database compaction was postponed until the next launch because there is not enough free space.")
            }
        } catch {
            initialized = false
            report(error)
        }
    }

    public func generate() async { await generate(parentWorkID: selectedWorkID) }

    private func generate(parentWorkID: String?, fork: Bool = false) async {
        guard fork ? canForkDescription : canGenerate, let host, let bootstrap else { return }
        if inputMode == "ddl" {
            if let work = selectedWork, work.id == parentWorkID {
                _ = await drawEditedDDL(work: work, source: ddlText, paperID: canvasID)
            } else { _ = await drawNewDDL(ddlText, presentation: .workspace) }
            return
        }
        let runningMode = inputMode
        let runningImage = runningMode == "image" ? imageInput : nil
        let freshRequest: GenerationRequest
        do {
            if runningMode == "image", let image = runningImage {
                freshRequest = try requestForImage(image, provenance: imageProvenance)
            } else {
                let parentSource = selectedWork.flatMap { $0.id == parentWorkID ? $0.effectiveSourceText : nil }
                freshRequest = try requestForCurrentInput(inputMode: runningMode, parentWorkID: parentWorkID,
                    derivationKind: DescriptionDrawDerivation.kind(hasParent: parentWorkID != nil, fork: fork,
                                                                   description: descriptionText, parentSource: parentSource))
            }
        } catch { report(error); return }
        let boxes = currentBoxes(runningMode == "image" ? .picture : .description)
        let initialStatus = runningMode == "description" && drawRoute == "read_and_draw" ? display.webCopy(sketchMode == "on" ? "readDrawReading" : "readDrawWriting", sketchMode == "on" ? "記述を読んでいます…" : "指示書を書いています…") : "生成中"
        _ = await performSerialized(status: initialStatus, singleInputMode: runningMode, clearProgressJournals: true, discardPreviousExecution: true) { [weak self] token in
            guard let self else { return }
            await self.runGeneration(host: host, bootstrap: bootstrap, token: token, parentWorkID: parentWorkID,
                                     boxes: boxes, image: runningImage, freshRequest: freshRequest)
        }
    }

    private func runGeneration(host: PipelineHost, bootstrap: Bootstrap, token: UUID, parentWorkID: String?,
                               boxes: RunBoxes, image: PreparedImageInput?, freshRequest: GenerationRequest) async {
        runBoxes = boxes
        do {
            let request = try await pinPersonalPlanRequests([freshRequest])[0]
            let view = try await host.generate(request, image: image) { [weak self] progress in
                Task { @MainActor in self?.receive(progress, token: token, models: request.models) }
            }
            await recordDescriptionFeedback(request: request, view: view)
            await notifyCommittedWork(view)
            if view.savedWorkID != nil { settleSent(boxes) }
            guard generationToken == token, !Task.isCancelled else { return }
            let saved: SavedWork?
            if let id = view.savedWorkID { saved = try await database?.work(id: id) }
            else { saved = nil }
            let context: SavedAuthoringContext?
            if let saved { context = try await host.savedAuthoringContext(workID: saved.id) }
            else { context = nil }
            guard generationToken == token, !Task.isCancelled else { return }
            if runFollowed { apply(view) }
            else { finishProviderStage(view); status = statusText(for: view) }
            if runFollowed, let work = saved {
                let writing = takenNow(boxes)
                displayWork(work, taking: writing)
                selectedContext = context
                adoptImageRecord(writing)
            } else if runFollowed {
                awaitingRun = (view.executionID, boxes)
                keepUndrawn(view, boxes, text: view.visibleDDL)
            }
            try await reloadWorks()
        } catch {
            guard generationToken == token, !Task.isCancelled else { return }
            report(error)
        }
    }

    /// The displayed work's own records of the picture and the reading, after a drawing from the boxes.
    private func adoptImageRecord(_ writing: RunWriting) {
        savedImageDDL = selectedContext?.imageDDL
        savedDescriptionDDL = selectedContext?.descriptionDDL
        guard savedImageDDL != nil, usesDrawDefaults || writing.taken.contains(.picture) else { return }
        imageInput = nil; imageFileName = ""; imageProvenanceTyped = false
        settledProvenance = imageProvenance
    }

    public func cancel() async {
        updatePhoneCompletion(.stopped)
        if phoneDrawingWait?.running == true {
            phoneDrawingWait?.cancelled = true
            phoneDrawingWait?.cancelPreflight()
        }
        guard let operation = activeOperation, !stopping else { return }
        stopping = true
        providerProgress?.finish(.cancelled, at: Date())
        status = "停止中"
        let executionID = activeExecutionID
        operation.cancel()
        if let id = executionID, let host {
            do { _ = try await host.cancel(executionID: id) }
            catch { report(error) }
        }
        await operation.value
        if let id = executionID { recordDrawingLog(executionID: id) }
    }

    /// Shows a work and puts its texts in the boxes, whatever they hold: the author was asked before (`openWorkForAuthor`).
    public func selectWork(_ work: SavedWork, adoptDrawOptions: Bool = true) async {
        await showWork(work, adoptDrawOptions: adoptDrawOptions, taking: .everything)
    }

    private func showWork(_ work: SavedWork, adoptDrawOptions: Bool = true, taking writing: RunWriting) async {
        guard let token = startShowing(work, taking: writing) else { return }
        await loadShown(work, token: token, adoptDrawOptions: adoptDrawOptions, taking: writing)
    }

    /// The batch's picture on the canvas becomes the work opened, as its tab is left: the next drawing is its child. The
    /// description, the picture tab and the next conditions stay as they are. With unsaved instructions the canvas goes
    /// back to the work they edit, and this answers false.
    @discardableResult
    func adoptBatchWork(_ work: SavedWork) -> Bool {
        guard !usesDrawDefaults, !work.trashed, !isBusy || backgroundDrawing, instructionsBox?.holdsWriting != true,
              let token = startShowing(work, taking: .none, keepsDescription: true) else { return false }
        Task {
            await loadShown(work, token: token, adoptDrawOptions: false, taking: .none, movesTabs: false)
            guard displayToken == token, selectedWorkID == work.id, let database else { return }
            // The batch's copy may be older than the trash.
            if let saved = try? await database.work(id: work.id), !saved.trashed { return }
            guard displayToken == token, selectedWorkID == work.id else { return }
            leftWorkID = work.id
            await displayedWorkLeft(next: works)
        }
        return true
    }

    private func startShowing(_ work: SavedWork, taking writing: RunWriting, keepsDescription: Bool = false) -> UUID? {
        guard !isBrowsingLocked else { return nil }
        if let currentExecutionID { discardUnsavedExecutions([currentExecutionID]) }
        stopFollowingRun()
        if !isBusy && !backgroundDrawing {
            providerProgress = nil
            errorText = nil
        }
        displayWork(work, taking: writing, loadSelectedAnnotation: false, keepsDescription: keepsDescription)
        currentExecutionID = nil
        currentView = nil
        selectedContext = nil
        savedImageDDL = nil
        patchProposalJSON = ""
        patchCandidate = ""
        completionIssues = []
        diagnosticsJSON = ""
        return displayToken
    }

    private func loadShown(_ work: SavedWork, token selectionToken: UUID, adoptDrawOptions: Bool, taking writing: RunWriting,
                           movesTabs: Bool = true) async {
        await library.loadSelectedAnnotation(workID: work.id)
        guard displayToken == selectionToken, selectedWorkID == work.id, !isBrowsingLocked else { return }
        guard let host else { return }
        let recordedMetrics = (try? await host.savedProviderMetrics(workID: work.id)) ?? []
        guard displayToken == selectionToken, selectedWorkID == work.id, !isBrowsingLocked else { return }
        providerMetrics = recordedMetrics
        do {
            let context = try await host.savedAuthoringContext(workID: work.id)
            guard displayToken == selectionToken, selectedWorkID == work.id, !isBrowsingLocked else { return }
            if let document = context.document,
               (try ExactJSON(data: document))["saijiki"].string != SaijikiEdition.current {
                throw HostError("saijiki_migration_required")
            }
            selectedContext = context
            savedImageDDL = context.imageDDL
            savedDescriptionDDL = context.descriptionDDL
            // A picture not drawn yet and a note being written stay in their tab, unless a picture's work takes it.
            let kept = unfinishedWriting()
            let keepsPictureTab = !usesDrawDefaults && (kept.contains(.picture) || kept.contains(.sourceNote))
                && (context.imageDDL == nil || !writing.taken.contains(.picture))
            if movesTabs, !keepsPictureTab { imageProvenanceTyped = false }
            let recordedTab = context.imageDDL == nil ? "describe" : "image"
            let recordedOptions = try prepareRecordedOptions(work, isImage: context.imageDDL != nil,
                                                             resolvedCatalogMode: DrawOptionsCore.resolvedCatalogMode(configuration: context.configuration))
            if adoptDrawOptions { drawSelections[recordedTab] = try DrawOptionsCore.forRecorded(recordedOptions, tab: recordedTab, defaults: drawDefaults) }
            if !movesTabs {
                // The tab the author went to stays in front, with its own box.
            } else if context.imageDDL != nil {
                if !keepsPictureTab { emptyPictureTab(note: context.imageProvenance ?? "") }
                inputMode = "image"
            } else if inputMode == "image" {
                if !keepsPictureTab { emptyPictureTab() }
                inputMode = "description"
            }
            authoringAuthority = context.authority
            authoringOrigin = context.origin
            authoringRevision = context.revision
            authoringPhase = "completed"
            let presentation = try await host.savedWorkPresentation(workID: work.id)
            guard displayToken == selectionToken, selectedWorkID == work.id, !isBrowsingLocked else { return }
            diagnosticsJSON = try presentation.diagnosticsJSON.map(Self.pretty) ?? ""
        } catch {
            guard displayToken == selectionToken, selectedWorkID == work.id, !isBrowsingLocked else { return }
            if adoptDrawOptions, let recorded = try? prepareRecordedOptions(work, isImage: false),
               let options = try? DrawOptionsCore.forRecorded(recorded, tab: "describe", defaults: drawDefaults) {
                drawSelections["describe"] = options
            }
            if (error as? HostError)?.code == "saijiki_migration_required" { errorText = failureMessage(error) }
            authoringAuthority = "legacy_unknown"
            authoringOrigin = work.ddlSourceOrigin ?? "legacy_unknown"
            authoringRevision = "0"
            authoringPhase = "saved"
            diagnosticsJSON = "この保存作品には編集用の共通コア設定がありません。保存された画像とScoreを表示しています。"
        }
    }

    private func emptyPictureTab(note: String = "") {
        imageInput = nil; imageFileName = ""; imageProvenance = note; settledProvenance = note; pictureDrawn = false
    }

    /// Shows a saved work. Every caller says what becomes of the boxes: the ones `writing` takes, and the ones without
    /// unsaved writing, get the work's text; the others keep the author's. The iPhone has no such boxes and always takes all.
    private func displayWork(_ work: SavedWork, taking writing: RunWriting, loadSelectedAnnotation: Bool = true,
                             keepsDescription: Bool = false) {
        let kept = usesDrawDefaults ? [] : unfinishedWriting(countingSent: true).filter { !writing.taken.contains($0) }
        displayToken = UUID()
        leftWorkID = nil; leftListing = nil
        let selectionToken = displayToken
        importedDDL = nil; importedMacroNames = []
        previewWork = nil
        // Instructions that stay become an edit of the work now shown: drawing them makes its child.
        if kept.contains(.instructions), let text = instructionsBox?.text {
            instructionsBox = InstructionsBox(workID: work.id, text: text, settled: work.ddl ?? "")
        } else if !usesDrawDefaults || instructionsBox?.workID != work.id { instructionsBox = nil }
        selectedWorkID = work.id
        selectedWork = work
        // Web `adoptSketch`: another work on screen brings its own prose; an edit belongs to the work it was made on.
        if loadSelectedAnnotation {
            Task { @MainActor [weak self] in
                guard let self, self.displayToken == selectionToken,
                      self.selectedWorkID == work.id, self.previewWork == nil else { return }
                await self.library.loadSelectedAnnotation(workID: work.id)
            }
        }
        providerMetrics = currentView?.savedWorkID == work.id ? currentView?.providerMetrics ?? [] : []
        if currentView?.savedWorkID != work.id, let host {
            Task { @MainActor [weak self] in
                let metrics = (try? await host.savedProviderMetrics(workID: work.id)) ?? []
                guard let self, self.displayToken == selectionToken, self.selectedWorkID == work.id,
                      self.previewWork == nil, !self.isBrowsingLocked else { return }
                self.providerMetrics = metrics
            }
        }
        currentSVG = work.svg
        visibleDDL = work.ddl ?? ""
        ddlText = work.ddl ?? ""
        if !keepsDescription, !kept.contains(.description) {
            descriptionText = work.effectiveSourceText
            settledDescription = descriptionText
        }
    }

    /// What the canvas and the panel said about the work shown before a run: a stopped run leaves none of its own.
    private struct ShownState {
        var token: UUID, view: PipelineView?, executionID: String?, svg: String, visibleDDL: String, ddlText: String
        var revision: String, authority: String, origin: String, phase: String
        var proposal: String, candidate: String, issues: [HoleCompletionIssue], diagnostics: String, metrics: [ProviderAttemptMetric]
        mutating func forgetAnswer() {
            view = nil; executionID = nil; phase = ""; proposal = ""; candidate = ""; issues = []; diagnostics = ""
        }
    }
    @ObservationIgnored private var shownBeforeRun: ShownState?

    private func shownState(discardingPrevious: Bool) -> ShownState {
        var state = ShownState(token: displayToken, view: currentView, executionID: currentExecutionID, svg: currentSVG,
                               visibleDDL: visibleDDL, ddlText: ddlText, revision: authoringRevision, authority: authoringAuthority,
                               origin: authoringOrigin, phase: authoringPhase, proposal: patchProposalJSON, candidate: patchCandidate,
                               issues: completionIssues, diagnostics: diagnosticsJSON, metrics: providerMetrics)
        // An earlier run without a work is discarded when the next one starts: it cannot be answered any more.
        if discardingPrevious, let view = currentView, view.savedWorkID == nil {
            state.forgetAnswer()
            if let work = selectedWork { state.svg = work.svg; state.visibleDDL = work.ddl ?? ""; state.ddlText = work.ddl ?? "" }
        }
        return state
    }

    private func showStateBeforeStoppedRun() {
        guard var state = shownBeforeRun, runFollowed, state.token == displayToken else { return }
        // A stopped answer cannot be given again either.
        if state.executionID != nil, state.executionID == activeExecutionID { state.forgetAnswer() }
        currentView = state.view; currentExecutionID = state.executionID; currentSVG = state.svg
        visibleDDL = state.visibleDDL; ddlText = state.ddlText
        authoringRevision = state.revision; authoringAuthority = state.authority
        authoringOrigin = state.origin; authoringPhase = state.phase
        patchProposalJSON = state.proposal; patchCandidate = state.candidate
        completionIssues = state.issues; diagnosticsJSON = state.diagnostics; providerMetrics = state.metrics
    }

    private func finishOperation(token: UUID) {
        guard generationToken == token else { return }
        if stopping || activeOperation?.isCancelled == true { showStateBeforeStoppedRun() }
        shownBeforeRun = nil
        if stopping || activeOperation?.isCancelled == true { providerProgress?.finish(.cancelled, at: Date()) }
        else if providerProgress?.outcome == .running { providerProgress?.finish(.succeeded, at: Date()) }
        if stopping { status = "停止しました" }
        activeOperation = nil
        activeExecutionID = nil
        generationToken = nil
        runBoxes = nil
        progressJournals.removeAll()
        providerModelsByExecution.removeAll()
        chatGPTFailureCodes.removeAll()
        chatGPTFailureConnection.removeAll()
        journalExecutionID = nil
        activeSingleInputMode = nil
        operationBrowsingLocked = false
        stopping = false
        isBusy = false
    }

    public func localDataDirectory() -> URL? { database?.url.deletingLastPathComponent() }
    public var stageDefaultProviderID: String {
        ProviderModelReference.split(settings.models.stage1Model, providers: settings.providers)?.providerID
            ?? ProviderModelReference.stageDefaultProviderID
    }
    /// Resolve display text from the current provider settings without changing the stored reference.
    public func modelDisplayName(_ reference: String?, empty: String = "") -> String {
        _ = providerSettingsRevision
        guard let reference, !reference.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return empty }
        return ModelNaming(providers: settings.providers, stageProvider: stageDefaultProviderID,
                           language: display.preferences.language).displayName(reference)
    }
    func reloadPluginPackages() throws {
        guard let directory = localDataDirectory() else { throw HostError("database_unavailable") }
        let updated = try Bootstrap(pluginDataDirectory: directory)
        _ = try updated.macroCatalogValue(language: instructionLanguage(for: currentInputText), settings: settings,
                                           importedPlugins: importedDDL?.plugins ?? [])
        bootstrap = updated
        pluginWords = updated.pluginWords.filter { settings.plugins?.isEnabled($0.packageID ?? "") ?? true }
    }

    public func checkPluginPackage(data: Data, isArchive: Bool) async throws -> PluginPackageCheck {
        guard !isBusy, let directory = localDataDirectory(), let bootstrap else { throw HostError("plugin_package_busy") }
        return try await PluginPackageRepository(dataDirectory: directory).check(data: data, isArchive: isArchive, bootstrap: bootstrap)
    }

    @discardableResult
    public func installPluginPackage(data: Data, isArchive: Bool, replace: Bool) async throws -> PluginPackageCheck {
        guard !isBusy, let directory = localDataDirectory(), let bootstrap else { throw HostError("plugin_package_busy") }
        let repository = PluginPackageRepository(dataDirectory: directory)
        let checked = try await repository.check(data: data, isArchive: isArchive, bootstrap: bootstrap)
        guard checked.ok else { return checked }
        guard !isBusy else { throw HostError("plugin_package_busy") }
        try repository.install(checked, replace: replace)
        try reloadPluginPackages()
        return checked
    }

    public func deletePluginPackage(_ id: String) async throws {
        guard !isBusy, let directory = localDataDirectory() else { throw HostError("plugin_package_busy") }
        let repository = PluginPackageRepository(dataDirectory: directory)
        guard try repository.load().contains(where: { $0.id == id }) else { throw HostError("plugin_package_not_found") }
        try repository.delete(id)
        var updated = await hostSettings()
        var preferences = updated.plugins ?? .init()
        preferences.disabledPackageIDs.remove(id)
        updated.plugins = preferences
        try await updateHostSettings(updated)
        try reloadPluginPackages()
    }
    /// The database file in use, once opened.
    public var databaseFileURL: URL? { database?.url }

    public func hostSettings() async -> HostSettings { settings }

    public func nextGenerationSettings() async -> HostSettings { nextGenerationHostSettings }

    public func selectSharedDrawingModel(_ reference: String) async throws {
        guard !isBusy, SettingsModel.isModelAvailable(reference, settings: settings, facts: routingFacts) else { throw HostError("drawing_model_not_available") }
        nextDrawingModelReference = reference
    }

    public func selectDemoDrawingModel(stage: Int, reference: String) async throws {
        guard !isBusy, [1, 2].contains(stage), SettingsModel.isBatchModelAvailable(reference, settings: settings, facts: routingFacts) else {
            throw HostError("drawing_model_not_available")
        }
        let next = nextDrawingModelReference
        var changed = settings
        if stage == 1 { changed.models.stage1Model = reference }
        else { changed.models.stage2Model = reference }
        try await updateHostSettings(changed)
        nextDrawingModelReference = next
    }

    private var nextGenerationHostSettings: HostSettings {
        var next = settings
        next.models.stage1Model = nextDrawingModelReference
        next.models.stage2Model = nextDrawingModelReference
        return next
    }

    public func refinementModelAvailable(_ reference: String) -> Bool {
        SettingsModel.isModelAvailable(reference, settings: settings, facts: routingFacts)
    }

    /// A refinement dialog's model row: "Not set" for a model this device cannot draw with, as the drawing defaults
    /// show (Android's "core ＋使えなければ未設定"); the paint buttons are held for the same reason.
    public func refinementModelName(_ reference: String) -> String {
        if reference.isEmpty { return display.localized("選択してください") }
        guard refinementModelAvailable(reference) else { return display.localized("未設定") }
        return modelDisplayName(reference, empty: display.localized("選択してください"))
    }

    public func refinementHostSettings(modelReference: String) throws -> HostSettings {
        guard refinementModelAvailable(modelReference) else { throw HostError("drawing_model_not_available") }
        var next = settings
        next.models.stage1Model = modelReference
        next.models.stage2Model = modelReference
        return next
    }

    /// Web model-inspection `$effect`: a saved comparison model that is no longer offered leaves the saved choice at once,
    /// not at the next tick of a checkbox.
    func pruneComparisonModels() {
        guard let saved = display.preferences.comparisonModels else { return }
        let kept = Array(saved.filter { reference in
            // An unreadable sign-in store is not evidence that its publication was removed.
            if reference.hasPrefix("chatgpt:"), routingFacts.plan == nil { return true }
            let result = try? ProviderModelReference.target(reference, providers: settings.providers, models: settings.models,
                                                             keys: routingFacts.keys, signIn: routingFacts.signIn)
            return result?["offered"] as? Bool == true
        }.prefix(4))
        if kept != saved { display.preferences.comparisonModels = kept }
    }

    private func synchronizeNextDrawingModel() {
        refreshDrawingAvailability()
        providerSettingsRevision += 1
    }

    public func updateHostSettings(_ settings: HostSettings) async throws {
        guard !isSettingsInteractionLocked, let settingsStore,
              !isBusy || settings.plugins == self.settings.plugins else { throw HostError("settings_busy_or_unavailable") }
        var settings = settings
        if self.settings.providerDefaultsInstalled == true { settings.providerDefaultsInstalled = true }
        if settings.inactiveBuiltinProviderIDs == nil { settings.inactiveBuiltinProviderIDs = self.settings.inactiveBuiltinProviderIDs }
        if let limits = settings.drawingLimits {
            guard let drawingLimitDefinition else { throw HostError("installation_unavailable") }
            settings.drawingLimits = drawingLimitDefinition.normalized(limits)
        }
        _ = try bootstrap?.macroCatalogValue(language: instructionLanguage(for: currentInputText), settings: settings, importedPlugins: importedDDL?.plugins ?? [])
        settings = try await settingsStore.save(settings)
        self.settings = settings
        await refreshRoutingFacts()
        synchronizeNextDrawingModel()
        pruneComparisonModels()
        if let bootstrap {
            pluginWords = bootstrap.pluginWords.filter { settings.plugins?.isEnabled($0.packageID ?? "") ?? true }
        }
    }

    public func drawingLimits() throws -> [String: UInt32] {
        guard let drawingLimitDefinition else { throw HostError("installation_unavailable") }
        return drawingLimitDefinition.normalized(settings.drawingLimits)
    }

    public var svgLimitMiB: Int { settings.svgLimitMiB ?? SVGGenerationLimit.recommendedMiB }

    public func updateDrawingLimits(_ limits: [String: UInt32], svgLimitMiB: Int? = nil) async throws {
        var changed = settings
        changed.drawingLimits = limits
        if let svgLimitMiB { changed.svgLimitMiB = svgLimitMiB }
        try await updateHostSettings(changed)
    }

    func refreshRoutingFacts() async {
        let current = settings
        var keys: [String: Bool] = [:]
        for provider in current.providers where provider.kind != .chatGPTPlan {
            keys[provider.id] = (try? await credentials.isConfigured(for: provider.credentialID)) == true
        }
        let plan = try? await personalRuntime?.routingPlan()
        guard current == settings else { return }
        routingFacts = .init(keys: keys, plan: plan ?? nil)
        refreshDrawingAvailability()
    }

    public func auxiliaryProvider() throws -> AuxiliaryProvider {
        guard let selectedTransport = managedTransport ?? transport,
              let auxiliaryTransport = selectedTransport as? any AuxiliaryTransport else { throw HostError("auxiliary_transport_unavailable") }
        return AuxiliaryProvider(transport: auxiliaryTransport, credentials: credentials)
    }

    public func auxiliaryDatabase() throws -> InkuDatabase {
        guard let database else { throw HostError("pipeline_unavailable") }
        return database
    }

    public func personalPlanRuntime() throws -> ChatGPTPlanRuntime {
        guard let personalRuntime else { throw HostError("pipeline_unavailable") }; return personalRuntime
    }
    public func shutdownPersonalPlan() async { await personalRuntime?.shutdown() }

    /// Copies the active ChatGPT profile's published models into the settings the model pickers read. It reads the
    /// saved publication only (no catalog or token refresh). Like the Server's `/api/models`, a failed read never
    /// writes: only a successful read (0 published models included) or a read sign-in state of "not signed in"
    /// changes the saved list, and the next model list reads again.
    public func synchronizePersonalPlanModels() async {
        guard let personalRuntime else { return }
        let publication: ChatGPTPlanPublication?
        var readFailed = false
        do { publication = try await personalRuntime.publication() } catch { publication = nil; readFailed = true }
        var signedIn: Bool?
        if readFailed, let state = try? await personalRuntime.state() {
            signedIn = SignInConnectionView.make(state: state, busy: false, attempt: .init(), code: nil,
                                                 lastOperation: nil, revocationConfirmed: nil)?.guide == true
        }
        switch Self.personalPlanMirrorAction(publicationRead: !readFailed, signedIn: signedIn) {
        case .mirror: await synchronizePersonalPlanModels(publication)
        case .clear: await synchronizePersonalPlanModels(nil)
        case .keep: break
        }
        await refreshRoutingFacts()
    }

    enum PersonalPlanMirrorAction: Equatable { case mirror, clear, keep }
    /// A failed publication read must never clear the saved list (it emptied the iPhone's models at launch).
    /// Only a known "not signed in" clears it, as the Server shows no ChatGPT group then.
    static func personalPlanMirrorAction(publicationRead: Bool, signedIn: Bool?) -> PersonalPlanMirrorAction {
        if publicationRead { return .mirror }
        return signedIn == false ? .clear : .keep
    }
    public func synchronizePersonalPlanModels(_ publication: ChatGPTPlanPublication?) async {
        let next = SettingsModel.mirroringPersonalPlan(settings, publication: publication)
        guard next != settings else { return }
        try? await updateHostSettings(next)
    }

    /// New runs pin once before journaling. A supplied pin is checked and is never replaced.
    public func pinPersonalPlanRequests(_ requests: [GenerationRequest]) async throws -> [GenerationRequest] {
        guard let personalRuntime else { throw HostError("pipeline_unavailable") }
        var freshPin: ChatGPTPlanSession?
        var pinned: [GenerationRequest] = []
        for var request in requests {
            if request.provenance?.uiLanguage == nil {
                request.provenance?.uiLanguage = display.preferences.language
            }
            if request.captureProviderIO == nil {
                request.captureProviderIO = developerModeEnabled && display.preferences.captureProviderIO == true
            }
            if request.captureProviderIO == true, !developerModeEnabled {
                throw HostError("developer_provider_observations_not_available")
            }
            // Direct DDL needs no model to compile. Keep a stable account if one is available,
            // but only a real send effect requires a usable route (including for layout options).
            if request.authoring.isDirect {
                if request.retainedDocument == nil {
                    if let session = request.chatGPTSession {
                        guard freshPin == nil || freshPin == session else { throw HostError("chatgpt_session_pin_conflict") }
                        freshPin = session
                    } else if PersonalPlanRoutingTransport.isPersonal(request.models.stage1Model, providers: request.providers)
                                || PersonalPlanRoutingTransport.isPersonal(request.models.stage2Model, providers: request.providers) {
                        if freshPin == nil { freshPin = try? await personalRuntime.pin() }
                        request.chatGPTSession = freshPin
                    }
                }
                pinned.append(request)
                continue
            }
            let stage1 = try PersonalPlanRoutingTransport.personalModel(request.models.stage1Model, providers: request.providers, models: request.models, stage: "stage1")
            let stage2 = try PersonalPlanRoutingTransport.personalModel(request.models.stage2Model, providers: request.providers, models: request.models, stage: "stage2")
            let usesPersonal = stage1 != nil || stage2 != nil
            guard usesPersonal, request.retainedDocument == nil else { pinned.append(request); continue }
            if let session = request.chatGPTSession {
                try await personalRuntime.validate(session)
                guard freshPin == nil || freshPin == session else { throw HostError("chatgpt_session_pin_conflict") }
                freshPin = session
            }
            else {
                if freshPin == nil { freshPin = try await personalRuntime.pin() }
                request.chatGPTSession = freshPin
            }
            pinned.append(request)
        }
        return pinned
    }
    private func validatePinnedRequest(_ request: GenerationRequest) async throws {
        if request.captureProviderIO == true, !developerModeEnabled {
            throw HostError("developer_provider_observations_not_available")
        }
        guard request.retainedDocument == nil, !request.authoring.isDirect else { return }
        let stage1 = try PersonalPlanRoutingTransport.personalModel(request.models.stage1Model, providers: request.providers, models: request.models, stage: "stage1")
        let stage2 = try PersonalPlanRoutingTransport.personalModel(request.models.stage2Model, providers: request.providers, models: request.models, stage: "stage2")
        let usesPersonal = stage1 != nil || stage2 != nil
        guard usesPersonal else { return }
        if let session = request.chatGPTSession { try await personalPlanRuntime().validate(session) }
        else { throw HostError("chatgpt_session_pin_required") }
    }

    public func clearPreview() async {
        guard !isBusy else { return }
        // Closing a candidate is no step away from the boxes.
        if let selectedWork { await showWork(selectedWork, adoptDrawOptions: false, taking: .none) }
        else { clearWorkOutput(emptying: []) }
    }

    func discardUnsavedExecutions(_ ids: [String]) {
        guard let host, !ids.isEmpty else { return }
        Task {
            for id in Set(ids) {
                do { _ = try await host.discardUnsavedExecution(id: id) }
                catch { NSLog("Could not clean up an unsaved execution: %@", error.localizedDescription) }
            }
        }
    }

    public func savePreview() async {
        guard !isBusy, let previewWork, let executionID = currentExecutionID, let host else { return }
        _ = await performSerialized(status: "候補を保存中") { [weak self] _ in
            guard let self else { return }
            let saved = try await host.saveCandidate(executionID: executionID)
            await self.notifySavedWork(saved)
            guard saved.id == previewWork.id else { throw HostError("candidate_identity_changed") }
            try await self.reloadWorks()
            let context = try await host.savedAuthoringContext(workID: saved.id)
            if self.runFollowed {
                self.displayWork(saved, taking: .none)
                self.selectedContext = context
                self.currentExecutionID = nil
            }
            self.status = "選択した候補を保存しました"
        }
    }

    public func savedConfiguration(workID: String) async throws -> SavedAuthoringContext {
        guard let host else { throw HostError("pipeline_unavailable") }
        let context = try await host.savedAuthoringContext(workID: workID)
        let locked = try await host.descriptionLocked(workID: workID)
        // With the state, so that a moved work is never named by the state alone.
        try? await readDescriptionHolds([workID])
        workActionStates[workID] = SavedWorkActionState(context, locked: locked)
        if context.imageDDL != nil { imageWorkProvenance[workID] = context.imageProvenance ?? "" }
        return context
    }

    /// Read once for each work, a page at a time. The iPhone shows none.
    private func readDescriptionHolds(_ workIDs: Set<String>) async throws {
        let ids = Array(workIDs.subtracting(descriptionHoldReads))
        guard !usesDrawDefaults, !ids.isEmpty, let database else { return }
        let token = workActionReadToken
        let whole = try await database.descriptionHolds(workIDs: ids), own = try await database.descriptionHoldReasons(workIDs: ids)
        guard token == workActionReadToken else { return }
        descriptionHoldReads.formUnion(ids)
        if !whole.isEmpty { descriptionHolds.merge(whole) { _, new in new } }
        if !own.isEmpty { stripDescriptionHolds.merge(own) { _, new in new } }
    }

    public func compositionRecord(work: SavedWork) async throws -> CompositionRecordSnapshot {
        guard let host else { throw HostError("pipeline_unavailable") }
        return try await host.compositionRecord(work: work)
    }

    public func descriptionLocked(workID: String) async throws -> Bool {
        guard let host else { throw HostError("pipeline_unavailable") }
        return try await host.descriptionLocked(workID: workID)
    }

    public func compositionWorkBoxes(work: SavedWork) async throws -> ExactJSON {
        guard let host else { throw HostError("pipeline_unavailable") }
        return try await host.compositionWorkBoxes(work: work)
    }

    func loadCompositionBoxes(work: SavedWork) async {
        let token = UUID(); compositionBoxToken = token
        compositionBoxWorkID = work.id; compositionBoxSource = work.ddl ?? ""; activeCompositionThing = nil
        if let cached = compositionBoxCache[work.id], cached.source == compositionBoxSource {
            compositionUnits = cached.units; return
        }
        compositionUnits = []
        guard let result = try? await compositionWorkBoxes(work: work), !Task.isCancelled,
              token == compositionBoxToken, let units = result["units"].array else { return }
        compositionUnits = units
        compositionBoxCache[work.id] = (work.ddl ?? "", units)
    }

    func clearCompositionBoxes(workID: String) {
        guard compositionBoxWorkID == workID else { return }
        compositionBoxToken = UUID(); compositionBoxWorkID = nil; compositionUnits = []; activeCompositionThing = nil; compositionQuotes = [:]
    }

    public func makeCompositionPlaceRequest(work: SavedWork, chunk: String, at: String) async throws -> GenerationRequest {
        guard let host, let parentNodeID = work.lineageNodeID else { throw HostError("lineage_parent_unavailable") }
        let result = try await host.compositionPlace(work: work, chunk: chunk, at: at)
        let context = try await savedConfiguration(workID: work.id)
        // Manual placement already chose the source. It does not ask for another composition.
        var request = try await makeRefinementRequest(work: work, kind: "layout_change",
                                                     placedDDL: result.requiredString("ddl"))
        request.noProviderEffects = true
        request.derivationMetadata = nil
        let parentConfig = try ExactJSON(data: context.configuration)
        var config = try ExactJSON(data: request.configuration)
        var options = try ExactJSON(data: request.renderOptions)
        config["compiler"]["composition_seed"] = parentConfig["compiler"]["composition_seed"]
        options["composition_seed"] = parentConfig["compiler"]["composition_seed"]
        request.configuration = config.data; request.renderOptions = options.data
        request.compositionRuleSettings = ExactJSON.object([
            "lineage_parent_node_id": .string(parentNodeID),
            "derivation_metadata": .object(["place": result["place"]])
        ]).data
        return request
    }

    public func proposeCompositionTheses(ask: ExactJSON, request: GenerationRequest, token: UUID) async throws -> (theses: [String], digest: String) {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        let pinned = try await pinPersonalPlanRequests([request])
        let result = try await host.proposeCompositionTheses(ask: ask, request: pinned[0])
        try Task.checkCancellation()
        guard generationToken == token, !stopping else { throw CancellationError() }
        return result
    }

    func savedDiagnostics(workID: String) async throws -> String {
        guard let host else { throw HostError("pipeline_unavailable") }
        let presentation = try await host.savedWorkPresentation(workID: workID)
        return try presentation.diagnosticsJSON.map(Self.pretty) ?? ""
    }

    func savedGenerationInformation(work: SavedWork) async throws -> SavedGenerationInformation {
        guard let host, let database else { throw HostError("pipeline_unavailable") }
        var presentation: SavedWorkPresentation?
        var context: SavedAuthoringContext?
        var metrics: [ProviderAttemptMetric] = []
        var providerUsage: ExactJSON?
        do {
            presentation = try await host.savedWorkPresentation(workID: work.id)
            metrics = try await host.savedProviderMetrics(workID: work.id)
            providerUsage = try await host.savedProviderUsage(workID: work.id)
            context = try await host.savedAuthoringContext(workID: work.id)
        } catch let error as HostError where ["saved_performance_context_unavailable", "saved_authoring_context_unavailable"].contains(error.code) {
            // Old work can retain its own Score/SVG without a compiler/prompt journal.
        }
        let nodeID = work.lineageNodeID ?? work.id
        let generations = try await database.lineageGenerations(nodeIDs: [nodeID])
        let edge = try await database.edge(childNodeID: nodeID)
        let annotation = try await database.libraryAnnotation(id: work.id)
        return SavedGenerationInformation(presentation: presentation, context: context, metrics: metrics,
            providerUsage: providerUsage, generation: generations[nodeID], edge: edge, annotation: annotation)
    }

    public func workActionState(for work: SavedWork) -> SavedWorkActionState? {
        if let state = workActionStates[work.id] { return state }
        return nil
    }

    public func workPresentationTitle(_ work: SavedWork) -> String {
        if let provenance = imageWorkProvenance[work.id] {
            return display.label("画像", "Image") + (provenance.isEmpty ? "" : " · " + provenance)
        }
        return LibraryWorkPresentation.title(work, untitled: display.localized("無題"))
    }

    /// Web `HistoryManager.svelte:1273`: a lineage group is named by its representative's title, else by what a work is named.
    public func groupRepresentativeTitle(_ work: SavedWork) -> String {
        work.title ?? workPresentationTitle(work)
    }

    public func loadWorkActionState(_ work: SavedWork) async {
        await loadWorkActionStates(workIDs: [work.id])
    }

    /// Export feedback must not replace a drawing operation's live progress.
    public func reportExportStatus(_ message: String) {
        guard !isBusy else { return }
        status = message
    }

    public func loadWorkActionStates(workIDs: [String]) async {
        if !Set(workIDs).isDisjoint(with: workActionReadsInFlight) {
            await withCheckedContinuation { workActionReadWaiters.append($0) }
            guard !Task.isCancelled else { return }
            await loadWorkActionStates(workIDs: workIDs)
            return
        }
        let eligible = Set(workIDs).subtracting(workActionReadsInFlight)
        let missing = eligible.filter { workActionStates[$0] == nil }
        let labelIDs = eligible.subtracting(displayLabelReads)
        guard !missing.isEmpty || !labelIDs.isEmpty || (!usesDrawDefaults && !eligible.isSubset(of: descriptionHoldReads)), let host else { return }
        let token = workActionReadToken
        let reading = Set(missing).union(labelIDs)
        workActionReadsInFlight.formUnion(reading)
        defer {
            if token == workActionReadToken { workActionReadsInFlight.subtract(reading) }
            let waiters = workActionReadWaiters
            workActionReadWaiters.removeAll()
            for waiter in waiters { waiter.resume() }
        }
        do {
            LibraryPerformanceProbe.actionSummaryRead()
            let summaries = try await host.savedAuthoringSummaries(workIDs: Array(missing))
            let locks = try await host.descriptionLocks(workIDs: Array(missing))
            var labels = try await host.savedDisplayLabels(workIDs: Array(labelIDs))
            let batchLines = try await host.savedBatchLineNumbers(workIDs: Array(labelIDs))
            try await readDescriptionHolds(eligible)
            guard token == workActionReadToken, !Task.isCancelled else { return }
            // "DDL" names a work drawn straight from instructions; moving a thing in another work saves the same origin.
            labels = labels.filter { $0.value != "DDL" || [nil, .written].contains(descriptionHolds[$0.key]) }
            let states = Dictionary(uniqueKeysWithValues: missing.map { id in
                (id, summaries[id].map { $0.isImage ? .image : SavedWorkActionState(origin: $0.origin, locked: locks[id] ?? true) } ?? .unavailable)
            })
            // Every menu observes this dictionary. Publish the page once, not once per card, and not at all when
            // nothing new came back: an unchanged write still redraws every reader.
            if !states.isEmpty { workActionStates.merge(states) { _, new in new } }
            let imageLabels = summaries.reduce(into: [String: String]()) { values, item in
                if item.value.isImage { values[item.key] = item.value.imageProvenance ?? "" }
            }
            if !imageLabels.isEmpty { imageWorkProvenance.merge(imageLabels) { _, new in new } }
            if !labels.isEmpty { savedDisplayLabels.merge(labels) { _, new in new } }
            if !batchLines.isEmpty { savedBatchLineNumbers.merge(batchLines) { _, new in new } }
            displayLabelReads.formUnion(labelIDs)
        } catch {
            guard token == workActionReadToken, !Task.isCancelled else { return }
            errorText = error.localizedDescription
        }
    }

    public func applyDDLImport(_ value: DDLPackageImport) throws {
        guard !isBusy, let bootstrap else { throw HostError("ddl_import_busy_or_unavailable") }
        let language = value.language ?? instructionLanguage(for: value.source)
        let catalog = try bootstrap.macroCatalogValue(language: language, settings: settings, importedPlugins: value.plugins)
        clearWorkOutput()
        importedDDL = value; importedMacroNames = value.names
        inputMode = "ddl"; ddlText = value.source
        if !(catalog["diagnostics"].array ?? []).isEmpty {
            diagnosticsJSON = ExactJSON.object(["catalog_diagnostics": catalog["diagnostics"]]).prettyText
        }
        status = "DDLを読み込みました。生成して保存できます。"
        if let count = value.migratedEdits {
            status += " " + display.webCopyFormat("ddlImportMigrated", "旧い歳時記から %@ 箇所を書き換えました。", count)
        }
    }

    public func placementQuery(source: String, workID: String?, draft: Data?, saved: SavedAuthoringContext? = nil,
                        imported: DDLPackageImport? = nil) async throws -> PlacementQuery {
        let live = workID != nil && currentView?.savedWorkID == workID ? currentView : nil
        let saved = saved ?? (workID != nil && selectedWorkID == workID ? selectedContext : nil)
        let resolved = imported?.language ?? instructionLanguage(for: source)
        let settings = nextGenerationHostSettings
        return try await Task.detached(priority: .userInitiated) { [bootstrap, catalogID, canvasID, seedText, wild] in
            func json(_ data: Data?) throws -> ExactJSON? { try data.map { try ExactJSON(data: $0) } }
            if let view = live {
                var context = try json(view.placementContextJSON) ?? .object([:])
                if let marker = try json(saved?.migrationPlacement) { context["migration_placement"] = marker }
                return try PlacementQuery(source: source, config: json(view.configurationJSON),
                    record: json(draft ?? view.placementRecordJSON ?? saved?.placementRecord),
                    completion: json(view.completionRangesJSON ?? saved?.completionRanges), context: context)
            }
            if workID != nil {
                guard let saved else { throw HostError("saved_authoring_context_unavailable") }
                var context = try json(saved.lawsRecords) ?? .object([:])
                context["description_ddl"] = try json(saved.descriptionDDL) ?? .null
                context["migration_placement"] = try json(saved.migrationPlacement) ?? .null
                return try PlacementQuery(source: source, config: json(saved.configuration),
                    record: json(draft ?? saved.placementRecord), completion: json(saved.completionRanges), context: context)
            }
            guard let bootstrap else { throw HostError("installation_unavailable") }
            let request = try bootstrap.request(inputMode: "ddl", source: source, description: "",
                language: resolved, catalogID: catalogID, canvasID: canvasID, seed: seedText, wild: wild,
                settings: settings, importedPlugins: imported?.plugins ?? [])
            return try PlacementQuery(source: source, config: json(request.configuration), record: json(draft))
        }.value
    }

    public func requestForCurrentInput(inputMode: String? = nil, source: String? = nil, description: String? = nil,
                                      parentWorkID: String? = nil, derivationKind: String = "new",
                                      catalogModeOverride: String? = nil, sketchOverride: SketchRequest? = nil,
                                      wildOverride: Bool? = nil) throws -> GenerationRequest {
        guard let bootstrap else { throw HostError("installation_unavailable") }
        let mode = inputMode ?? self.inputMode
        if mode == "description", !SettingsModel.isModelAvailable(nextDrawingModelReference, settings: settings, facts: routingFacts) {
            throw HostError("drawing_model_not_available")
        }
        // A locked work accepts unchanged words except for the two rereading forks.
        if parentWorkID != nil && mode == "description" && sourceLocked,
           try (CoreDerivations.rereadsUnchanged(derivationKind) || parentWorkID != selectedWorkID
            || DescriptionLabels.rewords(description ?? descriptionText, selectedWork?.effectiveSourceText ?? "")) {
            throw HostError("description_source_locked")
        }
        let sketch: SketchRequest = sketchOverride
            ?? (sketchMode == "on" ? .on : sketchMode == "supplied" ? .supplied(sketchText) : .off)
        let savedConfig = parentWorkID == selectedWorkID && parentWorkID != nil ? selectedContext?.configuration : nil
        let parent = parentWorkID == selectedWorkID ? selectedWork : nil
        let route = mode == "description" ? drawRoute : "stages"
        let review = route == "read_and_draw" && SettingsModel.isRegisteredModelAvailable(nextGenerationHostSettings.models.stage1Model, purpose: "vision", settings: nextGenerationHostSettings, facts: routingFacts)
        // The process words (P9, 2026-12-06): a new work takes the tab's choice (its default; opening a work keeps
        // it), a child its parent's record, as the Server carries a parent's to a request that leaves them out.
        let kotei = mode == "description" && (parentWorkID == nil ? currentDrawOptions.kotei == "on"
            : Self.koteiRecorded(parent ?? works.first { $0.id == parentWorkID }))
        var request = try bootstrap.request(inputMode: mode, source: source ?? ddlText,
            description: description ?? descriptionText,
            language: instructionLanguage(for: mode == "ddl" ? source ?? ddlText : description ?? descriptionText), catalogID: catalogID,
            canvasID: canvasID, seed: seedText, wild: wildOverride ?? wild, settings: nextGenerationHostSettings,
            parentWorkID: parentWorkID, derivationKind: derivationKind, catalogMode: catalogModeOverride ?? catalogMode,
            sketch: sketch, savedConfiguration: savedConfig,
            importedPlugins: mode == "ddl" && parentWorkID == nil ? importedDDL?.plugins ?? [] : [],
            route: route, readsImages: review, parentCompositionSeed: parent?.compositionSeed,
            parentCatalogID: parent?.renderColorCatalogID ?? parent?.catalogID,
            parentColorMap: parent?.renderColorMap.map { Data($0.utf8) },
            parentRenderOptions: parent == nil ? nil : selectedContext?.renderOptions,
            parentClipPolicy: parent == nil ? nil : selectedContext?.clipPolicy, kotei: kotei,
            placement: positionNotation)
        if mode == "description" { applyDescriptionRoute(&request, settings: nextGenerationHostSettings) }
        // A description records the route, sketch, composition and process words it is drawn with, a child of an
        // opened work too (the Server records every run's `host_options`); without it core records "stages".
        request.recordsDrawOptions = mode == "description" && (parentWorkID != nil || derivationKind == "new") ? true : nil
        request.autoTitle = request.recordsDrawOptions == true && parentWorkID == nil && display.preferences.autoTitle
        request.captureProviderIO = developerModeEnabled && display.preferences.captureProviderIO == true
        // Server `start`: a direct DDL drawn from the selected saved work carries its completion range record.
        if mode == "ddl", parentWorkID != nil, parentWorkID == selectedWorkID {
            request.completionRanges = selectedContext?.completionRanges
            request.lawsRecords = selectedContext?.lawsRecords
        }
        return request
    }

    public func setImageProvenanceFromUser(_ text: String) {
        imageProvenance = text
        imageProvenanceTyped = true
    }

    public func setImageInput(_ image: PreparedImageInput, fileName: String, automaticProvenance: String = "") {
        let typed = imageProvenanceTyped && !imageProvenance.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            ? imageProvenance : nil
        if selectedWork != nil { inputMode = "image" }
        imageProvenance = typed ?? automaticProvenance
        imageProvenanceTyped = typed != nil
        if typed == nil { settledProvenance = automaticProvenance }
        pictureDrawn = false
        imageInput = image; imageFileName = fileName
    }

    /// An image's bytes as the image tab reads them: the prepared input, and the provenance its file name (when it has
    /// one) and Exif give under the display choices. A photo has no file name.
    public func preparedImage(data: Data, fileName: String?) throws -> (image: PreparedImageInput, provenance: String) {
        let image = try ImageInput.prepare(data)
        let provenance = ImageProvenance.text(data: data, fileName: fileName,
                                              includeFileName: display.preferences.imageIncludeFileName ?? true,
                                              includeExif: display.preferences.imageIncludeExif ?? true,
                                              language: display.preferences.language)
        return (image, provenance)
    }

    /// Why the iPhone's camera cannot draw now (nil when it can). The camera draws with the image defaults (設定「描く
    /// ときのデフォルト」の「画像」, the author's instruction 2026-11-13) and has no model choice of its own, so its model
    /// is checked before the photo is taken, as Android checks before its capture.
    public func cameraDrawRefusal(otherRunActive: Bool) async -> CameraDrawRefusal? {
        guard initialized, database != nil, host != nil, !isBusy, !otherRunActive else { return .busy }
        // An unsaved candidate on screen stops the image tab's drawing too (`canGenerate`).
        guard !isPreview else { return .previewOpen }
        guard !phoneNeedsReview else { return .needsReview }
        let vision = drawDefaults["image"]?.models.vision ?? ""
        guard !vision.isEmpty else { return .noModel }
        guard SettingsModel.isRegisteredModelAvailable(vision, purpose: "vision", settings: settings, facts: routingFacts) else {
            return .modelUnavailable(vision)
        }
        if let provider = settings.providers.first(where: { vision.hasPrefix($0.id + ":") }), provider.requiresAPIKey,
           (try? await credentials.isConfigured(for: provider.credentialID)) == false {
            return .keyMissing(vision)
        }
        return nil
    }

    public func requestForImage(_ image: PreparedImageInput, provenance: String, canvasID: String? = nil, options: DrawOptions? = nil) throws -> GenerationRequest {
        guard let bootstrap else { throw HostError("installation_unavailable") }
        let options = options ?? currentDrawOptions
        let vision = options.models.vision ?? ""
        guard SettingsModel.isRegisteredModelAvailable(vision, purpose: "vision", settings: settings, facts: routingFacts) else { throw HostError("vision_model_not_available") }
        let selectedCanvasID = canvasID ?? options.canvasAspect
        let resolvedCanvasID = selectedCanvasID == "image" ? image.nearestFormatID : selectedCanvasID
        var request = try bootstrap.request(inputMode: "image", source: "", description: "", language: instructionLanguage(for: ""),
            catalogID: options.catalog.id, canvasID: resolvedCanvasID, seed: seedText, wild: false,
            settings: nextGenerationHostSettings, parentWorkID: nil, derivationKind: "new",
            catalogMode: options.catalog.mode, sketch: .off)
        request.authoring = .image(input: image.authoringJSON, autoCatalog: options.catalog.mode == "auto")
        request.imageProvenance = provenance
        request.models.stage1Model = vision; request.models.stage2Model = vision
        return request
    }

    func makeBatchRows(_ entries: [(Int, String)], sketchMode: String, batchRunID: String) async throws -> [BatchRow] {
        guard ["off", "on"].contains(sketchMode) else { throw HostError("invalid_batch_sketch_mode") }
        guard let bootstrap else { throw HostError("installation_unavailable") }
        guard SettingsModel.isModelAvailable(nextDrawingModelReference, settings: settings, facts: routingFacts) else {
            throw HostError("drawing_model_not_available")
        }
        let capturedSettings = nextGenerationHostSettings
        let requestedLanguage = language, uiLanguage = display.preferences.language
        let chosenCatalog = catalogID, selectedCanvas = canvasID, mode = catalogMode, seed = seedText
        let useWild = wild, route = drawRoute, composition = descriptionComposition
        // The batch tab's process words, fixed for the whole batch (Web `drawChoices.batch_text.kotei`).
        let kotei = currentDrawOptions.kotei == "on"
        let placement = drawSelections["batch_text"]?.placement ?? "words"
        let review = SettingsModel.isRegisteredModelAvailable(capturedSettings.models.stage1Model, purpose: "vision", settings: capturedSettings, facts: routingFacts)
        let captureIO = developerModeEnabled && display.preferences.captureProviderIO == true
        let autoTitleSetting = display.preferences.autoTitle
        let catalogChoices = bootstrap.catalogs.map(\.id).filter { $0 != chosenCatalog }
        let task = Task.detached {
            struct Key: Hashable { let language: String; let catalog: String }
            let languages = entries.map { InkuCore.resolveInstructionLanguage(text: $0.1, requested: requestedLanguage, fallback: uiLanguage) ?? "ja" }
            let invariant = try bootstrap.batchInvariant(languages: Set(languages), settings: capturedSettings)
            var templates: [Key: (GenerationRequest, String)] = [:]
            var rows: [BatchRow] = []
            for (index, entry) in entries.enumerated() {
                try Task.checkCancellation()
                let selected: String
                if mode == "random" {
                    guard let choice = catalogChoices.randomElement() else { throw HostError("catalog_selection_unavailable") }
                    selected = choice
                } else { selected = chosenCatalog }
                let actualSeed = seed.isEmpty ? String(UInt64.random(in: 0...((UInt64(1) << 53) - 1))) : seed
                let key = Key(language: languages[index], catalog: selected)
                var request: GenerationRequest
                if let cached = templates[key] {
                    request = cached.1 == actualSeed ? cached.0 : try bootstrap.reseedBatchRequest(cached.0, seed: actualSeed,
                        language: key.language, invariant: invariant)
                }
                else {
                    request = try bootstrap.request(inputMode: "description", source: "", description: entry.1,
                        language: key.language, catalogID: chosenCatalog, canvasID: selectedCanvas, seed: actualSeed,
                        wild: useWild, settings: capturedSettings, catalogMode: mode,
                        sketch: sketchMode == "on" ? .on : .off, batchInvariant: invariant,
                        batchSelectedCatalog: mode == "random" ? selected : nil, route: route, readsImages: route == "read_and_draw" && review,
                        kotei: kotei, placement: placement)
                    if route == "read_and_draw" {
                        request.drawRoute = route; request.descriptionComposition = composition; request.descriptionReview = review
                    }
                    request.recordsDrawOptions = true; request.captureProviderIO = captureIO
                    request.autoTitle = autoTitleSetting
                    templates[key] = (request, actualSeed)
                }
                request.authoring = .description(entry.1, autoCatalog: mode == "auto", sketch: sketchMode == "on" ? .on : .off)
                request.description = entry.1
                var provenance = request.provenance ?? GenerationProvenance()
                provenance.batchRunID = batchRunID; provenance.batchLineNumber = entry.0
                provenance.displayLabel = "#\(entry.0)"; request.provenance = provenance
                rows.append(BatchRow(line: entry.0, input: entry.1, request: request))
            }
            return rows
        }
        return try await withTaskCancellationHandler { try await task.value } onCancel: { task.cancel() }
    }

    public func requestForDemoDescription(_ description: String, sketchMode: String) throws -> GenerationRequest {
        guard let bootstrap, ["off", "on"].contains(sketchMode),
              SettingsModel.isBatchModelAvailable(settings.models.stage1Model, settings: settings, facts: routingFacts) else {
            throw HostError("drawing_model_not_available")
        }
        // Web work/state.svelte.ts:636-641: the demo follows the catalog choice but has no wild setting (`wildOverride(false)`).
        var request = try bootstrap.request(inputMode: "description", source: "", description: description,
            language: instructionLanguage(for: description), catalogID: catalogID, canvasID: canvasID, seed: seedText, wild: false,
            settings: settings, parentWorkID: nil, derivationKind: "new",
            catalogMode: catalogMode == "auto" ? "auto" : "fixed", sketch: sketchMode == "on" ? .on : .off,
            route: drawRoute, readsImages: drawRoute == "read_and_draw" && SettingsModel.isRegisteredModelAvailable(settings.models.stage1Model, purpose: "vision", settings: settings, facts: routingFacts))
        applyDescriptionRoute(&request, settings: settings)
        request.autoTitle = display.preferences.autoTitle
        return request
    }

    /// The window of new instructions replaces the description too; it is asked about before drawing.
    public func drawNewDDL(_ source: String, imported: DDLPackageImport? = nil, placementDraft: Data? = nil,
                           presentation: CanvasFitPresentation = .editor, writing: RunWriting = .newInstructions,
                           losing: [WritingField] = []) async -> Bool {
        guard !isBusy, canvasFitQuestion == nil, let bootstrap,
              !source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return false }
        do {
            let paperID = canvasID
            let fit = await chooseCanvasFit(source: source, language: imported?.language, paperID: paperID, presentation: presentation, losing: losing)
            guard fit != .cancel, !isBusy, canvasID == paperID else { return false }
            var request = try bootstrap.request(inputMode: "ddl", source: source, description: "",
                language: imported?.language ?? instructionLanguage(for: source), catalogID: catalogID, canvasID: paperID,
                seed: seedText, wild: wild, settings: nextGenerationHostSettings, parentWorkID: nil, derivationKind: "new",
                importedPlugins: imported?.plugins ?? [], canvasFit: fit.manifestValue)
            request.placementRecord = placementDraft
            request.allowPlacement = true
            request = try await pinPersonalPlanRequests([request])[0]
            let drawn = await runAutomation(request: request, singleInputMode: "ddl", writing: writing) != nil
            if !drawn, let imported, looseInstructions?.text == source { instructionsBox?.imported = imported }
            return drawn
        } catch { report(error); return false }
    }

    /// The displayed work's box is what is drawn when an editor opened on it sends its text, or the source is the box's
    /// own text. Instructions from elsewhere (another work's editor, the ones before a review) leave the box alone.
    public func drawEditedDDL(work: SavedWork, source: String,
                              paperID: String? = nil, presentation: CanvasFitPresentation = .workspace,
                              forceEdit: Bool = false, placementDraft: Data? = nil, reposition: [Int]? = nil,
                              losing: [WritingField] = []) async -> Bool {
        guard !isBusy, canvasFitQuestion == nil, !work.trashed,
              !source.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return false }
        let sendsBox = selectedWorkID == work.id && (presentation == .editor || source.utf8.elementsEqual(ddlBoxText(for: work).utf8))
        do {
            _ = try await checkedSavedAdjustmentParent(work)
            let saved = try await savedConfiguration(workID: work.id)
            let options = try ExactJSON(data: saved.renderOptions)
            let target = paperID ?? options["canvas_aspect_id"].string ?? work.renderCanvasAspectID ?? canvasID
            let unchanged = !forceEdit && placementDraft == nil && reposition == nil && source == work.ddl
                && (work.stage1Model == nil || work.stage1Model == nextDrawingModelReference)
                && (work.stage2Model == nil || work.stage2Model == nextDrawingModelReference)
            let fit = await chooseCanvasFit(source: source, language: work.instructionLangResolved, recordedWork: unchanged ? work : nil,
                                             paperID: target, presentation: presentation, losing: losing)
            guard fit != .cancel, !isBusy else { return false }
            if fit == .contain, unchanged { return await drawFittedSavedWork(work, paperID: target) }
            guard let bootstrap, let catalog = work.renderColorCatalogID ?? work.catalogID ?? options["catalog_id"].string,
                  let seed = work.renderSeed ?? options["render_seed"].string ?? options["render_seed"].number else {
                throw HostError("saved_refinement_options_unavailable")
            }
            var request = try bootstrap.request(inputMode: "ddl", source: source, description: work.effectiveSourceText,
                language: work.instructionLangResolved ?? instructionLanguage(for: source), catalogID: catalog, canvasID: target,
                seed: seed, wild: work.renderWild ?? false, settings: nextGenerationHostSettings, parentWorkID: work.id,
                derivationKind: reposition == nil ? "ddl_edit" : "placement_change", savedConfiguration: saved.configuration, canvasFit: fit.manifestValue,
                parentCompositionSeed: work.compositionSeed, parentCatalogID: work.renderColorCatalogID ?? work.catalogID,
                parentColorMap: work.renderColorMap.map { Data($0.utf8) }, parentRenderOptions: saved.renderOptions, parentClipPolicy: saved.clipPolicy)
            request.completionRanges = saved.completionRanges
            request.lawsRecords = saved.lawsRecords
            request.placementRecord = placementDraft ?? saved.placementRecord
            request.allowPlacement = true
            if let reposition {
                request.reposition = reposition
                request.derivationMetadata = ExactJSON.object([
                    "indices": .array(reposition.map { .number(String($0)) }),
                    "model_before": work.stage1Model.map(ExactJSON.string) ?? .null,
                    "model_after": request.models.stage1Model.isEmpty ? .null : .string(request.models.stage1Model)
                ]).data
            }
            request.inheritedImageDDL = saved.imageDDL
            request.imageProvenance = saved.imageProvenance
            request = try await pinPersonalPlanRequests([request])[0]
            return await runAutomation(request: request, singleInputMode: "ddl", writing: sendsBox ? .instructions : .none) != nil
        } catch { report(error); return false }
    }

    /// Demo files are independent of the history checkbox and never open a save panel per iteration.
    public func saveDemoFiles(_ work: SavedWork) async -> Bool {
        guard let directory = localDataDirectory()?.appendingPathComponent("demo-output", isDirectory: true) else { return false }
        do {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            var options = display.preferences.exportDefaults.options
            options.format = .png
            options.pixelHeight = display.preferences.exportDefaults.resolution == 0
                ? display.preferences.exportDefaults.customHeight : display.preferences.exportDefaults.resolution
            let artifacts = try await ExportService.prepare(sources: [ExportSource(work: work)], options: options)
            for artifact in artifacts { try artifact.data.write(to: directory.appendingPathComponent(artifact.name), options: .atomic) }
            let name = "inku-" + work.id
            try Data(work.svg.utf8).write(to: directory.appendingPathComponent(name + ".svg"), options: .atomic)
            status = "デモの画像を保存しました: " + directory.path
            return true
        } catch { report(error); return false }
    }

    public func saveDemoCandidate(_ work: SavedWork) async -> SavedWork? {
        guard !isBusy, previewWork?.id == work.id, let executionID = currentExecutionID, let host else { return nil }
        var result: SavedWork?
        _ = await performSerialized(status: "候補を保存中") { [weak self] _ in
            guard let self else { return }
            let saved = try await host.saveCandidate(executionID: executionID)
            guard saved.id == work.id else { throw HostError("candidate_identity_changed") }
            await self.notifySavedWork(saved)
            try await self.reloadWorks()
            result = saved
            let context = try await host.savedAuthoringContext(workID: saved.id)
            if self.runFollowed { self.displayWork(saved, taking: .none); self.selectedContext = context }
        }
        return result
    }

    /// Allocate the entire round before any drawing, keeping saved colors, locks, policies and source authority.
    public func makeDrawingAdjustmentPlans(work: SavedWork, count: Int,
                                           wildOverride: Bool? = nil,
                                           modelReference: String? = nil,
                                           recomposeMode: Recomposition.Mode = .principled) async throws -> [DrawingAdjustmentPlan] {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        guard [1, 4].contains(count) else { throw HostError("invalid_adjustment_count") }
        let drawing = nextGenerationHostSettings
        let source = try await checkedSavedAdjustmentParent(work)
        let saved = try await host.savedAuthoringContext(workID: source.id)
        try Task.checkCancellation()
        guard ["description_authoritative", "ddl_authoritative"].contains(saved.authority) else { throw HostError("saved_authoring_context_unavailable") }
        let baseOptions = try ExactJSON(data: saved.renderOptions)
        guard let catalogID = source.renderColorCatalogID ?? source.catalogID ?? baseOptions["catalog_id"].string,
              baseOptions["resolved_color_map"].object != nil else {
            throw HostError("saved_refinement_options_unavailable")
        }
        guard let document = saved.document, let ddl = source.ddl, !ddl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            throw HostError("saved_document_unavailable")
        }
        let description = source.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace)
        var models = drawing.models
        models.stage2Model = modelReference ?? drawing.models.stage2Model
        var usedSeeds = Set([source.compositionSeed].compactMap { $0 }.compactMap(UInt64.init))
        guard let bootstrap, let canvas = baseOptions["canvas_aspect_id"].string,
              let renderSeed = baseOptions["render_seed"].string ?? baseOptions["render_seed"].number else {
            throw HostError("saved_refinement_options_unavailable")
        }
        var requests: [GenerationRequest] = []
        var recompositions: [Recomposition?] = []
        let migrationPlacement = try await host.database.migrationPlacement(workID: source.id)
        for _ in 0..<count {
            var seed: UInt64
            repeat { seed = UInt64.random(in: 0...((UInt64(1) << 53) - 1)) } while usedSeeds.contains(seed)
            usedSeeds.insert(seed)
            var request = try bootstrap.request(inputMode: "ddl", source: ddl, description: description,
                language: source.instructionLangResolved ?? "ja", catalogID: catalogID, canvasID: canvas,
                seed: renderSeed, wild: wildOverride ?? source.renderWild ?? baseOptions["wild"].bool ?? false, settings: drawing,
                parentWorkID: source.id, derivationKind: "layout_change", catalogMode: "fixed", savedConfiguration: saved.configuration,
                compositionSeed: String(seed), parentCompositionSeed: source.compositionSeed,
                parentCatalogID: source.renderColorCatalogID ?? source.catalogID,
                parentColorMap: source.renderColorMap.map { Data($0.utf8) }, parentRenderOptions: saved.renderOptions, parentClipPolicy: saved.clipPolicy)
            try Self.keepColors(of: source, catalogID: catalogID, in: &request)
            let configuration = try ExactJSON(data: request.configuration)
            // Server compose: the numeric ranges are chosen again with this option's exact configuration.
            let recomposition = Recomposition.choose(configuration: configuration, source: ddl, mode: recomposeMode,
                                                     seed: String(seed), lawsRecords: saved.lawsRecords, migrationPlacement: migrationPlacement,
                                                     placementRecord: saved.placementRecord)
            let chosen = try recomposition.sourceForDrawing(display: display)
            let metadata = try SavedVariants.refinementMetadata(["kind": .string("layout_change"),
                "composition_seed": .number(String(seed)), "recompose_mode": .string(recomposeMode.rawValue)])
            // A recomposed option is a new direct DDL from the saved work; unchanged ranges keep its document.
            let retains = chosen == nil
            request.authoring = .directDDL(chosen ?? ddl); request.models = models; request.saveHistory = false
            request.retainedDocument = retains ? document : nil; request.retainedAuthority = retains ? saved.authorityJSON : nil
            request.derivationMetadata = metadata
            request.placementRecord = recomposition.placementRecord ?? saved.placementRecord
            request.allowPlacement = false
            requests.append(request)
            recompositions.append(recomposition)
            // A redraw of the saved DDL keeps the parent's completion range and laws records (Server fork).
            requests[requests.count - 1].completionRanges = saved.completionRanges
            requests[requests.count - 1].lawsRecords = saved.lawsRecords
        }
        requests = try await pinPersonalPlanRequests(requests)
        try Task.checkCancellation()
        return zip(requests, recompositions).map { request, recomposition in
            DrawingAdjustmentPlan(stage1Model: request.models.stage1Model,
                stage2Model: request.models.stage2Model.isEmpty ? nil : request.models.stage2Model, parent: source, request: request,
                recomposition: recomposition)
        }
    }

    public func prepareDrawingAdjustmentCandidate(plan: DrawingAdjustmentPlan, token: UUID) async throws -> PreparedCandidate {
        guard generationToken == token, !stopping, host != nil else { throw CancellationError() }
        _ = try await checkedSavedAdjustmentParent(plan.parent)
        try Task.checkCancellation()
        let candidate = try await generateCandidate(request: plan.request, token: token, comparison: false)
        try Task.checkCancellation()
        guard generationToken == token, !stopping else { throw CancellationError() }
        return candidate
    }

    /// The committed transaction remains authoritative if cancellation or display refresh follows it.
    public func adoptDrawingAdjustmentCandidate(candidate: PreparedCandidate, token: UUID) async throws -> SavedWork {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        let saved = try await host.saveCandidate(executionID: candidate.executionID, expectedWorkID: candidate.work.id)
        recordDrawingLog(executionID: candidate.executionID)
        await notifySavedWork(saved)
        do { try await reloadWorks() } catch { report(error) }
        guard generationToken == token, !stopping, !Task.isCancelled, runFollowed else { return saved }
        do {
            let context = try await host.savedAuthoringContext(workID: saved.id)
            let view = try? await host.restore(executionID: candidate.executionID)
            guard generationToken == token, !stopping, !Task.isCancelled, runFollowed else { return saved }
            if let view, view.savedWorkID == saved.id { apply(view) }
            else {
                diagnosticsJSON = ""
            }
            displayWork(saved, taking: .none)
            selectedContext = context
            authoringAuthority = context.authority; authoringOrigin = context.origin; authoringRevision = context.revision
            authoringPhase = "completed"
            currentExecutionID = nil; currentView = nil
            patchProposalJSON = ""; patchCandidate = ""; completionIssues = []
            status = "選択した候補を保存しました"
        } catch { report(error) }
        return saved
    }

    /// Validate the pinned parent before an option page saves or replaces any candidates.
    public func validateSavedAdjustmentParent(_ work: SavedWork) async throws {
        try Task.checkCancellation()
        _ = try await checkedSavedAdjustmentParent(work)
        try Task.checkCancellation()
    }

    private func checkedSavedAdjustmentParent(_ work: SavedWork) async throws -> SavedWork {
        guard let database, let stored = try await database.work(id: work.id), !stored.trashed,
              stored.lineageNodeID != nil else { throw HostError("saved_work_changed_or_unavailable") }
        var expected = work
        expected.starred = stored.starred; expected.trashed = stored.trashed
        guard stored == expected else { throw HostError("saved_work_changed_or_unavailable") }
        return work
    }

    /// A layout change keeps the colors the work was drawn with: a changed color arrangement lives only in the saved map.
    /// The compiler's palette is resolved from the same map, because the core refuses a render whose colors differ from it.
    private static func keepColors(of work: SavedWork, catalogID: String, in request: inout GenerationRequest) throws {
        guard let map = try work.renderColorMap.map({ try ExactJSON(data: Data($0.utf8)) }), map.object?.isEmpty == false,
              let current = try request.renderColorMaps[catalogID].map({ try ExactJSON(data: $0) }), current != map else { return }
        var config = try ExactJSON(data: request.configuration)
        var options = try ExactJSON(data: request.renderOptions)
        func recolored(_ host: ExactJSON) throws -> ExactJSON {
            var next = host
            next["palette"] = try ExactJSON(data: InkuCore.resolvePalette(ExactJSON.object([
                "color_map": map, "catalog_id": .string(catalogID), "render_seed": options["render_seed"], "background": host["background"],
            ]).data))
            if let error = next["palette"]["error"].string { throw HostError(error) }
            return next
        }
        config["compiler"]["host"] = try recolored(config["compiler"]["host"])
        if let catalogs = config["catalogs"].array {
            config["catalogs"] = .array(try catalogs.map { entry in
                guard entry["resolved"]["resolved_catalog_id"].string == catalogID else { return entry }
                var next = entry; next["resolved"] = try recolored(entry["resolved"]); return next
            })
        }
        options["resolved_color_map"] = map
        request.configuration = config.data; request.renderOptions = options.data
        request.renderColorMaps[catalogID] = map.data
    }

    public func makeRefinementRequest(work: SavedWork, kind: String,
                                      modelReference: String? = nil, catalogIDOverride: String? = nil,
                                      wildOverride: Bool? = nil, compositionForm: String? = nil,
                                      compositionMainLaw: String? = nil, compositionThesis: String? = nil,
                                      thesisSource: String? = nil, thesisPromptDigest: String? = nil,
                                      placedDDL: String? = nil) async throws -> GenerationRequest {
        guard let bootstrap else { throw HostError("installation_unavailable") }
        guard ["layout_change", "catalog_change", "model_comparison", CompositionForm.derivationKind].contains(kind) else {
            throw HostError("unknown_refinement_kind")
        }
        let formChange = kind == CompositionForm.derivationKind
        if formChange {
            guard compositionForm != nil || compositionMainLaw != nil || compositionThesis != nil,
                  compositionForm.map(CompositionForm.all.contains) ?? true else { throw HostError("invalid_authoring_options") }
        }
        let saved = try await savedConfiguration(workID: work.id)
        let config = try ExactJSON(data: saved.configuration)
        let options = try ExactJSON(data: saved.renderOptions)
        let held = try await descriptionLocked(workID: work.id)
        let reading = CoreDerivations.rereadsUnchanged(kind)
        if held && reading { throw HostError("description_source_locked") }
        let language = work.instructionLangResolved ?? config["language"].string ?? instructionLanguage(for: work.effectiveSourceText)
        guard let renderSeed = work.renderSeed ?? options["render_seed"].string ?? options["render_seed"].number,
              let canvasID = work.renderCanvasAspectID ?? options["canvas_aspect_id"].string,
              let catalogID = work.renderColorCatalogID ?? work.catalogID ?? options["catalog_id"].string else {
            throw HostError("saved_refinement_options_unavailable")
        }
        let fresh = String(UInt64.random(in: 0...((UInt64(1) << 53) - 1)))
        // Every refinement but a color change keeps the work's own catalog, not the one chosen for the next drawing (SPEC,
        // Web refinementCatalogId); a new composition form also takes a sketch (its saved one, else a new one).
        let chosenCatalog = catalogIDOverride ?? catalogID
        let description = work.effectiveSourceText
        let savedSketch = work.sketchRequested.map { $0 == "1" || $0 == "on" }
            ?? work.sketchState.map { !["off", "not_applicable"].contains($0) }
        let sketch: SketchRequest = work.sketchText.flatMap { $0.isEmpty ? nil : SketchRequest.supplied($0) }
            ?? ((formChange || (kind == "model_comparison" && savedSketch == true)) ? .on : .off)
        let route = formChange ? "read_and_draw" : (kind == "model_comparison" ? (work.drawRoute ?? saved.drawRoute ?? "stages") : "stages")
        let review = kind == "model_comparison" && config["description_ddl"]["review"].bool == true
        var request = try bootstrap.request(inputMode: reading ? "description" : "ddl", source: work.ddl ?? "", description: description,
            language: language, catalogID: chosenCatalog, canvasID: canvasID, seed: renderSeed, wild: wildOverride ?? work.renderWild ?? false,
            settings: nextGenerationHostSettings, parentWorkID: work.id, derivationKind: kind,
            catalogMode: reading && !formChange && kind != "model_comparison" ? self.catalogMode : "fixed", sketch: sketch,
            savedConfiguration: saved.configuration, compositionSeed: kind == "layout_change" ? fresh : nil,
            route: route, readsImages: review, parentCompositionSeed: work.compositionSeed,
            parentCatalogID: work.renderColorCatalogID ?? work.catalogID, parentColorMap: work.renderColorMap.map { Data($0.utf8) },
            parentRenderOptions: saved.renderOptions, parentClipPolicy: saved.clipPolicy,
            kotei: reading && Self.koteiRecorded(work), placement: describePlacement)
        if kind == "layout_change", chosenCatalog == catalogID { try Self.keepColors(of: work, catalogID: catalogID, in: &request) }
        if kind == "model_comparison" {
            request.recordsDrawOptions = true
            request.drawRoute = work.drawRoute ?? saved.drawRoute ?? "stages"
            request.descriptionComposition = work.compositionRequested.map { $0 == "1" || $0 == "on" }
                ?? (saved.descriptionDDL.flatMap { try? ExactJSON(data: $0) }?["composition"].object != nil)
            request.descriptionReview = config["description_ddl"]["review"].bool ?? false
        }
        if formChange {
            request.recordsDrawOptions = true
            request.drawRoute = "read_and_draw"; request.descriptionComposition = true
            request.descriptionCompositionForm = compositionForm
            request.descriptionCompositionMainLaw = compositionMainLaw
            request.descriptionCompositionThesis = compositionThesis
            request.compositionThesisSource = thesisSource
            request.compositionThesisPromptDigest = thesisPromptDigest
        }
        let nextConfig = try ExactJSON(data: request.configuration)
        // Web composeLayoutGeneration: the AI process chooses the ranges again by principle.
        var recomposed: String?
        if kind == "layout_change", !reading {
            if let placedDDL {
                recomposed = placedDDL
            } else if let ddl = work.ddl {
                let result = Recomposition.choose(configuration: nextConfig, source: ddl, mode: .principled, seed: fresh,
                                                  lawsRecords: saved.lawsRecords,
                                                  migrationPlacement: try await database?.migrationPlacement(workID: work.id),
                                                  placementRecord: saved.placementRecord)
                request.placementRecord = result.placementRecord
                recomposed = try result.sourceForDrawing(display: display)
            }
            if let chosen = recomposed { request.authoring = .directDDL(chosen) }
        }
        if let modelReference {
            guard !modelReference.isEmpty else { throw HostError("model_reference_missing") }
            request.models.stage1Model = modelReference; request.models.stage2Model = modelReference
        }
        if kind == "layout_change" {
            request.derivationMetadata = try SavedVariants.refinementMetadata(["kind": .string(kind),
                "composition_seed": .number(fresh), "recompose_mode": .string("principled")])
        } else if kind == "model_comparison" {
            request.derivationMetadata = try SavedVariants.refinementMetadata(["kind": .string(kind),
                "stage1_model": .string(request.models.stage1Model), "stage2_model": .string(request.models.stage2Model)])
        } else if kind == "catalog_change" {
            request.derivationMetadata = try SavedVariants.refinementMetadata(["kind": .string(kind),
                "catalog_id_from": .string(catalogID), "catalog_id_to": .string(chosenCatalog)])
        }
        if formChange || kind == "model_comparison" {
            guard let parentNodeID = work.lineageNodeID else { throw HostError("lineage_parent_unavailable") }
            var metadataSettings: ExactJSON = .object([
                "lineage_parent_node_id": .string(parentNodeID),
                "stage1_model": .string(request.models.stage1Model), "stage2_model": .string(request.models.stage2Model)
            ])
            if let compositionForm { metadataSettings["composition_form"] = .string(compositionForm) }
            if let compositionMainLaw { metadataSettings["composition_main_law"] = .string(compositionMainLaw) }
            if let compositionThesis { metadataSettings["composition_thesis"] = .string(compositionThesis) }
            if let thesisSource { metadataSettings["composition_thesis_source"] = .string(thesisSource) }
            if let thesisPromptDigest { metadataSettings["composition_thesis_prompt_digest"] = .string(thesisPromptDigest) }
            request.compositionRuleSettings = metadataSettings.data
        }
        if !reading {
            guard let document = saved.document else { throw HostError("saved_document_unavailable") }
            request.allowPlacement = false
            request.placementRecord = request.placementRecord ?? saved.placementRecord
            if recomposed == nil { request.retainedDocument = document; request.retainedAuthority = saved.authorityJSON }
            request.completionRanges = saved.completionRanges
            request.lawsRecords = saved.lawsRecords
        }
        return request
    }

    /// A saved-work edit starts a child from its pinned configuration, independently of editor restoration.
    /// `metadata` adds fields to a description edit's record (a juxtaposition's `juxtaposition`).
    public func makeSavedWorkEditRequest(work: SavedWork, mode: WorkEditMode, description: String,
                                        sketchMode: String = "off", wildOverride: Bool? = nil,
                                        metadata: [String: ExactJSON] = [:], drawingSettings: HostSettings? = nil) async throws -> GenerationRequest {
        guard !isBusy, !isPreview, database != nil else { throw HostError("authoring_busy_or_unavailable") }
        let drawing = drawingSettings ?? nextGenerationHostSettings
        let chosen = currentDrawOptions
        guard drawingSettings != nil || hasNextDrawingModel else { throw HostError("model_reference_missing") }
        let saved = try await savedWorkEditContext(work)
        let text = (mode == .description ? description : work.effectiveSourceText).trimmingCharacters(in: DescriptionLabels.descriptionWhitespace)
        let selectedLanguage = instructionLanguage(for: text)
        guard ["ja", "en"].contains(selectedLanguage) else { throw HostError("invalid_instruction_language") }
        guard !text.isEmpty else { throw HostError("description_required") }
        guard let bootstrap else { throw HostError("installation_unavailable") }
        let options = try ExactJSON(data: saved.renderOptions)
        guard let canvas = options["canvas_aspect_id"].string,
              let seed = options["render_seed"].string ?? options["render_seed"].number else { throw HostError("saved_refinement_options_unavailable") }
        let sketch: SketchRequest
        if mode == .sketch {
            guard ["off", "on"].contains(sketchMode) else { throw HostError("invalid_sketch_mode") }
            // Explicitly asking for the layer runs it anew; it never replays saved prose.
            sketch = sketchMode == "on" ? .on : .off
        } else if let prose = work.sketchText, !prose.isEmpty {
            sketch = text == work.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace) ? .supplied(prose) : .on
        } else { sketch = .off }
        let review = chosen.route == "read_and_draw" && SettingsModel.isRegisteredModelAvailable(drawing.models.stage1Model, purpose: "vision", settings: drawing, facts: routingFacts)
        var request = try bootstrap.request(inputMode: "description", source: "", description: text,
            language: selectedLanguage, catalogID: chosen.catalog.id, canvasID: canvas, seed: seed,
            wild: wildOverride ?? work.renderWild ?? options["wild"].bool ?? false, settings: drawing, parentWorkID: work.id,
            derivationKind: mode == .description ? "description_edit" : "sketch_grain_change", catalogMode: chosen.catalog.mode,
            sketch: sketch, savedConfiguration: saved.configuration, route: chosen.route, readsImages: review,
            parentCompositionSeed: work.compositionSeed, parentCatalogID: work.renderColorCatalogID ?? work.catalogID,
            parentColorMap: work.renderColorMap.map { Data($0.utf8) }, parentRenderOptions: saved.renderOptions, parentClipPolicy: saved.clipPolicy,
            kotei: Self.koteiRecorded(work), placement: describePlacement)
        request.derivationMetadata = ExactJSON.object(mode == .description
            ? metadata.merging(["edited_from_history_id": .string(work.id)]) { _, edited in edited }
            : ["edited_from_history_id": .string(work.id), "from_sketch_state": work.sketchState.map(ExactJSON.string) ?? .null,
               "to_sketch_mode": .string(sketchMode)]).data
        try Task.checkCancellation()
        // Record the route, sketch, composition, process words and catalog mode in the child's row, with either route
        // (the Server records every child's `host_options`); without it core records "stages" and the sketch as on.
        request.recordsDrawOptions = true
        request.drawRoute = chosen.route == "read_and_draw" ? "read_and_draw" : "stages"
        if chosen.route == "read_and_draw" {
            request.descriptionComposition = chosen.composition == "on"
            request.descriptionReview = SettingsModel.isRegisteredModelAvailable(request.models.stage1Model, purpose: "vision", settings: drawing, facts: routingFacts)
        }
        let pinned = try await pinPersonalPlanRequests([request])[0]
        try Task.checkCancellation()
        return pinned
    }

    private func savedWorkEditContext(_ work: SavedWork) async throws -> SavedAuthoringContext {
        guard let database, let stored = try await database.work(id: work.id), !stored.trashed,
              stored.lineageNodeID != nil else { throw HostError("saved_work_changed_or_unavailable") }
        var expected = work
        // Stars are mutable annotations, while the saved source and performance remain immutable.
        expected.starred = stored.starred
        expected.trashed = stored.trashed
        guard stored == expected else { throw HostError("saved_work_changed_or_unavailable") }
        try Task.checkCancellation()
        let context = try await savedConfiguration(workID: work.id)
        try Task.checkCancellation()
        guard ["description_authoritative", "ddl_authoritative"].contains(context.authority) else { throw HostError("saved_authoring_context_unavailable") }
        guard try await !descriptionLocked(workID: work.id) else { throw HostError("description_source_locked") }
        guard !work.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace).isEmpty else { throw HostError("description_required") }
        return context
    }

    /// Keep the displayed workspace intact until this dialog's child is actually committed.
    public func runSavedWorkEdit(request: GenerationRequest) async -> SavedWork? {
        guard let host, request.parentWorkID != nil,
              ["description_edit", "sketch_grain_change"].contains(request.derivationKind),
              request.retainedDocument == nil, case .description = request.authoring else { return nil }
        let previousExecution = currentExecutionID
        let previousView = currentView
        var result: SavedWork?
        var adopted = false
        _ = await performSerialized(status: "生成中") { [weak self] token in
            guard let self else { return }
            defer {
                if !adopted && self.runFollowed { self.currentExecutionID = previousExecution; self.currentView = previousView }
            }
            let candidate = try await self.generateCandidate(request: request, token: token, comparison: false)
            try Task.checkCancellation()
            let saved = try await self.saveComparisonCandidate(executionID: candidate.executionID, token: token)
            self.recordDrawingLog(executionID: candidate.executionID)
            result = saved
            guard self.generationToken == token, !self.stopping, !Task.isCancelled else { return }
            guard self.runFollowed else { try await self.reloadWorks(); return }
            let view = try await host.restore(executionID: candidate.executionID)
            let context = try await host.savedAuthoringContext(workID: saved.id)
            guard self.generationToken == token, !self.stopping, !Task.isCancelled else { return }
            guard self.runFollowed else { try await self.reloadWorks(); return }
            self.apply(view)
            self.displayWork(saved, taking: .none)
            self.selectedContext = context
            // This execution remains a preview writer. Future edits must fork the committed saved context.
            self.currentExecutionID = nil
            self.currentView = nil
            adopted = true
            self.status = "作品を保存しました"
        }
        return result
    }

    public func makeDemoRequest(template: GenerationRequest, description: String, randomizeSeed: Bool) throws -> GenerationRequest {
        guard case .description(_, let auto, let sketch) = template.authoring,
              template.retainedDocument == nil else { throw HostError("demo_requires_description_template") }
        var request = template
        request.authoring = .description(description, autoCatalog: auto, sketch: sketch)
        request.description = description
        guard randomizeSeed else { return request }
        let seed = String(UInt64.random(in: 0...((UInt64(1) << 53) - 1)))
        var config = try ExactJSON(data: request.configuration)
        var options = try ExactJSON(data: request.renderOptions)
        func reseed(_ host: ExactJSON) throws -> ExactJSON {
            guard let id = host["resolved_catalog_id"].string, let map = request.renderColorMaps[id] else {
                throw HostError("resolved_catalog_render_map_required")
            }
            var next = host
            next["palette"] = try ExactJSON(data: InkuCore.resolvePalette(ExactJSON.object([
                "color_map": try ExactJSON(data: map), "catalog_id": .string(id), "render_seed": .string(seed), "background": host["background"],
            ]).data))
            if let error = next["palette"]["error"].string { throw HostError(error) }
            return next
        }
        config["compiler"]["host"] = try reseed(config["compiler"]["host"])
        config["compiler"]["composition_seed"] = .string(seed)
        if config.object?["catalog_seed"] != nil { config["catalog_seed"] = .string(seed) }
        if let catalogs = config["catalogs"].array {
            config["catalogs"] = .array(try catalogs.map { entry in
                var next = entry; next["resolved"] = try reseed(entry["resolved"]); return next
            })
        }
        options["render_seed"] = .string(seed); options["composition_seed"] = .string(seed)
        request.configuration = config.data; request.renderOptions = options.data
        return request
    }

    @discardableResult
    public func performComparison(status: String, restoreDisplayStatus: Bool = false,
                                  operation: @escaping @MainActor (UUID) async throws -> Void) async -> Bool {
        let execution = currentExecutionID
        let originalWorkID = selectedWorkID
        let originalStatus = self.status
        return await performSerialized(status: status) { [weak self] token in
            defer {
                if let self, self.runFollowed {
                    self.currentExecutionID = self.selectedWorkID == originalWorkID ? execution : nil
                }
            }
            try await operation(token)
            if restoreDisplayStatus { self?.status = originalStatus }
        }
    }

    public func generateCandidate(request: GenerationRequest, token: UUID, comparison: Bool = true) async throws -> PreparedCandidate {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        updatePhoneCompletion(.started)
        var request = request; request.saveHistory = false; request.historyVisibility = "normal"
        try await validatePinnedRequest(request)
        let models = request.models
        let view = try await host.generate(request) { [weak self] progress in
            Task { @MainActor in self?.receiveCandidate(progress, token: token, comparison: comparison, models: models) }
        }
        recordDrawingLog(executionID: view.executionID)
        if generationToken == token, !stopping, !Task.isCancelled { finishProviderStage(view) }
        await recordDescriptionFeedback(request: request, view: view)
        try Task.checkCancellation()
        if view.phase == "failed", let events = try ExactJSON(data: view.eventsJSON).array,
           let failure = events.last(where: { $0["tag"].string == "failed" })?["payload"],
           failure["reason"].string == "svg_too_large" {
            throw HostError("svg_too_large", svgLimitMiB: failure["svg_limit_mib"].number.flatMap(Int.init))
        }
        guard generationToken == token, let work = view.candidateWork else {
            // The iPhone's card has nothing but this text to say why.
            if phoneSeriesRun.running, let reason = reviewReason(for: view) { throw PhoneCandidateFailure(errorDescription: reason) }
            throw HostError("comparison_candidate_requires_edit")
        }
        return PreparedCandidate(executionID: view.executionID, work: work, authority: view.authority, providerMetrics: view.providerMetrics,
                                 composition: try await host.candidateComposition(executionID: view.executionID))
    }

    public func prepareReplayComparison(work: SavedWork, token: UUID) async throws -> ReplayComparisonSnapshot {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        try Task.checkCancellation()
        _ = try await checkedSavedAdjustmentParent(work)
        try Task.checkCancellation()
        guard generationToken == token, !stopping else { throw CancellationError() }
        let snapshot = try await host.prepareReplayComparison(work: work)
        try Task.checkCancellation()
        guard generationToken == token, !stopping, snapshot.workID == work.id else { throw CancellationError() }
        _ = try await checkedSavedAdjustmentParent(work)
        try Task.checkCancellation()
        guard generationToken == token, !stopping else { throw CancellationError() }
        return snapshot
    }

    public func makeToolVariantPlans(work: SavedWork, mode: ToolChangeMode) async throws -> [ToolVariantPlan] {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        _ = try await checkedSavedAdjustmentParent(work)
        return try await host.makeToolVariantPlans(workID: work.id, mode: mode)
    }

    /// The page the work's place points at. Reading it does not move the place; `passColorArrangementPage` does.
    public func nextColorArrangementPage(work: SavedWork) async throws -> ColorArrangementPage? {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        _ = try await checkedSavedAdjustmentParent(work)
        let cursor: SavedVariantOrdinal
        switch colorArrangementCursors[work.id] ?? .next(0) {
        case .exhausted: return nil
        case .next(let value): cursor = value
        }
        return try await host.makeColorArrangementPage(workID: work.id, cursor: cursor)
    }

    /// Web `passPage`: moves the work's place past a page once every option of it is on screen. A stopped or
    /// failed page keeps its place, and the next press draws it again.
    func passColorArrangementPage(_ page: ColorArrangementPage, work: SavedWork) {
        colorArrangementCursors[work.id] = page.nextCursor.map(ColorArrangementCursor.next) ?? .exhausted
    }

    /// A page read at `cursor`; `nextColorArrangementPage`'s own place does not move.
    func colorArrangementPage(work: SavedWork, cursor: SavedVariantOrdinal) async throws -> ColorArrangementPage {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        return try await host.makeColorArrangementPage(workID: work.id, cursor: cursor)
    }

    func makeUniformToolPlans(work: SavedWork, excluding: Set<String>, count: Int) async throws -> [ToolVariantPlan] {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        return try await host.makeUniformToolPlans(workID: work.id, excluding: excluding, count: count)
    }

    func catalogColorMap(id: String) throws -> Data {
        guard let bootstrap, let canvas = canvases.first else { throw HostError("installation_unavailable") }
        return try bootstrap.replayOptions(catalogID: id, canvasID: canvas.id).colorMap
    }

    public func makeGroundVariantPlans(work: SavedWork) async throws -> [SavedScoreVariantPlan] {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        _ = try await checkedSavedAdjustmentParent(work)
        return try await host.makeGroundVariantPlans(workID: work.id)
    }

    public func prepareSavedScoreVariant(_ plan: SavedScoreVariantPlan, token: UUID) async throws -> PreparedCandidate {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        let candidate = try await host.previewSavedScoreVariant(plan)
        try Task.checkCancellation()
        guard generationToken == token, !stopping else { throw CancellationError() }
        return candidate
    }

    public func prepareToolVariant(_ plan: ToolVariantPlan, token: UUID) async throws -> PreparedCandidate {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        let candidate = try await host.previewToolVariant(plan)
        try Task.checkCancellation()
        guard generationToken == token, !stopping else { throw CancellationError() }
        return candidate
    }

    public func previewCatalogCandidate(work: SavedWork, catalogID: String, token: UUID) async throws -> PreparedCandidate {
        guard generationToken == token, !stopping, let host, let bootstrap else { throw CancellationError() }
        let context = try await savedConfiguration(workID: work.id)
        let savedOptions = try ExactJSON(data: context.renderOptions)
        guard let canvasID = work.renderCanvasAspectID ?? savedOptions["canvas_aspect_id"].string else { throw HostError("saved_canvas_unavailable") }
        let options = try bootstrap.replayOptions(catalogID: catalogID, canvasID: canvasID)
        guard let oldCatalogID = work.renderColorCatalogID ?? work.catalogID ?? savedOptions["catalog_id"].string else {
            throw HostError("saved_refinement_options_unavailable")
        }
        let metadata = try SavedVariants.refinementMetadata(["kind": .string("catalog_change"),
            "catalog_id_from": .string(oldCatalogID), "catalog_id_to": .string(catalogID)])
        let candidate = try await host.previewReplay(workID: work.id, options: options, derivationKind: "catalog_change", derivationMetadata: metadata)
        try Task.checkCancellation()
        guard generationToken == token else { throw CancellationError() }
        return candidate
    }

    func openGrab(workID: String) async throws -> HostGrabDraft {
        guard !isPreview, !stopping, let host else { throw HostError("authoring_busy_or_unavailable") }
        return HostGrabDraft(host: host, draft: try await host.grabDraft(workID: workID))
    }

    /// The moved things become one new work of the series. The caller says why it could not be saved; the app's alert does not.
    func saveGrab(_ draft: GrabDraft) async throws -> SavedWork {
        var result: Result<SavedWork, any Error> = .failure(HostError("authoring_busy_or_unavailable"))
        let ended = await performComparison(status: "選択した候補を保存中", restoreDisplayStatus: true) { token in
            guard let host = self.host else { return }
            do {
                let candidate = try await host.previewGrab(draft)
                do {
                    try Task.checkCancellation()
                    result = .success(try await self.saveComparisonCandidate(executionID: candidate.executionID, token: token))
                } catch {
                    self.discardUnsavedExecutions([candidate.executionID])
                    throw error
                }
            } catch { result = .failure(error) }
        }
        // A stop cancels the task whatever the step under way answered; a work already saved stays saved.
        if !ended, case .failure(let error) = result, (error as? HostError)?.code != "authoring_busy_or_unavailable" { throw CancellationError() }
        return try result.get()
    }

    public func saveComparisonCandidate(executionID: String, token: UUID) async throws -> SavedWork {
        guard generationToken == token, !stopping, let host else { throw CancellationError() }
        let saved = try await host.saveCandidate(executionID: executionID)
        // As adoptDrawingAdjustmentCandidate: the "saving the chosen options" line does not outlive the save.
        status = "選択した候補を保存しました"
        await notifySavedWork(saved)
        // The explicit transaction result remains authoritative if a later refresh is interrupted.
        do { try await reloadWorks() } catch { report(error) }
        return saved
    }

    /// A committed option becomes the displayed child; the author's next description remains a draft.
    public func showSavedRefinement(_ work: SavedWork) async {
        if usesDrawDefaults {
            let descriptionDraft = descriptionText
            await selectWork(work)
            descriptionText = descriptionDraft
        } else { await showWork(work, taking: .none) }
        await library.loadLineage(work: work)
    }

    /// The busy flag remains held until cancellation has drained the active task.
    @discardableResult
    public func performSerialized(status: String, background: Bool = false, locksBrowsing: Bool = false, singleInputMode: String? = nil,
                                  clearProgressJournals: Bool = false,
                                  discardPreviousExecution: Bool = false,
                                  preserveWorkspace: Bool = false,
                                  operation: @escaping @MainActor (UUID) async throws -> Void) async -> Bool {
        guard !isBusy, activeOperation == nil, database != nil else { return false }
        shownBeforeRun = background || preserveWorkspace || usesDrawDefaults ? nil : shownState(discardingPrevious: discardPreviousExecution)
        if singleInputMode != nil || discardPreviousExecution { updatePhoneCompletion(.started) }
        if discardPreviousExecution, !background, !preserveWorkspace, let currentExecutionID { discardUnsavedExecutions([currentExecutionID]) }
        let token = UUID()
        generationToken = token
        activeSingleInputMode = singleInputMode
        providerProgress = nil
        activeExecutionID = nil
        if clearProgressJournals { progressJournals.removeAll() }
        if !background && !preserveWorkspace { currentExecutionID = nil }
        backgroundDrawing = background
        operationBrowsingLocked = locksBrowsing
        runFollowed = !preserveWorkspace
        stopping = false
        isBusy = true
        errorText = nil
        self.status = status
        var succeeded = false
        let task = Task { @MainActor [weak self] in
            guard let self else { return }
            do {
                try await operation(token)
                if !Task.isCancelled { succeeded = true }
            } catch {
                if self.generationToken == token && !Task.isCancelled {
                    // A home drawing with a committed work can still encounter an error reloading the library.
                    if preserveWorkspace, self.phoneDrawingWait?.completion != nil { return }
                    if background {
                        self.automationFailureMessage = self.failureMessage(error)
                        if !self.stopping { self.providerProgress?.finish(.failed, at: Date()) }
                        self.status = "処理を完了できませんでした"
                    } else {
                        self.report(error)
                    }
                }
            }
        }
        activeOperation = task
        await task.value
        finishOperation(token: token)
        await settleLeftWork()
        return succeeded
    }

    public func runAutomation(request: GenerationRequest, image: PreparedImageInput? = nil, background: Bool = false, locksBrowsing: Bool = false,
                              singleInputMode: String? = nil,
                              phoneHome: Bool = false,
                              writing: RunWriting = .none,
                              onExecutionStarted: (@MainActor @Sendable (String) async throws -> Void)? = nil) async -> SavedWork? {
        guard let host else { return nil }
        let wait = phoneHome ? phoneDrawingWait : nil
        let source: String? = if case .directDDL(let source) = request.authoring { source } else { nil }
        let boxes = currentBoxes(writing, source: source)
        var result: SavedWork?
        _ = await performSerialized(status: "生成中", background: background, locksBrowsing: locksBrowsing, singleInputMode: singleInputMode, discardPreviousExecution: true, preserveWorkspace: phoneHome) { [weak self] token in
            guard let self else { return }
            if !background { self.runBoxes = boxes }
            self.automationFailureMessage = nil
            try await self.validatePinnedRequest(request)
            // The transport reports attempt diagnostics before core decides whether the run can continue.
            let phoneOutcome = Mutex<(diagnostic: String?, connection: Bool, savedAt: ContinuousClock.Instant?)>((nil, false, nil))
            let progressHandler: PipelineProgressHandler = { [weak self] progress in
                let instant = ContinuousClock.now
                if phoneHome {
                    switch progress {
                    case .providerDiagnostic(_, let diagnostic, let connection): phoneOutcome.withLock { $0.diagnostic = diagnostic.code; $0.connection = connection }
                    case .saved: phoneOutcome.withLock { $0.savedAt = instant }
                    default: break
                    }
                }
                Task { @MainActor in
                    self?.receivePhoneDrawing(progress, wait: wait, at: instant)
                    self?.receive(progress, token: token, models: request.models, presentProviderDiagnostic: !phoneHome)
                }
            }
            let view: PipelineView
            do {
                view = try await host.generate(request, image: image, onStarted: onExecutionStarted,
                                               phoneProcess: wait != nil, progress: progressHandler)
            } catch let failure as HostError {
                if let id = failure.workIDBeforeCompletion, let work = try await self.database?.work(id: id) {
                    await self.notifySavedWork(work)
                    self.settleSent(boxes)
                    try Task.checkCancellation()
                    try await self.reloadWorks()
                    try await self.showCommittedWork(work, host: host, background: background, detach: true, taking: self.takenNow(boxes))
                }
                throw failure
            }
            if phoneHome {
                let outcome = phoneOutcome.withLock { $0 }
                if view.phase == "completed", let id = view.savedWorkID {
                    self.receivePhoneDrawing(.changed(view), wait: wait, at: .now)
                    self.receivePhoneDrawing(.saved(executionID: view.executionID, workID: id), wait: wait, at: outcome.savedAt ?? .now)
                } else if view.phase == "failed", let code = outcome.diagnostic {
                    self.chatGPTFailureCodes[view.executionID] = code
                    self.chatGPTFailureConnection[view.executionID] = outcome.connection
                }
            }
            if phoneHome && (view.phase == "awaiting_patch_approval" || view.phase == "needs_user_edit" || !view.completionIssues.isEmpty) {
                self.phonePendingReview = view
            }
            if self.generationToken == token, !self.stopping {
                self.activeExecutionID = view.executionID
                if (!phoneHome || view.savedWorkID == nil), let message = self.drawingFailureText(view) {
                    self.automationFailureMessage = message
                    // Background batch failures belong to their original row, not the single-drawing notice.
                    // A ChatGPT failure reaches the app-wide state only when the host's scope answer says it is the connection's.
                    let onConnection = self.chatGPTFailureCodes[view.executionID] == nil || self.chatGPTFailureConnection[view.executionID] == true
                    if !background, onConnection, self.errorText == nil { self.errorText = message }
                }
                if background {
                    self.finishProviderStage(view)
                    self.status = self.statusText(for: view)
                }
            }
            await self.recordDescriptionFeedback(request: request, view: view)
            await self.notifyCommittedWork(view)
            if view.savedWorkID != nil { self.settleSent(boxes) }
            else if !background, self.runFollowed { self.awaitingRun = (view.executionID, boxes) }
            try Task.checkCancellation()
            if !background && self.runFollowed {
                self.apply(view)
                self.keepUndrawn(view, boxes, text: source ?? view.visibleDDL)
            }
            else if !background { self.finishProviderStage(view); self.status = self.statusText(for: view) }
            try await self.reloadWorks()
            if let id = view.savedWorkID, let work = try await self.database?.work(id: id) {
                try await self.showCommittedWork(work, host: host, background: background, detach: request.retainedDocument != nil,
                                                 taking: self.takenNow(boxes))
                result = work
            } else if !request.saveHistory, let work = view.candidateWork {
                if !background && self.runFollowed {
                    self.previewWork = work
                    self.providerMetrics = view.providerMetrics
                    self.status = "未保存の候補を表示しています"
                }
                result = work
            }
        }
        return result
    }

    private func showCommittedWork(_ work: SavedWork, host: PipelineHost, background: Bool, detach: Bool,
                                   taking writing: RunWriting) async throws {
        guard !background, runFollowed else { return }
        let context = try await host.savedAuthoringContext(workID: work.id)
        guard runFollowed, !Task.isCancelled else { return }
        // A retained compilation or a cancelled completion has no editable execution.
        if detach { currentExecutionID = nil; currentView = nil }
        displayWork(work, taking: writing)
        selectedContext = context
    }

    func savedAutomationWork(executionID: String) async throws -> SavedWork? {
        guard let host else { throw HostError("database_unavailable") }
        return try await host.savedWorkForExecution(executionID)
    }

    /// Detach the next drawing without erasing the author's texts, the chosen picture or the sketch.
    public func detachLineage() {
        guard !isBusy else { return }
        let mode = inputMode
        let ddl = selectedWork.map { ddlBoxText(for: $0) } ?? ddlText
        let settled = selectedWork?.ddl ?? ddl
        let sketch = sketchText
        clearWorkOutput(emptying: [])
        ddlText = ddl; inputMode = mode; sketchText = sketch
        instructionsBox = ddl.isEmpty ? nil : InstructionsBox(workID: nil, text: ddl, settled: settled)
    }

    /// Web `clearInputNow`: empties the tab it is pressed in and the instructions; the other tabs keep their boxes.
    public func newWork(resetTab: String? = nil) {
        guard !isBusy else { return }
        let tab = resetTab ?? activeDrawTab
        resetDrawOptions(tab: tab)
        clearWorkOutput(emptying: UnfinishedWriting.Tab(drawTab: tab).boxes.union([.instructions]))
    }

    private func clearWorkOutput(emptying boxes: Set<WritingField> = Set(WritingField.allCases)) {
        guard !isBusy else { return }
        let emptied = usesDrawDefaults ? Set(WritingField.allCases) : boxes
        // Instructions that stay belong to no work any more.
        if emptied.contains(.instructions) || instructionsBox?.holdsWriting != true { instructionsBox = nil }
        else { instructionsBox?.workID = nil }
        if let currentExecutionID { discardUnsavedExecutions([currentExecutionID]) }
        backgroundDrawing = false
        displayToken = UUID()
        library.clearSelectedAnnotation()
        providerProgress = nil
        providerMetrics = []
        status = "準備完了"
        selectedWork = nil
        selectedWorkID = nil
        previewWork = nil
        importedDDL = nil; importedMacroNames = []
        selectedContext = nil
        currentView = nil
        savedDescriptionDDL = nil; savedImageDDL = nil
        if emptied.contains(.picture) { emptyPictureTab(); imageProvenanceTyped = false }
        currentExecutionID = nil
        currentSVG = ""
        visibleDDL = ""
        authoringAuthority = ""
        authoringOrigin = ""
        authoringRevision = "0"
        authoringPhase = ""
        patchProposalJSON = ""
        patchCandidate = ""
        completionIssues = []
        diagnosticsJSON = ""
        errorText = nil
        inputMode = activeDrawTab == "image" ? "image" : "description"
        if emptied.contains(.description) { descriptionText = ""; settledDescription = "" }
        ddlText = ""
        sketchText = ""
    }

    public func commitDDL(wildOverride: Bool? = nil, presentation: CanvasFitPresentation = .workspace) async {
        guard canCommitDDL else { return }
        if let work = displayedWork, !work.trashed {
            _ = await drawEditedDDL(work: work, source: ddlText, presentation: presentation)
        } else if let id = currentExecutionID, wildOverride == nil {
            await performCommand(executionID: id, command: .commitUserDDL(expectedRevision: authoringRevision, source: ddlText), kind: "ddl_edit",
                                 writing: .instructions)
        } else if selectedContext != nil {
            do {
                let request = try requestForCurrentInput(inputMode: "ddl", parentWorkID: selectedWorkID, derivationKind: "ddl_edit", wildOverride: wildOverride)
                _ = await runAutomation(request: request, writing: .instructions)
            } catch { report(error) }
        }
    }

    public func approvePatch() async {
        guard !isBusy, let id = currentExecutionID,
              let bytes = patchProposalJSON.data(using: .utf8), let proposal = try? ExactJSON(data: bytes),
              let digest = proposal["proposal_digest"].string else { return }
        await performCommand(executionID: id, command: .approvePatch(expectedRevision: authoringRevision, proposalDigest: digest), kind: "ddl_edit")
    }

    public func declinePatch() async {
        guard !isBusy, let id = currentExecutionID,
              let bytes = patchProposalJSON.data(using: .utf8), let proposal = try? ExactJSON(data: bytes),
              let digest = proposal["proposal_digest"].string else { return }
        await performCommand(executionID: id, command: .declinePatch(proposalDigest: digest), kind: "ddl_edit")
    }

    /// An answer (`writing` nil) goes on with the boxes of the run it answers.
    private func performCommand(executionID: String, command: PipelineCommand, kind: String, writing: RunWriting? = nil) async {
        guard let host else { return }
        let boxes = writing.map { currentBoxes($0, source: ddlText) } ?? awaitedBoxes(executionID: executionID)
        let parentID: String?
        switch command {
        case .approvePatch, .declinePatch, .completeHoles:
            // Completion belongs to the execution that proposed it. Its original parent is already
            // pinned by the host; the currently displayed work may be unrelated or absent.
            parentID = nil
        default:
            parentID = selectedWorkID
        }
        _ = await performSerialized(status: "DDLを処理中") { [weak self] token in
            guard let self else { return }
            self.updatePhoneCompletion(.started)
            self.activeExecutionID = executionID
            self.runBoxes = boxes
            if self.runFollowed { self.currentExecutionID = executionID }
            let stage2: Bool?
            switch command {
            case .completeHoles: stage2 = true
            case .generateFromDescription: stage2 = false
            default: stage2 = nil
            }
            if let stage2 {
                let context = try await host.personalPlanContext(executionID: executionID, stage2: stage2)
                if context.required {
                    let runtime = try self.personalPlanRuntime()
                    let session: ChatGPTPlanSession
                    if let existing = context.session { try await runtime.validate(existing); session = existing }
                    else { session = try await runtime.pin() }
                    try await host.bindPersonalPlanSession(executionID: executionID, session: session)
                }
            }
            let view = try await host.perform(executionID: executionID, command: command, parentWorkID: parentID, derivationKind: kind) { [weak self] progress in
                Task { @MainActor in self?.receive(progress, token: token) }
            }
            if case .generateFromDescription(_, let description, _, _) = command {
                await self.recordDescriptionFeedback(description: description, view: view)
            }
            await self.notifyCommittedWork(view)
            if view.savedWorkID != nil { self.settleSent(boxes) }
            else if self.runFollowed { self.awaitingRun = (view.executionID, boxes) }
            try Task.checkCancellation()
            if self.runFollowed {
                self.apply(view)
                self.keepUndrawn(view, boxes, text: view.visibleDDL ?? boxes.source)
            } else { self.finishProviderStage(view); self.status = self.statusText(for: view) }
            try await self.reloadWorks()
            if self.runFollowed, let id = view.savedWorkID, let work = try await self.database?.work(id: id), self.runFollowed {
                let writing = self.takenNow(boxes)
                self.displayWork(work, taking: writing)
                let context = try await host.savedAuthoringContext(workID: id)
                if self.runFollowed {
                    self.selectedContext = context
                    if writing.taken.contains(.picture) { self.adoptImageRecord(writing) }
                }
            }
        }
    }

    /// The iPhone's direct share card reads a saved snapshot only; it never starts or stops a drawing.
    public func preparePhoneShareCard(workID: String) async throws -> ExportArtifact {
        guard let database else { throw HostError("export_busy_or_unavailable") }
        let revision = restorationRevision
        guard let work = try await database.work(id: workID), !work.trashed, !work.svg.isEmpty,
              revision == restorationRevision else { throw HostError("saved_export_work_changed") }
        var options = display.preferences.exportDefaults.options
        options.format = .shareCard
        options.pixelHeight = display.preferences.exportDefaults.resolution == 0
            ? display.preferences.exportDefaults.customHeight : display.preferences.exportDefaults.resolution
        let artifacts = try await ExportService.prepare(sources: [ExportSource(work: work)], options: options.normalized())
        guard revision == restorationRevision, let latest = try await database.work(id: workID), !latest.trashed,
              latest.renderHash == work.renderHash, latest.at == work.at, let artifact = artifacts.first else {
            throw HostError("saved_export_work_changed")
        }
        return artifact
    }

    public func prepareExportSources(works: [SavedWork], profile: String = "display", requiresPluginDefinitions: Bool = false, lineAnimation: Bool = false) async throws -> [ExportSource] {
        guard canReadSavedWorks, let host, let database else { throw HostError("export_busy_or_unavailable") }
        let exportRevision = restorationRevision
        var sources: [ExportSource] = []
        for candidate in works {
            try Task.checkCancellation()
            let work: SavedWork
            if candidate.svg.isEmpty {
                guard let full = try await database.work(id: candidate.id),
                      canReadSavedWorks, restorationRevision == exportRevision,
                      full.renderHash == candidate.renderHash, full.at == candidate.at,
                      full.trashed == candidate.trashed else {
                    throw HostError("saved_export_work_changed")
                }
                work = full
            } else { work = candidate }
            var value: ExactJSON = .object([:])
            var locks: [ExactJSON] = []
            var lineRequest: ExactJSON?
            do {
                if requiresPluginDefinitions {
                    guard let bootstrap else { throw HostError("saved_export_plugin_context_unavailable") }
                    let bytes = try await host.pluginSavedContextBytes(workID: work.id)
                    value = try bootstrap.pluginWorkContext(language: work.instructionLangResolved ?? "ja", settings: settings, kind: "saved", bytes: bytes)
                    locks = value["locks"].array ?? []
                }
                if lineAnimation {
                    let context = try await host.savedAuthoringContext(workID: work.id)
                    let animationLocks = try context.document.map { try ExactJSON(data: $0)["macro_locks"].array ?? [] } ?? []
                    lineRequest = try PipelineHost.lineAnimationRequest(work: work, context: context, locks: animationLocks)
                }
            }
            catch {
                if profile != "display" || requiresPluginDefinitions || lineAnimation { throw HostError("saved_export_plugin_context_unavailable") }
            }
            var profiles: [String: String] = [:]
            if profile != "display" { profiles[profile] = try await host.exportSVG(workID: work.id, profile: profile) }
            guard canReadSavedWorks, restorationRevision == exportRevision else { throw HostError("saved_export_work_changed") }
            sources.append(ExportSource(work: work, profiles: profiles,
                pluginDefinitions: value["definitions"].array ?? [], pluginSummaries: value["summaries"].array?.compactMap(\.string) ?? [], pluginLocks: locks,
                language: value["language"].string ?? work.instructionLangResolved, lineAnimationRequest: lineRequest))
        }
        return sources
    }

    @discardableResult
    public func backup(to url: URL, cleanup: Bool = true) async -> Bool {
        guard let database else { return false }
        let backupTime = Date()
        let saved = await performComparison(status: "バックアップ中") { [weak self] _ in
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            try Task.checkCancellation()
            try await database.backup(to: url)
            try Task.checkCancellation()
            self?.status = "バックアップを保存しました"
        }
        if saved && cleanup && display.preferences.cleanupAfterBackup {
            await cleanupAfterBackup(url: url, backupTime: backupTime)
        }
        return saved
    }

    func cleanupAfterBackup(url: URL, backupTime: Date) async {
        guard display.preferences.cleanupAfterBackup else { return }
        var preferences = display.preferences
        preferences.cleanupLastAt = Date(); preferences.cleanupLastBackup = url.lastPathComponent
        preferences.cleanupLastDeleted = 0; preferences.cleanupLastKept = 0
        preferences.cleanupLastLogsDeleted = 0
        preferences.cleanupLastSkipped = false; preferences.cleanupLastError = nil
        guard !isBusy, let database, let host else {
            preferences.cleanupLastSkipped = true; display.preferences = preferences; return
        }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let days = min(365, max(1, preferences.cleanupGraceDays))
        let cutoff = Int64(min(backupTime.timeIntervalSince1970, Date().timeIntervalSince1970 - Double(days) * 86400) * 1000)
        do {
            let ids = try await database.executionIDs(olderThan: cutoff)
            for id in ids {
                if isBusy { preferences.cleanupLastSkipped = true; break }
                let result = try await host.discardUnsavedExecution(id: id, olderThan: cutoff, backupURL: url)
                if result == .discarded { preferences.cleanupLastDeleted! += 1 }
                else { preferences.cleanupLastKept! += 1 }
            }
            if !preferences.cleanupLastSkipped! && !isBusy {
                isBusy = true
                do {
                    preferences.cleanupLastLogsDeleted = try await maintenance.removeOldLogs(olderThan: Date(timeIntervalSince1970: Double(cutoff) / 1000))
                    isBusy = false
                } catch { isBusy = false; throw error }
            } else { preferences.cleanupLastSkipped = true }
        } catch {
            if let partial = error as? LogCleanupError { preferences.cleanupLastLogsDeleted = partial.deleted }
            preferences.cleanupLastError = error.localizedDescription
        }
        // Merge only cleanup fields so changes made while the task awaited are retained.
        display.preferences.cleanupLastAt = preferences.cleanupLastAt
        display.preferences.cleanupLastBackup = preferences.cleanupLastBackup
        display.preferences.cleanupLastDeleted = preferences.cleanupLastDeleted
        display.preferences.cleanupLastKept = preferences.cleanupLastKept
        display.preferences.cleanupLastLogsDeleted = preferences.cleanupLastLogsDeleted
        display.preferences.cleanupLastSkipped = preferences.cleanupLastSkipped
        display.preferences.cleanupLastError = preferences.cleanupLastError
    }

    public func restore(from url: URL) async {
        guard !isBusy, activeOperation == nil, let database, let host else { return }
        backgroundDrawing = false
        isBusy = true
        defer { isBusy = false }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        do {
            try await host.cancelAll()
            progressJournals.removeAll()
            providerModelsByExecution.removeAll()
            chatGPTFailureCodes.removeAll()
            chatGPTFailureConnection.removeAll()
            journalExecutionID = nil
            try await database.restore(from: url)
            displayToken = UUID()
            activeExecutionID = nil
            currentExecutionID = nil
            generationToken = nil
            currentSVG = ""
            visibleDDL = ""
            selectedWorkID = nil
            selectedWork = nil
            previewWork = nil
            importedDDL = nil; importedMacroNames = []
            selectedContext = nil
            currentView = nil
            workActionStates = [:]
            descriptionHolds = [:]; stripDescriptionHolds = [:]; descriptionHoldReads = []
            imageWorkProvenance = [:]
            savedDisplayLabels = [:]
            savedBatchLineNumbers = [:]
            displayLabelReads = []
            workActionReadsInFlight = []
            workActionReadToken = UUID()
            pluginWorkContexts.removeAll()
            recordedOptionsByWork.removeAll()
            recordedOptionsResolved.removeAll()
            compositionBoxCache.removeAll()
            compositionBoxToken = UUID()
            colorArrangementCursors.removeAll()
            await library.resetAfterRestore()
            await thumbnails.synchronize()
            await forgetDraftsOfMissingWorks()
            restorationRevision &+= 1
            try await reloadWorks()
            status = "復元しました"
        } catch { report(error) }
    }

    public func exportSVG(to url: URL) async {
        guard let work = selectedWork else { return }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        do {
            let displaySVG = try ExportSource(work: work).svg(profile: "display")
            let svg = try WatermarkCore.applySVG(
                displaySVG,
                options: display.preferences.exportDefaults.options.watermark,
                work: work,
                exportKind: "svg",
                allowVisible: true
            )
            try Data(svg.utf8).write(to: url, options: .atomic)
            status = "SVGを書き出しました"
        }
        catch { report(error) }
    }

    public func importWorkPack(_ reader: WorkPackReader) async throws -> WorkPackDecision {
        guard !isBusy else { throw PersistenceError.invalidRecord("drawing in progress") }
        isBusy = true
        defer { isBusy = false }
        guard let bootstrap else { throw HostError("installation_unavailable") }
        let result = try await auxiliaryDatabase().importWorkPack(reader, renderDefaults: bootstrap.workPackRenderDefaults(),
                                                                   colorMaps: bootstrap.workPackColorMaps())
        recordedOptionsByWork.removeAll()
        recordedOptionsResolved.removeAll()
        compositionBoxCache.removeAll()
        compositionBoxToken = UUID()
        colorArrangementCursors.removeAll()
        await library.resetAfterRestore()
        await thumbnails.synchronize()
        // The import is committed: a failed reload is reported, not thrown, so the count and the close still follow.
        await refreshWorks()
        status = display.label("\(result.workIDs.count) 作品を取り込み、\(result.skipped) 作品を飛ばしました", "Imported \(result.workIDs.count) works; skipped \(result.skipped)")
        if result.skippedTrashed > 0 {
            status += display.label("（うち \(result.skippedTrashed) 作品はごみ箱にあります）", " (\(result.skippedTrashed) in the trash)")
        }
        if result.refinementContextsSkipped > 0 {
            status += display.label("。推敲の文脈を復元できなかった作品は \(result.refinementContextsSkipped) 件です。",
                                    ". Refinement data was unavailable for \(result.refinementContextsSkipped) imported works.")
        }
        return result
    }

    public func copyImage(work target: SavedWork? = nil) async {
        guard InkuPasteboard.supportsImages else { return }
        guard !isBusy, let work = target ?? displayedWork, !work.svg.isEmpty else { return }
        let executionID = currentExecutionID
        let height = min(4096, max(256, display.preferences.clipboardHeight))
        clipboardMessageKey = nil
        let copied = await performSerialized(status: "コピー画像を準備中") { [weak self] _ in
            guard let self else { return }
            defer { if self.runFollowed { self.currentExecutionID = executionID } }
            let options = self.display.preferences.clipboardExportOptions(height: height)
            let artifacts = try await ExportService.prepare(sources: [ExportSource(work: work)], options: options)
            try Task.checkCancellation()
            guard let data = artifacts.first?.data else {
                throw HostError("clipboard_image_unavailable")
            }
            try InkuPasteboard.copy(image: data)
            self.status = "画像をコピーしました（Y軸 \(height)px）"
        }
        let key = copied ? "canvasCopiedToClipboard" : "clipboardCopyFailed"
        clipboardMessageKey = key
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(copied ? 2500 : 8000))
            if self?.clipboardMessageKey == key { self?.clipboardMessageKey = nil }
        }
    }

    private func reloadWorks() async throws {
        guard let database else { return }
        works = try await database.recentMetadata(limit: 100)
        if let id = selectedWorkID {
            let selectionToken = displayToken
            let saved = try await database.work(id: id)
            if displayToken == selectionToken, selectedWorkID == id {
                if let saved {
                    if selectedWork?.trashed != saved.trashed { leftWorkID = saved.trashed ? id : nil }
                    selectedWork = saved
                } else {
                    leftWorkID = id
                    displayToken = UUID()
                    selectedWork = nil
                    selectedWorkID = nil
                    selectedContext = nil
                    currentView = nil
                    currentExecutionID = nil
                    currentSVG = ""
                    visibleDDL = ""
                }
            }
        }
        await library.refresh()
    }
    /// The view that moved works to the trash or deleted them calls this when that is done, with the works it lists. If
    /// the work shown was among them, the first of the list takes its place, unless that would replace unsaved writing:
    /// then the picture goes, and the writing stays for a next drawing without a parent. Nothing changes on a failure.
    func displayedWorkLeft(next listed: [SavedWork]) async {
        guard !usesDrawDefaults, let left = leftWorkID, let database else { leftListing = nil; return }
        // A drawing under way takes the canvas if it ends in a work; else its end settles this.
        guard !isBusy, !isBrowsingLocked else { leftListing = listed; return }
        func stillLeft() -> Bool { leftWorkID == left && (selectedWorkID == nil || selectedWorkID == left) }
        guard stillLeft() else { leftWorkID = nil; leftListing = nil; return }
        var next: SavedWork?
        for work in listed where work.id != left && !work.trashed {
            if let saved = try? await database.work(id: work.id), !saved.trashed { next = saved; break }
        }
        // What was moved in the picture went with its work.
        let writing = unfinishedWriting().filter { $0 != .moved }
        var isImage: Bool?
        if let next, writing.contains(.picture) || writing.contains(.sourceNote), let context = try? await savedConfiguration(workID: next.id) {
            isImage = context.imageDDL != nil
        }
        guard stillLeft() else { return }
        guard !isBusy, !isBrowsingLocked else { leftListing = listed; return }
        leftWorkID = nil; leftListing = nil
        if let next, UnfinishedWriting.lostByOpening(writing, imageWork: isImage, batch: false).isEmpty {
            await showWork(next, taking: .everything)
        } else { clearWorkOutput(emptying: []) }
    }

    /// After any drawing, also a failed or a stopped one: the work that went while it ran. Why it ended stays to be read.
    private func settleLeftWork() async {
        guard let listed = leftListing else { return }
        let reason = errorText, ended = status
        await displayedWorkLeft(next: listed)
        guard !isBusy, leftListing == nil else { return }
        if errorText == nil { errorText = reason }
        status = ended
    }

    public func refreshWorks() async {
        do { try await reloadWorks() } catch { report(error) }
    }
    private func recordDescriptionFeedback(request: GenerationRequest, view: PipelineView) async {
        guard request.retainedDocument == nil, case .description(let description, _, _) = request.authoring else { return }
        await recordDescriptionFeedback(description: description, view: view)
    }
    private func recordDescriptionFeedback(description: String, view: PipelineView) async {
        guard let database, let ddl = view.visibleDDL, view.candidateWork != nil || view.savedWorkID != nil else { return }
        do {
            try await Task { @MainActor in try await DescriptionFeedback.record(description: description, ddl: ddl, database: database) }.value
        } catch { errorText = "作品は生成されましたが、未読語の記録に失敗しました: \(error.localizedDescription)" }
    }
    private func notifyCommittedWork(_ view: PipelineView) async {
        guard let id = view.savedWorkID else { return }
        if let work = view.candidateWork, work.id == id { await notifySavedWork(work) }
        else if let work = try? await database?.work(id: id) { await notifySavedWork(work) }
    }
    private func notifySavedWork(_ work: SavedWork) async {
        await thumbnails.bakeSaved(work)
        guard let callback = onSavedWork else { return }
        // A separate task makes the committed snapshot independent of later caller cancellation.
        await Task { @MainActor in await callback(work) }.value
    }
    /// Web `runningStageLabel`: the laws stage and the color stage name themselves while they wait and receive.
    private func choosingStatus(comparison: Bool) -> String? {
        switch providerProgress?.stage {
        case .some(.laws): comparison ? "比較候補の法則の選択中…" : "法則の選択中…"
        case .some(.colors): comparison ? "比較候補の配色の選択中…" : "配色の選択中…"
        default: nil
        }
    }
    private func receive(_ progress: PipelineProgress, token: UUID, models: ModelSelection? = nil,
                         presentProviderDiagnostic: Bool = true) {
        recordDrawingProgress(progress)
        guard generationToken == token, !stopping else { return }
        receiveProviderProgress(progress, models: models, comparison: false)
        switch progress {
        case .changed(let view):
            if backgroundDrawing || !runFollowed { status = statusText(for: view) }
            else { apply(view) }
        case .providerAttempt(_, _, _, let deadline):
            if let stage = providerProgress?.stage, [.descriptionReading, .descriptionComposition, .descriptionWriting, .descriptionReview].contains(stage) {
                status = providerProgress?.displayTitle(display) ?? ""
            }
            else if let choosing = choosingStatus(comparison: false) { status = choosing }
            else { status = providerProgress?.stage == .composition ? "構図を読んでいます" : "モデルの応答待ち（期限 \(deadline.formatted(date: .omitted, time: .standard))）" }
        case .transportBytes(_, let count):
            if let stage = providerProgress?.stage, [.descriptionReading, .descriptionComposition, .descriptionWriting, .descriptionReview].contains(stage) {
                status = providerProgress?.displayTitle(display) ?? ""
            }
            else if let choosing = choosingStatus(comparison: false) { status = choosing }
            else { status = providerProgress?.stage == .composition ? "構図の応答を受信中" : "応答を受信中（\(count) bytes）" }
        case .providerDiagnostic(let id, let diagnostic, let connection):
            if presentProviderDiagnostic { receive(diagnostic, executionID: id, connection: connection) }
        case .providerMetric, .runProgress: break
        case .saved(_, _): status = "作品を保存しました"
        }
    }
    private func receiveCandidate(_ progress: PipelineProgress, token: UUID, comparison: Bool = true, models: ModelSelection? = nil) {
        recordDrawingProgress(progress)
        guard generationToken == token, !stopping else { return }
        receiveProviderProgress(progress, models: models, comparison: comparison)
        switch progress {
        case .changed(let view): if runFollowed { currentExecutionID = view.executionID }
        case .providerAttempt(_, _, _, let deadline):
            if let choosing = choosingStatus(comparison: comparison) { status = choosing }
            else if providerProgress?.stage == .composition { status = comparison ? "比較候補の構図を読んでいます" : "構図を読んでいます" }
            else { status = comparison ? "比較候補のモデル応答待ち（期限 \(deadline.formatted(date: .omitted, time: .standard))）" : "モデルの応答待ち（期限 \(deadline.formatted(date: .omitted, time: .standard))）" }
        case .transportBytes(_, let count):
            if let choosing = choosingStatus(comparison: comparison) { status = choosing }
            else if providerProgress?.stage == .composition { status = comparison ? "比較候補の構図の応答を受信中" : "構図の応答を受信中" }
            else { status = comparison ? "比較候補を受信中（\(count) bytes）" : "応答を受信中（\(count) bytes）" }
        case .providerDiagnostic(let id, let diagnostic, let connection): receive(diagnostic, executionID: id, connection: connection)
        case .providerMetric, .runProgress: break
        case .saved: break
        }
    }
    /// Web words a ChatGPT plan failure with `chatgptStatus(code)`.
    func receive(_ diagnostic: ChatGPTPlanDiagnostic, executionID: String, connection: Bool) {
        chatGPTFailureCodes[executionID] = diagnostic.code
        chatGPTFailureConnection[executionID] = connection
        // The run's own screen always shows the failure (`chatGPTFailureCodes`); the app-wide state only when it is the connection's.
        // The iPhone's series says it on the option's card.
        guard connection, !phoneSeriesRun.running else { return }
        errorText = ChatGPTStatusCopy.text(diagnostic.code, language: display.preferences.language)
    }
    func receiveProviderProgress(_ progress: PipelineProgress, models: ModelSelection?, comparison: Bool) {
        switch progress {
        case .runProgress(let id, let data):
            guard let value = try? ExactJSON(data: data), value["run_progress"].object != nil else { break }
            if progressJournals[id] == nil { progressJournals[id] = RunProgressJournal(report: value["run_progress"]) }
            else { progressJournals[id]?.report = value["run_progress"] }
        case .providerAttempt(let id, let report, let beganAt, let deadline):
            activeExecutionID = id
            if let models { providerModelsByExecution[id] = models }
            if let next = ProviderProgressSnapshot.start(executionID: id, report: report, beganAt: beganAt,
                deadline: deadline, models: models ?? providerModelsByExecution[id], comparison: comparison, previous: providerProgress) {
                providerProgress = next
            }
        case .changed(let view):
            activeExecutionID = view.executionID
            if let models { providerModelsByExecution[view.executionID] = models }
            finishProviderStage(view)
        case .transportBytes(let id, let bytes):
            if providerProgress?.executionID == id { providerProgress?.receive(bytes: bytes) }
        case .providerMetric(let id, let metric):
            if providerProgress?.executionID == id { providerProgress?.receive(metric: metric) }
            if progressJournals[id] == nil { progressJournals[id] = RunProgressJournal(report: .object([:])) }
            progressJournals[id]?.receive(metric)
        case .providerDiagnostic, .saved: break
        }
    }

    public func drawingLogs() async throws -> [DrawingLogRecord] {
        guard let host else { throw HostError("database_unavailable") }
        return try await host.drawingLogs()
    }

    /// Checks and inspectors request these durable outputs only when they need them.
    public func outputSnapshot() async -> OutputSnapshot {
        let score = displayedWork?.score ?? currentView?.scoreJSON.map { String(decoding: $0, as: UTF8.self) } ?? ""
        if let view = currentView {
            let restored: PipelineView
            if let host, let value = try? await host.restore(executionID: view.executionID) { restored = value }
            else { restored = view }
            let prompt = restored.promptJSON.flatMap { try? Self.pretty($0) } ?? ""
            let events = (try? Self.pretty(restored.eventsJSON)) ?? String(decoding: restored.eventsJSON, as: UTF8.self)
            return OutputSnapshot(prompt: prompt, promptAvailability: prompt.isEmpty ? .notRecorded : .recorded,
                                  events: events, score: score)
        }
        guard let host, let work = selectedWork else {
            return OutputSnapshot(prompt: "", promptAvailability: .unavailable, events: "", score: score)
        }
        do {
            let presentation = try await host.savedWorkPresentation(workID: work.id)
            let prompt = try presentation.promptJSON.map(Self.pretty) ?? ""
            let events = try presentation.eventsJSON.map(Self.pretty) ?? ""
            return OutputSnapshot(prompt: prompt, promptAvailability: presentation.promptJSON == nil ? .notRecorded : .recorded,
                                  events: events, score: score)
        } catch {
            return OutputSnapshot(prompt: "", promptAvailability: .unavailable, events: "", score: score)
        }
    }

    private func recordDrawingProgress(_ progress: PipelineProgress) {
        // Durable logs outlive the UI token, including delayed terminal callbacks after Stop.
        switch progress {
        case .changed(let view): recordDrawingLog(executionID: view.executionID)
        case .providerMetric(let id, _): recordDrawingLog(executionID: id)
        default: break
        }
    }

    private func recordDrawingLog(executionID: String) {
        guard display.preferences.saveResultLog, let host, let callback = onDrawingLog else { return }
        // Read durable public facts, independent of UI selection and the caller's cancellation.
        Task { @MainActor in
            do {
                if let record = try await host.drawingLog(executionID: executionID) { await callback(record) }
            } catch { self.errorText = "描画ログを読み込めませんでした。" }
        }
    }
    private func finishProviderStage(_ view: PipelineView) {
        if providerProgress?.executionID == view.executionID {
            if let metric = view.providerMetrics.last(where: { $0.action == providerProgress?.action && Int($0.identity.attempt) == providerProgress?.attempt }) {
                providerProgress?.receive(metric: metric)
            }
            providerProgress?.changed(phase: view.phase, at: Date())
        }
    }

    /// Raw IO is fetched only by an explicit developer inspector action, never by the normal metric path.
    public func savedProviderObservations(workID: String) async throws -> [ProviderAttemptObservation] {
        guard developerModeEnabled, let host else { throw HostError("developer_provider_observations_not_available") }
        return try await host.savedProviderObservations(workID: workID)
    }
    public func providerObservations(executionID: String) async throws -> [ProviderAttemptObservation] {
        guard developerModeEnabled, let host else { throw HostError("developer_provider_observations_not_available") }
        return try await host.providerObservations(executionID: executionID)
    }
    private func apply(_ view: PipelineView) {
        finishProviderStage(view)
        currentView = view
        currentExecutionID = view.executionID
        if isBusy, view.savedWorkID == displayedWork?.id { providerMetrics = view.providerMetrics }
        if let ddl = view.visibleDDL, ddl != visibleDDL {
            visibleDDL = ddl
            ddlText = ddl
        }
        if let svg = view.svg { currentSVG = svg }
        else if view.renderInvalidated { currentSVG = "" }
        authoringRevision = view.revision
        authoringAuthority = view.authority
        authoringOrigin = view.origin
        authoringPhase = view.phase
        completionIssues = view.completionIssues
        if let bytes = view.patchProposalJSON {
            if formattedPatch?.bytes != bytes {
                let text = (try? Self.pretty(bytes)) ?? String(decoding: bytes, as: UTF8.self)
                let candidate = (try? ExactJSON(data: bytes))?["candidate"]["source"].string ?? ""
                formattedPatch = (bytes, text, candidate)
            }
            patchProposalJSON = formattedPatch?.text ?? ""
            patchCandidate = formattedPatch?.candidate ?? ""
        } else {
            patchProposalJSON = ""
            patchCandidate = ""
        }
        if let bytes = view.deliveryJSON {
            if formattedDelivery?.bytes != bytes {
                formattedDelivery = (bytes, (try? Self.pretty(bytes)) ?? String(decoding: bytes, as: UTF8.self))
            }
            let newDiagnostics = formattedDelivery?.text ?? ""
            if newDiagnostics != diagnosticsJSON { diagnosticsJSON = newDiagnostics }
        }
        status = statusText(for: view)
    }
    /// Web PipelineStatus prints `pipelineAttentionText` for a failed run, not a bare "failed".
    private func statusText(for view: PipelineView) -> String {
        if let failure = drawingFailureText(view) { return failure }
        if view.phase == "score_ready", drawRoute == "read_and_draw", activeSingleInputMode == "description" { return display.webCopy("readDrawSaving", "作品を保存しています…") }
        switch view.actionTag {
        case "read_description": return display.webCopy("readDrawReading", "記述を読んでいます…")
        case "compose_description": return display.webCopy("readDrawComposing", "構図と法則を決めています…")
        case "write_description_ddl": return display.webCopy("readDrawWriting", "指示書を書いています…")
        case "review_description_ddl": return display.webCopy("readDrawReviewing", "描いた画を見て直しています…")
        case "select_image_catalog": return display.webCopy("imageSelectingCatalog", "画像から色カタログを選んでいます…")
        case "write_image_ddl": return display.webCopy("imageWritingDdl", "画像から指示書を書いています…")
        case "draw_image_review": return display.localized("見比べる画を描いています…")
        case "review_image_ddl": return display.webCopy("imageReviewingDdl", "画像と描いた画を見比べています…")
        default:
            if view.phase == "score_ready", drawRoute == "read_and_draw" { return display.webCopy("readDrawSaving", "作品を保存しています…") }
            return Self.phaseStatus(view.phase)
        }
    }
    func drawingFailureText(_ view: PipelineView) -> String? {
        guard let text = DrawingFailureMessage.text(for: view, language: display.preferences.language,
                                   chatGPTCode: chatGPTFailureCodes[view.executionID], copy: { key, fallback in self.display.webCopy(key, fallback) }) else { return nil }
        if let delivery = view.deliveryJSON, let document = try? ExactJSON(data: delivery),
           ["upstream_diagnostics", "downstream_diagnostics", "resource_omissions", "relation_omissions", "render_warnings", "catalog_diagnostics"].contains(where: { !(document[$0].array ?? []).isEmpty }) {
            return text + "\n" + PipelineDiagnosticText.formatDocument(String(decoding: delivery, as: UTF8.self), display: display, pluginWords: pluginWords)
        }
        return text
    }
    private static func phaseStatus(_ phase: String) -> String {
        [
            "authoring_started": "生成を開始しました", "awaiting_llm": "モデルの応答待ち",
            "awaiting_visible_ddl_commit": "DDLを確認しています", "awaiting_patch_approval": "補完案の承認待ち",
            "score_ready": "描画中", "completed": "生成を完了しました",
            "needs_user_edit": "DDLを編集してください", "failed": "生成できませんでした",
            "cancelled": "停止しました",
        ][phase] ?? "処理中"
    }
    /// Web restores the catalog, paper and wild choice at start-up; a saved catalog or paper that is gone is the default.
    private func restoreNextConditions() {
        do {
            drawDefaults = try DrawOptionsCore.normalized(settings: settings, preferences: display.preferences,
                                                           colorIDs: catalogs.map(\.id))
            drawSelections = drawDefaults
        } catch { report(error) }
    }

    func initializePhoneDrawDefaults() {
        guard !phoneDefaultsInitialized else { return }
        phoneDefaultsInitialized = true
        guard display.preferences.drawDefaults == nil else { return }
        var options = drawDefaults
        // Before the catalog is known the preferred model is the start; `adoptPhoneChatGPTDefaultIfNeeded` replaces it
        // from the catalog when that model is not offered.
        options["describe"]?.models.stage1 = PhoneChatGPTDefault.preferredReference
        options["describe"]?.models.stage2 = PhoneChatGPTDefault.preferredReference
        drawDefaults = options
        drawSelections["describe"] = options["describe"]
    }

    func phoneDrawingAvailability() async -> (hasConnection: Bool, keyMissing: Bool, chatGPT: Bool, signedIn: Bool, available: Bool) {
        let reference = drawDefaults["describe"]?.models.stage1 ?? ""
        let provider = settings.providers.first { reference.hasPrefix($0.id + ":") }
        let missing = if let provider, provider.requiresAPIKey {
            (try? await credentials.isConfigured(for: provider.credentialID)) == false
        } else { false }
        let chatGPT = reference.hasPrefix("chatgpt:")
        let state = chatGPT ? try? await personalPlanRuntime().state() : nil
        let signedIn = !chatGPT || (SignInConnectionView.make(state: state, busy: false, attempt: .init(), code: nil,
                                                               lastOperation: nil, revocationConfirmed: nil)?.guide == true)
        return (!settings.providers.isEmpty, missing, chatGPT, signedIn, SettingsModel.isModelAvailable(reference, settings: settings, facts: routingFacts))
    }

    /// The iPhone offers no model of a connection that needs an API key and has none.
    func phoneUsableProviders(_ providers: [ProviderSettings]) async -> [ProviderSettings] {
        var usable: [ProviderSettings] = []
        for provider in providers {
            if provider.requiresAPIKey, (try? await credentials.isConfigured(for: provider.credentialID)) == false { continue }
            usable.append(provider)
        }
        return usable
    }

    static func shouldAdoptPhoneChatGPTDefault(available: Bool, keyMissing: Bool, candidateInCatalog: Bool) -> Bool {
        (!available || keyMissing) && candidateInCatalog
    }

    func adoptPhoneChatGPTDefaultIfNeeded() async throws {
        let availability = await phoneDrawingAvailability()
        let runtime = try personalPlanRuntime()
        let publication = try await runtime.publication()
        let candidate = PhoneChatGPTDefault.pick(publication.models, purposes: publication.purposes(of:), wanted: "llm")
        guard let modelID = candidate?.id,
              Self.shouldAdoptPhoneChatGPTDefault(available: availability.available, keyMissing: availability.keyMissing,
                                                  candidateInCatalog: true) else { return }
        try await publishPhoneChatGPTModel(modelID, purpose: "llm", runtime: runtime, publication: publication)
        await refreshRoutingFacts()
        guard SettingsModel.isModelAvailable("chatgpt:" + modelID, settings: settings, facts: routingFacts) else { return }
        var defaults = drawDefaults
        defaults["describe"]?.models.stage1 = "chatgpt:" + modelID
        defaults["describe"]?.models.stage2 = "chatgpt:" + modelID
        try saveDrawDefaults(defaults)
    }

    /// Publishes a ChatGPT model for a purpose (keeping what is published) and mirrors it into the connection.
    private func publishPhoneChatGPTModel(_ modelID: String, purpose: String, runtime: ChatGPTPlanRuntime,
                                          publication: ChatGPTPlanPublication) async throws {
        var selected = publication.published
        selected.insert(modelID)
        var purposes = publication.purposes
        purposes[modelID] = Array(Set((purposes[modelID] ?? []) + [purpose]))
        _ = try await runtime.savePublication(profileID: publication.profileID, generation: publication.generation,
                                              models: selected.sorted(), purposes: purposes)
        await synchronizePersonalPlanModels()
    }

    /// The iPhone's "描く準備" facts for what it draws with, and the nearest model it can draw with now.
    func phoneDrawGuide(purpose: PhoneDrawPurpose) async -> PhoneDrawGuide {
        await synchronizePersonalPlanModels() // heal an earlier failed read, as the Server's next model list does
        let camera = purpose == .camera
        let reference = camera ? (drawDefaults["image"]?.models.vision ?? "") : (drawDefaults["describe"]?.models.stage1 ?? "")
        let naming = ModelNaming(providers: settings.providers, stageProvider: stageDefaultProviderID, language: display.preferences.language)
        var facts = PhoneDrawGuide.Facts()
        facts.reference = reference
        facts.modelName = naming.displayName(reference)
        let provider = settings.providers.first { reference.hasPrefix($0.id + ":") }
        facts.chatGPT = reference.hasPrefix("chatgpt:")
        // The sign-in connection exists in the list only once it publishes a model, so it is never "missing".
        facts.providerRegistered = provider != nil || facts.chatGPT
        if let provider {
            facts.providerID = provider.id
            facts.providerName = naming.providerLabel(provider.id)
            facts.requiresKey = provider.requiresAPIKey
            if provider.requiresAPIKey {
                facts.keyConfigured = (try? await credentials.isConfigured(for: provider.credentialID)) == true
            } else { facts.keyConfigured = true }
        } else if facts.chatGPT { facts.providerID = "chatgpt"; facts.providerName = "ChatGPT" }
        let state = try? await personalPlanRuntime().state()
        let signedIn = SignInConnectionView.make(state: state, busy: false, attempt: .init(), code: nil,
                                                 lastOperation: nil, revocationConfirmed: nil)?.guide == true
        facts.signedIn = signedIn
        facts.modelAvailable = SettingsModel.isRegisteredModelAvailable(reference, purpose: camera ? "vision" : "llm", settings: settings, facts: routingFacts)
        facts.readinessState = SettingsModel.modelReadiness(reference, purpose: camera ? "vision" : "llm", settings: settings, facts: routingFacts)
        var shortcut: PhoneDrawGuide.Shortcut?
        if signedIn, let publication = try? await personalPlanRuntime().publication() {
            if publication.models.isEmpty {
                // The catalog fetch after sign-in failed once and never retries: offer to fetch it first.
                shortcut = .init(reference: PhoneChatGPTDefault.preferredReference, modelName: "ChatGPT", publishes: true, fetchesCatalog: true)
            }
            let wanted = camera ? "vision" : "llm"
            let terra = PhoneChatGPTDefault.preferredModelID
            let pick = publication.models.first { $0.id == terra }
                ?? publication.models.first { publication.published.contains($0.id) && publication.purposes(of: $0.id).contains(wanted) }
            if let pick {
                let usable = publication.published.contains(pick.id) && publication.purposes(of: pick.id).contains(wanted)
                let label = pick.label.isEmpty ? pick.id : pick.label
                shortcut = .init(reference: "chatgpt:" + pick.id, modelName: "ChatGPT / " + label, publishes: !usable)
            }
        }
        return PhoneDrawGuide(purpose: purpose, facts: facts, shortcut: shortcut)
    }

    /// "このモデルで描く": publishes the model when it is not yet (for this purpose), then makes it the draw default.
    /// Returns the reference chosen (a catalog fetch picks it only now).
    @discardableResult
    func usePhoneDrawShortcut(_ shortcut: PhoneDrawGuide.Shortcut, purpose: PhoneDrawPurpose) async throws -> String {
        let camera = purpose == .camera
        let wanted = camera ? "vision" : "llm"
        var reference = shortcut.reference
        if shortcut.fetchesCatalog {
            let runtime = try personalPlanRuntime()
            let publication = try await runtime.refreshPublication()
            guard let pick = PhoneChatGPTDefault.pick(publication.models, purposes: publication.purposes(of:), wanted: wanted) else {
                throw HostError("chatgpt_models_unavailable")
            }
            reference = "chatgpt:" + pick.id
            if !(publication.published.contains(pick.id) && publication.purposes(of: pick.id).contains(wanted)) {
                try await publishPhoneChatGPTModel(pick.id, purpose: wanted, runtime: runtime, publication: publication)
            }
        } else if shortcut.publishes {
            let runtime = try personalPlanRuntime()
            let publication = try await runtime.publication()
            try await publishPhoneChatGPTModel(String(shortcut.reference.dropFirst("chatgpt:".count)),
                                               purpose: wanted, runtime: runtime, publication: publication)
        }
        try setPhoneDrawModel(reference, purpose: purpose)
        return reference
    }

    /// The iPhone's draw default for a purpose: both stages of the words, or the camera's image model.
    func setPhoneDrawModel(_ reference: String, purpose: PhoneDrawPurpose) throws {
        var defaults = drawDefaults
        if purpose == .camera { defaults["image"]?.models.vision = reference }
        else {
            defaults["describe"]?.models.stage1 = reference
            defaults["describe"]?.models.stage2 = reference
        }
        try saveDrawDefaults(defaults)
    }

    func requestForPhoneDescription(_ text: String) throws -> GenerationRequest {
        guard let bootstrap, let options = drawDefaults["describe"] else { throw HostError("installation_unavailable") }
        let reference = options.models.stage1 ?? ""
        guard SettingsModel.isModelAvailable(reference, settings: settings, facts: routingFacts) else { throw HostError("drawing_model_not_available") }
        var requestSettings = settings
        requestSettings.models.stage1Model = reference
        requestSettings.models.stage2Model = options.models.stage2 ?? reference
        var request = try bootstrap.request(inputMode: "description", source: "", description: text,
            language: instructionLanguage(for: text), catalogID: options.catalog.id, canvasID: options.canvasAspect,
            seed: "", wild: options.wild == "on", settings: requestSettings, parentWorkID: nil,
            derivationKind: "new", catalogMode: options.catalog.mode, sketch: options.sketch == "on" ? .on : .off,
            route: options.route, readsImages: options.route == "read_and_draw" && SettingsModel.isRegisteredModelAvailable(reference, purpose: "vision", settings: requestSettings, facts: routingFacts),
            kotei: options.kotei == "on", placement: options.placement)
        if options.route == "read_and_draw" {
            request.drawRoute = "read_and_draw"
            request.descriptionComposition = options.composition == "on"
            request.descriptionReview = SettingsModel.isRegisteredModelAvailable(reference, purpose: "vision", settings: requestSettings, facts: routingFacts)
        }
        request.recordsDrawOptions = true
        request.autoTitle = !usesDrawDefaults && display.preferences.autoTitle
        request.captureProviderIO = developerModeEnabled && display.preferences.captureProviderIO == true
        return request
    }

    @discardableResult func drawPhoneDescription() async -> SavedWork? {
        guard !hasActiveRun, phoneDrawingWait?.running != true, previewWork == nil, !phoneNeedsReview,
              DescriptionLabels.hasDrawableText(phoneDrawText) else { return nil }
        let availability = await phoneDrawingAvailability()
        guard !hasActiveRun, phoneDrawingWait?.running != true, previewWork == nil, !phoneNeedsReview, availability.hasConnection, !availability.keyMissing,
              (!availability.chatGPT || availability.signedIn), availability.available else { return nil }
        let description = phoneDrawText
        return await runPhoneDrawing(PhoneDrawingWait(description: description, aspect: phoneCanvasAspect(drawDefaults["describe"]?.canvasAspect))) {
            try self.requestForPhoneDescription(description)
        }
    }

    /// Draws a photo with the image defaults. A photo that cannot be drawn now is kept with the reason, so that the
    /// band can draw it again.
    func drawPhonePhoto(_ photo: PhoneDrawingWait.Photo, otherRunActive: Bool = false) async -> CameraDrawRefusal? {
        let paper = drawDefaults["image"]?.canvasAspect
        let wait = PhoneDrawingWait(photo: photo, aspect: phoneCanvasAspect(paper == "image" ? photo.image.nearestFormatID : paper))
        let refusal = await cameraDrawRefusal(otherRunActive: otherRunActive)
        guard phoneDrawingWait?.running != true else { return .busy }
        if let refusal {
            wait.running = false; wait.visible = false; wait.cancelled = true
            phoneDrawingWait = wait
            return refusal
        }
        await runPhoneDrawing(wait) {
            guard let options = self.drawDefaults["image"] else { throw HostError("installation_unavailable") }
            return try self.requestForImage(photo.image, provenance: photo.provenance, options: options)
        }
        return nil
    }

    private func phoneCanvasAspect(_ id: String?) -> Double {
        canvases.first { $0.id == id }.map { Double($0.widthRatio) / Double(max(1, $0.heightRatio)) } ?? 1
    }

    /// One drawing of the iPhone, from words or from a photo: its page, its failure and what is left when it ends.
    @discardableResult func runPhoneDrawing(_ wait: PhoneDrawingWait,
                                            request makeRequest: () throws -> GenerationRequest) async -> SavedWork? {
        phoneBackgroundStopped = false; phoneDrawFailure = nil; phonePendingReview = nil
        updatePhoneCompletion(.started)
        phoneDrawingWait = wait
        defer {
            wait.running = false
            if wait.completion == nil {
                wait.failure = phoneBackgroundStopped ? display.localized("アプリを離れている間に、描画が止まりました。") : phoneDrawFailure
                if wait.failure != nil { updatePhoneCompletion(.failed) }
                if wait.failure == nil && !phoneNeedsReview { wait.visible = false }
            }
        }
        do {
            let request = try await pinPersonalPlanRequests([makeRequest()])[0]
            guard !wait.cancelled else { return nil }
            let work = await runAutomation(request: request, image: wait.photo?.image,
                                           singleInputMode: wait.photo == nil ? "description" : "image", phoneHome: true)
            if work == nil && wait.completion == nil && !phoneBackgroundStopped && phonePendingReview == nil {
                phoneDrawFailure = (automationFailureMessage ?? errorText).map(phoneDrawingFailureText)
                errorText = nil
            }
            return work
        } catch { phoneDrawFailure = phoneDrawingFailureText(failureMessage(error)); return nil }
    }
    private func receivePhoneDrawing(_ progress: PipelineProgress, wait: PhoneDrawingWait?, at instant: ContinuousClock.Instant) {
        guard let wait, phoneDrawingWait === wait else { return }
        let alreadySaved = wait.completion != nil
        wait.receive(progress, at: instant)
        guard !alreadySaved, let completion = wait.completion, !wait.cancelled else { return }
        clearPhoneDraft(of: wait)
        let outside = PhoneDrawingNotice.isOutsideApp
        let watching = wait.visible && !outside
        updatePhoneCompletion(.saved(id: completion.id, watching: watching))
        if !watching {
            wait.visible = false
            PhoneDrawingNotice.announce(completion.id, display: display)
        }
    }

    private func clearPhoneDraft(of wait: PhoneDrawingWait) {
        if wait.photo == nil && phoneDrawText == wait.description { phoneDrawText = "" }
    }

    func updatePhoneCompletion(_ event: PhoneDrawingBanner.Event) {
        let next = PhoneDrawingBanner.next(phoneCompletionID, for: event)
        if next != phoneCompletionID { phoneCompletionID = next }
    }

    func stopPhoneDrawing() async {
        updatePhoneCompletion(.stopped)
        phoneDrawingWait?.cancelled = true
        phoneDrawingWait?.cancelPreflight()
        if hasActiveRun { await stopEveryRun() }
    }

    func phoneAssemblyContext(_ id: String) async -> SavedAuthoringContext? {
        try? await host?.savedAuthoringContext(workID: id)
    }

    func phoneDrawingFailureText(_ message: String) -> String {
        let code = message.range(of: #"^[a-z][a-z0-9_]*$"#, options: .regularExpression) != nil
        guard code else { return message }
        if message.hasPrefix("chatgpt_") { return ChatGPTStatusCopy.text(message, language: display.preferences.language) }
        return display.label("描画できませんでした。もう一度お試しください。", "Could not draw. Please try again.")
    }
    var phoneNeedsReview: Bool { phonePendingReview != nil || patchReview != nil || !completionIssues.isEmpty || authoringPhase == "needs_user_edit" }
    func openPhonePendingReview() {
        guard let view = phonePendingReview else { return }
        currentExecutionID = view.executionID; apply(view); phonePendingReview = nil
    }
    /// Why the review is open, from the execution it holds.
    var phoneReviewStage: PhoneReviewStage {
        if patchReview != nil { return .proposal }
        if !completionIssues.isEmpty { return .issues }
        return ["needs_user_edit", "failed"].contains(authoringPhase) ? .undrawable : .settled
    }
    /// The work already saved by the execution under review.
    var phoneReviewSavedID: String? { currentView == nil ? selectedWorkID : currentView?.savedWorkID }
    var phoneReviewReason: String? { currentView.flatMap { reviewReason(for: $0) } }
    private func reviewReason(for view: PipelineView) -> String? {
        if let failure = drawingFailureText(view) { return phoneDrawingFailureText(failure) }
        let key = view.projectionJSON.flatMap { try? ExactJSON(data: $0) }?["message_key"].string ?? view.phaseReason
        return key.map { display.webCopy("attentionReason." + $0, "") }.flatMap { $0.isEmpty ? nil : $0 }
    }
    /// The author's answer to a completion proposal. A failure is returned for the window instead of the app's alert,
    /// which cannot show over it.
    func answerPhoneReview(approve: Bool) async -> String? {
        errorText = nil
        if approve { await approvePatch() } else { await declinePatch() }
        defer { errorText = nil }
        return errorText.map(phoneDrawingFailureText)
    }
    /// The one way out of a review. Afterwards nothing waits for the author, so the next picture can be drawn. Returns
    /// the saved work to open; without one the words and the photo stay for another drawing.
    @discardableResult func finishPhoneReview() async -> SavedWork? {
        guard !isBusy else { return nil }
        openPhonePendingReview()
        let savedID = phoneReviewSavedID, description = currentView?.description ?? ""
        authoringPhase = ""; patchProposalJSON = ""; patchCandidate = ""; completionIssues = []
        if let savedID, let work = try? await database?.work(id: savedID) {
            if let wait = phoneDrawingWait, !wait.running, wait.completion == nil {
                clearPhoneDraft(of: wait)
                phoneDrawingWait = nil
            }
            await selectWork(work)
            return work
        }
        if phoneDrawText.isEmpty && phoneDrawingWait?.photo == nil { phoneDrawText = description }
        newWork()
        return nil
    }

    /// What the iPhone's band says under its screens, the running drawing first.
    var phoneBands: [PhoneRunBand] {
        var bands: [PhoneRunBand] = []
        if let id = phoneCompletionID { bands.append(.completed(workID: id)) }
        if phoneDrawingWait?.running == true { return bands + [.drawing] }
        if phoneSeriesRun.running { return bands + [.refining] }
        if hasActiveRun { return bands + [.otherRun] }
        if let reason = phoneSeriesRun.problem(display: display) { bands.append(.refinementFailed(reason: reason)) }
        if phoneNeedsReview { return bands + [.review] }
        let photo = phoneDrawingWait.flatMap { $0.completion == nil ? $0.photo : nil }
        if phoneBackgroundStopped {
            bands.append(.failed(reason: display.localized("アプリを離れている間に、描画が止まりました。"), photo: photo != nil))
        } else if let phoneDrawFailure {
            bands.append(.failed(reason: phoneDrawFailure, photo: photo != nil))
        } else if photo != nil {
            bands.append(.failed(reason: display.label("写真はまだ描かれていません。", "The photo has not been drawn."), photo: true))
        }
        return bands
    }
    /// Where a press on the band leads. Another run belongs to no screen of the iPhone.
    func openPhoneBand(_ band: PhoneRunBand) {
        switch band {
        case .drawing: phoneDrawingWait?.visible = true
        case .otherRun: break
        case .completed(let id):
            updatePhoneCompletion(.opened(id))
            phoneWorkToView = id
        case .review: phoneReviewShown = true
        case .failed: retryPhoneDrawing()
        case .refining, .refinementFailed:
            guard let series = phoneSeriesRun.seriesKey, let parent = phoneSeriesRun.parentID else { return }
            phoneSeriesToView = .init(series: series, workID: parent)
        }
    }
    /// The kept photo is drawn again; words come back to their window.
    func retryPhoneDrawing() {
        if let photo = phoneDrawingWait?.photo, phoneDrawingWait?.completion == nil {
            Task {
                if let refusal = await drawPhonePhoto(photo) { phoneBackgroundStopped = false; phoneDrawFailure = display.cameraRefusalText(refusal) }
            }
        } else {
            clearPhoneDrawFailure()
            phoneDrawSheetShown = true
        }
    }
    func dismissPhoneFailure() {
        clearPhoneDrawFailure()
        if phoneDrawingWait?.running != true { phoneDrawingWait = nil }
    }
    func markPhoneBackgroundStop() { if hasActiveRun { phoneBackgroundStopped = true } }
    func clearPhoneDrawFailure() { phoneDrawFailure = nil; phoneBackgroundStopped = false; errorText = nil }

    public func saveDrawDefaults(_ defaults: [String: DrawOptions]) throws {
        let updated = try DrawOptionsCore.update(defaults, settings: settings, preferences: display.preferences,
                                                 colorIDs: catalogs.map(\.id))
        drawDefaults = updated
        display.saveDrawDefaults(updated)
        for (tab, options) in updated {
            drawSelections[tab]?.placement = options.placement
        }
    }

    public func resetDrawOptions(tab: String) {
        if let defaults = drawDefaults[tab] { drawSelections[tab] = defaults }
    }

    private func report(_ error: Error) {
        if generationToken != nil, !stopping { providerProgress?.finish(.failed, at: Date()) }
        errorText = failureMessage(error)
        status = "処理を完了できませんでした"
    }

    private func reportDatabaseVerificationFailure() {
        errorText = display.label("DB の検査で壊れた所が見つかりました。設定から backup で戻すことを考えてください。",
                                  "The database check found damage. Consider restoring from a backup in Settings.")
    }
    public func failureMessage(_ error: Error) -> String {
        if let failure = error as? PersistenceError, case .invalidRecord(let reason) = failure,
           reason.hasPrefix("saijiki_migration") {
            return display.label("歳時記 v5 への移行を完了できませんでした。保存作品は移行前の状態です。",
                                 "The migration to Saijiki v5 failed. Your saved works are unchanged.")
        }
        if let failure = error as? HostError {
            let reason: String?
            switch failure.code {
            case "invalid_placement_request", "invalid_placement_response", "invalid_placement_index", "migration_placement_unavailable":
                reason = display.webCopy("placementFailed", "置きを更新できませんでした。")
            case "model_not_offered", "drawing_model_not_available":
                reason = display.webCopy("drawingModelUnavailable", "選択した描画モデルは利用できません。使えるモデルを選んでください。")
            case "api_key_missing":
                reason = display.webCopy("drawingKeyMissingAdmin", "描画モデルの接続先にAPIキーがありません。設定の「モデル設定」でAPIキーを入力すると描けます。")
            case "saved_authoring_context_unavailable":
                reason = display.localized(SavedWorkActionState.missingSavedConditionsReason)
            default:
                reason = DrawingFailureMessage.hostReason(failure.code, language: display.preferences.language)
            }
            if failure.savedBeforeCompletion {
                let saved = display.label("補完が必要な部分は描かずに保存しました。", "The work was saved without the parts that need completion.")
                if ["chatgpt_not_connected", "chatgpt_provider_selection_required", "chatgpt_session_pin_required"].contains(failure.code) {
                    return saved + display.label("ChatGPT にサインインしてモデルを選び、もう一度描いてください。",
                                                 " Sign in with ChatGPT, select a model and draw again.")
                }
                let english = display.preferences.language == "en"
                let stop = english ? "." : "。"
                let explanation = reason.map { $0.hasSuffix(stop) ? $0 : $0 + stop }
                return [saved, explanation, display.label("もう一度描いてください。", "Draw again.")].compactMap { $0 }
                    .joined(separator: english ? " " : "")
            }
            if let reason { return reason }
        }
        if (error as? PersistenceError) == .backupTooOld {
            return display.label("この backup は古すぎるため戻せません。", "This backup is too old to restore.")
        }
        if let workPackError = error as? WorkPackError {
            return workPackError.message(language: display.preferences.language)
        }
        switch (error as? HostError)?.code {
        case "candidate_not_found": return display.label("案が見つかりません。もう一度作ってください。", "The candidate was not found. Please create it again.")
        case "saijiki_migration_required": return display.label("この作品は旧い歳時記の語で保存されていて、移行が済むまで開けません。", "This work was saved in the words of an older Saijiki and cannot be opened until it is migrated.")
        case "image_missing", "image_expired": return display.webCopy("imageMissing", "画像を読み直してください。画像ファイルを選び直してから描いてください。")
        case "image_invalid": return display.webCopy("imageInvalid", "画像を読めません。JPEG・PNG・GIF・TIFF のファイルを選んでください。")
        case "image_too_large": return display.webCopy("imageTooLarge", "画像が大きすぎます。小さくしてから選んでください。")
        case "vision_model_not_available", "image_model_not_vision": return display.webCopy("imageVisionRequired", "画像を見る Vision のモデルを選んでください。")
        case "description_ddl_failed": return display.webCopy("descriptionDdlFailed", "記述から指示書を書けませんでした。モデルを変えて、もう一度描いてください")
        case "description_ddl_undrawable": return display.webCopy("descriptionDdlUndrawable", "書いた指示書から何も描けませんでした。記述かモデルを変えて、もう一度描いてください")
        case "image_ddl_failed", "image_ddl_undrawable": return display.webCopy("imageDdlFailed", "画像から指示書を書けませんでした。モデルを変えて、もう一度描いてください。")
        default: break
        }
        if (error as? HostError)?.code == "touch_change_unavailable" {
            return display.localized("この作品のてざわりを替えられません。")
        }
        if ["svg_too_large", "svg_output_too_large"].contains((error as? HostError)?.code ?? "") {
            if let limit = (error as? HostError)?.svgLimitMiB {
                return DrawingFailureMessage.svgLimitText(limit, language: display.preferences.language)
            }
            return display.localized("生成SVGが設定した容量の上限を超えました。設定→制限値で上限を変更できます。")
        }
        if let code = (error as? HostError)?.code,
           ["resource_authority", "performance_stopped", "invalid_score", "mark_too_large", "output_too_large",
            "non_finite_value", "invalid_saved_performance", "internal_invariant", "invalid_svg_limit"].contains(code) {
            return display.webCopy("renderRefusalReason." + code, code)
        }
        return error.localizedDescription
    }
    private static func pretty(_ bytes: Data) throws -> String {
        let value = try ExactJSON(data: bytes)
        // Pretty formatting may round JSON numbers; retain exact wire lexemes in the displayed output.
        return value.text
    }
}

extension AppModel {
    /// The shared core resolves the requested instruction language against the UI fallback.
    public func instructionLanguage(for text: String) -> String {
        InkuCore.resolveInstructionLanguage(text: text, requested: language, fallback: display.preferences.language) ?? "ja"
    }

    /// Web's shownDdlLang: no displayed text uses the UI language; otherwise prefer the work's recorded language.
    public var shownDDLLanguage: String? {
        guard !ddlText.isEmpty else { return nil }
        if let recorded = displayedWork?.instructionLangResolved, ["ja", "en"].contains(recorded) { return recorded }
        return instructionLanguage(for: ddlText)
    }

    var currentInputText: String { inputMode == "ddl" ? ddlText : descriptionText }

    /// Web `ddlCompletions`: the enabled saijiki words and macro names, in the language the instructions read in.
    public var ddlCompletions: DdlCompletions {
        let disabled = (settings.plugins?.disabledPackageIDs ?? []).sorted()
        let uiLanguage = display.preferences.language
        if let cached = completionCache, cached.disabled == disabled, cached.uiLanguage == uiLanguage, cached.language == language { return cached.value }
        let value = DdlCompletions(saijiki: saijiki, plugins: pluginWords.filter { $0.packageID.map { !disabled.contains($0) } ?? true }, uiLanguage: uiLanguage, languageKey: language + "|" + uiLanguage) { [weak self] text in self?.instructionLanguage(for: text) ?? "ja" }
        completionCache = (disabled, uiLanguage, language, value)
        return value
    }

    /// `losing` is the writing the drawing takes away: the question about the paper names it, and where there is none it is
    /// asked about by itself.
    private func chooseCanvasFit(source: String, language: String? = nil, recordedWork: SavedWork? = nil, paperID: String,
                                 presentation: CanvasFitPresentation, losing: [WritingField]) async -> CanvasFitChoice {
        func unasked() async -> CanvasFitChoice { await mayLose(losing, .new, in: presentation) ? .unchanged : .cancel }
        guard let paper = canvases.first(where: { $0.id == paperID }),
              let target = CanvasRatio(width: Int(paper.widthRatio), height: Int(paper.heightRatio)) else { return await unasked() }
        let recorded = recordedWork.flatMap { work in
            canvases.first { $0.id == (work.renderCanvasAspectID ?? work.renderCanvasAspect) }
        }.flatMap { CanvasRatio(width: Int($0.widthRatio), height: Int($0.heightRatio)) }
        guard let basis = CoreCanvasRatio.declared(in: source, language: language ?? instructionLanguage(for: source)) ?? recorded, basis != target else { return await unasked() }
        guard canvasFitQuestion == nil else { return .cancel }
        let question = CanvasFitQuestion(ratio: basis, paper: paper, presentation: presentation, losing: losing)
        if let handler = canvasFitChoiceHandler {
            canvasFitQuestion = question
            let choice = await handler(question)
            guard canvasFitQuestion?.id == question.id else { return .cancel }
            canvasFitQuestion = nil
            if choice != .cancel { letGo(losing) }
            return choice
        }
        let choice = await withCheckedContinuation { continuation in
            canvasFitContinuation = continuation
            canvasFitQuestion = question
        }
        if choice != .cancel { letGo(losing) }
        return choice
    }

    public func resolveCanvasFit(_ choice: CanvasFitChoice, id: UUID) {
        guard canvasFitQuestion?.id == id else { return }
        let continuation = canvasFitContinuation
        canvasFitContinuation = nil
        canvasFitQuestion = nil
        continuation?.resume(returning: choice)
    }

    private func drawFittedSavedWork(_ work: SavedWork, paperID: String) async -> Bool {
        guard !isBusy, let host, let bootstrap else { return false }
        do {
            let paper = try bootstrap.replayOptions(catalogID: catalogID, canvasID: paperID)
            return await performSerialized(status: "はめ込み中") { [weak self] _ in
                guard let self else { return }
                let result = try await host.fitSavedWork(workID: work.id, paper: paper)
                await self.notifySavedWork(result)
                try Task.checkCancellation()
                try await self.reloadWorks()
                if self.runFollowed {
                    let context = try await host.savedAuthoringContext(workID: result.id)
                    if self.runFollowed {
                        self.displayWork(result, taking: .none)
                        self.selectedContext = context
                        self.currentView = nil; self.currentExecutionID = nil
                    }
                }
                self.status = "はめ込みを保存しました"
            }
        } catch { report(error); return false }
    }
}


/// The iPhone's ChatGPT start for drawing: the preferred model when the catalog offers it, otherwise the catalog's
/// first model that can draw, so a catalog without the preferred model still gives a usable default.
enum PhoneChatGPTDefault {
    static let preferredModelID = "gpt-6.1-terra"
    static var preferredReference: String { "chatgpt:" + preferredModelID }
    static func pick(_ models: [ChatGPTPlanModel], purposes: (String) -> [String], wanted: String) -> ChatGPTPlanModel? {
        models.first { $0.id == preferredModelID } ?? models.first { purposes($0.id).contains(wanted) }
    }
}
