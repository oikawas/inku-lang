import InkuPersistence
import XCTest
@testable import InkuUI

/// The conditions on the listing and the ways out of them, the strip's arrows, and what is asked and said when works
/// are changed.
@MainActor
final class LibraryConditionTests: XCTestCase {
    private func makeApp(works count: Int = 0) async throws -> AppModel {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-conditions-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        for index in 0..<count {
            let work = SavedWork(id: "work-\(index)", at: Int64(index + 1), input: "test \(index)", score: "{}", svg: "<svg/>",
                                 lineageNodeID: "node-\(index)")
            try await app.auxiliaryDatabase().save(work, node: LineageNode(id: "node-\(index)", historyID: work.id, at: work.at))
        }
        return app
    }

    func testClearingRemovesEveryConditionButNotThePlace() async throws {
        let app = try await makeApp()
        let library = app.library
        XCTAssertFalse(library.conditioned)
        library.query = "  "
        XCTAssertFalse(library.conditioned, "Blanks search for nothing")
        library.isTrash = true
        XCTAssertFalse(library.conditioned, "The trash is a place")
        let choice = LibraryModelFilterChoice(label: "m", filter: try XCTUnwrap(LibraryModelFilter(models: ["m"])), count: 1)
        let conditions: [() -> Void] = [
            { library.query = "moon" }, { library.starredOnly = true }, { library.revisionOnly = true }, { library.modelFilter = choice },
        ]
        for condition in conditions {
            condition()
            XCTAssertTrue(library.conditioned)
            library.clearConditions()
            XCTAssertFalse(library.conditioned)
        }
        for condition in conditions { condition() }
        library.clearConditions()
        XCTAssertFalse(library.conditioned)
        XCTAssertEqual(library.query, "")
        XCTAssertTrue(library.isTrash)
    }

    func testAnEmptyListingSaysWhyAndHowToGoOn() async throws {
        let display = try await makeApp().display
        display.preferences.language = "ja"
        func listing(_ grouping: LibraryModel.Grouping, _ layout: LibraryLayout, trash: Bool = false, conditioned: Bool = false) -> LibraryEmptyListing {
            LibraryEmptyListing(grouping: grouping, layout: layout, isTrash: trash, conditioned: conditioned)
        }
        for conditioned in [false, true] {
            let thumbnails = listing(.lineage, .grid, conditioned: conditioned)
            XCTAssertTrue(thumbnails.offersTimeline)
            XCTAssertEqual(thumbnails.offersClearing, conditioned)
            XCTAssertTrue(thumbnails.message(display).contains("2 つ以上ある系譜だけ"))
            XCTAssertNil(thumbnails.heading(display))
            XCTAssertTrue(listing(.description, .grid, conditioned: conditioned).message(display).contains("2 つ以上ある記述だけ"))
            let rows = listing(.lineage, .list, conditioned: conditioned)
            XCTAssertFalse(rows.offersTimeline, "The list shows every lineage")
            XCTAssertEqual(rows.offersClearing, conditioned)
        }
        let filtered = listing(.timeline, .grid, trash: true, conditioned: true)
        XCTAssertEqual(filtered.reason, .noMatch)
        XCTAssertEqual(filtered.message(display), "この条件に合う作品はありません。")
        XCTAssertTrue(filtered.offersClearing)
        XCTAssertFalse(filtered.offersTimeline)
        XCTAssertEqual(listing(.timeline, .grid, trash: true).reason, .trash)
        XCTAssertEqual(listing(.timeline, .list).reason, .library)
        XCTAssertFalse(listing(.timeline, .list).offersClearing)
    }

