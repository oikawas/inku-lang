import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuUI

/// The iPhone's refinements that ask a model: each option is saved in the series as it is drawn, and the band leads
/// back to its tiles. A fixture answers for the provider.
@MainActor final class PhoneRefineTests: XCTestCase {
    private var root = URL(fileURLWithPath: "/")

    override func setUp() async throws {
        root = FileManager.default.temporaryDirectory.appendingPathComponent("phone-refine-\(UUID())")
    }
    override func tearDown() async throws { try? FileManager.default.removeItem(at: root) }

    /// A work drawn in words with composition by `fixture:own`, the first of its series.
    private func drawn(route: String = "read_and_draw", words: String = "紫の にほへる妹") async throws -> (app: AppModel, provider: RefineFixture, work: SavedWork, series: String) {
        let provider = RefineFixture()
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"), transport: provider)
        app.usesDrawDefaults = true
        await app.initialize()
        let service = ProviderSettings(id: "fixture", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false,
                                       models: ["own", "a", "b", "c", "d", "e"].map { .init(id: $0) })
        try await app.updateHostSettings(HostSettings(providers: [service], models: .init(stage1Model: "fixture:own", stage2Model: "fixture:own")))
        var defaults = app.drawDefaults
        defaults["describe"]?.models.stage1 = "fixture:own"; defaults["describe"]?.models.stage2 = "fixture:own"
        defaults["describe"]?.route = route; defaults["describe"]?.composition = "on"; defaults["describe"]?.sketch = "off"
        defaults["describe"]?.catalog.mode = "fixed"
        try app.saveDrawDefaults(defaults)
        app.phoneDrawText = words
        let saved = await app.drawPhoneDescription()
        let work = try XCTUnwrap(saved, app.phoneDrawFailure ?? "")
        let key = try await app.auxiliaryDatabase().seriesKey(workID: work.id)
        return (app, provider, work, try XCTUnwrap(key))
    }

    private func children(_ app: AppModel, _ series: String) async throws -> [LibrarySeriesWork] {
        Array(try await app.auxiliaryDatabase().seriesWorks(key: series).dropFirst())
    }

    private func picked(_ models: [String], _ app: AppModel, _ work: SavedWork) async -> ComparisonModel {
        let comparison = ComparisonModel(work: work, kind: .model)
        await comparison.initialize(app: app)
        for model in models { comparison.selectModel("fixture:" + model, selected: true) }
        return comparison
    }

    private func form(_ app: AppModel, _ work: SavedWork) async -> CompositionFormModel {
        let form = CompositionFormModel(work: work)
        await form.initialize(app: app)
        XCTAssertNil(form.errorText)
        return form
    }

    private func edit(_ text: String, _ app: AppModel, _ work: SavedWork) async -> WorkEditModel {
        let edit = WorkEditModel(work: work, mode: .description)
        await edit.initialize(app: app)
        edit.draftText = text
        return edit
    }

    private func waitUntil(_ condition: () async -> Bool, file: StaticString = #filePath, line: UInt = #line) async throws {
        for _ in 0..<1000 {
            if await condition() { return }
            try await Task.sleep(for: .milliseconds(10))
        }
        XCTFail("waited too long", file: file, line: line)
    }

    // MARK: Models and composition

    func testOnlyConnectionsThatCanDrawOfferModels() async throws {
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        let open = ProviderSettings(id: "open", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: false, models: [])
        let keyless = ProviderSettings(id: "keyless-\(UUID())", baseURL: URL(string: "http://127.0.0.1:1")!, requiresAPIKey: true, models: [])
        let usable = await app.phoneUsableProviders([keyless, open])
        XCTAssertEqual(usable.map(\.id), ["open"])
    }

