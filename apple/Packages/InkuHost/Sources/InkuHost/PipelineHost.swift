import Foundation
import OSLog
import CryptoKit
import ImageIO
import UniformTypeIdentifiers
import InkuCore
import InkuPersistence

/// Coordinates independent executions. Each driver serializes its own core and SQLite mutations.
public actor PipelineHost {
    public nonisolated let database: InkuDatabase
    private let transport: any ProviderTransport
    private let credentials: any CredentialStore
    let svgLimitBytes: @Sendable () async throws -> UInt64
    private var executions: [String: ExecutionDriver] = [:]
    private var executionUsers: [String: Int] = [:]
    private var discardingExecutions: Set<String> = []
    private var pendingExecutionReleases: [String: [UUID: Task<Void, Never>]] = [:]
    public init(database: InkuDatabase, transport: (any ProviderTransport)? = nil,
                credentials: any CredentialStore = KeychainCredentialStore(),
                svgLimitBytes: @escaping @Sendable () async throws -> UInt64 = { try SVGGenerationLimit.bytes(nil) }) {
        self.database = database
        if let native = transport as? URLSessionProviderTransport { self.transport = native.withRateDatabase(database) }
        else { self.transport = transport ?? URLSessionProviderTransport(database: database) }
        self.credentials = credentials
        self.svgLimitBytes = svgLimitBytes
    }

    public func discardUnsavedExecution(id: String, expectedRevision: Int64? = nil,
                                        olderThan: Int64? = nil, backupURL: URL? = nil) async throws -> InkuDatabase.DiscardExecutionResult {
        guard !discardingExecutions.contains(id), executionUsers[id] == nil, executions[id] == nil else { return .kept(.busy) }
        discardingExecutions.insert(id)
        defer { discardingExecutions.remove(id) }
        let releases = pendingExecutionReleases[id].map { Array($0.values) } ?? []
        for release in releases { await release.value }
        return try await database.discardUnsavedExecution(id: id, expectedRevision: expectedRevision, olderThan: olderThan, backupURL: backupURL)
    }

    /// Send the core's schema-bearing thesis prompt through the work's pinned provider.
    public func proposeCompositionTheses(ask: ExactJSON, request: GenerationRequest) async throws -> (theses: [String], digest: String) {
        let made = try CompositionTheses.request(ask: ask)
        var promptRequest = made["request"]
        var digest = try CompositionTheses.digest(request: promptRequest)
        var models = request.models
        models.stage1MaxTokens = 4096
        let config = try ExactJSON(data: request.configuration)
        let limit = config["prompt_limits"]["max_response_bytes"]
        guard let argumentLimit = (limit.number ?? limit.string).flatMap(Int.init), argumentLimit > 0 else {
            throw HostError("pipeline_schema_violation")
        }
        for attempt in 1...2 {
            try Task.checkCancellation()
            let effect = try CompositionTheses.effect(request: promptRequest, actionID: "theses-\(UUID().uuidString)-\(attempt)")
            let bytes: Data
            if let personal = transport as? any ChatGPTPlanEffectTransport {
                bytes = try await personal.performPersonalPlan(action: effect.data, models: models, providers: request.providers,
                    session: request.chatGPTSession, argumentLimit: argumentLimit, credentials: credentials,
                    onBytes: { _ in }, onDiagnostic: { _ in })
            } else {
                guard try PersonalPlanRoutingTransport.personalModel(models.stage1Model, providers: request.providers, models: models) == nil else { throw HostError("chatgpt_transport_unavailable") }
                bytes = try await transport.perform(action: effect.data, models: models, providers: request.providers,
                                                    credentials: credentials, onBytes: { _ in })
            }
            let answer = try ExactJSON(data: bytes)
            guard answer["tag"].string == "normalized_ddl_generated", let text = answer["response"].string else {
                throw HostError(answer["failure"].string ?? "provider_failed")
            }
            let checked = try CompositionTheses.retry(ask: ask, answer: text, attempt: attempt)
            if checked["next"].string == "accept" {
                return (checked["theses"].array?.compactMap(\.string) ?? [], digest)
            }
            guard attempt == 1, checked["next"].string == "send" else { throw HostError("invalid_answer") }
            promptRequest = checked["request"]
            digest = try checked.requiredString("prompt_digest")
        }
        throw HostError("invalid_answer")
    }

    public func generate(_ request: GenerationRequest, image: PreparedImageInput? = nil,
                         progress: @escaping PipelineProgressHandler = { _ in }) async throws -> PipelineView {
        try await generate(request, image: image, onStarted: nil, progress: progress)
    }

    public func generate(_ request: GenerationRequest, image: PreparedImageInput? = nil,
                         onStarted: (@Sendable (String) async throws -> Void)?,
                         phoneProcess: Bool = false,
                         progress: @escaping PipelineProgressHandler = { _ in }) async throws -> PipelineView {
        var request = try request.normalizedForNewWork()
        if request.captureProviderIO == true, !ProviderObservationPolicy.developerModeEnabled {
            throw HostError("developer_provider_observations_not_available")
        }
        guard request.historyVisibility == "normal" else { throw HostError("invalid_history_visibility") }
        if let parentID = request.parentWorkID, request.retainedDocument == nil, request.retainedAuthority == nil,
           let (context, parent) = try? await savedPerformanceContextAndWork(workID: parentID) {
            let history = try ExactJSON(data: JSONEncoder().encode(parent))
            let answer = try SavedPerformance.core(.object(["action": .string("read"), "bytes": .string(context.text),
                "derivation_kind": .string(request.derivationKind), "history": history]))
            let inherit = try answer.requiredObject("inherit")
            if request.placementRecord == nil, inherit["placement_record"].object != nil {
                request.placementRecord = inherit["placement_record"].data
            }
            request.completionRanges = inherit["completion_ranges"].object == nil ? nil : inherit["completion_ranges"].data
            request.lawsRecords = LawsRecords.of(inherit)?.data
            (request.inheritedImageDDL, request.imageProvenance) = Self.inheritedImage(inherit, authoring: request.authoring)
        }
        if request.authoring.isDirect, let parent = request.parentWorkID {
            request.migrationPlacement = try await database.migrationPlacement(workID: parent)
        }
        // A locked work allows its unchanged description except for the two rereading forks.
        try CompositionForm.validate(request)
        if !request.authoring.isDirect, let parentID = request.parentWorkID,
           try await descriptionLocked(workID: parentID) {
            if CoreDerivations.rereadsUnchanged(request.derivationKind) { throw HostError("description_source_locked") }
            guard let parent = try await database.work(id: parentID),
                  try !DescriptionLabels.rewords(request.description, parent.effectiveSourceText) else {
                throw HostError("description_source_locked")
            }
        }
        if request.retainedDocument != nil || request.retainedAuthority != nil {
            return try await generateRetained(request, progress: progress)
        }
        let report = try ExactJSON(data: Data(InkuCore.versionReport.utf8))
        guard report["binding_version"].string == "1.1.0", report["protocol_version"].string == "1.0.0" else { throw HostError("binding_protocol_mismatch") }
        let driver = try ExecutionDriver(request: request, image: image, database: database, transport: transport, credentials: credentials, phoneProcess: phoneProcess, svgLimitBytes: svgLimitBytes)
        let started = try await driver.start(progress: progress)
        executions[started.executionID] = driver
        executionUsers[started.executionID, default: 0] += 1
        await database.beginExecutionUse(started.executionID)
        defer { releaseExecution(started.executionID) }
        defer { Task { await driver.clearImages() } }
        try await onStarted?(started.executionID)
        try Task.checkCancellation()
        let allowProvider = request.noProviderEffects != true
        return try await withTaskCancellationHandler {
            try await driver.drive(progress: progress, allowProvider: allowProvider)
        } onCancel: {
            Task { _ = try? await driver.cancel(progress: progress) }
        }
    }

    public func perform(executionID: String, command: PipelineCommand, parentWorkID: String? = nil, derivationKind: String? = nil,
                        derivationMetadata: Data? = nil,
                        progress: @escaping PipelineProgressHandler = { _ in }) async throws -> PipelineView {
        if let derivationKind { try CoreDerivations.requireWritable(derivationKind) }
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return try await withTaskCancellationHandler {
            try await driver.perform(command, parentWorkID: parentWorkID, derivationKind: derivationKind,
                                     derivationMetadata: derivationMetadata, progress: progress)
        } onCancel: {
            Task { _ = try? await driver.cancel(progress: progress) }
        }
    }
    public func cancel(executionID: String) async throws -> PipelineView {
        guard !discardingExecutions.contains(executionID) else { throw HostError("busy") }
        if let record = try await database.loadExecution(id: executionID),
           let stored = try? JSONDecoder().decode(StandaloneCandidate.self, from: record.snapshot), stored.schema == "inku.swift-candidate.v1" {
            // Pure replay/compilation has already completed; it has no live provider effect to cancel.
            let context = try SavedPerformance.candidateContext(stored.candidate, executionID: executionID)
            let authority = try context.requiredObject("authority")
            return PipelineView(executionID: executionID, variationID: executionID, sequence: "0",
                revision: try authority.requiredString("revision"), phase: "completed",
                authority: try authority.requiredString("authority"), origin: try authority.requiredString("origin"),
                visibleDDL: stored.candidate.work.ddl, scoreJSON: Data(stored.candidate.work.score.utf8), renderedJSON: nil,
                svg: stored.candidate.work.svg, savedWorkID: stored.saved ? stored.candidate.work.id : nil,
                patchProposalJSON: nil, eventsJSON: Data("[]".utf8), busy: false, interruptedProvider: false,
                description: stored.candidate.work.effectiveSourceText, configurationJSON: context["config"].data,
                documentJSON: context["document"].data, deliveryJSON: nil, promptJSON: nil, holeIDs: [], candidateWork: stored.candidate.work,
                providerMetrics: try metrics(in: context), phaseReason: nil)
        }
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return try await driver.cancel(progress: { _ in })
    }

    /// Run before publishing the host. Cancel interrupted work from drawing logs not inspected yet, without resuming effects.
    /// A log is marked inspected only after its check, at the revision that was read. A log the core refuses as an
    /// invalid snapshot (one that still needs the Saijiki migration) cannot be cancelled, so it counts as inspected too.
    public func cancelInterruptedExecutionsAtStartup() async {
        let logger = Logger(subsystem: "app.inku", category: "drawing")
        let targets: [(id: String, revision: Int64)]
        do { targets = try await database.uncheckedExecutions() }
        catch {
            logger.error("Could not list drawing executions to inspect at startup: \(Self.describe(error))")
            return
        }
        for (id, _) in targets {
            if Task.isCancelled { return }
            guard executions[id] == nil, executionUsers[id] == nil else { continue }
            let record: ExecutionSnapshot
            let interrupted: Bool
            do {
                guard let loaded = try await database.loadExecution(id: id) else { continue }
                record = loaded
            } catch {
                logger.error("Could not read a drawing execution at startup: \(Self.describe(error))")
                continue
            }
            do { interrupted = try interruptedAtStartup(record) }
            catch let error as HostError where error.code == "pipeline_view_failed" && error.detail == "invalid/snapshot" {
                interrupted = false
            } catch {
                logger.error("Could not inspect a drawing execution at startup: \(Self.describe(error))")
                continue
            }
            if interrupted {
                do {
                    // Cancelling moves the revision, so the cancelled state is inspected once at the next start.
                    _ = try await cancel(executionID: id)
                } catch {
                    logger.error("Could not cancel an interrupted drawing execution at startup: \(Self.describe(error))")
                }
            } else {
                do { try await database.markExecutionChecked(id: id, revision: record.revision) }
                catch { logger.error("Could not mark a drawing execution as inspected at startup: \(Self.describe(error))") }
            }
        }
    }

    private static func describe(_ error: Error) -> String {
        if let host = error as? HostError { return "HostError code=\(host.code)" + (host.detail.map { " detail=\($0)" } ?? "") }
        return String(describing: type(of: error)) + ": " + String(describing: error)
    }

    private func interruptedAtStartup(_ record: ExecutionSnapshot) throws -> Bool {
        struct Header: Decodable {
            let schema: String?
            let snapshot: Data?
            let svgFailure: String?
            let svgRefusal: SVGRefusalFact?
            let pendingProviderAction: Data?
            let rendered: Data?
            let savedWorkID: String?
        }
        let header = try JSONDecoder().decode(Header.self, from: record.snapshot)
        guard header.schema == "inku.swift-pipeline-execution.v1", header.svgFailure == nil, header.svgRefusal == nil,
              let bytes = header.snapshot else { return false }
        let projection = try PipelineProjection.read(snapshot: bytes, facts: .object([
            "svg_refusal": .bool(false), "send_mark": .bool(header.pendingProviderAction != nil),
            "has_rendered": .bool(header.rendered != nil), "saved_revision": .bool(header.savedWorkID != nil),
            "provider_failure": .bool(false), "image_sha256_present": .array([])
        ]))
        return projection["view"]["can_cancel"].bool == true && projection["next"]["kind"].string != "wait_for_author"
    }

    /// An explicit editor action can bind a previously unbound execution; an old pin is never replaced.
    public func bindPersonalPlanSession(executionID: String, session: ChatGPTPlanSession) async throws {
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        try await driver.bindPersonalPlanSession(session)
    }
    public func personalPlanContext(executionID: String, stage2: Bool) async throws -> (required: Bool, session: ChatGPTPlanSession?) {
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return try await driver.personalPlanContext(stage2: stage2)
    }

    /// Restore is read-only: an unfinished paid call is never automatically repeated.
    public func restore(executionID: String) async throws -> PipelineView {
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return try await driver.view()
    }

    /// A committed work and its execution snapshot are saved together; never infer completion from a request alone.
    public func savedWorkForExecution(_ id: String) async throws -> SavedWork? {
        guard !discardingExecutions.contains(id) else { throw HostError("busy") }
        guard let record = try await database.loadExecution(id: id) else { return nil }
        let execution = try JSONDecoder().decode(StoredExecution.self, from: record.snapshot)
        guard execution.schema == "inku.swift-pipeline-execution.v1" else { throw HostError("invalid_execution_snapshot") }
        guard let workID = execution.savedWorkID else { return nil }
        return try await database.work(id: workID)
    }

    /// Resume follows the core's decision and never resends a marked provider effect.
    public func resume(executionID: String, progress: @escaping PipelineProgressHandler = { _ in }) async throws -> PipelineView {
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return try await driver.resume(progress: progress)
    }

    /// Restores stored Score and SVG without starting a new performance.
    public func restoreSavedWork(workID: String) async throws -> SavedWork {
        guard let work = try await database.work(id: workID) else { throw HostError("work_not_found") }
        return work
    }

    /// Metrics are safe for ordinary presentation. Raw records have a separate developer-only boundary.
    public func providerMetrics(executionID: String) async throws -> [ProviderAttemptMetric] {
        guard !discardingExecutions.contains(executionID) else { throw HostError("busy") }
        guard let record = try await database.loadExecution(id: executionID) else { throw HostError("execution_not_found") }
        if let stored = try? JSONDecoder().decode(StandaloneCandidate.self, from: record.snapshot) {
            return try metrics(in: SavedPerformance.candidateContext(stored.candidate, executionID: executionID))
        }
        return try JSONDecoder().decode(StoredMetricRead.self, from: record.snapshot).providerObservations?.map(\.metric) ?? []
    }

    public func savedProviderMetrics(workID: String) async throws -> [ProviderAttemptMetric] {
        try metrics(in: await savedPerformanceContext(workID: workID))
    }

    /// The work's `provider_usage` by stage (2026-12-07, I-761). Nil for a work saved before it was recorded.
    public func savedProviderUsage(workID: String) async throws -> ExactJSON? {
        let usage = try await savedPerformanceContext(workID: workID)["host"]["provider_usage"]
        return usage.object == nil ? nil : usage
    }

    public func savedWorkPresentation(workID: String) async throws -> SavedWorkPresentation {
        try SavedWorkPresentation(context: await savedPerformanceContext(workID: workID))
    }

    public func providerObservations(executionID: String) async throws -> [ProviderAttemptObservation] {
        guard !discardingExecutions.contains(executionID) else { throw HostError("busy") }
        guard ProviderObservationPolicy.developerModeEnabled else { throw HostError("developer_provider_observations_not_available") }
        guard let record = try await database.loadExecution(id: executionID) else { throw HostError("execution_not_found") }
        if let stored = try? JSONDecoder().decode(StandaloneCandidate.self, from: record.snapshot) {
            return try await observations(in: SavedPerformance.candidateContext(stored.candidate, executionID: executionID))
        }
        return try JSONDecoder().decode(StoredExecution.self, from: record.snapshot).providerObservations?.filter { $0.raw != nil } ?? []
    }

    public func savedProviderObservations(workID: String) async throws -> [ProviderAttemptObservation] {
        guard ProviderObservationPolicy.developerModeEnabled else { throw HostError("developer_provider_observations_not_available") }
        return try await observations(in: savedPerformanceContext(workID: workID))
    }

    private func metrics(in context: ExactJSON) throws -> [ProviderAttemptMetric] {
        guard context["host"]["provider_metrics"].array != nil else { return [] }
        return try JSONDecoder().decode([ProviderAttemptMetric].self, from: context["host"]["provider_metrics"].data)
    }

    private func observations(in context: ExactJSON) async throws -> [ProviderAttemptObservation] {
        guard let executionID = context["host"]["provider_observation_execution_id"].string else { return [] }
        let fixed = try metrics(in: context)
        let records = try await providerObservations(executionID: executionID)
        return records.filter { observation in fixed.contains { $0.identity == observation.metric.identity } }
    }

    public func savedAuthoringContext(workID: String) async throws -> SavedAuthoringContext {
        let (context, work) = try await savedPerformanceContextAndWork(workID: workID)
        guard context["config"].object != nil, context["render"].object != nil, context["authority"].object != nil else {
            throw HostError("saved_authoring_context_unavailable")
        }
        let history = try ExactJSON(data: JSONEncoder().encode(work))
        let read = try SavedPerformance.core(.object(["action": .string("read"), "bytes": .string(context.text),
            "derivation_kind": .string("ddl_edit"), "history": history]))
        let inherit = try read.requiredObject("inherit")
        guard inherit["render_options"].object != nil else { throw HostError("saved_authoring_context_unavailable") }
        var renderOptions = inherit["render_options"]
        for key in ["render_seed", "composition_seed"] {
            if let value = renderOptions[key].number { renderOptions[key] = .string(value) }
        }
        var authority = context["authority"]
        let revision = authority["revision"].string ?? "0"
        if authority["revision"].string == nil {
            authority["revision"] = .string(revision)
            authority["protocol_version"] = .string("inku.variation-authority.v1")
        }
        return SavedAuthoringContext(configuration: inherit["config"].data,
            renderOptions: renderOptions.data, clipPolicy: inherit["render"]["clip"].data,
            document: context["document"].object == nil ? nil : context["document"].data,
            authority: try context["authority"].requiredString("authority"),
            origin: try authority.requiredString("origin"), revision: revision, authorityJSON: authority.data,
            completionRanges: inherit["completion_ranges"].object == nil ? nil : inherit["completion_ranges"].data,
            placementRecord: inherit["placement_record"].object == nil ? nil : inherit["placement_record"].data,
            migrationPlacement: try await database.migrationPlacement(workID: workID),
            lawsRecords: LawsRecords.of(inherit)?.data,
            imageDDL: inherit["image_ddl"].object == nil ? nil : inherit["image_ddl"].data,
            imageProvenance: inherit["image_provenance"].string,
            drawRoute: work.drawRoute,
            descriptionDDL: context["description_ddl"].object == nil ? nil : context["description_ddl"].data,
            catalogReading: context["catalog_reading"].object == nil ? nil : context["catalog_reading"].data)
    }

    /// Reconstruct the line-animation request from the same persisted values used by retained rendering.
    public static func lineAnimationRequest(work: SavedWork, context: SavedAuthoringContext, locks: [ExactJSON]) throws -> ExactJSON {
        let configuration = try ExactJSON(data: context.configuration)
        var compiler = try configuration.requiredObject("compiler")
        if case .object(var fields) = compiler {
            fields.removeValue(forKey: "stage15_variation")
            compiler = .object(fields)
        }
        let document = try context.document.map { try ExactJSON(data: $0) } ?? .object([
            "source": .string(work.ddl ?? ""),
            "language": .string(work.instructionLangResolved ?? configuration["language"].string ?? "ja"),
            "macro_locks": .array(locks), "saijiki": .string(SaijikiEdition.current)
        ])
        return .object(["document": document, "definitions": configuration["definitions"], "compiler": compiler,
                        "options": try ExactJSON(data: context.renderOptions), "clip": try ExactJSON(data: context.clipPolicy),
                        "saved_svg": .string(work.svg), "saved_score": try ExactJSON(data: Data(work.score.utf8))])
    }

    public func savedAuthoringSummaries(workIDs: [String]) async throws -> [String: SavedAuthoringSummary] {
        let locations = Set(workIDs).map { id in
            let location = try? WorkIdentity.location(id)
            return (workID: id, executionID: location?.executionID ?? "", effectID: location?.effectID ?? "")
        }
        return try await database.savedAuthoringSummaries(locations: locations)
    }

    /// Every work under the filter with its authoring summary, read in one transaction (the description grouping).
    public func libraryDescriptionSnapshot(query: LibraryQuery, includeSVG: Bool) async throws -> LibraryDescriptionSnapshot {
        try await database.libraryDescriptionSnapshot(query: query, includeSVG: includeSVG) { id in
            let location = try? WorkIdentity.location(id)
            return (executionID: location?.executionID ?? "", effectID: location?.effectID ?? "")
        }
    }

    /// Read only persisted display provenance, without decoding each complete performance.
    public func savedDisplayLabels(workIDs: [String]) async throws -> [String: String] {
        let locations = Set(workIDs).map { id in
            let location = try? WorkIdentity.location(id)
            return (workID: id, executionID: location?.executionID ?? "", effectID: location?.effectID ?? "")
        }
        return try await database.savedDisplayLabels(locations: locations)
    }

    /// A work's number in its batch, only when its saved provenance holds the batch run's ID as well.
    public func savedBatchLineNumbers(workIDs: [String]) async throws -> [String: Int] {
        let locations = Set(workIDs).map { id in
            let location = try? WorkIdentity.location(id)
            return (workID: id, executionID: location?.executionID ?? "", effectID: location?.effectID ?? "")
        }
        return try await database.savedBatchLineNumbers(locations: locations)
    }

    public func exportSVG(workID: String, profile: String) async throws -> String {
        guard ["display", "editable", "compat", "live"].contains(profile) else { throw HostError("invalid_svg_profile") }
        let work = try await restoreSavedWork(workID: workID)
        let (context, _) = try await savedPerformanceContextAndWork(workID: workID, work: work)
        var request = try SavedPerformance.coreRenderRequest(work: work, context: context, renderSeed: nil, wild: nil)
        request["request"]["options"]["svg_profile"] = .string(profile)
        try Task.checkCancellation()
        let output = InkuCore.renderSavedSvgLimited(request.data, maxSvgBytes: InkuCore.svgConsumerMaximumBytes)
        var rendered = try ExactJSON(data: output.json)
        if let svg = output.svg { rendered["svg"] = .string(svg) }
        if let code = rendered["error"].string { throw Self.exportRenderError(code) }
        return try rendered.requiredString("svg")
    }

    static func exportRenderError(_ code: String) -> HostError {
        HostError(code == "svg_output_too_large" ? "svg_consumer_too_large" : code)
    }

    public func savedPerformanceContext(workID: String) async throws -> ExactJSON {
        try await savedPerformanceContextAndWork(workID: workID).0
    }

    /// Pure saved-work read and composition, with no provider call or new drawing.
    public func onpu(workID: String, drawingLimits: [String: UInt32]?) async throws -> Data {
        let work = try await restoreSavedWork(workID: workID)
        guard !work.trashed else { throw HostError("onpu_unavailable") }
        let stored = try await database.performanceContext(workID: workID)
        try Task.checkCancellation()
        let context = try stored.map { bytes in
            try SavedPerformance.core(.object(["action": .string("read"), "bytes": .string(String(decoding: bytes, as: UTF8.self)),
                "expected": .object(["ddl": .optional(work.ddl)])])).requiredObject("context")
        }
        let input = try SavedPerformance.onpuRequest(work: work, context: context, drawingLimits: drawingLimits)
        try Task.checkCancellation()
        let output = InkuCore.onpuFromWork(input.data)
        try Task.checkCancellation()
        let value = try ExactJSON(data: output)
        if let code = value["error"].string { throw HostError(code) }
        return output
    }

    private func savedPerformanceContextAndWork(workID: String, work suppliedWork: SavedWork? = nil) async throws -> (ExactJSON, SavedWork) {
        guard let bytes = try await database.performanceContext(workID: workID) else {
            throw HostError("saved_performance_context_unavailable")
        }
        let work: SavedWork
        if let suppliedWork { work = suppliedWork }
        else { work = try await restoreSavedWork(workID: workID) }
        let request: ExactJSON = .object(["action": .string("read"), "bytes": .string(String(decoding: bytes, as: UTF8.self)),
            "expected": .object(["ddl": .optional(work.ddl)])])
        return (try SavedPerformance.core(request).requiredObject("context"), work)
    }

    /// Supply stored material without decoding its plugin fields in the host.
    public func pluginSavedContextBytes(workID: String) async throws -> Data {
        guard let bytes = try await database.performanceContext(workID: workID) else {
            throw HostError("saved_performance_context_unavailable")
        }
        return bytes
    }

    public func pluginExecutionSnapshotBytes(executionID: String) async throws -> Data {
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return await driver.pluginSnapshotBytes()
    }

    /// Ordinary replay compares SVGs without creating an execution, history row or lineage child.
    public func prepareReplayComparison(work: SavedWork) async throws -> ReplayComparisonSnapshot {
        try Task.checkCancellation()
        try await checkReplayComparisonParent(work)
        let (context, _) = try await savedPerformanceContextAndWork(workID: work.id, work: work)
        let comparison = try SavedPerformance.replayComparisonRequest(work: work, context: context)
        try Task.checkCancellation()
        let rendered = try await renderSavedLimited(comparison.request.data, description: work.effectiveSourceText)
        if let code = rendered["error"].string { throw HostError(code) }
        let snapshot = ReplayComparisonSnapshot(workID: work.id, originalSVG: work.svg,
            replayedSVG: try rendered.requiredString("svg"), recordedVersion: work.renderEngineVersion,
            currentVersion: try rendered["metadata"].requiredString("render_engine_version"),
            provisionalSeed: comparison.provisionalSeed, providerMetrics: try metrics(in: context))
        try Task.checkCancellation()
        try await checkReplayComparisonParent(work)
        try Task.checkCancellation()
        return snapshot
    }

    private func checkReplayComparisonParent(_ work: SavedWork) async throws {
        guard let stored = try await database.work(id: work.id), !stored.trashed,
              let nodeID = work.lineageNodeID,
              try await database.node(id: nodeID)?.historyID == work.id else {
            throw HostError("saved_work_changed_or_unavailable")
        }
        var expected = work
        expected.starred = stored.starred; expected.trashed = stored.trashed
        guard stored == expected else { throw HostError("saved_work_changed_or_unavailable") }
    }

    /// Draws the saved Score with its attested policies and saves one new lineage child.
    public func replay(workID: String, renderSeed: String? = nil, wild: Bool? = nil, options replayOptions: ReplayOptions? = nil) async throws -> SavedWork {
        let candidate = try await previewReplay(workID: workID, renderSeed: renderSeed, wild: wild, options: replayOptions, derivationKind: "replay")
        return try await saveCandidate(executionID: candidate.executionID)
    }

    public func previewReplay(workID: String, renderSeed: String? = nil, wild: Bool? = nil,
                              options replayOptions: ReplayOptions? = nil, derivationKind: String = "catalog_change",
                              derivationMetadata: Data? = nil) async throws -> PreparedCandidate {
        let plan = try await makeSavedScoreReplayPlan(workID: workID, renderSeed: renderSeed, wild: wild,
                                                     options: replayOptions, derivationKind: derivationKind, derivationMetadata: derivationMetadata)
        return try await previewSavedScoreReplay(plan)
    }

    /// Freeze all saved rendering facts before any candidate starts, without resolving today's colors.
    public func makeSavedScoreReplayPlan(workID: String, renderSeed: String? = nil, wild: Bool? = nil,
                                        options replayOptions: ReplayOptions? = nil, compositionSeed: String? = nil,
                                        derivationKind: String = "replay", derivationMetadata: Data? = nil) async throws -> SavedScoreReplayPlan {
        try CoreDerivations.requireWritable(derivationKind)
        let source = try await restoreSavedWork(workID: workID)
        let context = try await savedPerformanceContext(workID: workID)
        guard let parentNodeID = source.lineageNodeID,
              let parentNode = try await database.node(id: parentNodeID) else { throw HostError("saved_performance_context_invalid") }
        let request = try SavedPerformance.coreRenderRequest(work: source, context: context, renderSeed: renderSeed, wild: wild,
                                                        replayOptions: replayOptions, compositionSeed: compositionSeed)
        _ = try metadataText(derivationMetadata)
        try Task.checkCancellation()
        return SavedScoreReplayPlan(work: source, parentNode: parentNode, context: context.data, renderRequest: request.data,
            derivationKind: derivationKind, derivationMetadata: derivationMetadata)
    }

    /// Four validated touch assignments, built entirely from the saved parent's Score and core reading.
    public func makeToolVariantPlans(workID: String, mode: ToolChangeMode) async throws -> [ToolVariantPlan] {
        let touch = try await toolVariantBase(workID: workID, mode: mode)
        let offered = try touch.offer(seed: UInt64.random(in: .min ... .max))
        return try (offered["entries"].array ?? []).map { entry in
            try Task.checkCancellation()
            return try touch.plan(entry, labels: offered["tool_labels"])
        }
    }

    /// Up to `count` plans that give the whole work one tool, none of them in `excluding`. The core goes through its
    /// seeds in order (`uniform_tool_choice`), so the same exclusions always give the same tools.
    public func makeUniformToolPlans(workID: String, excluding: Set<String>, count: Int) async throws -> [ToolVariantPlan] {
        let touch = try await toolVariantBase(workID: workID, mode: .uniform)
        let offered = try touch.uniform(excluding: excluding, count: count)
        return try (offered["entries"].array ?? []).map { entry in
            try Task.checkCancellation()
            return try touch.plan(entry, labels: offered["tool_labels"])
        }
    }

    /// The saved parent as the core's touch actions read it.
    private struct ToolVariantBase {
        let replay: SavedScoreReplayPlan
        let context: ExactJSON
        let mode: ToolChangeMode
        let arguments: [String: ExactJSON]

        func offer(seed: UInt64) throws -> ExactJSON {
            try SavedVariants.response(.object(arguments.merging([
                "action": .string("tool_plan"), "seed": .integer(seed)]) { _, new in new }))
        }

        func uniform(excluding: Set<String>, count: Int) throws -> ExactJSON {
            var request = arguments
            request["mode"] = nil
            request["action"] = .string("uniform_tool_choice")
            request["excluded_tools"] = .array(excluding.sorted().map(ExactJSON.string))
            request["count"] = .integer(UInt64(count))
            return try SavedVariants.response(.object(request))
        }

        func plan(_ entry: ExactJSON, labels: ExactJSON) throws -> ToolVariantPlan {
            // Server `render.py`: the core writes the parent's laws record for the touched source; the basis stays the
            // parent's, so a laws move stops on the new DDL.
            var render = arguments.merging(["action": .string("tool_render"), "tools": entry["tools"]]) { _, new in new }
            if context["laws_layers"].object != nil { render["laws_layers"] = context["laws_layers"] }
            let written = try SavedVariants.response(.object(render))
            let metadata = try written.requiredObject("derivation_metadata")
            let ddl = try written.requiredString("ddl")
            var request = try ExactJSON(data: replay.renderRequest)
            request["request"]["score"] = try written.requiredObject("score")
            let child = try SavedPerformance.coreContext(.object(["action": .string("derive"), "parent": .string(context.text),
                "changes": .object(["records": .object(["laws_layers": written["laws_layers"]])])]))
            var plan = SavedScoreReplayPlan(work: replay.work, parentNode: replay.parentNode, context: child.data,
                renderRequest: request.data, derivationKind: "tool_change", derivationMetadata: metadata.data)
            plan.retouchedSource = ddl
            return ToolVariantPlan(mode: mode,
                tools: try JSONDecoder().decode([String: String].self, from: metadata["tools"].data),
                changes: try JSONDecoder().decode([ToolChange].self, from: metadata["changes"].data),
                source: ddl, labels: try JSONDecoder().decode([TouchTool].self, from: labels.data), replay: plan)
        }
    }

    private func toolVariantBase(workID: String, mode: ToolChangeMode) async throws -> ToolVariantBase {
        let base = try await makeSavedScoreReplayPlan(workID: workID, derivationKind: "tool_change")
        guard base.work.renderSeed != nil, let source = base.work.ddl else { throw HostError("saved_refinement_options_unavailable") }
        let context = try ExactJSON(data: base.context)
        return ToolVariantBase(replay: base, context: context, mode: mode, arguments: [
            "config": try context.requiredObject("config"), "source": .string(source),
            "score": try ExactJSON(data: Data(base.work.score.utf8)), "mode": .string(mode.rawValue)])
    }

    public func previewToolVariant(_ plan: ToolVariantPlan) async throws -> PreparedCandidate {
        try await previewSavedScoreReplay(plan.replay)
    }

    public func previewSavedScoreReplay(_ plan: SavedScoreReplayPlan) async throws -> PreparedCandidate {
        let began = Date()
        let source = plan.work
        guard let stored = try await database.work(id: source.id), !stored.trashed,
              try await database.node(id: plan.parentNode.id)?.historyID == source.id else { throw HostError("lineage_parent_unavailable") }
        var expected = source
        expected.starred = stored.starred; expected.trashed = stored.trashed
        guard stored == expected else { throw HostError("saved_work_changed_or_unavailable") }
        let context = try ExactJSON(data: plan.context)
        let request = try ExactJSON(data: plan.renderRequest)
        try Task.checkCancellation()
        let rendered = try await renderSavedLimited(request.data, description: source.effectiveSourceText)
        if let code = rendered["error"].string { throw HostError(code) }
        let svg = try rendered.requiredString("svg")
        try Task.checkCancellation()
        let executionID = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
        let id = WorkIdentity.savedID(executionID: executionID, sequence: "0")
        let nodeID = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        var work = source
        if let ddl = plan.retouchedSource {
            work.ddl = ddl
            work.score = request["request"]["score"].text
        }
        if plan.derivationKind == "canvas_fit" { work.score = request["request"]["score"].text }
        work.id = id; work.at = now; work.svg = svg; work.lineageNodeID = nodeID
        work.elapsedMS = max(0, Int64(Date().timeIntervalSince(began) * 1000))
        work.starred = false; work.trashed = false; work.historyVisibility = "normal"
        // This device and build drew the child; the parent's are not carried (the saved provenance stays the parent's).
        work.recordRenderHost()
        let options = request["request"]["options"]
        work.renderSeed = options["render_seed"].number ?? options["render_seed"].string
        work.compositionSeed = options["composition_seed"].number ?? options["composition_seed"].string
        work.variationAmplitude = nil; work.variationSeed = nil
        work.renderWild = options["wild"].bool
        work.catalogID = options["catalog_id"].string
        work.renderColorCatalogID = options["catalog_id"].string
        work.renderColorMap = options["resolved_color_map"].text
        work.renderCanvasAspectID = options["canvas_aspect_id"].string
        work.renderCanvasAspect = options["canvas_aspect_id"].string
        if let width = options["canvas"]["width"].number.flatMap(Double.init),
           let height = options["canvas"]["height"].number.flatMap(Double.init), height > 0 {
            work.renderCanvasAspectRatio = width / height
        }
        work.renderEngineID = rendered["metadata"]["render_engine_id"].string
        work.renderEngineVersion = rendered["metadata"]["render_engine_version"].string
        work.renderHash = try WorkIdentity.render(score: request["request"]["score"], options: options, metadata: rendered["metadata"])
        let node = LineageNode(id: nodeID, historyID: id, at: now, descriptionHash: work.descriptionHash,
                               renderHash: work.renderHash, rootNodeID: plan.parentNode.rootNodeID ?? plan.parentNode.id)
        let edge = LineageEdge(id: UUID().uuidString, parentNodeID: plan.parentNode.id, childNodeID: nodeID,
                               derivationKind: plan.derivationKind, metadataJSON: try metadataText(plan.derivationMetadata), at: now)
        var changes: ExactJSON = .object(["variation_id": .string(executionID),
            "render": .object(["canvas": options["canvas"], "clip": context["render"]["clip"]])])
        if let ddl = plan.retouchedSource { changes["source"] = .string(ddl) }
        if plan.derivationKind == "canvas_fit" {
            changes["canvas_format_id"] = options["canvas_aspect_id"]
            changes["canvas_fit"] = .string("contain")
        }
        var host = context["host"]
        host["presentation"] = try SavedPresentation.replay(context: context, rendered: rendered)
        // Only the same picture drawn again is still the batch's line; the name on its card stays with every child.
        if plan.derivationKind != "replay" { host["presentation"] = SavedPresentation.leavingBatch(host["presentation"]) }
        changes["host"] = host
        let nextContext = try SavedPerformance.coreContext(.object(["action": .string("derive"),
            "parent": .string(context.text), "changes": changes]))
        let candidate = StoredCandidate(work: work, node: node, edge: edge, context: nextContext.data)
        return try await prepareCandidate(executionID: executionID, candidate: candidate)
    }

    private func metadataText(_ data: Data?) throws -> String {
        guard let data else { return "{}" }
        let value = try ExactJSON(data: data)
        guard value.object != nil else { throw HostError("invalid_derivation_metadata") }
        return value.text
    }

    /// Explicit adoption is idempotent; previews never enter the history table.
    public func saveCandidate(executionID: String, expectedWorkID: String? = nil) async throws -> SavedWork {
        guard !discardingExecutions.contains(executionID) else { throw HostError("busy") }
        executionUsers[executionID, default: 0] += 1
        await database.beginExecutionUse(executionID)
        defer { releaseExecution(executionID) }
        do { return try await saveCandidateClaimed(executionID: executionID, expectedWorkID: expectedWorkID) }
        catch PersistenceError.revisionConflict {
            if try await database.loadExecution(id: executionID) == nil { throw HostError("candidate_not_found") }
            throw PersistenceError.revisionConflict
        }
    }

    private func saveCandidateClaimed(executionID: String, expectedWorkID: String?) async throws -> SavedWork {
        guard let record = try await database.loadExecution(id: executionID) else { throw HostError("candidate_not_found") }
        if var stored = try? JSONDecoder().decode(StandaloneCandidate.self, from: record.snapshot), stored.schema == "inku.swift-candidate.v1" {
            guard expectedWorkID == nil || expectedWorkID == stored.candidate.work.id else { throw HostError("candidate_identity_changed") }
            if stored.saved, let work = try await database.work(id: stored.candidate.work.id) { return work }
            try Task.checkCancellation()
            stored.candidate = try await compositionMetadataForSaving(stored.candidate, database: database)
            let savedContext = try SavedPerformance.candidateContext(stored.candidate, executionID: executionID)
            stored.saved = true
            let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]
            _ = try await database.commitEffect(id: executionID, expectedRevision: record.revision, effectID: "save-render:0",
                snapshot: encoder.encode(stored), acknowledgement: SavedPerformance.acknowledgement(workID: stored.candidate.work.id,
                    context: savedContext), work: stored.candidate.work,
                node: stored.candidate.node, edge: stored.candidate.edge, savedContext: savedContext.data)
            return stored.candidate.projectedWork(context: savedContext)
        }
        let driver = try await acquireExecution(executionID)
        defer { releaseExecution(executionID) }
        return try await driver.saveCandidate(expectedWorkID: expectedWorkID)
    }

    public func candidateComposition(executionID: String) async throws -> ExactJSON? {
        guard !discardingExecutions.contains(executionID) else { throw HostError("busy") }
        guard let record = try await database.loadExecution(id: executionID) else { throw HostError("candidate_not_found") }
        let decoder = JSONDecoder()
        let candidate = (try? decoder.decode(StandaloneCandidate.self, from: record.snapshot))?.candidate
            ?? (try? decoder.decode(StoredExecution.self, from: record.snapshot))?.candidate
        guard let candidate else { return nil }
        let context = try SavedPerformance.candidateContext(candidate, executionID: executionID)
        return try CompositionRecords.ownRecord(descriptionDDL: context["description_ddl"].object == nil ? nil : context["description_ddl"].data,
                                                derivationKind: candidate.edge?.derivationKind, ddl: candidate.work.ddl,
                                                parentDDL: try await replayParentDDL(candidate.edge))
    }

    /// The image record a child takes from its parent. A description draw takes none, as the Server's `start` copies
    /// `image_ddl` and `image_provenance` only into a run that is not a description (`pipeline_api.py`): the core hands
    /// them on to a `replay`, which reads the description only by its DDL (`saved_work.rs` `read`).
    static func inheritedImage(_ inherit: ExactJSON, authoring: GenerationAuthoring) -> (ddl: Data?, provenance: String?) {
        if case .description = authoring { return (nil, nil) }
        return (inherit["image_ddl"].object == nil ? nil : inherit["image_ddl"].data, inherit["image_provenance"].string)
    }

    /// The parent's DDL a `replay` candidate is compared with (`CompositionRecords.ownRecord`); no other kind needs it.
    private func replayParentDDL(_ edge: LineageEdge?) async throws -> String? {
        guard let edge, edge.derivationKind == "replay",
              let historyID = try await database.node(id: edge.parentNodeID)?.historyID else { return nil }
        return try await database.work(id: historyID)?.ddl
    }

    private func prepareCandidate(executionID: String, candidate: StoredCandidate) async throws -> PreparedCandidate {
        try Task.checkCancellation()
        let stored = StandaloneCandidate(candidate: candidate)
        let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]
        let bytes = try encoder.encode(stored)
        let execution = try await database.compareAndSwapExecution(id: executionID, expectedRevision: nil, snapshot: bytes)
        let ack: ExactJSON = .object(["tag": .string("rendered_candidate_prepared"), "candidate_id": .string(executionID)])
        _ = try await database.commitEffect(id: executionID, expectedRevision: execution.revision, effectID: "prepare-candidate:0",
            snapshot: bytes, acknowledgement: ack.data)
        let context = try SavedPerformance.candidateContext(candidate, executionID: executionID)
        return PreparedCandidate(executionID: executionID, work: candidate.work, authority: context["authority"]["authority"].string ?? "legacy_unknown",
            providerMetrics: try metrics(in: context), composition: try CompositionRecords.ownRecord(
                descriptionDDL: context["description_ddl"].object == nil ? nil : context["description_ddl"].data,
                derivationKind: candidate.edge?.derivationKind, ddl: candidate.work.ddl,
                parentDDL: try await replayParentDDL(candidate.edge)))
    }

    private func generateRetained(_ request: GenerationRequest, progress: PipelineProgressHandler) async throws -> PipelineView {
        let began = Date()
        guard let documentBytes = request.retainedDocument, let authorityBytes = request.retainedAuthority,
              let parentID = request.parentWorkID, let parent = try await database.work(id: parentID),
              let parentNodeID = parent.lineageNodeID, let parentNode = try await database.node(id: parentNodeID) else {
            throw HostError("retained_source_context_unavailable")
        }
        let document = try ExactJSON(data: documentBytes)
        let authority = try ExactJSON(data: authorityBytes)
        let saved = try await savedAuthoringContext(workID: parentID)
        guard let savedDocument = saved.document, document == (try ExactJSON(data: savedDocument)),
              authority == (try ExactJSON(data: saved.authorityJSON)), document["source"].string == parent.ddl,
              ["description_authoritative", "ddl_authoritative"].contains(authority["authority"].string ?? "") else {
            throw HostError("retained_source_changed")
        }
        let config = try ExactJSON(data: request.configuration)
        let compiler = try config.requiredObject("compiler")
        let options = try ExactJSON(data: request.renderOptions)
        let clip = try ExactJSON(data: request.clipPolicy)
        let input: ExactJSON = .object(["document": document, "definitions": config["definitions"], "compiler": compiler,
            "options": options, "clip": clip])
        try Task.checkCancellation()
        let maximum = try await svgLimitBytes()
        let output = InkuCore.compileAndRenderSvgLimited(input.data, maxSvgBytes: maximum)
        let combined = try ExactJSON(data: output.json)
        if combined["error"].string == "svg_output_too_large" {
            _ = try await renderedLimited(output, maximum: maximum, description: request.description, models: request.models)
        }
        if let code = combined["error"].string { throw HostError(code) }
        let delivery = try combined.requiredObject("delivery")
        if let code = delivery["error"].string { throw HostError(code) }
        guard delivery["score"].object != nil else { throw HostError("retained_source_requires_edit") }
        let rendered = try await renderedLimited((json: combined["rendered"].data, svg: output.svg),
            maximum: maximum, description: request.description, models: request.models)
        if let code = rendered["error"].string { throw HostError(code) }
        let executionID = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
        let nodeID = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
        let id = WorkIdentity.savedID(executionID: executionID, sequence: "0")
        let now = Int64(Date().timeIntervalSince1970 * 1000)
        let score = delivery["score"]
        var work = parent
        work.id = id; work.at = now; work.svg = try rendered.requiredString("svg"); work.score = score.text
        work.elapsedMS = max(0, Int64(Date().timeIntervalSince(began) * 1000)); work.lineageNodeID = nodeID
        work.starred = false; work.trashed = false; work.historyVisibility = request.historyVisibility
        // This device and build drew the child, not the parent's.
        work.recordRenderHost()
        work.renderSeed = options["render_seed"].string ?? options["render_seed"].number
        work.compositionSeed = score["composition_seed"].string ?? score["composition_seed"].number ?? compiler["composition_seed"].string
        work.renderWild = options["wild"].bool
        work.catalogID = options["catalog_id"].string; work.renderColorCatalogID = options["catalog_id"].string
        work.renderColorMap = options["resolved_color_map"].text
        work.renderCanvasAspectID = options["canvas_aspect_id"].string; work.renderCanvasAspect = options["canvas_aspect_id"].string
        if let width = options["canvas"]["width"].number.flatMap(Double.init),
           let height = options["canvas"]["height"].number.flatMap(Double.init), height > 0 { work.renderCanvasAspectRatio = width / height }
        work.renderEngineID = rendered["metadata"]["render_engine_id"].string; work.renderEngineVersion = rendered["metadata"]["render_engine_version"].string
        work.variationAmplitude = compiler["stage15_variation"]["amplitude"].string
        work.variationSeed = compiler["stage15_variation"]["seed"].string
        work.renderHash = try WorkIdentity.render(score: score, options: options, metadata: rendered["metadata"])
        let node = LineageNode(id: nodeID, historyID: id, state: "active",
            at: now, descriptionHash: work.descriptionHash, renderHash: work.renderHash, rootNodeID: parentNode.rootNodeID ?? parentNode.id)
        let edge = LineageEdge(id: UUID().uuidString, parentNodeID: parentNodeID, childNodeID: nodeID,
            derivationKind: request.derivationKind, metadataJSON: try metadataText(request.derivationMetadata), at: now)
        let parentContext = try await savedPerformanceContext(workID: parentID)
        var records: ExactJSON = .object([:])
        if let record = request.placementRecord { records["placement_record"] = try ExactJSON(data: record) }
        var laws: ExactJSON = .object([:])
        try LawsRecords.write(request.lawsRecords, into: &laws)
        for key in ["laws_layers", "laws_basis"] { records[key] = laws[key] }
        var host = parentContext["host"]
        host["presentation"] = try SavedPresentation.capture(delivery: delivery, rendered: rendered,
            prompts: nil, events: Data("[]".utf8), configuration: config, document: document,
            disabledPluginNames: request.disabledPluginNames ?? [], enabledPluginNames: request.enabledPluginNames ?? [],
            pluginNames: request.pluginNames ?? [], provenance: request.provenance)
        let context = try SavedPerformance.coreContext(.object(["action": .string("derive"),
            "parent": .string(parentContext.text), "changes": .object(["variation_id": .string(executionID),
                "config": config, "render": .object(["canvas": options["canvas"], "clip": clip]),
                "records": records, "host": host])]))
        let candidate = try await prepareCandidate(executionID: executionID,
            candidate: StoredCandidate(work: work, node: node, edge: edge, context: context.data,
                                       compositionRuleSettings: request.compositionRuleSettings))
        let savedID: String?
        if request.saveHistory { savedID = try await saveCandidate(executionID: executionID).id }
        else { savedID = nil }
        let view = PipelineView(executionID: executionID, variationID: executionID, sequence: "0",
            revision: try authority.requiredString("revision"), phase: "completed", authority: try authority.requiredString("authority"),
            origin: try authority.requiredString("origin"), visibleDDL: document["source"].string,
            scoreJSON: score.data, renderedJSON: rendered.data, svg: work.svg, savedWorkID: savedID,
            patchProposalJSON: nil, eventsJSON: Data("[]".utf8), busy: false, interruptedProvider: false,
            description: work.effectiveSourceText, configurationJSON: config.data, documentJSON: document.data,
            deliveryJSON: delivery.data, promptJSON: nil, holeIDs: [], candidateWork: candidate.work,
            providerMetrics: try metrics(in: context), phaseReason: nil)
        progress(.changed(view))
        return view
    }

    public func cancelAll() async throws {
        for driver in executions.values { _ = try await driver.cancel(progress: { _ in }) }
        executions.removeAll()
    }

    private func renderSavedLimited(_ input: Data, description: String) async throws -> ExactJSON {
        let maximum = try await svgLimitBytes()
        let output = InkuCore.renderSavedSvgLimited(input, maxSvgBytes: maximum)
        return try await renderedLimited(output, maximum: maximum, description: description, models: .init())
    }

    func renderedLimited(_ output: (json: Data, svg: String?), maximum: UInt64,
                                 description: String, models: ModelSelection) async throws -> ExactJSON {
        var rendered = try ExactJSON(data: output.json)
        if rendered["error"].string == "svg_output_too_large" {
            let limitMiB = Int(maximum / (1_024 * 1_024))
            let failure = StoredSVGFailure(description: description, models: models, limitMiB: limitMiB)
            _ = try await database.compareAndSwapExecution(id: UUID().uuidString, expectedRevision: nil,
                                                           snapshot: JSONEncoder().encode(failure))
            throw HostError("svg_too_large", svgLimitMiB: limitMiB)
        }
        if let svg = output.svg { rendered["svg"] = .string(svg) }
        return rendered
    }

    private func acquireExecution(_ id: String) async throws -> ExecutionDriver {
        guard !discardingExecutions.contains(id) else { throw HostError("busy") }
        executionUsers[id, default: 0] += 1
        await database.beginExecutionUse(id)
        var acquired = false
        defer { if !acquired { releaseExecution(id) } }
        if let current = executions[id] { acquired = true; return current }
        guard let record = try await database.loadExecution(id: id) else { throw HostError("execution_not_found") }
        // Another reentrant load may already have installed the current actor.
        if let current = executions[id] { acquired = true; return current }
        let driver = try ExecutionDriver(record: record, database: database, transport: transport, credentials: credentials, svgLimitBytes: svgLimitBytes)
        executions[id] = driver; acquired = true; return driver
    }

    private func releaseExecution(_ id: String) {
        guard let count = executionUsers[id] else { return }
        let token = UUID()
        let release = Task { [database] in
            await database.endExecutionUse(id)
            self.finishExecutionRelease(id, token: token)
        }
        pendingExecutionReleases[id, default: [:]][token] = release
        if count > 1 { executionUsers[id] = count - 1 }
        else { executionUsers.removeValue(forKey: id); executions.removeValue(forKey: id) }
    }

    private func finishExecutionRelease(_ id: String, token: UUID) {
        pendingExecutionReleases[id]?[token] = nil
        if pendingExecutionReleases[id]?.isEmpty == true { pendingExecutionReleases[id] = nil }
    }
}

