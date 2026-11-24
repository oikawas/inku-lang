import CoreGraphics
import XCTest
@testable import InkuUI

final class CaptionLayoutTests: XCTestCase {
    func testCaptionRangesMatchWebCommentBoundaries() {
        let text = "#50 朝。😀 [注] ［別の注］ [閉じない\r\n  推敲方針： 色を変える\nRefinement direction: edit\n1. [外[内]外]"
        let source = text as NSString
        XCTAssertEqual(CaptionLayout.batchNumberRange(text).map(source.substring(with:)), "#50")
        XCTAssertNil(CaptionLayout.batchNumberRange("朝の #50"))
        XCTAssertNil(CaptionLayout.batchNumberRange(" #50"))
        XCTAssertEqual(CaptionLayout.commentRanges(text).map(source.substring(with:)),
                       ["[注]", "［別の注］", "  推敲方針： 色を変える", "Refinement direction: edit", "[内]"])
    }

    func testPlateWidthAndReservedPictureArea() {
        XCTAssertEqual(CaptionLayout.plateWidth(available: 400, natural: 300), 300)
        XCTAssertEqual(CaptionLayout.plateWidth(available: 400, natural: 301), 400)
        let size = CGSize(width: 500, height: 400)
        let plate = CGSize(width: 150, height: 80)
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: plate, vertical: false, edge: 58),
                       CGRect(x: 0, y: 24, width: 500, height: 214))
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: plate, vertical: false, edge: 58, reserveHistorySpace: true),
                       CGRect(x: 60, y: 24, width: 380, height: 214))
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: plate, vertical: true, edge: 12, reserveHistorySpace: true),
                       CaptionLayout.pictureArea(size, plate: plate, vertical: true, edge: 12))
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: CGSize(width: 150, height: 320),
                                                vertical: false, edge: 58),
                       CGRect(x: 0, y: 10.5, width: 500, height: 1))
    }

    func testVerticalCaptionFollowsTheCenteredFittedPicture() {
        let size = CGSize(width: 700, height: 200)
        let plate = CGSize(width: 150, height: 200)
        let area = CaptionLayout.pictureArea(size, plate: plate, vertical: true, edge: 12)
        XCTAssertEqual(area, CGRect(x: 186, y: 0, width: 328, height: 200))
        let picture = CanvasInteraction.fittedPicture(aspect: 1, in: area)
        XCTAssertEqual(picture, CGRect(x: 250, y: 0, width: 200, height: 200))
        XCTAssertEqual(CaptionLayout.verticalPlateShift(canvasWidth: size.width, plateWidth: plate.width,
                                                        edge: 12, picture: picture, right: false), 64)
        XCTAssertEqual(CaptionLayout.verticalPlateShift(canvasWidth: size.width, plateWidth: plate.width,
                                                        edge: 12, picture: picture, right: true), -64)
    }

    func testNarrowVerticalCaptionLeavesRoomForArtwork() {
        let width: CGFloat = 400
        let content = CaptionLayout.verticalPlateContentWidth(160, canvasWidth: width, edge: 24, padding: 24)
        XCTAssertEqual(content, 78)
        let area = CaptionLayout.pictureArea(CGSize(width: width, height: 600),
                                             plate: CGSize(width: content + 24, height: 480), vertical: true, edge: 24)
        XCTAssertEqual(area, CGRect(x: 150, y: 0, width: 100, height: 600))
    }

    func testCompactWorkspaceAndCaptionClearance() {
        XCTAssertTrue(WorkspaceCanvasLayout.isCompact(width: 719))
        XCTAssertFalse(WorkspaceCanvasLayout.isCompact(width: 720))
        XCTAssertEqual(WorkspaceCanvasLayout.captionInset(width: 1000, cornerWidth: 260, minimum: 18), 284)
        XCTAssertEqual(WorkspaceCanvasLayout.captionInset(width: 690, cornerWidth: 154, minimum: 18), 178)
        XCTAssertEqual(WorkspaceCanvasLayout.captionInset(width: 400, cornerWidth: 154, minimum: 18), 18)
        XCTAssertEqual(WorkspaceCanvasLayout.captionInset(width: 680, cornerWidth: 154, minimum: 12, vertical: true), 12)
        XCTAssertEqual(WorkspaceCanvasLayout.captionInset(width: 800, cornerWidth: 154, minimum: 12, vertical: true), 178)
        XCTAssertEqual(WorkspaceCanvasLayout.captionBottom(controlsHeight: 34), 58)
        XCTAssertEqual(WorkspaceCanvasLayout.captionBottom(controlsHeight: 76), 100)
    }
}