    func testArrowsOpenTheFirstWorkWhenTheShownOneIsNotInTheList() async throws {
        let app = try await makeApp(works: 3)
        let history = HistoryModel()
        await history.connect(app: app)
        XCTAssertNil(history.selectedIndex)
        XCTAssertTrue(history.canMoveNewer)
        XCTAssertTrue(history.canMoveOlder)
        for delta in [-1, 1] {
            let opened = await history.navigate(app: app, fromWorkID: "elsewhere", delta: delta, selectWork: false)
            XCTAssertEqual(opened?.id, "work-2", "The newest, whichever arrow")
        }
        let older = await history.navigate(app: app, fromWorkID: "work-2", delta: 1, selectWork: false)
        XCTAssertEqual(older?.id, "work-1")
        let empty = HistoryModel()
        await empty.connect(app: try await makeApp())
        XCTAssertFalse(empty.canMoveNewer)
        XCTAssertFalse(empty.canMoveOlder)
    }

    func testAFailedMarkIsSaidInTheNoticeAndLeavesNothingElse() async throws {
        let app = try await makeApp(works: 1)
        await app.library.refresh()
        let gone = SavedWork(id: "gone", at: 1, input: "test", score: "{}", svg: "<svg/>")
        let notice = LibraryChangeNotice()
        await app.library.change(notice: notice) { await $0.toggleRevision(gone) }
        XCTAssertNotNil(notice.reason)
        XCTAssertNil(app.library.errorText)
        notice.close()
        await app.library.change(notice: notice) { await $0.toggleStar($0.works[0]) }
        XCTAssertNil(notice.reason)
        XCTAssertTrue(app.library.works[0].starred)
        await app.library.change(notice: nil) { await $0.toggleRevision(gone) }
        XCTAssertNotNil(app.library.errorText, "Where no window shows it, it stays as before")
    }

    func testQuestionsBeforeTrashAndDeletion() async throws {
        let display = try await makeApp().display
        display.preferences.language = "ja"
        let trash = LibraryDeletion(ids: ["a", "b"], movesToTrash: true).question(display: display, trashed: 9)
        XCTAssertEqual(trash.message, "2件をごみ箱に移動しますか？ あとで戻せます。")
        XCTAssertEqual(trash.runLabel, "ごみ箱へ移動")
        XCTAssertFalse(trash.destructive)
        let delete = LibraryDeletion(ids: ["a"]).question(display: display, trashed: 9)
        XCTAssertTrue(delete.message.hasPrefix("1件を完全に削除しますか？ 元に戻せません。"))
        XCTAssertEqual(delete.runLabel, "完全に削除")
        XCTAssertTrue(delete.destructive)
        XCTAssertTrue(LibraryDeletion(ids: [], empty: true).question(display: display, trashed: 9).message.hasPrefix("9件を"))
        display.preferences.language = "en"
        XCTAssertEqual(LibraryDeletion(ids: ["a"], movesToTrash: true).question(display: display, trashed: 0).message,
                       "Move 1 work to trash? You can restore it later.")
    }

    func testPreviewClosesWhenItsWorkGoesToTheTrash() async {
        let listed = SavedWork(id: "fixture", at: 1, input: "test", score: "{}", svg: "")
        var moved = listed; moved.trashed = true
        for closes in [false, true] {
            let preview = LibraryPreviewModel()
            preview.show(listed)
            await preview.loadAnnotation(using: { _ in LibraryAnnotation() }, readWork: { _ in moved }, closesWhenTrashed: closes)
            XCTAssertEqual(preview.work == nil, closes)
            preview.show(moved)
            await preview.loadAnnotation(using: { _ in LibraryAnnotation() }, readWork: { _ in moved }, closesWhenTrashed: closes)
            XCTAssertNotNil(preview.work, "A work shown from the trash stays")
        }
    }

    func testSearchPlaceholderShortensOnlyWhenItDoesNotFit() {
        XCTAssertTrue(InkuClearableSearchField.fits(130, box: 0, textScale: 1), "Not laid out yet")
        XCTAssertTrue(InkuClearableSearchField.fits(130, box: 180, textScale: 1))
        XCTAssertFalse(InkuClearableSearchField.fits(130, box: 150, textScale: 1))
    }
}