private struct StoredExecution: Codable, Sendable {
    var schema = "inku.swift-pipeline-execution.v1"
    var snapshot: Data
    var rendered: Data?
    var svgFailure: String? = nil
    var svgFailureLimitMiB: Int? = nil
    var svgRefusal: SVGRefusalFact? = nil
    var events: Data = Data("[]".utf8)
    var models: ModelSelection
    var providers: [ProviderSettings]
    var renderOptions: Data
    var clipPolicy: Data
    var renderColorMaps: [String: Data]
    var description: String
    var inputKind: String? = nil
    var parentWorkID: String?
    var derivationKind: String
    var derivationMetadata: Data? = nil
    var compositionRuleSettings: Data? = nil
    var interpretationSeed: String? = nil
    var pendingProviderAction: Data?
    var savedWorkID: String?
    var prompts: Data? = nil
    var saveHistory: Bool? = nil
    var historyVisibility: String? = nil
    var candidate: StoredCandidate? = nil
    var chatGPTSession: ChatGPTPlanSession? = nil
    var captureProviderIO: Bool? = nil
    var disabledPluginNames: [String]? = nil
    var enabledPluginNames: [String]? = nil
    var pluginNames: [PluginDiagnosticName]? = nil
    var provenance: GenerationProvenance? = nil
    var imageProvenance: String? = nil
    var inheritedImageDDL: Data? = nil
    var providerObservations: [ProviderAttemptObservation]? = nil
    var readAndDrawElapsedMS: UInt64? = nil
    var requestedDrawRoute: String? = nil
    var requestedSketch: String? = nil
    var requestedComposition: String? = nil
    /// "1" when the request asked for the process words (P9); the core records them only for read and draw.
    var requestedKotei: String? = nil
    var requestedCatalogMode: String? = nil
    var startedAt: Date
}

