import InkuHost
#if os(macOS)
import AppKit
typealias BadgeFont = NSFont
private typealias BadgeColor = NSColor
private typealias BadgePath = NSBezierPath
#else
import UIKit
typealias BadgeFont = UIFont
private typealias BadgeColor = UIColor
private typealias BadgePath = UIBezierPath
#endif

/// The closing parenthesis supplies a single layout slot even when its numbers fold away.
/// Never insert an attachment or modify the backing string, attributes or selection.
struct PlacementCaption: Equatable {
    let end: Int
    let titles: [String]
    let pending: Bool

    @MainActor static func captions(_ draft: PlacementDraft?, source: String, owner: String?,
                                    display: DisplaySettings) -> [Self] {
        guard let draft, draft.ready(source, workID: owner), let rows = draft.states?.rows else { return [] }
        return rows.compactMap { row in
            let titles = row.tags.compactMap { tag -> String? in
                switch tag {
                case "numbers_changed": display.webCopy("placementMoved", "言葉から離れた")
                case "words_changed": display.webCopy("placementWordsTag", "言葉を直した")
                case "unplaced": display.webCopy("placementEmpty", "まだ置いていない")
                case "off_law": display.webCopy("placementOff", "法則から外れた")
                case "law_fitted": display.webCopy("placementFitted", "法則が合わせた")
                case "reference_moved": display.webCopy("placementReference", "参照先が動いた")
                default: nil
                }
            }
            guard !titles.isEmpty, row.span.length > 0 else { return nil }
            return Self(end: NSMaxRange(row.span), titles: titles,
                        pending: row.state == "words_changed" || row.state == "unplaced")
        }
    }
}

final class PlacementTextLayout: NSLayoutManager, NSLayoutManagerDelegate {
    private struct Slot {
        let prefix: NSAttributedString
        let labels: [NSAttributedString]
        let width: CGFloat
        let tint: BadgeColor
    }
    private var slots: [Int: Slot] = [:]
    private var hidden = InkuHiddenRangeIndex([])
    private var folded: [NSRange] = []
    private var captions: [PlacementCaption] = []
    private var pointSize: CGFloat = 0
    var badgeCount: Int { slots.count }

    /// TextKit snaps insertion points to word edges. Hit-test the displayed glyph instead.
    func phraseCharacter(at point: CGPoint, in container: NSTextContainer) -> Int? {
        let glyph = glyphIndex(for: point, in: container)
        guard glyph < numberOfGlyphs,
              boundingRect(forGlyphRange: NSRange(location: glyph, length: 1), in: container).contains(point)
        else { return nil }
        return characterIndexForGlyph(at: glyph)
    }

    func hideForComposition() {
        if !slots.isEmpty || !folded.isEmpty { update(folds: [], badges: [], size: pointSize) }
    }

    @discardableResult
    func update(folds: [NSRange], badges: [PlacementCaption], size: CGFloat) -> Bool {
        guard folds != folded || badges != captions || pointSize != size, let storage = textStorage else { return false }
        folded = folds
        hidden = InkuHiddenRangeIndex(folds)
        captions = badges
        pointSize = size
        slots.removeAll(keepingCapacity: true)
        let source = storage.string as NSString
        for badge in badges where badge.end > 0 && badge.end <= source.length {
            let index = badge.end - 1
            let closing = source.substring(with: NSRange(location: index, length: 1))
            guard closing == "）" || closing == ")" else { continue }
            #if os(macOS)
            let ink = BadgeColor.labelColor
            #else
            let ink = BadgeColor.label
            #endif
            let prefix = NSAttributedString(string: hidden.contains(index) ? "" : closing,
                attributes: [.font: BadgeFont.systemFont(ofSize: size), .foregroundColor: ink])
            let font = BadgeFont.systemFont(ofSize: max(10, size * 0.76), weight: .medium)
            let labels = badge.titles.map { NSAttributedString(string: $0, attributes: [.font: font, .foregroundColor: ink]) }
            let width = labels.reduce(ceil(prefix.size().width) + 3) { $0 + ceil($1.size().width) + 13 }
            slots[index] = Slot(prefix: prefix, labels: labels, width: width, tint: badge.pending ? .systemOrange : .systemBlue)
        }
        let full = NSRange(location: 0, length: storage.length)
        invalidateGlyphs(forCharacterRange: full, changeInLength: 0, actualCharacterRange: nil)
        invalidateLayout(forCharacterRange: full, actualCharacterRange: nil)
        invalidateDisplay(forCharacterRange: full)
        return true
    }

    func layoutManager(_ layoutManager: NSLayoutManager, shouldGenerateGlyphs glyphs: UnsafePointer<CGGlyph>,
                       properties props: UnsafePointer<NSLayoutManager.GlyphProperty>, characterIndexes indexes: UnsafePointer<Int>,
                       font: BadgeFont, forGlyphRange range: NSRange) -> Int {
        guard !folded.isEmpty || !slots.isEmpty else { return 0 }
        var changed = false
        let properties = (0..<range.length).map { i -> NSLayoutManager.GlyphProperty in
            if slots[indexes[i]] != nil { changed = true; return .controlCharacter }
            if hidden.contains(indexes[i]) { changed = true; return .null }
            return props[i]
        }
        guard changed else { return 0 }
        properties.withUnsafeBufferPointer {
            setGlyphs(glyphs, properties: $0.baseAddress!, characterIndexes: indexes, font: font, forGlyphRange: range)
        }
        return range.length
    }

    func layoutManager(_ layoutManager: NSLayoutManager, shouldUse action: NSLayoutManager.ControlCharacterAction,
                       forControlCharacterAt index: Int) -> NSLayoutManager.ControlCharacterAction {
        slots[index] == nil ? action : .whitespace
    }

    func layoutManager(_ layoutManager: NSLayoutManager, boundingBoxForControlGlyphAt glyph: Int,
                       for container: NSTextContainer, proposedLineFragment rect: CGRect,
                       glyphPosition: CGPoint, characterIndex index: Int) -> CGRect {
        CGRect(x: 0, y: 0, width: slots[index]?.width ?? 0, height: 0)
    }

    override func drawGlyphs(forGlyphRange range: NSRange, at origin: CGPoint) {
        super.drawGlyphs(forGlyphRange: range, at: origin)
        guard !slots.isEmpty, let storage = textStorage else { return }
        for (index, slot) in slots where index < storage.length {
            let glyph = glyphIndexForCharacter(at: index)
            guard NSLocationInRange(glyph, range) else { continue }
            let line = lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil)
            var x = origin.x + line.minX + location(forGlyphAt: glyph).x
            let y = origin.y + line.midY
            if slot.prefix.length > 0 {
                slot.prefix.draw(at: CGPoint(x: x, y: y - slot.prefix.size().height / 2))
                x += ceil(slot.prefix.size().width)
            }
            for label in slot.labels {
                let size = label.size()
                let rect = CGRect(x: x + 3, y: y - ceil(size.height + 3) / 2,
                                  width: ceil(size.width) + 10, height: ceil(size.height + 3))
                slot.tint.withAlphaComponent(0.18).setFill()
                #if os(macOS)
                BadgePath(roundedRect: rect, xRadius: 4, yRadius: 4).fill()
                #else
                BadgePath(roundedRect: rect, cornerRadius: 4).fill()
                #endif
                label.draw(at: CGPoint(x: rect.minX + 5, y: y - size.height / 2))
                x = rect.maxX
            }
        }
    }
}
