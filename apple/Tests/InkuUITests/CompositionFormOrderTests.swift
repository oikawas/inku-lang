import Foundation
import InkuHost
import XCTest
@testable import InkuUI

/// `CompositionFormView` looks up the form names by index (`compositionFormNames.N`); the order must be the core's.
@MainActor final class CompositionFormOrderTests: XCTestCase {
    func testFormIndexOrderMatchesCoreVocabulary() throws {
        XCTAssertEqual(CompositionForm.all.count, 7)
        XCTAssertEqual(CompositionNames.formIDs, CompositionForm.all)
        let url = try XCTUnwrap(Bundle.module.url(forResource: "ui-reference", withExtension: "json"))
        let root = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
        var found: [String: String]?
        func walk(_ value: Any) {
            if let dict = value as? [String: Any] {
                if dict["compositionFormNames.0"] != nil { found = dict.compactMapValues { $0 as? String } }
                dict.values.forEach(walk)
            }
        }
        walk(root)
        let names = try XCTUnwrap(found)
        for (index, id) in CompositionForm.all.enumerated() {
            XCTAssertEqual(names["compositionFormNames.\(index)"], CompositionNames.formName(id, language: "ja"), "index \(index) \(id)")
        }
    }
}