    func testModelsAreDrawnTogetherAndSavedInTheSeries() async throws {
        let (app, provider, work, series) = try await drawn()
        let comparison = await picked(["a", "b", "c", "d", "e"], app, work)
        XCTAssertEqual(comparison.modelReferences.count, 4, "at most four")
        await provider.gather(4)
        await app.phoneSeriesRun.start(models: comparison, series: series, app: app)
        let most = await provider.mostAtOnce
        XCTAssertEqual(most, 4)
        let saved = try await children(app, series)
        XCTAssertEqual(Set(saved.compactMap(\.item.work.stage1Model)), ["fixture:a", "fixture:b", "fixture:c", "fixture:d"])
        XCTAssertTrue(saved.allSatisfy { $0.edge?.derivationKind == "model_comparison" && $0.edge?.parentNodeID == work.lineageNodeID })
        let run = app.phoneSeriesRun
        XCTAssertNil(run.notice); XCTAssertTrue(run.lanes.isEmpty); XCTAssertEqual(run.savedCount, 4)
        XCTAssertNil(app.errorText); XCTAssertEqual(app.phoneBands.filter { $0 == .refining }, [])
        XCTAssertTrue(comparison.candidates.isEmpty)
        let listed = try await app.auxiliaryDatabase().librarySeries(limit: 10)
        XCTAssertEqual(listed.total, 1)
    }

    func testOneOrFourPicturesOfTheChosenComposition() async throws {
        let (app, provider, work, series) = try await drawn()
        let one = await form(app, work)
        one.selectedForm = "grid"
        await app.phoneSeriesRun.start(composition: one, count: 1, series: series, app: app)
        XCTAssertNil(app.phoneSeriesRun.notice)
        let first = try await children(app, series)
        XCTAssertEqual(first.map { $0.edge?.derivationKind }, ["composition_form_change"])
        XCTAssertEqual(try ExactJSON(data: Data(XCTUnwrap(first.first?.edge).metadataJSON.utf8))["form_to"].string, "grid")

        let theses = await form(app, work)
        theses.change = .proposedTheses
        XCTAssertFalse(theses.allows(1)); XCTAssertTrue(theses.allows(4))
        await provider.gather(4)
        await app.phoneSeriesRun.start(composition: theses, count: 4, series: series, app: app)
        XCTAssertNil(app.phoneSeriesRun.notice); XCTAssertTrue(app.phoneSeriesRun.lanes.isEmpty)
        let all = try await children(app, series)
        XCTAssertEqual(all.count, 5)
        let asked = try all.dropFirst().compactMap { try ExactJSON(data: Data(XCTUnwrap($0.edge).metadataJSON.utf8))["thesis_to"].string }
        XCTAssertEqual(asked.count, 4)
    }

    func testAMeaningThatOnlySaysTheNameAgainIsLeftOut() {
        XCTAssertEqual(PhoneRefineChoice.note("格子", of: "格子"), "")
        XCTAssertEqual(PhoneRefineChoice.note("横の帯を重ねる", of: "帯"), "横の帯を重ねる")
        XCTAssertEqual(PhoneRefineChoice.note("", of: "帯"), "")
    }

    func testAWrittenThesisIsDrawnOnce() async throws {
        let (app, _, work, series) = try await drawn()
        let thesis = await form(app, work)
        thesis.change = .authorThesis
        XCTAssertFalse(thesis.allows(1), "nothing is written")
        thesis.authorThesis = "妹を右下に置く。"
        XCTAssertTrue(thesis.allows(1)); XCTAssertFalse(thesis.allows(4))
        await app.phoneSeriesRun.start(composition: thesis, count: 1, series: series, app: app)
        let saved = try await children(app, series)
        XCTAssertEqual(saved.count, 1)
    }

    /// The windows of the iPad and the Mac keep their candidates unsaved.
    func testTheSharedWindowsStillSaveNothingByThemselves() async throws {
        let (app, _, work, series) = try await drawn()
        let comparison = await picked(["a", "b"], app, work)
        await comparison.generate(app: app)
        XCTAssertEqual(comparison.candidates.map(\.label), ["a", "b"]); XCTAssertTrue(comparison.hasUnsaved)
        let composed = await form(app, work)
        composed.change = .proposedTheses
        await composed.generate(app: app, count: 1)
        XCTAssertTrue(composed.candidates.isEmpty)
        await composed.generate(app: app, count: 4)
        XCTAssertEqual(composed.candidates.count, 4); XCTAssertTrue(composed.hasUnsaved)
        XCTAssertTrue(composed.candidates.first?.label.hasPrefix("1. ") == true)
        let saved = try await children(app, series)
        XCTAssertTrue(saved.isEmpty)
    }

    // MARK: Failing and stopping

