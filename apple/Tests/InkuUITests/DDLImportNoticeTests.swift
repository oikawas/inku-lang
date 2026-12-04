import Foundation
import InkuHost
import XCTest
@testable import InkuUI

@MainActor final class DDLImportNoticeTests: XCTestCase {
    func testMigratedImportNoticeAppearsOnlyForImportedDocument() throws {
        let app = AppModel(databaseURL: FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString))
        let controller = DDLImportController()
        let data = Data(#"{"schema":"inku.ddl-export.v2","language":"ja","ddl":"青い細筆の線を引く。","plugins":[]}"#.utf8)
        let imported = try DDLPackageImport.parse(data)
        XCTAssertNotNil(imported.migratedEdits)
        XCTAssertTrue(controller.visibleMessage(app: app, imported: imported).contains("書き換え"))
        XCTAssertEqual(controller.visibleMessage(app: app, imported: nil), "")
    }
}
