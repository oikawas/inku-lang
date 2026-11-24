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
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: plate, vertical: false, right: false, edge: 58),
                       CGRect(x: 0, y: 24, width: 500, height: 214))
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: plate, vertical: true, right: false, edge: 12),
                       CGRect(x: 186, y: 0, width: 290, height: 400))
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: plate, vertical: true, right: true, edge: 12),
                       CGRect(x: 24, y: 0, width: 290, height: 400))
        XCTAssertEqual(CaptionLayout.pictureArea(size, plate: CGSize(width: 150, height: 320),
                                                vertical: false, right: true, edge: 58),
                       CGRect(x: 0, y: 10.5, width: 500, height: 1))
    }

    func testVerticalPictureAlignsToCaptionEdge() {
        let size = CGSize(width: 500, height: 200)
        let plate = CGSize(width: 150, height: 200)

        let left = CaptionLayout.pictureArea(size, plate: plate, vertical: true, right: false, edge: 12)
        let leftFit = CanvasInteraction.fittedPicture(aspect: 1, in: left)
        XCTAssertEqual(CaptionLayout.alignPicture(leftFit, against: left, captionOnRight: false),
                       CGRect(x: 186, y: 0, width: 200, height: 200))

        let right = CaptionLayout.pictureArea(size, plate: plate, vertical: true, right: true, edge: 12)
        let rightFit = CanvasInteraction.fittedPicture(aspect: 1, in: right)
        XCTAssertEqual(CaptionLayout.alignPicture(rightFit, against: right, captionOnRight: true),
                       CGRect(x: 114, y: 0, width: 200, height: 200))
    }
}
