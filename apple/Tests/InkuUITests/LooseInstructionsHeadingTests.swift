import SwiftUI
import XCTest
@testable import InkuUI

#if os(macOS)
/// The heading of the instructions that belong to no work, in the narrow panel of the description.
@MainActor final class LooseInstructionsHeadingTests: XCTestCase {
    /// Failure: in English, or with larger words, the heading breaks inside a word and the buttons say "New in…".
    func testTheHeadingAndItsButtonsKeepTheirWords() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("loose-heading-\(UUID())")
        defer { try? FileManager.default.removeItem(at: root) }
        let app = try await WritingFixture.app(root: root, transport: WritingFixture())
        app.inputMode = "description"; app.descriptionText = "a red circle"
        await app.generate()
        let work = try XCTUnwrap(app.selectedWork)
        app.setDdlBoxText("place one circle.", for: work)
        await app.library.trash(ids: [work.id])
        await app.displayedWorkLeft(next: [])
        XCTAssertNotNil(app.looseInstructions)
        let display = app.display, before = display.preferences
        defer { display.preferences = before }

        func host(_ view: some View) -> NSHostingView<AnyView> {
            NSHostingView(rootView: AnyView(view.environment(display).environment(\.inkuTextScale, display.preferences.textScale).environment(\.colorScheme, .light)))
        }
        func box(_ width: CGFloat) -> CGFloat {
            let host = host(LooseInstructionsBox(model: app, disabled: false, onNewDDL: {}, onOpenEditor: {}).frame(width: width))
            return host.fittingSize.height
        }
        func button(_ icon: InkuIconName, _ title: String) -> CGSize {
            host(Button {} label: { InkuIconLabel(icon: icon, title: title) }.buttonStyle(InkuGhostButtonStyle())).fittingSize
        }
        for language in ["ja", "en"] {
            for step in [1, 4] {
                display.preferences.language = language; display.preferences.textSizeStep = step
                let name = "\(language) \(step)", one = box(800)
                let new = button(.btnDdlNew, display.webCopy("ddlNewButton", "")), editor = button(.btnDdlEditor, display.localized("指示書エディタ"))
                XCTAssertLessThan(max(new.width, editor.width), 270, name)
                // The buttons go under the heading, and under each other where they do not fit side by side.
                let rows: CGFloat = new.width + 8 + editor.width > 290 ? 2 : 1
                XCTAssertGreaterThan(box(290), one + rows * new.height - 6, name)
                // In the wide window's panel nothing moves at the usual size.
                if step == 1 { XCTAssertEqual(box(400), one, name) }
            }
        }
    }
}
#endif
