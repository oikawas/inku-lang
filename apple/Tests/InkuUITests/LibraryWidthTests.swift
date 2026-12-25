import AppKit
import InkuPersistence
import SwiftUI
import XCTest
@testable import InkuUI

/// The library keeps every control inside an upright iPad's width: a row that does not fit wraps.
@MainActor
final class LibraryWidthTests: XCTestCase {
    func testControlsStayInsideNarrowWidths() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-width-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        let work = SavedWork(id: "w1", at: 1, input: "moon", score: "{}", svg: "<svg/>", lineageNodeID: "n1")
        try await app.auxiliaryDatabase().save(work, node: LineageNode(id: "n1", historyID: "w1", at: 1, rootNodeID: "n1"))
        await app.library.refresh()
        let states: [(name: String, apply: () -> Void)] = [
            ("timeline", { app.library.grouping = .timeline }),
            ("description", { app.library.grouping = .description }),
            ("search", { app.library.grouping = .timeline; app.library.query = String(repeating: "moon ", count: 12) }),
            ("trash", { app.library.query = ""; app.library.isTrash = true }),
        ]
        for state in states {
            state.apply()
            for language in ["ja", "en"] {
                app.display.preferences.language = language
                for scale in [1.0, 1.3] {
                    for width in [820.0, 744, 600] {
                        // The library measures the width it is given, so its rows are asked for theirs one by one.
                        let detail = LibraryBarDetail.fitting(width: width, textScale: scale, english: language == "en",
                                                              ordered: app.library.grouping == .description)
                        let host = NSHostingController(rootView: bars(app, detail).environment(\.inkuTextScale, scale))
                        let used = host.sizeThatFits(in: CGSize(width: width, height: 1100)).width
                        XCTAssertLessThanOrEqual(used, width + 0.5, "\(state.name) \(language) \(scale)")
                    }
                }
            }
        }
    }

    /// At the narrowest width of each step, both rows are still one line each and no word breaks.
    func testEachStepFitsTwoRowsAtItsNarrowestWidth() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-library-steps-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let app = AppModel(databaseURL: root.appendingPathComponent("works.sqlite"))
        await app.initialize()
        for (grouping, trash) in [(LibraryModel.Grouping.timeline, false), (.lineage, false), (.description, false), (.timeline, true)] {
            app.library.grouping = grouping
            app.library.isTrash = trash
            for language in ["ja", "en"] {
                app.display.preferences.language = language
                for scale in [1.0, 1.3] {
                    for detail in LibraryBarDetail.allCases where detail != .wrapping {
                        let width = 12 * max(1, scale) * detail.minimumEm(english: language == "en", ordered: grouping == .description)
                        let name = "\(grouping) trash \(trash) \(language) \(scale) \(detail)"
                        for row in [AnyView(bars(app, detail).head), AnyView(bars(app, detail).tools)] {
                            let host = NSHostingController(rootView: row.environment(\.inkuTextScale, scale))
                            let oneLine = host.sizeThatFits(in: CGSize(width: 6000, height: 1000)).height
                            let used = host.sizeThatFits(in: CGSize(width: width - 24, height: 1000))
                            XCTAssertLessThanOrEqual(used.width, width - 24 + 0.5, name)
                            XCTAssertEqual(used.height, oneLine, accuracy: 0.5, name)
                        }
                    }
                }
            }
        }
    }

    func testStepsHideTheNoteThenTheHeadingsThenTheWords() {
        for english in [false, true] {
            for ordered in [false, true] {
                let steps = LibraryBarDetail.allCases.map { $0.minimumEm(english: english, ordered: ordered) }
                XCTAssertEqual(steps, steps.sorted(by: >))
                func detail(_ width: Double, _ scale: Double = 1) -> LibraryBarDetail {
                    .fitting(width: width, textScale: scale, english: english, ordered: ordered)
                }
                XCTAssertEqual(detail(2000), .full)
                XCTAssertNotEqual(detail(1000), .wrapping, "Two rows in a window 1000 wide")
                XCTAssertFalse(detail(1000).showsWords)
                XCTAssertEqual(detail(600), .wrapping)
                XCTAssertGreaterThan(detail(1500, 1.3), detail(1500), "Larger words leave earlier")
                XCTAssertEqual(detail(1500, 0.85), detail(1500))
            }
        }
        XCTAssertFalse(LibraryBarDetail.withoutNote.showsNote)
        XCTAssertTrue(LibraryBarDetail.withoutNote.showsHeadings)
        XCTAssertFalse(LibraryBarDetail.withoutHeadings.showsHeadings)
        XCTAssertTrue(LibraryBarDetail.withoutHeadings.showsWords)
    }

    private func bars(_ app: AppModel, _ detail: LibraryBarDetail) -> LibraryBars {
        LibraryBars(model: app, detail: detail, naming: ModelNaming(), visibleIDs: ["w1"], writingDisabled: false,
                    deletion: .constant(nil), onClose: {})
    }

}