    func testAFailedModelSaysWhyAndTheBandLeadsToItsTiles() async throws {
        let (app, provider, work, series) = try await drawn()
        await provider.fail("b")
        await app.phoneSeriesRun.start(models: await picked(["a", "b"], app, work), series: series, app: app)
        let run = app.phoneSeriesRun
        let saved = try await children(app, series)
        XCTAssertEqual(saved.compactMap(\.item.work.stage1Model), ["fixture:a"])
        guard case .failed(let reason)? = run.lanes.first?.state, run.lanes.count == 1 else { return XCTFail("\(run.lanes)") }
        XCTAssertFalse(reason.isEmpty); XCTAssertNotEqual(reason, app.failureMessage(HostError("comparison_candidate_requires_edit")))
        XCTAssertNil(app.errorText, "the shared alert stays out of it")
        XCTAssertEqual(app.phoneBands.last, .refinementFailed(reason: reason))
        app.openPhoneBand(.refinementFailed(reason: reason))
        XCTAssertEqual(app.phoneSeriesToView, .init(series: series, workID: work.id))
        run.dismissProblem()
        XCTAssertTrue(run.lanes.isEmpty)
        XCTAssertFalse(app.phoneBands.contains(.refinementFailed(reason: reason)))
    }

    func testStoppingModelsKeepsWhatIsSavedHereAndInTheBackground() async throws {
        let (app, provider, work, series) = try await drawn()
        let run = app.phoneSeriesRun
        await provider.hold("b")
        for away in [false, true] {
            let before = try await children(app, series).count
            let task = Task { await run.start(models: await self.picked(["a", "b"], app, work), series: series, app: app) }
            try await waitUntil { run.done == 1 && run.running }
            XCTAssertEqual(app.phoneBands.last, .refining)
            XCTAssertEqual(run.progressText(display: app.display).suffix(3), "1/2")
            app.openPhoneBand(.refining)
            XCTAssertEqual(app.phoneSeriesToView?.series, series)
            if away { app.markPhoneBackgroundStop() }
            await app.stopEveryRun(); await task.value
            let after = try await children(app, series).count
            XCTAssertEqual(after, before + 1)
            XCTAssertTrue(run.lanes.isEmpty); XCTAssertFalse(app.hasActiveRun)
            XCTAssertEqual(run.notice, away ? .stoppedInBackground : .stopped)
            XCTAssertEqual(app.phoneBands.contains { if case .refinementFailed = $0 { true } else { false } }, away)
            XCTAssertFalse(app.phoneBackgroundStopped)
        }
    }

    func testStoppingWhileThesesAreAskedFor() async throws {
        let (app, provider, work, series) = try await drawn()
        let theses = await form(app, work)
        theses.change = .proposedTheses
        await provider.hold("own")
        let task = Task { await app.phoneSeriesRun.start(composition: theses, count: 4, series: series, app: app) }
        try await waitUntil { await provider.held }
        XCTAssertEqual(app.phoneSeriesRun.lanes.count, 4)
        await app.phoneSeriesRun.stop(app: app); await task.value
        XCTAssertEqual(app.phoneSeriesRun.notice, .stopped)
        XCTAssertFalse(app.hasActiveRun)
    }

    // MARK: Words

    func testEditedWordsBecomeTheNextTile() async throws {
        let (app, _, work, series) = try await drawn()
        await app.phoneSeriesRun.start(words: await edit("紫の にほへる妹 人妻ゆゑに", app, work), series: series, app: app)
        XCTAssertNil(app.phoneSeriesRun.notice); XCTAssertTrue(app.phoneSeriesRun.lanes.isEmpty)
        let saved = try await children(app, series)
        XCTAssertEqual(saved.map { $0.edge?.derivationKind }, ["description_edit"])
        XCTAssertEqual(saved.first?.item.work.effectiveSourceText, "紫の にほへる妹 人妻ゆゑに")
        XCTAssertFalse(app.phoneNeedsReview)
    }

