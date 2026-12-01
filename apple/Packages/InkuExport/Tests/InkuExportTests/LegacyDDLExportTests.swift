import Foundation
import InkuHost
import InkuPersistence
import XCTest
@testable import InkuExport

final class LegacyDDLExportTests: XCTestCase {
    func testExportPreservesLegacyOriginAndNullBody() throws {
        let noBody = SavedWork(id: "empty", at: 0, input: "", score: "{}", svg: "<svg/>", ddl: nil)
        let emptyFile = try ExactJSON(data: ExportService.ddl(ExportSource(work: noBody)))
        XCTAssertEqual(emptyFile["ddl"], .null)
        let legacy = SavedWork(id: "legacy", at: 0, input: "", score: "{}", svg: "<svg/>",
                               ddl: "draw a line.", ddlSourceOrigin: "legacy_expanded")
        let file = try ExactJSON(data: ExportService.ddl(ExportSource(work: legacy)))
        XCTAssertEqual(file["ddl"].string, "draw a line.")
        XCTAssertEqual(file["ddl_source_origin"].string, "legacy_expanded")
    }
}
