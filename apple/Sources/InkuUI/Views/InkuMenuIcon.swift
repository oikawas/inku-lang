import SwiftUI
#if os(macOS)
import AppKit
#else
import UIKit
#endif

/// A Web icon as a template image, for the places only an `Image` reaches: the items of a `Menu`, a `contextMenu`
/// and the menu-form `Section`s draw an item's `Label` icon as an image (`NSMenuItem.image`, `UIAction.image`) and
/// never a `Canvas`, so `InkuIcon` cannot stand there. The image is the same glyph drawn on its 16 grid in black, a
/// template: the menu paints it in its own item colour (normal, highlighted, disabled), as it paints an SF Symbol,
/// and each element keeps its `opacity` as alpha. A fixed colour (only the logo's red) is lost, which no menu needs.
/// The image keeps the menu's own size (16 points) and does not follow the text-size setting: the menu's words do not
/// either. Self-drawn rows (the Mac's refinement popover) use `InkuIcon`.
enum InkuMenuIcon {
    @MainActor private static var memo: [InkuIconName: Image] = [:]

    @MainActor static func image(_ name: InkuIconName) -> Image {
        if let known = memo[name] { return known }
        let drawing = Drawing(InkuIconGlyph.named(name))
        let side = drawing.side
        #if os(macOS)
        // Drawn on demand at the screen's scale (a Retina menu gets 2x), with the grid's y pointing down.
        let image = NSImage(size: NSSize(width: side, height: side), flipped: true) { _ in
            guard let context = NSGraphicsContext.current?.cgContext else { return false }
            drawing.draw(in: context)
            return true
        }
        image.isTemplate = true
        let made = Image(nsImage: image).renderingMode(.template)
        #else
        let image = UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: .preferred())
            .image { drawing.draw(in: $0.cgContext) }
            .withRenderingMode(.alwaysTemplate)
        let made = Image(uiImage: image).renderingMode(.template)
        #endif
        memo[name] = made
        return made
    }

    /// The glyph's layers as Core Graphics paths, in grid units (1 unit = 1 point).
    private struct Drawing: @unchecked Sendable {
        struct Layer {
            let path: CGPath
            let fills: Bool
            let strokes: Bool
            let lineWidth: CGFloat
            let dash: [CGFloat]
            let opacity: CGFloat
        }

        let side: CGFloat
        let layers: [Layer]

        init(_ glyph: InkuIconGlyph) {
            side = glyph.grid.side
            layers = glyph.layers.map { layer in
                Layer(path: layer.path.cgPath, fills: layer.fill != nil, strokes: layer.stroke != nil,
                      lineWidth: layer.lineWidth ?? glyph.grid.lineWidth,
                      // SVG repeats an odd dash list to make it even.
                      dash: (layer.dash.count % 2 == 1 ? layer.dash + layer.dash : layer.dash).map { CGFloat($0) },
                      opacity: layer.opacity)
            }
        }

        /// SVG order, as `InkuIcon` draws it: each element's fill, then its stroke, the pair at the element's
        /// opacity as one group.
        func draw(in context: CGContext) {
            context.setFillColor(CGColor(gray: 0, alpha: 1))
            context.setStrokeColor(CGColor(gray: 0, alpha: 1))
            context.setLineCap(.round)
            context.setLineJoin(.round)
            for layer in layers {
                context.saveGState()
                context.setAlpha(layer.opacity)
                let grouped = layer.opacity < 1 && layer.fills && layer.strokes
                if grouped { context.beginTransparencyLayer(auxiliaryInfo: nil) }
                if layer.fills {
                    context.addPath(layer.path)
                    context.fillPath()
                }
                if layer.strokes {
                    context.setLineWidth(layer.lineWidth)
                    context.setLineDash(phase: 0, lengths: layer.dash)
                    context.addPath(layer.path)
                    context.strokePath()
                }
                if grouped { context.endTransparencyLayer() }
                context.restoreGState()
            }
        }
    }
}

extension InkuMenuIcon {
    /// `Label(title, systemImage:)` with a Web icon: a menu's item or a `Menu`'s own label.
    @MainActor static func label(_ title: String, _ icon: InkuIconName) -> Label<Text, Image> {
        Label { Text(title) } icon: { image(icon) }
    }
}

extension Button where Label == SwiftUI.Label<Text, Image> {
    /// A menu item with a Web icon in place of an SF Symbol: `Button(title, systemImage:)` with `InkuMenuIcon`.
    @MainActor init(_ title: String, inkuIcon: InkuIconName, role: ButtonRole? = nil, action: @escaping () -> Void) {
        self.init(role: role, action: action) { InkuMenuIcon.label(title, inkuIcon) }
    }
}
