import XCTest
@testable import InkuUI

@MainActor final class PersonalPlanMirrorTests: XCTestCase {
    /// Guards: a failed publication read must never clear the saved ChatGPT model list.
    func testFailedReadNeverClearsUnlessKnownSignedOut() {
        XCTAssertEqual(AppModel.personalPlanMirrorAction(publicationRead: true, signedIn: nil), .mirror)
        XCTAssertEqual(AppModel.personalPlanMirrorAction(publicationRead: false, signedIn: false), .clear)
        XCTAssertEqual(AppModel.personalPlanMirrorAction(publicationRead: false, signedIn: true), .keep)
        XCTAssertEqual(AppModel.personalPlanMirrorAction(publicationRead: false, signedIn: nil), .keep)
    }
}
