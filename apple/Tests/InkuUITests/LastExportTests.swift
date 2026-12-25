import InkuExport
import XCTest
@testable import InkuUI

/// The cases of the Web's `last-export.test.ts`, and the menu actions the app turns the forms into.
@MainActor final class LastExportTests: XCTestCase {
    private let templates = [ExportTemplate(id: "a4", name: "A4", pixelHeight: 2160),
                             ExportTemplate(id: "mine:2", name: "PNG 2160px", pixelHeight: 2160)]

    func testTheLastFormComesBackAsItWasKept() throws {
        let suite = "inku-last-export-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let forms: [LastExport] = [.png(template: "mine:2"), .svg(profile: "compat"), .card, .animation, .ddl, .wav, .workpack]
        for last in forms {
            last.remember(in: defaults)
            XCTAssertEqual(LastExport(json: defaults.string(forKey: LastExport.key) ?? ""), last)
        }
        for broken in ["", "null", "{", "7", #"{"form":"tiff"}"#, #"{"form":"png"}"#, #"{"form":"svg","profile":"old"}"#] {
            XCTAssertNil(LastExport(json: broken), broken)
        }
    }

    /// Failure: the offered entry makes another form than the one kept, or a removed size is still offered.
    func testTheOfferedActionMakesTheSameForm() {
        let forms: [LastExport] = [.png(template: "a4"), .png(template: "mine:2"), .svg(profile: "live"), .card, .animation, .ddl, .wav, .workpack]
        for last in forms {
            XCTAssertEqual(last.action(templates: templates).flatMap(LastExport.init(action:)), last)
        }
        XCTAssertNil(LastExport.png(template: "removed").action(templates: templates))
        XCTAssertEqual(LastExport.pngHeight(LastExport.pngAction(templates[1])), 2160)
        XCTAssertEqual(LastExport.pngHeight("export-png:1080"), 1080)
        XCTAssertNil(LastExport.pngHeight("export-png:20"))
        for action in ["export-png:1080", "export-svg:old", "export-format:apng", "export-format:aiSheet", "export"] {
            XCTAssertNil(LastExport(action: action), action)
        }
    }

    func testItsNameIsTheMenus() {
        let display = DisplaySettings()
        display.preferences.language = "ja"
        func line(_ last: LastExport) -> String {
            display.webCopyFormat("savedWorkExportSameAsLast", "", last.name(templates: templates, display: display))
        }
        XCTAssertEqual(line(.png(template: "a4")), "前回と同じ：PNG A4")
        XCTAssertEqual(line(.png(template: "mine:2")), "前回と同じ：PNG 2160px")
        XCTAssertEqual(line(.wav), "前回と同じ：音譜（ループする WAV）")
        XCTAssertEqual(line(.svg(profile: "display")), "前回と同じ：SVG " + display.webCopy("svgExportDisplayName", ""))
    }

    #if os(macOS)
    /// Failure: a pressed bubble stays over what the press opened, or never comes back for "Copied".
    func testAPressedTooltipGivesWayUntilItsWordsChange() {
        let outer = InkuTooltipToken(), inner = InkuTooltipToken()
        outer.text = "outer"; inner.text = "inner"
        XCTAssertTrue(InkuTooltipPresenter.front([outer, inner]) === inner)
        inner.pressed = true
        XCTAssertTrue(InkuTooltipPresenter.front([outer, inner]) === outer)
        outer.pressed = true
        XCTAssertNil(InkuTooltipPresenter.front([outer, inner]))
        inner.text = "inner"
        XCTAssertNil(InkuTooltipPresenter.front([outer, inner]))
        inner.text = "Copied"
        XCTAssertTrue(InkuTooltipPresenter.front([outer, inner]) === inner)
    }
    #endif
}
