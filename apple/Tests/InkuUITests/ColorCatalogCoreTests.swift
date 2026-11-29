import XCTest
@testable import InkuUI

final class ColorCatalogCoreTests: XCTestCase {
    func testRenamedIDOnlyResolvesForDisplay() throws {
        let bootstrap = try Bootstrap()
        let currentName = try XCTUnwrap(bootstrap.catalogs.first { $0.id == "ink_season" }?.name)
        XCTAssertEqual(ColorCatalogDisplay.name(id: "japanese", recorded: "old name"), currentName)
        XCTAssertThrowsError(try bootstrap.replayOptions(catalogID: "japanese", canvasID: "square"))
        XCTAssertNoThrow(try bootstrap.replayOptions(catalogID: "ink_season", canvasID: "square"))
    }
}