/// Normal metric reads skip private bodies during decoding as well as in their returned type.
private struct StoredMetricRead: Decodable {
    struct Record: Decodable { let metric: ProviderAttemptMetric }
    let providerObservations: [Record]?
}

struct StoredCandidate: Codable, Sendable {
    var work: SavedWork
    var node: LineageNode
    var edge: LineageEdge?
    var context: Data
    var compositionRuleSettings: Data? = nil

    // SavedWork encodes only database columns. Rebuild the display fact after decoding a candidate.
    func projectedWork(context: ExactJSON) -> SavedWork {
        var result = work
        if result.drawRoute == "read_and_draw",
           let value = context["config"]["description_ddl"]["placement"].string,
           ["words", "numbers"].contains(value) {
            result.positionNotation = value
        }
        return result
    }
}

struct StandaloneCandidate: Codable, Sendable {
    var schema = "inku.swift-candidate.v1"
    var candidate: StoredCandidate
    var saved = false
}

/// The candidate exists before this is called. The core decides what the edge may record.
private func compositionMetadataForSaving(_ candidate: StoredCandidate, database: InkuDatabase) async throws -> StoredCandidate {
    guard let bytes = candidate.compositionRuleSettings else { return candidate }
    guard var edge = candidate.edge else { throw HostError("lineage_parent_unavailable") }
    var settings = try ExactJSON(data: bytes)
    let parentNode = try await database.node(id: edge.parentNodeID)
    let parent: SavedWork?
    if let historyID = parentNode?.historyID { parent = try await database.work(id: historyID) } else { parent = nil }
    let reader = PipelineHost(database: database)
    let record: CompositionRecordSnapshot?
    let locked: Bool
    if let parent {
        locked = try await reader.descriptionLocked(workID: parent.id)
        record = try? await reader.compositionRecord(work: parent)
    } else { locked = true; record = nil }
    let composition = record?.own ?? record?.inherited
    let requestedParent = settings["lineage_parent_node_id"].string
    settings["save_history"] = .bool(false)
    settings["derivation_kind"] = .string(edge.derivationKind)
    let input: ExactJSON = .object([
        "action": .string("metadata"), "derivation_kind": .string(edge.derivationKind), "settings": settings,
        "parent_answer": composition?["answer"] ?? .null,
        "fork_kind": edge.derivationKind == "layout_change" ? .string("variation_ddl_fork") : .null,
        "candidate": .object(["ready": .bool(true), "parent_matches": .bool(candidate.node.id == edge.childNodeID && requestedParent == edge.parentNodeID),
            "history_found": .bool(parent != nil && parent?.trashed == false && parentNode?.state == "active"),
            "description_locked": .bool(locked),
            "requested_parent_node_id": requestedParent.map(ExactJSON.string) ?? .null])
    ])
    let result = try ExactJSON(data: InkuCore.compositionRules(input.data))
    guard result["outcome"].string == "ok", result["result"]["metadata"].object != nil else {
        throw HostError(result["reason"].string ?? "invalid_candidate")
    }
    edge.metadataJSON = result["result"]["metadata"].text
    var next = candidate; next.edge = edge
    return next
}

