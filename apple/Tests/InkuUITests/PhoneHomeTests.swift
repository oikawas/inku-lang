import Foundation
import InkuPersistence
import XCTest
@testable import InkuUI

@MainActor final class PhoneHomeTests: XCTestCase {
    func testTheTileNamesWordsAPhotoOrTheFirstInstruction() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        let ddl = "「空」\n背景を白で埋める。\n円を描く。"
        func title(_ input: String, ddl: String?, fromPhoto: Bool = false) -> PhoneTileTitle {
            PhoneTileTitle(SavedWork(id: "w", at: 1, input: input, score: "{}", svg: "", ddl: ddl), fromPhoto: fromPhoto, display: display)
        }
        XCTAssertEqual(title("雪の朝", ddl: ddl).text, "雪の朝")
        XCTAssertTrue(title("雪の朝", ddl: ddl).isWords)
        XCTAssertEqual(title("", ddl: ddl).text, "背景を白で埋める。")
        XCTAssertFalse(title("", ddl: ddl).isWords)
        XCTAssertEqual(title("", ddl: ddl, fromPhoto: true).text, "写真から")
        XCTAssertFalse(title("", ddl: ddl, fromPhoto: true).isWords)
        display.preferences.language = "en"
        XCTAssertEqual(title("", ddl: ddl, fromPhoto: true).text, "From a photo")
    }

    func testATileIsReadWithItsCountAndItsStar() {
        let display = DisplaySettings()
        for (language, both, starred, count, words) in [
            ("ja", "3 枚、スター、赤い椿", "スター、赤い椿", "2 枚、赤い椿", "赤い椿"),
            ("en", "3 works, Star, 赤い椿", "Star, 赤い椿", "2 works, 赤い椿", "赤い椿")
        ] {
            display.preferences.language = language
            XCTAssertEqual(PhoneTileTitle.spoken(count: 3, starred: true, "赤い椿", display: display), both)
            XCTAssertEqual(PhoneTileTitle.spoken(starred: true, "赤い椿", nil, display: display), starred)
            XCTAssertEqual(PhoneTileTitle.spoken(count: 2, starred: false, "赤い椿", display: display), count)
            XCTAssertEqual(PhoneTileTitle.spoken(count: 1, starred: false, "赤い椿", display: display), words)
        }
    }

    func testMakeLeadsToTheGuideTheReviewOrTheWords() {
        for state in [PhoneDrawState.noConnection, .keyMissing, .signIn, .modelUnavailable] { XCTAssertEqual(state.makeTarget, .guide) }
        XCTAssertEqual(PhoneDrawState.needsReview.makeTarget, .review)
        for state in [PhoneDrawState.drawing, .otherRun] { XCTAssertEqual(state.makeTarget, .unavailable) }
        for state in [PhoneDrawState.empty, .editing, .completedHere, .completedElsewhere, .stopped, .stoppedInBackground, .failed] {
            XCTAssertEqual(state.makeTarget, .words)
        }
    }

    func testAPageClosesOnceWithWhatItOpened() {
        var path = PhoneRoutePath([.work])
        path.open(.instructions(section: "空")); path.open(.instructions(section: "空")); path.open(.saijiki)
        XCTAssertEqual(path.routes, [.work, .instructions(section: "空"), .saijiki])
        path.close(.instructions(section: "空"))
        path.close(.instructions(section: "空"))
        XCTAssertEqual(path.routes, [.work])
        path.open(.series(key: "a", workID: "a1"))
        path.showWork()
        XCTAssertEqual(path.routes, [.work])
        path.close(.work)
        XCTAssertEqual(path.routes, [])
    }

    func testANotificationNamesItsWorkAndWaitsForTheScreen() {
        defer { PhoneDrawingNotice.onOpen = nil }
        XCTAssertNil(PhoneDrawingNotice.workID(notification: "another"))
        PhoneDrawingNotice.onOpen = nil
        PhoneDrawingNotice.open(notification: "drawing-w1")
        var opened: [String] = []
        PhoneDrawingNotice.onOpen = { opened.append($0) }
        XCTAssertEqual(opened, ["w1"])
        PhoneDrawingNotice.open(notification: "drawing-w2")
        XCTAssertEqual(opened, ["w1", "w2"])
        PhoneDrawingNotice.onOpen = { opened.append($0) }
        XCTAssertEqual(opened, ["w1", "w2"])
    }

    func testUndoBringsBackOnlyTheWorksJustMoved() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-phone-home-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let database = try app.auxiliaryDatabase()
        for (id, series) in [("a1", "a"), ("a2", "a"), ("a3", "a"), ("b1", "b")] {
            let node = "node-" + id
            try await database.save(SavedWork(id: id, at: Int64(id.dropFirst())!, input: "moon", score: "{}", svg: "<svg/>", lineageNodeID: node),
                                    node: LineageNode(id: node, historyID: id, at: 1, rootNodeID: "node-\(series)1"))
        }
        await app.library.trash(ids: ["a2"])
        let moved = await PhoneTrashedWorks.trashSeries("node-a1", in: app)
        let first = try XCTUnwrap(moved)
        XCTAssertEqual(Set(first.ids), ["a1", "a3"])
        let other = await PhoneTrashedWorks.trashSeries("node-b1", in: app)
        XCTAssertEqual(other?.ids, ["b1"])
        await first.restore(in: app)
        var trashed: Set<String> = []
        for id in ["a1", "a2", "a3", "b1"] where try await database.work(id: id)?.trashed == true { trashed.insert(id) }
        XCTAssertEqual(trashed, ["a2", "b1"])
        let nothing = await PhoneTrashedWorks.trashSeries("node-b1", in: app)
        XCTAssertNil(nothing)
    }
}
