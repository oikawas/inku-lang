import Foundation
import XCTest
@testable import InkuUI

@MainActor
final class Ddl3DViewModeTests: XCTestCase {
    func testViewModePersistsAcrossInputsAndControllers() throws {
        let suite = "Ddl3DViewModeTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let key = "ddl3d.viewMode"
        let controller = Ddl3DController(defaults: defaults)
        let page = ViewModePage()
        controller.mount(page: page)
        defer { controller.unmount(page: page) }
        controller.update(input: .success("work A"), locale: "ja")
        controller.receive(["type": "ready", "mountId": controller.mountID])
        XCTAssertEqual(page.lastLoad?["type"] as? String, "load-work")
        XCTAssertNil(page.lastLoad?["viewMode"])

        func receive(_ state: String, requestID: Int) {
            controller.receive(["type": "view-state", "mountId": controller.mountID,
                                "requestId": requestID, "viewState": state])
        }
        receive(#"{"viewMode":"glass","displayZoom":2}"#, requestID: controller.requestID)
        XCTAssertEqual(defaults.string(forKey: key), "glass")
        XCTAssertEqual(controller.displayZoom, 2)
        receive(#"{"viewMode":"solids"}"#, requestID: controller.requestID - 1)
        receive(#"{"viewMode":"invalid"}"#, requestID: controller.requestID)
        XCTAssertEqual(defaults.string(forKey: key), "glass")
        controller.update(input: .success("work B"), locale: "ja")
        XCTAssertEqual(page.lastLoad?["viewMode"] as? String, "glass")
        XCTAssertNil(page.lastLoad?["viewState"])

        let reopened = Ddl3DController(defaults: try XCTUnwrap(UserDefaults(suiteName: suite)))
        let reopenedPage = ViewModePage()
        reopened.mount(page: reopenedPage)
        defer { reopened.unmount(page: reopenedPage) }
        reopened.receive(["type": "ready", "mountId": reopened.mountID])
        reopened.update(input: .success("work C"), locale: "ja")
        XCTAssertEqual(reopenedPage.lastLoad?["viewMode"] as? String, "glass")

        receive(#"{"viewMode":"solids","displayZoom":3}"#, requestID: controller.requestID)
        reopened.update(input: .success("work B"), locale: "ja")
        XCTAssertEqual(reopenedPage.lastLoad?["viewMode"] as? String, "solids")
        XCTAssertEqual((reopenedPage.lastLoad?["viewState"] as? [String: Any])?["displayZoom"] as? Double, 3)
        defaults.set("invalid", forKey: key)
        reopened.update(input: .success("work D"), locale: "ja")
        XCTAssertNil(reopenedPage.lastLoad?["viewMode"])
    }
}

@MainActor
private final class ViewModePage: Ddl3DPage {
    private(set) var lastLoad: [String: Any]?
    func mount(_ mountID: String) {}
    func deliver(_ message: [String: Any]) {
        if message["type"] as? String == "load-work" { lastLoad = message }
    }
    func focusViewer() {}
}