actor AsyncGate {
    private var locked = false
    private struct Waiter {
        let id: UUID
        let continuation: CheckedContinuation<Bool, Never>
    }
    private var waiters: [Waiter] = []
    func lock() async {
        if locked { _ = await withCheckedContinuation { waiters.append(Waiter(id: UUID(), continuation: $0)) } }
        else { locked = true }
    }
    func lockCancellable() async throws {
        let id = UUID()
        let acquired = await withTaskCancellationHandler {
            if Task.isCancelled { return false }
            if !locked { locked = true; return true }
            return await withCheckedContinuation { waiters.append(Waiter(id: id, continuation: $0)) }
        } onCancel: {
            Task { await self.cancelWaiter(id) }
        }
        guard acquired else { throw CancellationError() }
        if Task.isCancelled { unlock(); throw CancellationError() }
    }
    private func cancelWaiter(_ id: UUID) {
        guard let index = waiters.firstIndex(where: { $0.id == id }) else { return }
        waiters.remove(at: index).continuation.resume(returning: false)
    }
    func waitingCountForChecks() -> Int { waiters.count }
    func unlock() {
        if waiters.isEmpty { locked = false }
        else { waiters.removeFirst().continuation.resume(returning: true) }
    }
}

private actor ExecutionDriver {
    func pluginSnapshotBytes() -> Data { state.snapshot }
    let database: InkuDatabase
    let transport: any ProviderTransport
    let credentials: any CredentialStore
    let svgLimitBytes: @Sendable () async throws -> UInt64
    let gate = AsyncGate()
    var state: StoredExecution
    private var viewRenderedBytes: Data?
    private var viewSVG: String?
    private let phoneProcess: Bool
    var databaseRevision: Int64?
    var snapshot: ExactJSON
    // Only the live driver's last adopted step owns these reports; restored snapshots use the core readers.
    private var stepRunProgress: Data?
    private var stepProviderAttempt: Data?
    private var stepProjection: ExactJSON?
    var initialRequest: GenerationRequest?
    var providerTask: Task<Data, Error>?
    var driving = false
    var restored = false
    var images: [String: String] = [:]
    func clearImages() { images.removeAll() }
    let maximumEffectSteps = 32
    // A native private-capture lifetime budget; normal metrics do not consume this budget.
    let maximumExecutionRawBodyBytes = 64 * 1_024 * 1_024

    init(request: GenerationRequest, image: PreparedImageInput?, database: InkuDatabase, transport: any ProviderTransport, credentials: any CredentialStore,
         phoneProcess: Bool = false,
         svgLimitBytes: @escaping @Sendable () async throws -> UInt64) throws {
        guard try ExactJSON(data: request.configuration).object != nil,
              try ExactJSON(data: request.renderOptions).object != nil,
              try ExactJSON(data: request.clipPolicy).object != nil else { throw HostError("invalid_pipeline_configuration") }
        self.database = database; self.transport = transport; self.credentials = credentials
        self.svgLimitBytes = svgLimitBytes
        self.phoneProcess = phoneProcess
        self.state = StoredExecution(snapshot: Data(), models: request.models, providers: request.providers,
                                     renderOptions: request.renderOptions, clipPolicy: request.clipPolicy,
                                     renderColorMaps: request.renderColorMaps,
                                     description: request.description, parentWorkID: request.parentWorkID,
                                     derivationKind: request.derivationKind, startedAt: Date())
        self.snapshot = .null; self.initialRequest = request
        self.state.saveHistory = request.saveHistory
        switch request.authoring {
        case .directDDL: self.state.inputKind = "direct_ddl"
        case .description: self.state.inputKind = "description"
        case .image: self.state.inputKind = "image"
        }
        self.state.historyVisibility = request.historyVisibility
        self.state.chatGPTSession = request.chatGPTSession
        self.state.captureProviderIO = request.captureProviderIO
        self.state.disabledPluginNames = request.disabledPluginNames
        self.state.enabledPluginNames = request.enabledPluginNames
        self.state.pluginNames = request.pluginNames
        self.state.provenance = request.provenance
        self.state.imageProvenance = request.imageProvenance
        self.state.inheritedImageDDL = request.inheritedImageDDL
        if request.recordsDrawOptions == true,
           case .description(_, _, let sketch) = request.authoring {
            let route = request.drawRoute ?? "stages"
            self.state.requestedDrawRoute = route
            if case .off = sketch { self.state.requestedSketch = "0" }
            else { self.state.requestedSketch = "1" }
            self.state.requestedComposition = route == "stages" || request.descriptionComposition == true ? "1" : "0"
            self.state.requestedKotei = request.kotei == true ? "1" : "0"
            self.state.requestedCatalogMode = request.catalogMode ?? "fixed"
        }
        self.state.providerObservations = []
        if let metadata = request.derivationMetadata {
            guard try ExactJSON(data: metadata).object != nil else { throw HostError("invalid_derivation_metadata") }
        }
        self.state.derivationMetadata = request.derivationMetadata
        self.state.compositionRuleSettings = request.compositionRuleSettings
        self.state.interpretationSeed = request.interpretationSeed
        if let image { self.images[image.sha256] = "data:image/jpeg;base64," + image.jpeg.base64EncodedString() }
    }
    init(record: ExecutionSnapshot, database: InkuDatabase, transport: any ProviderTransport, credentials: any CredentialStore,
         svgLimitBytes: @escaping @Sendable () async throws -> UInt64) throws {
        self.phoneProcess = false
        let stored = try JSONDecoder().decode(StoredExecution.self, from: record.snapshot)
        guard stored.schema == "inku.swift-pipeline-execution.v1" else { throw HostError("stored_execution_invalid") }
        let snapshot = try ExactJSON(data: stored.snapshot)
        guard snapshot["execution_id"].string == record.id else { throw HostError("stored_execution_invalid") }
        self.database = database; self.transport = transport; self.credentials = credentials
        self.svgLimitBytes = svgLimitBytes
        self.state = stored; self.snapshot = snapshot; self.databaseRevision = record.revision; self.restored = true
    }

    /// Server `start`: a direct DDL drawn from a saved work carries that work's completion range and laws records.
    private func authoring(_ request: GenerationRequest) throws -> ExactJSON {
        var authoring = request.authoring.json
        if case .description(let text, _, _) = request.authoring, request.drawRoute == "read_and_draw" {
            authoring["route"] = .string("read_and_draw")
            authoring["description"] = .string(try InkuCore.descriptionWithoutLabels(text))
            if request.descriptionComposition == true {
                var composition: [String: ExactJSON] = ["mode": .string("on")]
                if let form = request.descriptionCompositionForm { composition["form"] = .string(form) }
                if let law = request.descriptionCompositionMainLaw { composition["main_law"] = .string(law) }
                if let thesis = request.descriptionCompositionThesis { composition["thesis"] = .string(thesis) }
                authoring["composition"] = .object(composition)
            }
            let result = try ExactJSON(data: Data(InkuCore.descriptionSourceLabels(text).utf8))
            guard let labels = result.array, labels.allSatisfy({ $0.string != nil }) else { throw HostError("provider_core_invalid") }
            if !labels.isEmpty { authoring["source_labels"] = .array(labels) }
        }
        // Server `pipeline_api.py:680`: a description, no parent, kept in history. The core omits a false.
        if request.asksForAutoTitle { authoring["auto_title"] = .bool(true) }
        if request.authoring.isDirect, request.parentWorkID == nil, request.declareCanvas == true {
            authoring["declare_canvas"] = .bool(true)
        }
        // Legacy input only. Core chooses a readable record and commits placement_record alone.
        if request.authoring.isDirect, let record = request.completionRanges { authoring["completion_ranges"] = try ExactJSON(data: record) }
        if request.authoring.isDirect {
            try LawsRecords.write(request.lawsRecords, into: &authoring)
            if let record = request.placementRecord { authoring["placement_record"] = try ExactJSON(data: record) }
            if let marker = request.migrationPlacement { authoring["migration_placement"] = try ExactJSON(data: marker) }
            authoring["allow_placement"] = .bool(request.allowPlacement == true && request.saveHistory
                && request.noProviderEffects != true && ["new", "ddl_edit", "placement_change"].contains(request.derivationKind))
        }
        return authoring
    }

    func start(progress: PipelineProgressHandler) async throws -> PipelineView {
        try await gate.lockCancellable(); defer { Task { await gate.unlock() } }
        guard let request = initialRequest else { throw HostError("execution_already_started") }
        var fields = try ExactJSON(data: request.configuration).object ?? [:]
        for key in ["placement_reader", "placement_render", "reposition"] { fields.removeValue(forKey: key) }
        if case .image = request.authoring {} else {
            fields["placement_reader"] = .string(request.models.stage1Model)
            if request.authoring.isDirect || (request.drawRoute != "read_and_draw" && fields["composition"]?.object != nil) {
                var options = try ExactJSON(data: request.renderOptions)
                if let id = options["catalog_id"].string, let colors = request.renderColorMaps[id] {
                    options["resolved_color_map"] = try ExactJSON(data: colors)
                }
                fields["placement_render"] = options
            }
        }
        if let indices = request.reposition {
            guard request.derivationKind == "placement_change", request.allowPlacement == true, request.authoring.isDirect,
                  request.parentWorkID != nil, request.saveHistory, indices.allSatisfy({ $0 >= 0 }) else { throw HostError("invalid_placement_index") }
            fields["reposition"] = .array(indices.map { .number(String($0)) })
        }
        let config = ExactJSON.object(fields)
        if request.allowPlacement == true, case .directDDL(let source) = request.authoring {
            let context = try authoring(request)
            let states = try PlacementQuery(source: source, config: config, record: context.object?["placement_record"],
                completion: context.object?["completion_ranges"], context: context).states()
            if let selected = request.reposition {
                let eligible = states.rows.filter(\.hasPlacementWords).map(\.id)
                guard !eligible.isEmpty, selected.allSatisfy(eligible.contains) else { throw HostError("invalid_placement_index") }
            }
        }
        let payload: ExactJSON = .object(["tag": .string("start"), "variation_id": .string(newID()), "authoring_nonce": .string(newID()),
                                         "config": config,
                                         "authority": .object(["protocol_version": .string("inku.variation-authority.v1"), "revision": .string("0"),
                                                                "origin": .string(request.authoring.isDirect ? "user_authored_ddl" : "stage1_generated"),
                                                                "authority": .string(request.authoring.isDirect ? "ddl_authoritative" : "description_authoritative")]),
                                         "authoring": try authoring(request)])
        let next = try await coreStep(payload)
        let id = try next.snapshot.requiredString("execution_id")
        let saved = try await database.compareAndSwapExecution(id: id, expectedRevision: nil, snapshot: encoded(next.state))
        adopt(next, revision: saved.revision)
        initialRequest = nil
        let result = try makeView(); try emitProgress(progress, view: result); return result
    }

    func view() async throws -> PipelineView {
        try await gate.lockCancellable(); defer { Task { await gate.unlock() } }
        return try makeView()
    }
    func bindPersonalPlanSession(_ session: ChatGPTPlanSession) async throws {
        try await gate.lockCancellable(); defer { Task { await gate.unlock() } }
        guard providerTask == nil, state.pendingProviderAction == nil else { throw HostError("provider_effect_in_flight") }
        guard state.chatGPTSession == nil || state.chatGPTSession == session else { throw HostError("chatgpt_session_changed") }
        var changed = state; changed.chatGPTSession = session
        let record = try await database.compareAndSwapExecution(id: executionID(), expectedRevision: databaseRevision, snapshot: encoded(changed))
        state = changed; databaseRevision = record.revision
    }
    func personalPlanContext(stage2: Bool) async throws -> (required: Bool, session: ChatGPTPlanSession?) {
        (try PersonalPlanRoutingTransport.personalModel(stage2 ? state.models.stage2Model : state.models.stage1Model,
            providers: state.providers, models: state.models, stage: stage2 ? "stage2" : "stage1") != nil, state.chatGPTSession)
    }

    func perform(_ command: PipelineCommand, parentWorkID: String?, derivationKind: String?, derivationMetadata: Data?,
                 progress: @escaping PipelineProgressHandler) async throws -> PipelineView {
        if case .cancel = command { return try await cancel(progress: progress) }
        try await gate.lockCancellable()
        do {
            let nextKind = try projection()["next"]["kind"].string
            let interrupted = nextKind == "cancel_interrupted_send" || nextKind == "host_facts_required"
            guard !(restored && interrupted) else { throw HostError("interrupted_execution_requires_cancel") }
            guard providerTask == nil else { throw HostError("provider_effect_in_flight") }
            restored = false
            let oldState = state
            if let parentWorkID { state.parentWorkID = parentWorkID }
            if let derivationKind {
                if let metadata = derivationMetadata {
                    guard try ExactJSON(data: metadata).object != nil else { throw HostError("invalid_derivation_metadata") }
                }
                state.derivationKind = derivationKind; state.derivationMetadata = derivationMetadata
            }
            if case .generateFromDescription(_, let text, _, _) = command { state.description = text; state.inputKind = "description" }
            if case .commitUserDDL = command { state.inputKind = "direct_ddl" }
            do { try await advance(command.payload()) }
            catch { state = oldState; throw error }
            try emitProgress(progress, view: makeView())
            await gate.unlock()
        } catch { await gate.unlock(); throw error }
        return try await drive(progress: progress)
    }

    func cancel(progress: PipelineProgressHandler) async throws -> PipelineView {
        await gate.lock(); defer { Task { await gate.unlock() } }
        providerTask?.cancel()
        if try projection()["view"]["can_cancel"].bool == true {
            try await advance(.object(["tag": .string("cancel")]), clearProvider: true)
        }
        let result = try makeView(); try emitProgress(progress, view: result); return result
    }

    func resume(progress: @escaping PipelineProgressHandler) async throws -> PipelineView {
        try await gate.lockCancellable()
        do {
            let nextKind = try projection()["next"]["kind"].string
            guard providerTask == nil, nextKind != "cancel_interrupted_send", nextKind != "host_facts_required" else {
                throw HostError("interrupted_execution_requires_cancel")
            }
            if try projection()["view"]["can_resume"].bool == true, state.svgRefusal != nil || state.svgFailure != nil {
                state.svgRefusal = nil; state.svgFailure = nil; state.svgFailureLimitMiB = nil
                stepProjection = nil
            }
            restored = false
            await gate.unlock()
        } catch { await gate.unlock(); throw error }
        return try await drive(progress: progress)
    }

    func drive(progress: @escaping PipelineProgressHandler, allowProvider: Bool = true) async throws -> PipelineView {
        try await gate.lockCancellable()
        if driving || restored {
            do {
                let result = try makeView()
                await gate.unlock()
                return result
            } catch {
                await gate.unlock()
                throw error
            }
        }
        driving = true; await gate.unlock()
        do {
            for _ in 0..<maximumEffectSteps {
                try Task.checkCancellation()
                try await gate.lockCancellable()
                let next: ExactJSON
                do { next = try projection()["next"] }
                catch { await gate.unlock(); throw error }
                guard let kind = next["kind"].string, kind != "host_facts_required" else {
                    await gate.unlock(); throw HostError("pipeline_view_incomplete")
                }
                let action = snapshot["action"]
                // A saved drawing may have a safe render before completion. A private layout
                // option must not draw that provisional image when its completion cannot run.
                let layoutCompletion = kind == "render" && state.derivationKind == "layout_change"
                    && state.saveHistory == false && action["tag"].string == "complete_visible_ddl_holes"
                if allowProvider, state.inputKind == "direct_ddl", kind == "send" || layoutCompletion,
                   let tag = action["tag"].string, let routed = transport as? PersonalPlanRoutingTransport {
                    do {
                        try await routed.validateDirectSend(tag: tag, models: state.models, providers: state.providers,
                                                            session: state.chatGPTSession, credentials: credentials)
                    } catch {
                        let savedID = tag == "complete_visible_ddl_holes" ? state.savedWorkID : nil
                        do { try await advance(.object(["tag": .string("cancel")]), clearProvider: true) }
                        catch { await gate.unlock(); throw error }
                        await gate.unlock()
                        if let savedID, var failure = error as? HostError {
                            failure.workIDBeforeCompletion = savedID
                            throw failure
                        }
                        throw error
                    }
                }
                if kind == "render" {
                    do {
                        var report = try ExactJSON(data: runProgressReport())
                        report["run_progress"]["current"] = .object(["kind": .string("local"), "action": .string("render")])
                        progress(.runProgress(executionID: try executionID(), report: report.data))
                        try await advance(.object(["tag": .string("render"), "options": try renderOptionsForDelivery(), "clip": try ExactJSON(data: state.clipPolicy)]))
                        try emitProgress(progress, view: makeView())
                        if state.rendered != nil && state.savedWorkID == nil { try await saveRendered(progress: progress) }
                        await gate.unlock(); continue
                    } catch { await gate.unlock(); throw error }
                }
                if ["wait_for_author", "finished", "stopped", "cancel_interrupted_send"].contains(kind) {
                    do {
                        if state.rendered != nil && state.savedWorkID == nil { try await saveRendered(progress: progress) }
                        let result = try makeView(); driving = false
                        await gate.unlock(); return result
                    } catch { await gate.unlock(); throw error }
                }
                guard let tag = action["tag"].string else { await gate.unlock(); throw HostError("pipeline_schema_violation") }
                if kind == "commit" {
                    do { try await commitVisibleDDL(action, payload: next["commit"]); try emitProgress(progress, view: makeView()); await gate.unlock() }
                    catch { await gate.unlock(); throw error }
                } else if kind == "draw_image_review" {
                    do {
                        let result: ExactJSON
                        do {
                            let maxBytes = try await svgLimitBytes()
                            let request: ExactJSON = .object(["options": try renderOptionsForDelivery(),
                                "clip": try ExactJSON(data: state.clipPolicy), "max_svg_bytes": .integer(maxBytes)])
                            let answer = try ExactJSON(data: InkuCore.imageReviewSvg(snapshot: state.snapshot, request: request.data))
                            let svg = try answer.requiredString("svg")
                            guard let width = action["payload"]["width"].number.flatMap(UInt32.init),
                                  let height = action["payload"]["height"].number.flatMap(UInt32.init), width > 0, height > 0,
                                  let image = try InkuCore.rasterize(svg: svg, targetWidth: width, targetHeight: height).makeCGImage() else {
                                throw HostError("image_review_undrawn")
                            }
                            let png = NSMutableData()
                            guard let destination = CGImageDestinationCreateWithData(png, UTType.png.identifier as CFString, 1, nil) else { throw HostError("image_review_undrawn") }
                            CGImageDestinationAddImage(destination, image, nil)
                            guard CGImageDestinationFinalize(destination) else { throw HostError("image_review_undrawn") }
                            let data = png as Data
                            let hash = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
                            images[hash] = "data:image/png;base64," + data.base64EncodedString()
                            result = .object(["tag": .string("image_review_drawn"), "identity": action["identity"],
                                "drawing": .object(["media_type": .string("image/png"), "width": .integer(Int(width)),
                                    "height": .integer(Int(height)), "sha256": .string(hash), "byte_len": .integer(data.count)])])
                        } catch is CancellationError {
                            throw CancellationError()
                        } catch {
                            result = .object(["tag": .string("image_review_undrawn"), "identity": action["identity"]])
                        }
                        try Task.checkCancellation()
                        try await advance(.object(["tag": .string("effect_result"), "result": result]))
                        try emitProgress(progress, view: makeView()); await gate.unlock()
                    } catch { await gate.unlock(); throw error }
                } else if kind == "send" {
                    if !allowProvider {
                        restored = true; driving = false
                        do {
                            let result = try makeView(); try emitProgress(progress, view: result); await gate.unlock(); return result
                        } catch { await gate.unlock(); throw error }
                    }
                    let task: Task<Data, Error>
                    do {
                        if tag == "place_words", snapshot["placing"]["migration"].bool == true,
                           !(transport is any ObservedProviderTransport || transport is any ObservedChatGPTPlanEffectTransport) {
                            throw ProviderObservationFailure.unsupportedTransport
                        }
                        if tag == "place_words", snapshot["placing"]["migration"].bool == true,
                           let routed = transport as? PersonalPlanRoutingTransport, !routed.observesOrdinary,
                           try PersonalPlanRoutingTransport.personalModel(state.models.stage1Model, providers: state.providers,
                               models: state.models, effect: tag) == nil { throw ProviderObservationFailure.unsupportedTransport }
                        var sendAction = action
                        if let references = next["required_image_sha256"].array, !references.isEmpty {
                            var urls: [ExactJSON] = []
                            for reference in references {
                                guard let hash = reference.string, let url = images[hash] else {
                                    try await advance(.object(["tag": .string("cancel")]))
                                    throw HostError("image_missing")
                                }
                                urls.append(.string(url))
                            }
                            sendAction["_transient_images"] = .array(urls)
                        }
                        guard providerTask == nil, state.pendingProviderAction == nil else { throw HostError("provider_effect_in_flight") }
                        // Persist the send claim before starting transport; restore can never infer a safe resend.
                        var claimed = state; claimed.pendingProviderAction = action.data
                        var prompts = (try claimed.prompts.map { try ExactJSON(data: $0).array } ?? nil) ?? []
                        prompts.append(PromptRecordPolicy.record(action))
                        claimed.prompts = ExactJSON.array(prompts).data
                        let record = try await database.compareAndSwapExecution(id: executionID(), expectedRevision: databaseRevision, snapshot: encoded(claimed))
                        state = claimed; databaseRevision = record.revision
                        let began = Date()
                        let delayMS = try canonicalUnsigned(action, key: "delay_ms")
                        let timeoutMS = try canonicalUnsigned(action, key: "timeout_ms")
                        progress(.providerAttempt(executionID: try executionID(), report: providerAttemptReport(), beganAt: began,
                                                  deadline: began.addingTimeInterval(Double(delayMS) / 1000 + Double(timeoutMS) / 1000)))
                        let bytes = sendAction.data; let models = state.models; let providers = state.providers
                        let personalSession = state.chatGPTSession
                        let limitValue = snapshot["config"]["prompt_limits"]["max_response_bytes"]
                        guard let argumentLimit = (limitValue.number ?? limitValue.string).flatMap(Int.init), argumentLimit > 0 else {
                            throw HostError("pipeline_schema_violation")
                        }
                        let id = try executionID(); let transport = self.transport; let credentials = self.credentials
                        let observation = ProviderObservationOptions(captureRaw: state.captureProviderIO == true)
                        task = Task {
                            if delayMS > 0 {
                                guard delayMS <= UInt64.max / 1_000_000 else { throw HostError("pipeline_schema_violation") }
                                try await Task.sleep(nanoseconds: delayMS * 1_000_000)
                            }
                            try Task.checkCancellation()
                            let willSend: ProviderObservationHandler = { value in
                                try await self.persistObservation(value, action: action, final: false, progress: progress)
                            }
                            let didFinish: ProviderObservationHandler = { value in
                                try await self.persistObservation(value, action: action, final: true, progress: progress)
                            }
                            if let personal = transport as? any ObservedChatGPTPlanEffectTransport {
                                return try await personal.performPersonalPlanObserved(action: bytes, models: models, providers: providers,
                                    session: personalSession, argumentLimit: argumentLimit, credentials: credentials,
                                    observation: observation, willSend: willSend, didFinish: didFinish,
                                    onBytes: { count in progress(.transportBytes(executionID: id, count: count)) },
                                    onDiagnostic: { diagnostic in
                                        let connection = await ChatGPTPolicy.failureConnection(diagnostic, session: personalSession, transport: transport)
                                        progress(.providerDiagnostic(executionID: id, diagnostic: diagnostic, connection: connection))
                                    })
                            }
                            if let observed = transport as? any ObservedProviderTransport {
                                return try await observed.performObserved(action: bytes, models: models, providers: providers, credentials: credentials,
                                    observation: observation, willSend: willSend, didFinish: didFinish,
                                    onBytes: { count in progress(.transportBytes(executionID: id, count: count)) })
                            }
                            guard !observation.captureRaw else { throw ProviderObservationFailure.unsupportedTransport }
                            if let personal = transport as? any ChatGPTPlanEffectTransport {
                                return try await personal.performPersonalPlan(action: bytes, models: models, providers: providers,
                                    session: personalSession, argumentLimit: argumentLimit, credentials: credentials,
                                    onBytes: { count in progress(.transportBytes(executionID: id, count: count)) },
                                    onDiagnostic: { diagnostic in
                                        let connection = await ChatGPTPolicy.failureConnection(diagnostic, session: personalSession, transport: transport)
                                        progress(.providerDiagnostic(executionID: id, diagnostic: diagnostic, connection: connection))
                                    })
                            }
                            let reference = ProviderWire.modelReference(tag: tag, models: models)
                            let stage = ProviderWire.effectInfo(tag: tag)?["stage"].string == "stage2" ? "stage2" : "stage1"
                            if try PersonalPlanRoutingTransport.personalModel(reference, providers: providers, models: models, stage: stage, effect: tag) != nil { throw HostError("chatgpt_transport_unavailable") }
                            return try await transport.perform(action: bytes, models: models, providers: providers, credentials: credentials,
                                                               onBytes: { count in progress(.transportBytes(executionID: id, count: count)) })
                        }
                        providerTask = task; await gate.unlock()
                    } catch { await gate.unlock(); throw error }
                    let response: Data
                    do { response = try await task.value }
                    catch {
                        await gate.lock(); providerTask = nil
                        // A cancel invalidates the old action, including a late or failed provider response.
                        if snapshot["action"] != action {
                            do {
                                let result = try makeView(); driving = false; await gate.unlock(); return result
                            } catch { await gate.unlock(); throw error }
                        }
                        await gate.unlock(); throw error
                    }
                    await gate.lock(); providerTask = nil
                    do {
                        if snapshot["action"] == action {
                            try await advance(.object(["tag": .string("effect_result"), "result": try ExactJSON(data: response)]), clearProvider: true)
                            try emitProgress(progress, view: makeView())
                        }
                        await gate.unlock()
                    } catch { await gate.unlock(); throw error }
                } else { await gate.unlock(); throw HostError("unsupported_pipeline_effect") }
            }
            throw HostError("pipeline_effect_limit")
        } catch {
            await gate.lock(); driving = false; await gate.unlock()
            throw error
        }
    }

    private func persistObservation(_ observation: ProviderAttemptObservation, action: ExactJSON, final: Bool,
                                    progress: PipelineProgressHandler) async throws {
        await gate.lock()
        do {
            let identity = try ProviderActionIdentity(action: action.data)
            let cancelledFinal = final && observation.metric.outcome == .cancelled
                && snapshot["phase"]["tag"].string == "cancelled"
                && state.providerObservations?.contains(where: { $0.metric.identity == identity && $0.metric.outcome == .requestSaved }) == true
            if !cancelledFinal { try Task.checkCancellation() }
            guard cancelledFinal || (snapshot["action"] == action && state.pendingProviderAction == action.data) else { throw CancellationError() }
            let reference = ProviderWire.modelReference(tag: action["tag"].string ?? "", models: state.models)
            guard observation.metric.identity == identity, observation.metric.action == action["tag"].string,
                  ProviderObservationStage(action: observation.metric.action) == observation.metric.stage,
                  observation.metric.requestedModelReference == reference,
                  observation.metric.timeoutMS == (try canonicalUnsigned(action, key: "timeout_ms")),
                  (final ? observation.metric.outcome != .requestSaved : observation.metric.outcome == .requestSaved) else {
                throw HostError("provider_observation_identity_mismatch")
            }
            if !final, state.captureProviderIO == true, !ProviderObservationPolicy.developerModeEnabled {
                throw HostError("developer_provider_observations_not_available")
            }
            var stored = observation
            if state.captureProviderIO != true { stored.raw = nil }
            if state.captureProviderIO == true, !final, stored.raw?.requestBody == nil {
                throw HostError("provider_observation_request_missing")
            }
            if let raw = stored.raw {
                guard (raw.requestBody?.utf8.count ?? 0) <= ProviderObservationPolicy.maximumRawBytes,
                      (raw.responseBody?.utf8.count ?? 0) <= ProviderObservationPolicy.maximumRawBytes else {
                    throw HostError("provider_observation_body_too_large")
                }
            }
            var changed = state
            var records = changed.providerObservations ?? []
            if state.captureProviderIO == true, !final {
                guard stored.raw?.responseBody == nil else { throw HostError("provider_observation_response_before_send") }
                let prior = try rawBodyBytes(in: records)
                let requestBytes = stored.raw?.requestBody?.utf8.count ?? 0
                // Reserve a full bounded response before HTTP, preserving every earlier capture.
                guard requestBytes <= maximumExecutionRawBodyBytes - prior,
                      ProviderObservationPolicy.maximumRawBytes <= maximumExecutionRawBodyBytes - prior - requestBytes else {
                    throw HostError("provider_observation_capture_budget_exhausted")
                }
            }
            if let index = records.firstIndex(where: { $0.metric.identity == identity }) {
                guard final, records[index].metric.outcome == .requestSaved else { throw HostError("provider_observation_already_finished") }
                records[index] = stored
            } else {
                // A classified rejection before HTTP can finish without a request body.
                guard !final || !stored.metric.sent else { throw HostError("provider_observation_request_missing") }
                records.append(stored)
            }
            if state.captureProviderIO == true { _ = try rawBodyBytes(in: records) }
            changed.providerObservations = records
            let spendsMigration = !final && action["tag"].string == "place_words" && snapshot["placing"]["migration"].bool == true
            if spendsMigration && state.parentWorkID == nil { throw HostError("migration_placement_unavailable") }
            let saved = try await database.compareAndSwapExecution(id: executionID(), expectedRevision: databaseRevision,
                snapshot: encoded(changed), consumingMigrationOf: spendsMigration ? state.parentWorkID : nil)
            state = changed; databaseRevision = saved.revision
            progress(.providerMetric(executionID: try executionID(), metric: stored.metric))
            await gate.unlock()
        } catch is CancellationError {
            await gate.unlock(); throw CancellationError()
        } catch {
            await gate.unlock()
            throw final ? ProviderObservationFailure.outcomeSaveFailed : ProviderObservationFailure.requestSaveFailed
        }
    }

    private func rawBodyBytes(in observations: [ProviderAttemptObservation]) throws -> Int {
        var total = 0
        for observation in observations {
            for bytes in [observation.raw?.requestBody?.utf8.count ?? 0, observation.raw?.responseBody?.utf8.count ?? 0] {
                guard bytes <= maximumExecutionRawBodyBytes - total else { throw HostError("provider_observation_capture_budget_exhausted") }
                total += bytes
            }
        }
        return total
    }

    private struct NextState {
        let state: StoredExecution
        let snapshot: ExactJSON
        var runProgress: Data? = nil
        var providerAttempt: Data? = nil
        var projection: ExactJSON? = nil
    }
    private func coreStep(_ payload: ExactJSON, clearProvider: Bool = false) async throws -> NextState {
        var payload = payload; payload["version"] = .integer(1)
        let messageID = newID()
        let current = snapshot.object == nil ? nil : snapshot
        let sequence = try current.map { try nextDecimal($0.requiredString("sequence")) } ?? "0"
        let envelope: ExactJSON = .object(["protocol": .string("inku.pipeline"), "version": .string("1.0.0"), "kind": .string("input"),
                                          "execution_id": .string(try current?.requiredString("execution_id") ?? "new"), "sequence": .string(sequence),
                                          "message_id": .string(messageID), "payload": payload])
        let config = current?["config"] ?? payload["config"]
        let limits = try config.requiredObject("envelope_limits")
        try within(state.snapshot.count, limit: limits["max_snapshot_bytes"])
        try within(envelope.data.count, limit: limits["max_input_bytes"])
        let maximum = payload["tag"].string == "render" ? try await svgLimitBytes() : try SVGGenerationLimit.bytes(32)
        let answer = try PipelineProjection.step(snapshot: state.snapshot, input: envelope.data, maxSVGBytes: maximum)
        let output = answer["envelope"]
        try within(output.data.count, limit: limits["max_output_bytes"])
        guard output["protocol"].string == "inku.pipeline", output["version"].string == "1.0.0" else { throw HostError("pipeline_protocol_mismatch") }
        if output["kind"].string == "error" { throw HostError(output["payload"]["code"].string ?? "pipeline_error") }
        guard output["kind"].string == "output", output["message_id"].string == messageID,
              output["payload"]["tag"].string == "step_result", output["payload"]["version"].number == "1" else { throw HostError("pipeline_schema_violation") }
        var result = try output.requiredObject("payload").requiredObject("result")
        if let svg = answer["svg"].string { result["rendered"]["svg"] = .string(svg) }
        let nextSnapshot = try result.requiredObject("snapshot")
        if let current { guard nextSnapshot["execution_id"] == current["execution_id"] else { throw HostError("pipeline_execution_identity_changed") } }
        let nextSnapshotData = output["payload"]["svg_refusal"].object == nil ? nextSnapshot.data : state.snapshot
        try within(nextSnapshotData.count, limit: limits["max_snapshot_bytes"])
        guard result["events"].array != nil else { throw HostError("pipeline_schema_violation") }
        var next = state; next.snapshot = nextSnapshotData; next.svgFailure = nil; next.svgFailureLimitMiB = nil
        next.svgRefusal = output["payload"]["svg_refusal"].object == nil ? nil : try SVGRefusalFact(output["payload"]["svg_refusal"])
        let priorEvents = try ExactJSON(data: state.events).array ?? []
        next.events = ExactJSON.array(priorEvents + (result["events"].array ?? [])).data
        if result["rendered"].object != nil { next.rendered = result["rendered"].data; next.savedWorkID = nil; next.candidate = nil }
        else if output["payload"]["render_invalidated"].bool == true {
            next.rendered = nil; next.savedWorkID = nil; next.candidate = nil
        }
        if clearProvider {
            next.pendingProviderAction = nil
            if ProviderWire.effectInfo(tag: current?["action"]["tag"].string ?? "")?["stage"].string == "read_and_draw",
               let elapsed = (payload["result"]["elapsed_ms"].string ?? payload["result"]["elapsed_ms"].number).flatMap(UInt64.init) {
                let sum = (next.readAndDrawElapsedMS ?? 0).addingReportingOverflow(elapsed)
                next.readAndDrawElapsedMS = sum.overflow ? UInt64.max : sum.partialValue
            }
        }
        let payloadFields = output["payload"].object ?? [:]
        return NextState(state: next, snapshot: nextSnapshot,
            runProgress: payloadFields["run_progress"].map { ExactJSON.object(["run_progress": $0]).data },
            providerAttempt: payloadFields["provider_attempt"].map { ExactJSON.object(["provider_attempt": $0]).data },
            projection: .object(["view": output["payload"]["view"], "next": output["payload"]["next"],
                                 "render_invalidated": output["payload"]["render_invalidated"]]))
    }
    private func advance(_ payload: ExactJSON, clearProvider: Bool = false) async throws {
        let next = try await coreStep(payload, clearProvider: clearProvider)
        let record = try await database.compareAndSwapExecution(id: executionID(), expectedRevision: databaseRevision, snapshot: encoded(next.state))
        adopt(next, revision: record.revision)
    }
    private func adopt(_ next: NextState, revision: Int64) {
        state = next.state; snapshot = next.snapshot; databaseRevision = revision
        stepRunProgress = next.runProgress; stepProviderAttempt = next.providerAttempt; stepProjection = next.projection
    }
    private func runProgressReport() -> Data {
        stepRunProgress ?? InkuCore.runProgress(snapshot: state.snapshot)
    }
    private func providerAttemptReport() -> Data {
        stepProviderAttempt ?? InkuCore.providerAttempt(snapshot: state.snapshot)
    }
    private func encoded(_ value: StoredExecution) throws -> Data { let encoder = JSONEncoder(); encoder.outputFormatting = [.sortedKeys]; return try encoder.encode(value) }

    private func commitVisibleDDL(_ action: ExactJSON, payload: ExactJSON) async throws {
        guard payload.object != nil else { throw HostError("pipeline_schema_violation") }
        let authority = try payload.requiredObject("authority")
        guard authority["expected_revision"] == snapshot["authority"]["revision"],
              payload["variation_id"] == snapshot["variation_id"] else { throw HostError("authority_conflict") }
        let current: ExactJSON = .object(["protocol_version": snapshot["authority"]["protocol_version"],
            "origin": snapshot["authority"]["origin"], "authority": snapshot["authority"]["authority"]])
        let request: ExactJSON = .object(["action": .string("authority_commit_check"), "current": current,
            "commit": .object(["origin": authority["next_state"]["origin"], "authority": authority["next_state"]["authority"],
                               "expected_revision": authority["expected_revision"]]), "create_if_missing": .bool(false)])
        let checked = try ExactJSON(data: InkuCore.savedWork(request.data))
        guard checked["outcome"].string == "ok" else { throw HostError(checked["code"].string ?? "authority_conflict") }
        let acknowledgement: ExactJSON = .object(["tag": .string("visible_normalized_ddl_committed"), "identity": action["identity"],
                                                  "supports_place_words": .bool(true),
                                                  "ddl_digest": payload["ddl_digest"], "revision": authority["next_state"]["revision"], "authority_digest": payload["authority_digest"]])
        let next = try await coreStep(.object(["tag": .string("effect_result"), "result": acknowledgement]))
        guard let revision = databaseRevision else { throw HostError("execution_not_started") }
        let committed = try await database.commitEffect(id: executionID(), expectedRevision: revision,
                                                       effectID: action["identity"].requiredString("action_id"), snapshot: encoded(next.state), acknowledgement: acknowledgement.data)
        adopt(next, revision: committed.execution.revision)
    }

    private func renderOptionsForDelivery() throws -> ExactJSON {
        let options = try ExactJSON(data: state.renderOptions)
        let compiler = snapshot["delivery"]["compiler_options"].object != nil
            ? try snapshot["delivery"].requiredObject("compiler_options")
            : try snapshot["config"].requiredObject("compiler")
        let host = try compiler.requiredObject("host")
        // Auto catalog selection changes the resolved compiler host. Its palette stays authoritative.
        let catalog = try host.requiredString("resolved_catalog_id")
        if options["catalog_id"].string != catalog {
            guard let bytes = state.renderColorMaps[catalog], (try? ExactJSON(data: bytes).object) != nil else {
                throw HostError("resolved_catalog_render_map_required")
            }
        }
        let maps = try state.renderColorMaps.mapValues { try ExactJSON(data: $0) }
        let result = try PipelineDefaults.call(.object(["action": .string("render_options"), "compiler_options": compiler,
            "color_maps": .object(maps), "render": .object(["options": options, "clip": try ExactJSON(data: state.clipPolicy)])]))
        return try result.requiredObject("options")
    }

    private func saveRendered(progress: PipelineProgressHandler) async throws {
        if state.saveHistory == false && state.candidate != nil { return }
        guard let renderedBytes = state.rendered, let revision = databaseRevision else { throw HostError("render_not_ready") }
        let rendered = try ExactJSON(data: renderedBytes)
        let svg = try rendered.requiredString("svg")
        let delivery = try snapshot.requiredObject("delivery")
        let options = try renderOptionsForDelivery()
        let metadata = rendered["metadata"]
        let id = WorkIdentity.savedID(executionID: try executionID(), sequence: try snapshot.requiredString("sequence"))
        let nodeID = newID(); let now = Int64(Date().timeIntervalSince1970 * 1000)
        var buildSnapshot = snapshot
        if snapshot["image_ddl"].object == nil, let inherited = state.inheritedImageDDL {
            buildSnapshot["image_ddl"] = try ExactJSON(data: inherited)
        }
        let kind = state.inputKind ?? (snapshot["image_ddl"].object != nil ? "image" :
            snapshot["authority"]["origin"].string == "user_authored_ddl" ? "direct_ddl" : "description")
        var hostOptions: ExactJSON = .object(["stage1_model": .optional(state.models.stage1Model.isEmpty ? nil : state.models.stage1Model),
            "stage2_model": .optional(state.models.stage2Model.isEmpty ? nil : state.models.stage2Model),
            "render_seed": options["render_seed"], "instruction_lang_resolved": snapshot["config"]["language"],
            "ui_lang": .optional(state.provenance?.uiLanguage), "catalog_mode": .optional(state.requestedCatalogMode),
            "route": .optional(state.requestedDrawRoute), "composition": .string(state.requestedComposition == "1" ? "on" : "off"),
            "derivation_kind": .string(state.derivationKind)])
        // The process words only when asked for (P9): the core records "1" for read and draw, "0" otherwise.
        if state.requestedKotei == "1" { hostOptions["kotei"] = .string("on") }
        // The sends' tokens by stage, counted as the Server counts them (2026-12-07, I-761).
        let providerUsage = try ProviderUsageRecord.record(state.providerObservations?.map(\.metric) ?? [])
        let parent: SavedWork?
        if let parentID = state.parentWorkID {
            guard let saved = try await database.work(id: parentID) else { throw HostError("lineage_parent_unavailable") }
            parent = saved
        } else {
            parent = nil
        }
        let rowInput: ExactJSON = .object(["input_kind": .string(kind), "committed_description": .string(state.description),
            "host_options": hostOptions, "performance_options": options, "render_metadata": metadata,
            "metrics": .object(["read_and_draw": .number(String(state.readAndDrawElapsedMS ?? 0))]),
            "provider_usage": providerUsage, "has_parent": .bool(parent != nil),
            "parent_models_unrecorded": .bool(SavedRowFacts.parentModelsUnrecorded(parent)),
            "derivation_kind": .string(state.derivationKind), "interpretation_seed": .optional(state.interpretationSeed),
            "image_provenance": .optional(state.imageProvenance),
            "sketch_request": .object(["mode": .string(state.requestedSketch == "0" ? "off" : "on")]),
            "plugin_context": SavedPresentation.pluginContext(document: snapshot["document"],
                disabled: state.disabledPluginNames ?? [], enabled: state.enabledPluginNames ?? [], names: state.pluginNames ?? [])])
        var build: ExactJSON = .object(["action": .string("build"), "snapshot": buildSnapshot,
            "render": .object(["canvas": options["canvas"], "clip": try ExactJSON(data: state.clipPolicy)]),
            "host": .object([:]), "row_input": rowInput])
        if let provenance = state.imageProvenance { build["image_provenance"] = .string(provenance) }
        let projected = try SavedPerformance.core(build)
        let row = try projected.requiredObject("row_facts")
        var work = try SavedRowFacts.work(row, id: id, at: now, svg: svg,
            elapsedMS: max(0, Int64(Date().timeIntervalSince(state.startedAt) * 1000)),
            visibility: state.historyVisibility ?? "normal", lineageNodeID: nodeID)
        let catalogs = try PipelineDefaults.call(.object(["action": .string("color_catalogs")]))
        SavedRowFacts.setCatalogLabels(&work, catalogs: catalogs["catalogs"].array ?? [])
        // Not in host_options: the saved context (and its digest) does not hold the device or build.
        work.recordRenderHost()
        guard let renderHash = work.renderHash, let descriptionHash = work.descriptionHash else { throw HostError("saved_row_facts_invalid") }
        var edge: LineageEdge?
        var rootNodeID = nodeID
        if let parent {
            guard let parentNodeID = parent.lineageNodeID,
                  let parentNode = try await database.node(id: parentNodeID) else { throw HostError("lineage_parent_unavailable") }
            rootNodeID = parentNode.rootNodeID ?? parentNode.id
            // Server `pipeline_product.py` / `history.py:1614`: a child with no title of its own takes its parent's.
            if work.title == nil { work.title = parent.title }
            let metadata = try state.derivationMetadata.map { try ExactJSON(data: $0).text } ?? "{}"
            edge = LineageEdge(id: newID(), parentNodeID: parentNodeID, childNodeID: nodeID,
                               derivationKind: state.derivationKind, metadataJSON: metadata, at: now)
        }
        let node = LineageNode(id: nodeID, historyID: id, state: "active",
            at: now, descriptionHash: descriptionHash, renderHash: renderHash, rootNodeID: rootNodeID)
        var savedState = state; savedState.savedWorkID = id
        let effectID = "save-render:" + (try snapshot.requiredString("sequence"))
        var host: ExactJSON = .object([:])
        if snapshot["description_ddl"].object != nil {
            host["elapsed_read_and_draw_ms"] = .number(String(state.readAndDrawElapsedMS ?? 0))
        }
        host["presentation"] = try SavedPresentation.capture(delivery: delivery, rendered: rendered,
            prompts: state.prompts, events: state.events, configuration: snapshot["config"], document: snapshot["document"],
            disabledPluginNames: state.disabledPluginNames ?? [], provenance: state.provenance,
            rowDiagnostics: row["pipeline_diagnostics"])
        // Freeze only public metrics at this save identity. Raw stays in the private execution snapshot.
        host["provider_metrics"] = try ExactJSON(data: JSONEncoder().encode(state.providerObservations?.map(\.metric) ?? []))
        host["provider_observation_execution_id"] = .string(try executionID())
        host["provider_usage"] = providerUsage
        if let session = state.chatGPTSession {
            host["personal_provider_context"] = .object(["provider": .string("chatgpt"),
                "profile_id": .string(session.profileID), "generation": .string(String(session.generation))])
        }
        build["host"] = host
        let performance = try SavedPerformance.coreContext(build)
        savedState.candidate = StoredCandidate(work: work, node: node, edge: edge, context: performance.data,
                                               compositionRuleSettings: state.compositionRuleSettings)
        try Task.checkCancellation()
        if state.saveHistory == false {
            savedState.savedWorkID = nil
            let acknowledgement: ExactJSON = .object(["tag": .string("rendered_candidate_prepared"), "candidate_id": .string(try executionID())])
            let committed = try await database.commitEffect(id: executionID(), expectedRevision: revision,
                effectID: "prepare-candidate:" + (try snapshot.requiredString("sequence")), snapshot: encoded(savedState), acknowledgement: acknowledgement.data)
            state = savedState; databaseRevision = committed.execution.revision
            try emitProgress(progress, view: makeView())
            return
        }
        let acknowledgement = SavedPerformance.acknowledgement(workID: id, context: performance)
        let committed = try await database.commitEffect(id: executionID(), expectedRevision: revision, effectID: effectID,
                                                       snapshot: encoded(savedState), acknowledgement: acknowledgement, work: work, node: node, edge: edge,
                                                       savedContext: performance.data)
        state = savedState; databaseRevision = committed.execution.revision
        progress(.saved(executionID: try executionID(), workID: id)); try emitProgress(progress, view: makeView())
    }

    /// Current Server pipeline_product.sketch_result maps only this run's new result.
    /// Historical NULL/not_applicable metadata remains untouched in saved-work replay.
    private func savedSketchResult() throws -> (text: String?, state: String?) {
        try PipelineProjection.savedSketch(projection()["view"])
    }

    private func projection() throws -> ExactJSON {
        if let stepProjection,
           stepProjection["view"]["needs"].array?.isEmpty == true,
           stepProjection["next"]["needs"].array?.isEmpty == true { return stepProjection }
        let events = try ExactJSON(data: state.events).array ?? []
        let lastFailure = events.last { $0["tag"].string == "failed" }?["payload"] ?? .null
        let stage = lastFailure["stage"].string.flatMap { ProviderWire.effectInfo(tag: $0)?["stage"].string }
        let failure: ExactJSON
        if let observed = stepProjection?["view"]["provider_observation"], observed.object != nil {
            failure = observed
        } else if let stage, let reason = lastFailure["reason"].string {
            failure = .object(["stage": .string(stage), "failure": .string(reason)])
        } else { failure = .bool(false) }
        let refusal: ExactJSON = state.svgRefusal?.json ?? state.svgFailure.map { .object(["code": .string($0)]) } ?? .bool(false)
        var resolved = try PipelineProjection.read(snapshot: state.snapshot, facts: .object([
            "send_mark": .bool(state.pendingProviderAction != nil), "svg_refusal": refusal,
            "has_rendered": .bool(state.rendered != nil),
            "image_sha256_present": .array(images.keys.sorted().map { .string($0) }),
            "saved_revision": .bool(state.savedWorkID != nil || state.candidate != nil),
            "provider_failure": failure
        ]))
        if let stepProjection {
            var view = resolved["view"]
            for (key, value) in stepProjection["view"].object ?? [:] where key != "needs" && value != .null {
                view[key] = value
            }
            resolved["view"] = view
            if stepProjection["next"]["needs"].array?.isEmpty == true { resolved["next"] = stepProjection["next"] }
        }
        return resolved
    }

    func saveCandidate(expectedWorkID: String? = nil) async throws -> SavedWork {
        try await gate.lockCancellable(); defer { Task { await gate.unlock() } }
        if let id = state.savedWorkID, let work = try await database.work(id: id) {
            guard expectedWorkID == nil || expectedWorkID == work.id else { throw HostError("candidate_identity_changed") }
            return work
        }
        guard let original = state.candidate, let revision = databaseRevision else { throw HostError("candidate_not_ready") }
        let candidate = try await compositionMetadataForSaving(original, database: database)
        guard expectedWorkID == nil || expectedWorkID == candidate.work.id else { throw HostError("candidate_identity_changed") }
        try Task.checkCancellation()
        var savedState = state; savedState.savedWorkID = candidate.work.id; savedState.candidate = candidate
        // Explicit promotion makes later editor commands ordinary committed child mutations.
        savedState.saveHistory = true
        let context = try SavedPerformance.candidateContext(candidate, executionID: executionID())
        let committed = try await database.commitEffect(id: executionID(), expectedRevision: revision,
            effectID: WorkIdentity.location(candidate.work.id).effectID, snapshot: encoded(savedState),
            acknowledgement: SavedPerformance.acknowledgement(workID: candidate.work.id, context: context),
            work: candidate.work, node: candidate.node, edge: candidate.edge, savedContext: context.data)
        state = savedState; databaseRevision = committed.execution.revision
        return candidate.projectedWork(context: context)
    }

    private func emitProgress(_ progress: PipelineProgressHandler, view: PipelineView) throws {
        progress(.changed(view))
        progress(.runProgress(executionID: view.executionID, report: runProgressReport()))
    }

    private func makeView() throws -> PipelineView {
        if state.rendered != viewRenderedBytes {
            let svg = try state.rendered.map { try ExactJSON(data: $0)["svg"].string } ?? nil
            viewRenderedBytes = state.rendered; viewSVG = svg
        }
        let projection = try projection()
        let view = projection["view"]
        guard let phase = view["phase"].string, let busy = view["running"].bool else { throw HostError("pipeline_view_incomplete") }
        return PipelineView(executionID: try executionID(), variationID: try snapshot.requiredString("variation_id"),
                            sequence: try snapshot.requiredString("sequence"), revision: try snapshot["authority"].requiredString("revision"), phase: phase,
                            authority: try snapshot["authority"].requiredString("authority"), origin: try snapshot["authority"].requiredString("origin"),
                            visibleDDL: snapshot["document"]["source"].string,
                            scoreJSON: snapshot["delivery"]["score"].object == nil ? nil : snapshot["delivery"]["score"].data,
                            renderedJSON: state.rendered, svg: viewSVG, savedWorkID: state.savedWorkID,
                            patchProposalJSON: view["proposal"].object == nil ? nil : view["proposal"].data,
                            eventsJSON: state.events, busy: busy || providerTask != nil,
                            interruptedProvider: restored && ["cancel_interrupted_send", "host_facts_required"].contains(projection["next"]["kind"].string ?? ""),
                            description: state.description, configurationJSON: snapshot["config"].data,
                            documentJSON: snapshot["document"].object == nil ? nil : snapshot["document"].data,
                            deliveryJSON: snapshot["delivery"].object == nil ? nil : snapshot["delivery"].data,
                            promptJSON: state.prompts,
                            holeIDs: snapshot["delivery"]["compiler_lock"]["hole_identities"].array?.compactMap(\.string) ?? [], candidateWork: state.candidate?.work,
                            providerMetrics: state.providerObservations?.map(\.metric) ?? [],
                            placementRecordJSON: snapshot["placement_record"].object == nil ? nil : snapshot["placement_record"].data,
                            placementContextJSON: ExactJSON.object((snapshot.object ?? [:]).filter {
                                ["description_ddl", "laws_basis", "migration_placement"].contains($0.key)
                            }).data,
                            completionRangesJSON: snapshot["completion_ranges"].object == nil ? nil : snapshot["completion_ranges"].data,
                            completionIssues: HoleCompletionIssue.issues(view: view),
                            actionTag: projection["next"]["action"].string,
                            phaseReason: view["reason"].string,
                            projectionJSON: view.data,
                            renderInvalidated: stepProjection?["render_invalidated"].bool == true || state.svgRefusal != nil || state.svgFailure != nil,
                            phoneProcessJSON: phoneProcessMaterial(sketch: view["sketch"]),
                            phoneAssemblyRequest: phase == "score_ready" ? phoneAssemblyRequest() : nil)
    }

    private func phoneAssemblyRequest() -> Data? {
        guard phoneProcess, state.rendered == nil,
              let instructions = snapshot["delivery"]["score"]["instructions"].array, instructions.count > 1,
              let options = try? renderOptionsForDelivery() else { return nil }
        let document = snapshot["document"]
        let authority = snapshot["authority"]
        let context = SavedAuthoringContext(
            configuration: snapshot["config"].data, renderOptions: options.data, clipPolicy: state.clipPolicy,
            document: document.object == nil ? nil : document.data, authority: "", origin: "",
            revision: "", authorityJSON: authority.data)
        // The final SVG does not exist yet. It is used only for the core's final-frame comparison.
        let work = SavedWork(id: "", at: 0, input: "", score: snapshot["delivery"]["score"].text, svg: "")
        return try? PipelineHost.lineAnimationRequest(work: work, context: context, locks: document["macro_locks"].array ?? []).data
    }
    private func phoneProcessMaterial(sketch: ExactJSON) -> Data? {
        guard phoneProcess else { return nil }
        let description = snapshot["description_ddl"]
        let composition = description["composition"].object != nil ? description["composition"] : snapshot["composition"]
        let plans = [snapshot["composition"]["plan"], snapshot["laws"]["composed"]["plan"],
                     snapshot["colors"]["printed"]["plan"], snapshot["stage1_fallback_plan"]]
        let plan = plans.first { $0.object != nil } ?? .null
        return ExactJSON.object([
            "sketch": sketch["text"], "sketch_state": sketch["state"],
            "reading": sketch["text"], "reading_state": sketch["state"],
            "dropped": description["dropped_items"],
            "answer": composition["answer"], "targets": composition["targets"],
            "before_review": description["before_review"].string == nil ? snapshot["image_ddl"]["before_review"] : description["before_review"],
            "layers": plan["layers"].array.map { .integer($0.count) } ?? .null,
            "support": plan["ground"],
            "catalog": snapshot["config"]["compiler"]["host"]["resolved_catalog_id"],
            "ground": description["composition"]["colors"]["ground"],
        ]).data
    }
    private func executionID() throws -> String { try snapshot.requiredString("execution_id") }
    private func canonicalUnsigned(_ value: ExactJSON, key: String) throws -> UInt64 {
        let text = try value.requiredString(key)
        guard let number = UInt64(text), String(number) == text else { throw HostError("pipeline_schema_violation") }
        return number
    }
    private func nextDecimal(_ value: String) throws -> String {
        guard let number = UInt64(value), String(number) == value, number < UInt64.max else { throw HostError("sequence_exhausted") }
        return String(number + 1)
    }
    private func within(_ count: Int, limit: ExactJSON) throws {
        guard let maximum = limit.number.flatMap(Int.init), maximum > 0 else { throw HostError("invalid_pipeline_limits") }
        guard count <= maximum else { throw HostError("transport_size_limit") }
    }
    private func canvasRatio(_ options: ExactJSON) -> Double? {
        guard let width = options["canvas"]["width"].number.flatMap(Double.init),
              let height = options["canvas"]["height"].number.flatMap(Double.init),
              width.isFinite, height.isFinite, width > 0, height > 0 else { return nil }
        return width / height
    }
    private func legacyRenderLimits(_ budget: ExactJSON) -> String? {
        let maximum = budget["maximum"]
        guard maximum.object != nil else { return nil }
        return ExactJSON.object(["max_expanded_primitives": maximum["primitive_marks"],
                                 "max_expanded_per_instruction": maximum["maximum_per_template_primitive_marks"],
                                 "schema_count_max": maximum["maximum_resolved_count"],
                                 "max_instructions": maximum["object_templates"]]).text
    }
    private func newID() -> String { UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased() }
}
