import Foundation
import SQLite3
import InkuHost
import InkuPersistence
import InkuUI

/// Server `_recompose` / Web layout options: numeric composition ranges chosen again by principle or by chance
/// with the real core, drawn as direct DDL children; ranges that cannot move keep the saved document.
@MainActor func runRecomposeChecks() async throws {
    let folder = FileManager.default.temporaryDirectory.appendingPathComponent("inku-recompose-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: folder) }
    let databaseURL = folder.appendingPathComponent("works.sqlite")
    let app = AppModel(databaseURL: databaseURL, transport: RecomposeNoProvider())
    await app.initialize()
    let provider = ProviderSettings(id: "check", baseURL: URL(string: "http://localhost:1/v1")!, requiresAPIKey: false,
                                    models: [ProviderModelSettings(id: "m")])
    try await app.updateHostSettings(HostSettings(providers: [provider], models: ModelSelection(stage1Model: "check:m", stage2Model: "check:m")))
    try await app.selectSharedDrawingModel("check:m")

    let ranged = """
    Paper.
    Fill the background with white.
    Fill one gray pen dense flat square side length 0.4 at the left half (horizontal 0 to 1/2, vertical 0 to 1).
    Place one red pen dense flat circle diameter 0.12 at the upper left quarter (horizontal 0 to 1/2, vertical 0 to 1/2).
    """
    guard await app.drawNewDDL(ranged), let parent = app.displayedWork, let parentDDL = parent.ddl else {
        throw CheckFailure.message("Ranged parent failed: \(app.errorText ?? app.status)")
    }
    guard await app.drawNewDDL("「空」（横0〜1、縦0〜1/3）に、赤い円を1個置く。"), let still = app.displayedWork else {
        throw CheckFailure.message("Unranged parent failed: \(app.errorText ?? app.status)")
    }
    // Reproduce a migrated work with no outstanding words. An unmarked paste below must stop.
    var connection: OpaquePointer?
    guard sqlite3_open(databaseURL.path, &connection) == SQLITE_OK else { throw CheckFailure.message("Fixture DB") }
    let statement = """
    INSERT INTO saijiki_migration(work_id,detail,placement)
    VALUES ('\(still.id)','{}','{"words":[],"consumed":false,"legacy_redraw":true}')
    """
    let inserted = sqlite3_exec(connection, statement, nil, nil, nil)
    sqlite3_close(connection)
    guard inserted == SQLITE_OK else { throw CheckFailure.message("Legacy fixture") }
    guard await app.drawNewDDL("「空」（横0〜1、縦0〜1/3）に、半径0.03の青の円を1個置く。"),
          let quoted = app.displayedWork else { throw CheckFailure.message("Quoted range failed") }
    let layout = RefinementModel(work: quoted)
    await layout.initialize(app: app)
    for count in [1, 4] {
        await layout.generate(app: app, count: count)
        guard layout.candidates.isEmpty, layout.slots.isEmpty, app.displayedWork?.id == quoted.id,
              layout.errorText == "置きの控えがないため、配置を変えられない。" else {
            throw CheckFailure.message("Missing placement record did not stop layout: \(layout.errorText ?? layout.status)")
        }
    }
    do {
        _ = try await app.makeRefinementRequest(work: quoted, kind: "layout_change")
        throw CheckFailure.message("Layout returned a request without a placement record")
    } catch where error.localizedDescription == layout.errorText {}
    var report: [String] = []
    var step = "principled"
    let succeeded = await app.performComparison(status: "recompose check") { token in
        // Failure: an option drew the saved ranges again instead of choosing them by principle.
        let principled = try await app.makeDrawingAdjustmentPlans(work: parent, count: 4)
        var candidates: [PreparedCandidate] = []
        for plan in principled {
            guard let recomposition = plan.recomposition, recomposition.mode == .principled, recomposition.recomposed,
                  !recomposition.moves.isEmpty, let source = recomposition.source, source != parentDDL else {
                throw CheckFailure.message("Principled option did not recompose: \(String(describing: plan.recomposition))")
            }
            let candidate = try await app.prepareDrawingAdjustmentCandidate(plan: plan, token: token)
            guard candidate.work.ddl == source else { throw CheckFailure.message("Option drew \(candidate.work.ddl ?? "-") instead of the chosen source") }
            candidates.append(candidate)
        }
        report.append("principled moves " + principled.map { String($0.recomposition!.moves.count) }.joined(separator: "/"))
        // Failure: the adopted child forgot how its ranges were chosen.
        step = "adopt"
        let saved = try await app.adoptDrawingAdjustmentCandidate(candidate: candidates[0], token: token)
        guard let node = saved.lineageNodeID, let edge = try await InkuDatabase(url: databaseURL).edge(childNodeID: node),
              edge.derivationKind == "layout_change",
              let metadata = try? ExactJSON(data: Data(edge.metadataJSON.utf8)),
              metadata["recompose_mode"].string == "principled", metadata["composition_seed"].number != nil else {
            throw CheckFailure.message("Adopted layout child lost recompose_mode or composition_seed")
        }
        // Failure: chance was not asked, or answered outside recomposed / same_ranges.
        step = "chance"
        let chance = try await app.makeDrawingAdjustmentPlans(work: parent, count: 4, recomposeMode: .chance)
        guard chance.allSatisfy({ plan in plan.recomposition.map { $0.mode == .chance && ($0.recomposed || $0.reason == "same_ranges") } ?? false }) else {
            throw CheckFailure.message("Chance options: \(chance.map { String(describing: $0.recomposition) })")
        }
        report.append("chance recomposed \(chance.filter { $0.recomposition!.recomposed }.count)/4")
        // Failure: a work without ranges did not say why, or did not keep its document.
        step = "unchanged"
        let kept = try await app.makeDrawingAdjustmentPlans(work: still, count: 1)
        guard let recomposition = kept[0].recomposition, !recomposition.recomposed, recomposition.reason == "nothing_to_move",
              recomposition.lines(display: app.display) == ["この作品には構図の範囲が無い。", "指示書は変えず、配置の seed を変えて描き直しました。"] else {
            throw CheckFailure.message("Unranged option: \(String(describing: kept[0].recomposition))")
        }
        step = "candidate"
        let keptCandidate = try await app.prepareDrawingAdjustmentCandidate(plan: kept[0], token: token)
        step = "seed"
        guard keptCandidate.work.ddl == still.ddl, let seed = keptCandidate.work.compositionSeed,
              seed != still.compositionSeed else { throw CheckFailure.message("Legacy redraw lost its DDL or new seed") }
        // Failure: the AI process drew a layout generation without choosing its ranges again.
        step = "generation"
        let generation = try await app.makeRefinementRequest(work: parent, kind: "layout_change")
        guard case .directDDL(let chosen) = generation.authoring, chosen != parentDDL, generation.retainedDocument == nil,
              let generationMetadata = generation.derivationMetadata.flatMap({ try? ExactJSON(data: $0) }),
              generationMetadata["recompose_mode"].string == "principled" else {
            throw CheckFailure.message("AI process layout did not recompose by principle")
        }
    }
    guard succeeded else { throw CheckFailure.message("Recompose check failed (\(step)): \(app.errorText ?? app.status)") }
    print("Recompose passed: layout-only dialog; 4 principled options recomposed (\(report[0])) and drew the chosen sources; the adopted child records recompose_mode; chance options (\(report[1])); a migrated work keeps its DDL with nothing_to_move; the AI process layout recomposes by principle. Real core, no provider.")
}

private actor RecomposeNoProvider: ProviderTransport {
    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        throw HostError("recompose_check_sends_nothing")
    }
}
