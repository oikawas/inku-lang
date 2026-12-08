import Foundation
import XCTest
@testable import InkuExport

final class WatermarkTests: XCTestCase {
    private let sampleSVG = """
    <svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200"><rect width="200" height="200" fill="#fbfaf7"/></svg>
    """

    func testDefaultsExcludeInstanceIdentifyingFields() throws {
        let options = WatermarkOptions()
        XCTAssertTrue(options.enabled)
        XCTAssertTrue(options.includeRenderHash)
        XCTAssertFalse(options.includeWorkId)
        XCTAssertFalse(options.includeCreatedAt)
        XCTAssertFalse(options.includeExportKind)
        XCTAssertEqual(options.author, "")
        XCTAssertFalse(options.visible)
    }

    func testSVGRoundtripAndDisabledNoOp() throws {
        let options = WatermarkOptions(
            enabled: true,
            includeRenderHash: true,
            includeWorkId: false,
            includeCreatedAt: false,
            includeExportKind: true,
            author: "Apple Author",
            visible: true
        )
        let stamped = try WatermarkCore.applySVG(sampleSVG, options: options, work: nil, exportKind: "svg")
        XCTAssertNotEqual(stamped, sampleSVG)

        let read = try WatermarkCore.read(svg: stamped)
        XCTAssertEqual(read["found"].bool, true)
        XCTAssertEqual(read["valid"].bool, true)
        XCTAssertEqual(read["visible"].bool, true)
        XCTAssertEqual(read["payload"]["author"].string, "Apple Author")
        XCTAssertEqual(read["payload"]["export_kind"].string, "svg")
        XCTAssertNil(read["payload"]["work_id"].string)

        let off = WatermarkOptions(enabled: false)
        let unchanged = try WatermarkCore.applySVG(sampleSVG, options: off, work: nil, exportKind: "svg")
        XCTAssertEqual(unchanged, sampleSVG)
    }

    func testPNGRoundtripCoexistsWithCaptureDate() throws {
        let image = try ExportRaster.image(svg: sampleSVG, height: 64, white: true)
        let rawPNG = try ExportService.png(image)
        let dated = try ExportService.stampPNG(rawPNG, date: Date(timeIntervalSince1970: 1_733_659_200))
        let options = WatermarkOptions(
            enabled: true,
            includeRenderHash: true,
            includeWorkId: false,
            includeCreatedAt: false,
            includeExportKind: true,
            author: "Apple PNG",
            visible: false
        )
        let stamped = try WatermarkCore.applyPNG(dated, options: options, work: nil, exportKind: "png")
        let read = try WatermarkCore.read(png: stamped)
        XCTAssertEqual(read["found"].bool, true)
        XCTAssertEqual(read["valid"].bool, true)
        XCTAssertEqual(read["payload"]["author"].string, "Apple PNG")
        XCTAssertEqual(read["payload"]["export_kind"].string, "png")

        let off = WatermarkOptions(enabled: false)
        let unchanged = try WatermarkCore.applyPNG(dated, options: off, work: nil, exportKind: "png")
        XCTAssertEqual(unchanged, dated)
    }
}
