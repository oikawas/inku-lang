import CoreGraphics
import XCTest
@testable import InkuUI

final class CompositionFigureCacheTests: XCTestCase {
    private func image(_ gray: UInt8) -> CGImage {
        let context = CGContext(data: nil, width: 2, height: 2, bitsPerComponent: 8, bytesPerRow: 0,
                                space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.none.rawValue)!
        context.setFillColor(gray: CGFloat(gray) / 255, alpha: 1)
        context.fill(CGRect(x: 0, y: 0, width: 2, height: 2))
        return context.makeImage()!
    }

    /// Changing the colour scheme must not show the figure drawn for the other scheme.
    func testFigureDrawnForOneSchemeIsNotServedForTheOther() {
        CompositionFigureCache.removeAll()
        let light = image(0), dark = image(255)
        CompositionFigureCache.store(light, id: "type-a", dark: false)
        XCTAssertTrue(CompositionFigureCache.image(id: "type-a", dark: false) === light)
        XCTAssertNil(CompositionFigureCache.image(id: "type-a", dark: true))
        XCTAssertNil(CompositionFigureCache.image(id: "type-b", dark: false))
        CompositionFigureCache.store(dark, id: "type-a", dark: true)
        XCTAssertTrue(CompositionFigureCache.image(id: "type-a", dark: true) === dark)
        XCTAssertTrue(CompositionFigureCache.image(id: "type-a", dark: false) === light)
    }
}
