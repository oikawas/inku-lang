import XCTest
import InkuHost
@testable import InkuUI

/// I-738: a drawing's ChatGPT failure always shows on its own run; it reaches the app-wide `errorText` only when the
/// host's `sign_in_auth_failure_scope` answer (`connection`) is true.
@MainActor final class ChatGPTFailureScopeTests: XCTestCase {
    private func model() throws -> (AppModel, URL) {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("inku-failure-scope-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        return (AppModel(databaseURL: root.appendingPathComponent("works.sqlite")), root)
    }

    func testFailureOutsideTheConnectionStaysOnItsRun() throws {
        let (app, root) = try model(); defer { try? FileManager.default.removeItem(at: root) }
        app.receive(ChatGPTPlanDiagnostic(code: "chatgpt_quota"), executionID: "run-1", connection: false)
        XCTAssertNil(app.errorText)
        XCTAssertEqual(app.chatGPTFailureCodes["run-1"], "chatgpt_quota")
        XCTAssertEqual(app.chatGPTFailureConnection["run-1"], false)
    }

    func testFailureOfTheConnectionReachesTheAppState() throws {
        let (app, root) = try model(); defer { try? FileManager.default.removeItem(at: root) }
        app.receive(ChatGPTPlanDiagnostic(code: "chatgpt_quota"), executionID: "run-2", connection: true)
        XCTAssertNotNil(app.errorText)
        XCTAssertEqual(app.chatGPTFailureCodes["run-2"], "chatgpt_quota")
        XCTAssertEqual(app.chatGPTFailureConnection["run-2"], true)
    }
}