    func testWordsThatFailOrAreStoppedSaveNothing() async throws {
        let (app, provider, work, series) = try await drawn()
        let run = app.phoneSeriesRun
        await provider.fail("own")
        await run.start(words: await edit("青い円", app, work), series: series, app: app)
        guard case .failed? = run.lanes.first?.state else { return XCTFail("\(run.lanes)") }
        XCTAssertEqual(run.lanes.first?.kind, "description_edit"); XCTAssertNil(app.errorText); XCTAssertNil(run.notice)

        await provider.hold("own")
        for away in [false, true] {
            let task = Task { await run.start(words: await self.edit("青い円", app, work), series: series, app: app) }
            try await waitUntil { await provider.held }
            XCTAssertEqual(app.phoneBands.last, .refining)
            if away { app.markPhoneBackgroundStop(); await app.stopEveryRun() } else { await run.stop(app: app) }
            await task.value
            XCTAssertEqual(run.notice, away ? .stoppedInBackground : .stopped)
            XCTAssertTrue(run.lanes.isEmpty); XCTAssertFalse(app.hasActiveRun)
            await provider.hold("own")
        }
        let saved = try await children(app, series)
        XCTAssertTrue(saved.isEmpty)
    }

    /// The core keeps the lines a description's own model could not mend, and asks for no completion: the edit is saved
    /// and nothing waits for the author.
    func testUnreadablePartsOfEditedWordsLeaveNoReview() async throws {
        let (app, provider, work, series) = try await drawn(route: "stages", words: "a red circle")
        await provider.leaveAHole()
        await app.phoneSeriesRun.start(words: await edit("orange circles", app, work), series: series, app: app)
        let saved = try await children(app, series), tags = await provider.tags
        XCTAssertEqual(saved.count, 1)
        XCTAssertTrue(saved.first?.item.work.ddl?.contains("randomly") == true)
        XCTAssertFalse(tags.contains("complete_visible_ddl_holes"))
        XCTAssertFalse(app.phoneNeedsReview); XCTAssertEqual(app.phoneBands, [])
    }

    /// A review left in the band outlives the models drawn meanwhile, holds back edited words, and still closes.
    func testAWaitingReviewIsNotReplaced() async throws {
        let (app, _, work, series) = try await drawn()
        let drawing = PhoneDrawingWait(description: "orange circles", aspect: 1)
        let other = await app.runPhoneDrawing(drawing) {
            var request = try app.requestForPhoneDescription("orange circles")
            request.authoring = .directDDL(RefineFixture.hole)
            return request
        }
        app.openPhonePendingReview()
        XCTAssertEqual(app.phoneReviewStage, .issues)
        await app.phoneSeriesRun.start(models: await picked(["a"], app, work), series: series, app: app)
        XCTAssertEqual(app.phoneReviewStage, .issues); XCTAssertEqual(app.phoneBands.last, .review)
        await app.phoneSeriesRun.start(words: await edit("紫の にほへる妹 人妻ゆゑに", app, work), series: series, app: app)
        let held = try await children(app, series).compactMap { $0.edge?.derivationKind }
        XCTAssertEqual(held, ["model_comparison"])
        app.openPhoneBand(.review)
        XCTAssertTrue(app.phoneReviewShown)
        let closed = await app.finishPhoneReview()
        XCTAssertEqual(closed?.id, try XCTUnwrap(other).id)
        XCTAssertFalse(app.phoneNeedsReview)
        await app.phoneSeriesRun.start(words: await edit("紫の にほへる妹 人妻ゆゑに", app, work), series: series, app: app)
        let after = try await children(app, series)
        XCTAssertEqual(after.count, 2)
    }

    // MARK: The cards

