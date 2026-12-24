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
            for previewed in [false, true] {
                let preview = LibraryPreviewModel()
                if previewed { preview.show(work) }
                for language in ["ja", "en"] {
                    app.display.preferences.language = language
                    for scale in [1.0, 1.3] {
                        let host = NSHostingController(rootView: LibraryView(model: app, preview: preview, onWorkAction: { _, _ in }, onClose: {})
                            .environment(\.inkuTextScale, scale))
                        for width in [820.0, 744, 600] {
                            let used = host.sizeThatFits(in: CGSize(width: width, height: 1100)).width
                            XCTAssertLessThanOrEqual(used, width + 0.5, "\(state.name) \(language) \(scale) preview \(previewed)")
                        }
                    }
                }
            }
        }
    }
}
