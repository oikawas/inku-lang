import XCTest
import InkuPersistence
@testable import InkuUI

/// The iPhone UI polish, step A (2026-12-09): the home header's filter button, the viewer's menu and the caption
/// settings gathered in Display and controls.
@MainActor final class PhoneUIPolishTests: XCTestCase {
    /// A1: the filter button is filled only while its menu's filters narrow the listing.
    func testFilterButtonIsFilledOnlyForTheRevisionMarksOrAModel() throws {
        let library = LibraryModel()
        XCTAssertFalse(library.filterMenuNarrows)
        // The starred choice has its own control; the order, the grouping and the layout leave every work in.
        library.starredOnly = true
        library.order = .oldest
        library.grouping = .description
        library.layout = .list
        XCTAssertFalse(library.filterMenuNarrows)
        library.revisionOnly = true
        XCTAssertTrue(library.filterMenuNarrows)
        library.revisionOnly = false
        let filter = try XCTUnwrap(LibraryModelFilter(models: ["openai / gpt-5"]))
        library.modelFilter = LibraryModelFilterChoice(label: "gpt-5", filter: filter, count: 3)
        XCTAssertTrue(library.filterMenuNarrows)
        library.modelFilter = nil
        XCTAssertFalse(library.filterMenuNarrows)
    }

    /// A2: the viewer's menu leads with the instructions, has no caption items and no "Work info", and keeps the rest
    /// in their order.
    func testViewerMenuLeadsWithTheInstructions() {
        XCTAssertEqual(PhoneViewerMenuItem.items(instructions: "背景を白で埋める。", inTrash: false),
                       [.instructions, .generationInformation, .lineage, .openInCreation, .export, .copyImage, .revisionMark,
                        .copyID, .newest, .oldest, .trash])
    }

    /// A2: a work without instructions has no instructions item; a work in the trash has no "move to trash".
    func testViewerMenuWithoutInstructionsOrInTheTrash() {
        for blank in [nil, "", " \n\t"] {
            XCTAssertFalse(PhoneViewerMenuItem.items(instructions: blank, inTrash: false).contains(.instructions))
        }
        let trashed = PhoneViewerMenuItem.items(instructions: "x", inTrash: true)
        XCTAssertEqual(trashed.first, .instructions)
        XCTAssertFalse(trashed.contains(.trash))
    }

    /// A2: the caption's display, writing direction and position, now set together in Display and controls, are the
    /// same three values of the device's interface file.
    func testCaptionSettingsKeepTheirValuesInTheInterfaceFile() throws {
        var preferences = DisplayPreferences()
        XCTAssertTrue(preferences.captionVisible)
        XCTAssertFalse(preferences.captionVertical)
        XCTAssertEqual(preferences.captionPosition, "left")
        preferences.captionVisible = false
        preferences.captionVertical = true
        preferences.captionPosition = "right"
        let data = try JSONEncoder().encode(preferences.forPersistence())
        let read = try DisplayPreferences.decodeInterfaceFile(data)
        XCTAssertFalse(read.captionVisible)
        XCTAssertTrue(read.captionVertical)
        XCTAssertEqual(read.captionPosition, "right")
    }

    func testCaptionButtonCyclesAndNamesTheNextAction() {
        func check(_ visible: Bool, _ vertical: Bool, _ supports: Bool, _ expectedVisible: Bool, _ expectedVertical: Bool, _ key: String) {
            let next = CanvasInteraction.nextCaption(visible: visible, vertical: vertical, supportsVertical: supports)
            XCTAssertEqual(next.visible, expectedVisible)
            XCTAssertEqual(next.vertical, expectedVertical)
            XCTAssertEqual(CanvasInteraction.captionActionKey(visible: visible, vertical: vertical, supportsVertical: supports), key)
        }
        check(false, true, true, true, false, "canvasCaptionShowHorizontal")
        check(true, false, true, true, true, "canvasCaptionSwitchVertical")
        check(true, true, true, false, true, "canvasCaptionHide")
        check(true, false, false, false, false, "canvasCaptionHide")
        XCTAssertTrue(CanvasInteraction.supportsVerticalCaption("朝霧の山"))
        XCTAssertFalse(CanvasInteraction.supportsVerticalCaption("mist over a mountain"))
        let display = DisplaySettings()
        for (language, show, vertical, hide) in [
            ("ja", "詞書を横書きで表示", "詞書を縦書きに切り替え", "詞書を隠す"),
            ("en", "Show caption horizontally", "Switch caption to vertical", "Hide caption")
        ] {
            display.preferences.language = language
            XCTAssertEqual(display.webCopy("canvasCaptionShowHorizontal", ""), show)
            XCTAssertEqual(display.webCopy("canvasCaptionSwitchVertical", ""), vertical)
            XCTAssertEqual(display.webCopy("canvasCaptionHide", ""), hide)
        }
    }

    func testCaptionButtonUsesTheWritingDirectionOfTheCurrentWork() {
        let display = DisplaySettings()
        display.preferences.captionVisible = true
        display.preferences.captionVertical = true
        let english = CanvasCaptionButton(display: display, caption: "mist over a mountain")
        XCTAssertEqual(english.icon, .btnCaptionHorizontal)
        XCTAssertEqual(english.actionKey, "canvasCaptionHide")
        XCTAssertFalse(english.nextCaption.visible)

        let japanese = CanvasCaptionButton(display: display, caption: "朝霧の山")
        XCTAssertEqual(japanese.icon, .btnCaptionVertical)
        XCTAssertEqual(japanese.actionKey, "canvasCaptionHide")
        XCTAssertFalse(japanese.nextCaption.visible)
        display.preferences.captionVertical = false
        XCTAssertEqual(japanese.icon, .btnCaptionHorizontal)
        XCTAssertEqual(japanese.actionKey, "canvasCaptionSwitchVertical")
        XCTAssertTrue(japanese.nextCaption.visible)
        XCTAssertTrue(japanese.nextCaption.vertical)
    }

    /// 2026-12-09 (the author): the library's long-press menu has the viewer's items in the viewer's order, without the
    /// viewer's own moves and its "move to trash".
    func testLibraryMenuFollowsTheViewerMenu() {
        XCTAssertEqual(PhoneViewerMenuItem.libraryItems(instructions: "x"),
                       [.instructions, .generationInformation, .lineage, .openInCreation, .export, .copyImage, .revisionMark, .copyID])
        XCTAssertEqual(PhoneViewerMenuItem.libraryItems(instructions: nil).first, .generationInformation)
    }

    /// 2026-12-09 (the author): the instructions are named in their own language, as the DDL box names a saved work's
    /// (Web `ddlLabelIn`), in the display language when the text decides nothing.
    func testInstructionsAreNamedInTheirLanguage() {
        XCTAssertEqual(SavedInstructionsHeading.key(ddl: "背景を白で埋める。", resolved: "ja", displayLanguage: "en"), "指示書（日本語DDL）")
        XCTAssertEqual(SavedInstructionsHeading.key(ddl: "place one small blue circle at center.", resolved: "en", displayLanguage: "ja"),
                       "指示書（英語DDL）")
        XCTAssertEqual(SavedInstructionsHeading.key(ddl: "背景を白で埋める。", resolved: nil, displayLanguage: "en"), "指示書（日本語DDL）")
        let display = DisplaySettings()
        display.preferences.language = "en"
        XCTAssertEqual(display.localized("指示書（英語DDL）"), "Instructions (English DDL)")
    }
}