    func testTheCardsNameColorsAlikeAndTheTool() async throws {
        let (app, _, _, _) = try await drawn()
        for (language, color, arrangement, tool) in [("ja", "色", "色", "デジタル"), ("en", "Color catalog", "Color arrangement", "digital")] {
            app.display.preferences.language = language
            XCTAssertEqual(PhoneSeriesView.name("catalog_change", display: app.display), color)
            XCTAssertEqual(PhoneSeriesView.name("color_arrangement_change", display: app.display), arrangement)
            func edge(_ tools: String) -> LineageEdge {
                LineageEdge(id: "e", parentNodeID: "p", childNodeID: "c", derivationKind: "tool_change", metadataJSON: #"{"tools":\#(tools)}"#, at: 0)
            }
            XCTAssertEqual(PhoneSeriesView.toolNames(edge(#"{"0":"computer","1":"computer"}"#), saijiki: app.saijiki, language: language), tool)
            XCTAssertNil(PhoneSeriesView.toolNames(edge(#"{"0":"rotring"}"#), saijiki: app.saijiki, language: language))
        }
    }
}

/// Answers every stage of both routes. A model can fail or be held until it is cancelled.
actor RefineFixture: ProviderTransport {
    static let hole = "scatter 10 orange circles diameter 0.12 randomly at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
    private var failing: Set<String> = [], holding: Set<String> = []
    private(set) var held = false
    private(set) var tags: [String] = []
    private var hole = false
    private var wanted = 0, inside = 0
    private(set) var mostAtOnce = 0

    func fail(_ model: String) { failing = [model]; holding = [] }
    func hold(_ model: String) { holding = [model]; failing = []; held = false }
    func leaveAHole() { hole = true }
    /// The next first answers wait for each other until `count` are asked for.
    func gather(_ count: Int) { wanted = count; mostAtOnce = 0 }

    func perform(action: Data, models: ModelSelection, providers: [ProviderSettings], credentials: any CredentialStore,
                 onBytes: @escaping @Sendable (Int) -> Void) async throws -> Data {
        let value = try ExactJSON(data: action), tag = try value.requiredString("tag")
        tags.append(tag)
        let model = String(models.stage1Model.split(separator: ":").last ?? "")
        let message = value["payload"]["prompt"]["message"].string ?? ""
        if failing.contains(model) { throw HostError("provider_failed") }
        if holding.contains(model) { held = true; try await Task.sleep(for: .seconds(60)) }
        if tag == "write_description_ddl", wanted > 0 {
            inside += 1; mostAtOnce = max(mostAtOnce, inside)
            for _ in 0..<500 where mostAtOnce < wanted { try await Task.sleep(for: .milliseconds(10)) }
            inside -= 1
        }
        let result: String, response: String
        switch tag {
        case "read_description":
            result = "description_read"
            response = #"{"viewpoint":{"speaker":"我","speaker_quote":"","eye":"妹の姿を見る。","addressee_quote":"","speaker_seen_quote":""},"core":["紫の姿"],"items":[{"kind":"scene","quote":"紫の にほへる妹","image":"紫の円"}],"reading":"紫の姿を読んだ。"}"#
        case "compose_description":
            result = "description_composed"
            let form = (try? ExactJSON(data: Data(message.utf8)))?["composition_form"].string ?? "one_corner"
            response = #"{"thesis":"紫の妹を左上に置く。","form":""# + form + #"","things":[{"thing":1,"what":"妹","role":"focal","kind":"cluster","quote":"妹"},{"thing":2,"what":"紫の影","role":"accent","kind":"cluster","quote":"紫"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"妹を画の中心にする。"}"#
        case "write_description_ddl", "review_description_ddl":
            result = tag == "write_description_ddl" ? "description_ddl_written" : "description_ddl_reviewed"
            response = #"{"sentences":[{"thing":0,"text":"背景を白で埋める。"},{"thing":1,"text":"画面の横0.381966、縦0.381966の位置に、直径0.3の紫の塗りの円を1個置く。"},{"thing":2,"text":"画面の横0.6、縦0.6の位置に、幅0.2、高さ0.15の青の薄い塗りの三角を1個置く。"}],"figures":[]}"#
        case "choose_colors":
            result = "colors_chosen"
            response = #"{"main_law":"C8","laws":{"C8":{"chord":"complement","assignments":[{"layer":1,"color":"yellow"}]}},"reason":"影を黄にする。"}"#
        case "complete_visible_ddl_holes":
            result = "visible_ddl_hole_patch_generated"
            let holes = try ExactJSON(data: Data(message.utf8))["selected_holes"].array ?? []
            response = ExactJSON.object(["results": .array(holes.map {
                .object(["id": $0["id"], "status": .string("unresolved"), "reason": .string("unsupported")])
            })]).text
        default:
            result = "normalized_ddl_generated"
            response = message.contains("theses") || value["payload"].text.contains(#""purpose":"theses""#) || value.text.contains("theses-")
                ? #"{"theses":["妹を左上に置く。","紫を画面の底に沈める。","円を縁へ寄せる。","影を中心に重ねる。"]}"#
                : hole ? #"{"normalized_ddl":"\#(Self.hole)"}"#
                : #"{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"#
        }
        return ExactJSON.object(["tag": .string(result), "identity": value["identity"], "response": .string(response), "elapsed_ms": .string("1")]).data
    }
}
