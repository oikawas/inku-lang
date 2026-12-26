import CoreText
import InkuHost
import SwiftUI

/// Folded UTF-16 character ranges, merged so glyph lookups can use binary search.
struct InkuHiddenRangeIndex {
    private let ranges: [NSRange]
    init(_ hidden: [NSRange]) {
        var merged: [NSRange] = []
        for range in hidden.filter({ $0.length > 0 }).sorted(by: { $0.location < $1.location }) {
            if let last = merged.last, range.location <= NSMaxRange(last) {
                merged[merged.count - 1].length = max(NSMaxRange(last), NSMaxRange(range)) - last.location
            } else { merged.append(range) }
        }
        ranges = merged
    }
    func contains(_ character: Int) -> Bool {
        var low = 0, high = ranges.count
        while low < high {
            let middle = low + (high - low) / 2
            if ranges[middle].location <= character { low = middle + 1 } else { high = middle }
        }
        return low > 0 && NSLocationInRange(character, ranges[low - 1])
    }
}

/// How a native editor lays out its text. The batch box follows Web's 14px/1.65 text without wrapping and numbers its lines;
/// the description box is the Web `.input-ta` (14px, line height 1.65, padding 9×10, wrapping) over the panel colour;
/// the DDL editor is `.ddl-edit-ta` (14px, line height 1.7, padding 10×11, wrapping) with a line-number gutter.
struct InkuEditorStyle: Equatable {
    var fontSize: CGFloat = 13
    var monospaced = true
    var lineHeightMultiple: CGFloat?
    var wraps = false
    var lineNumbers = true
    var inset = CGSize(width: 10, height: 8)
    var drawsBackground = true
    var focusOnAttach = false
    var emptyLineCount = 1

    static let batch = InkuEditorStyle(fontSize: 14, monospaced: false, lineHeightMultiple: 1.65,
                                      inset: CGSize(width: 10, height: 9))
    static let description = InkuEditorStyle(fontSize: 14, monospaced: false, lineHeightMultiple: 1.65, wraps: true,
                                             lineNumbers: false, inset: CGSize(width: 10, height: 9), drawsBackground: false)
    static let ddl = InkuEditorStyle(fontSize: 14, monospaced: false, lineHeightMultiple: 1.7, wraps: true,
                                     lineNumbers: true, inset: CGSize(width: 11, height: 10), drawsBackground: false, focusOnAttach: true)
    /// Web DdlViewer's `compact` editor: the same DDL editing without line numbers.
    static let ddlCompact = InkuEditorStyle(fontSize: 14, monospaced: false, lineHeightMultiple: 1.78, wraps: true,
                                            lineNumbers: false, inset: CGSize(width: 4, height: 4), drawsBackground: false)
}

/// A range an editor paints without changing its text: the grey band of a number or comment (Web LabelHighlight),
/// or a DDL token colour (Web `highlight.ts`). Painted as layout-manager temporary attributes, never while the IME composes.
struct InkuEditorMark: Equatable {
    enum Style: Equatable { case muted, token(DdlTokenClass), unknownName, title, compositionThing }
    let range: NSRange
    let style: Style

    static func descriptionLabels(_ text: String) -> [InkuEditorMark] {
        DescriptionLabels.excludedSpans(text).map { InkuEditorMark(range: $0.range, style: .muted) }
    }
}

/// Character edits are measured in the post-edit UTF-16 coordinate space.
struct InkuEditorPaintEdit {
    let range: NSRange
    let changeInLength: Int
}

func inkuEditorPaintRange(oldMarks: [InkuEditorMark], newMarks: [InkuEditorMark],
                          oldNames: [NSRange], newNames: [NSRange], edit: InkuEditorPaintEdit?,
                          length: Int) -> NSRange {
    func mapped(_ range: NSRange) -> NSRange {
        guard let edit else { return range }
        let start = edit.range.location
        let oldEnd = start + edit.range.length - edit.changeInLength
        func point(_ value: Int, end: Bool) -> Int {
            if value <= start { return value }
            if value >= oldEnd { return value + edit.changeInLength }
            return end ? NSMaxRange(edit.range) : start
        }
        let lower = point(range.location, end: false)
        let upper = point(NSMaxRange(range), end: true)
        return NSRange(location: lower, length: max(0, upper - lower))
    }
    let previousMarks = oldMarks.map { InkuEditorMark(range: mapped($0.range), style: $0.style) }
    let previousNames = oldNames.map(mapped)
    var ranges = previousMarks.filter { !newMarks.contains($0) }.map(\.range)
    ranges += newMarks.filter { !previousMarks.contains($0) }.map(\.range)
    ranges += previousNames.filter { !newNames.contains($0) }
    ranges += newNames.filter { !previousNames.contains($0) }
    if let edit { ranges.append(edit.range) }
    let clipped = ranges.compactMap { range -> NSRange? in
        let start = min(max(0, range.location), length)
        let end = min(max(start, NSMaxRange(range)), length)
        return end > start ? NSRange(location: start, length: end - start) : nil
    }
    guard let first = clipped.first else { return NSRange(location: 0, length: 0) }
    return clipped.dropFirst().reduce(first) { NSUnionRange($0, $1) }
}

enum InkuEditorMarksKey: Equatable {
    case description, none
    case placement(Int, Int, Bool, String?, NSRange?)
    case ddl(DdlHighlighter)
    case ddlRevision(Int, Int, Bool)
}

struct InkuEditorMarksCache {
    private var revision: Int?
    private var key: InkuEditorMarksKey?
    private(set) var marks: [InkuEditorMark] = []

    mutating func update(source: String, revision: Int, key: InkuEditorMarksKey, make: (String) -> [InkuEditorMark]) -> Bool {
        guard self.revision != revision || self.key != key else { return false }
        self.revision = revision; self.key = key; marks = make(source)
        return true
    }
}

/// Web `RangeEditorStatus`: the frame to show, whether a range is invalid, and whether the IME is composing.
struct RangeEditorStatus: Equatable {
    var preview: CompositionRanges.Preview?
    var invalid = false
    var composing = false
    var placementSpan: NSRange?
}

/// A word to put at the caret (Web DdlEditor `insertWord`), replacing the selection.
struct InkuEditorInsertion: Equatable {
    let id = UUID()
    let text: String
    /// Web DdlViewer `insertWord`: an editor the author has not used yet takes the word at its end.
    var atEndUnlessUsed = false
    /// Web `replaceValueWithHistory`: the whole text is replaced as one undoable step.
    var replacesAll = false
    /// A phone vocabulary insertion leaves the keyboard closed; other insertions keep their existing focus behavior.
    var focusAfterInsertion = true
    /// Only saijiki words get ASCII word boundaries; ordinary and whole-document insertions stay unchanged.
    var separateVocabulary = false

    static func vocabulary(_ text: String, phone: Bool = false, atEndUnlessUsed: Bool = false) -> Self {
        Self(text: text, atEndUnlessUsed: atEndUnlessUsed, focusAfterInsertion: !phone, separateVocabulary: true)
    }

    func replacementRange(length: Int, selected: NSRange, used: Bool) -> NSRange {
        let chosen = replacesAll ? NSRange(location: 0, length: length)
            : atEndUnlessUsed && !used ? NSRange(location: length, length: 0) : selected
        return NSRange(location: min(chosen.location, length), length: min(chosen.length, max(0, length - chosen.location)))
    }

    func caret(after range: NSRange) -> NSRange {
        NSRange(location: range.location + (text as NSString).length, length: 0)
    }

    func edit(in source: String, range: NSRange) -> (text: String, caret: NSRange) {
        guard separateVocabulary, !text.isEmpty else { return (text, caret(after: range)) }
        let source = source as NSString, word = text as NSString
        func alphanumeric(_ value: unichar) -> Bool {
            (48...57).contains(value) || (65...90).contains(value) || (97...122).contains(value)
        }
        let before = range.location > 0 ? source.character(at: range.location - 1) : nil
        let afterIndex = NSMaxRange(range)
        let after = afterIndex < source.length ? source.character(at: afterIndex) : nil
        let prefix = alphanumeric(word.character(at: 0)) && before.map { alphanumeric($0) || [44, 46, 59, 58, 41].contains($0) } == true
        let suffix = alphanumeric(word.character(at: word.length - 1)) && after.map(alphanumeric) == true
        let inserted = (prefix ? " " : "") + text + (suffix ? " " : "")
        return (inserted, NSRange(location: range.location + (prefix ? 1 : 0) + word.length, length: 0))
    }
}

struct InkuEditorReveal: Equatable {
    let id = UUID()
    let line: Int
}

@MainActor
protocol InkuEditorCompositionParticipant: AnyObject {
    func commitComposition()
}

@MainActor
enum InkuEditorComposition {
    private final class WeakParticipant {
        weak var value: (any InkuEditorCompositionParticipant)?
        init(_ value: any InkuEditorCompositionParticipant) { self.value = value }
    }
    private static var participants: [WeakParticipant] = []
    static func attach(_ participant: any InkuEditorCompositionParticipant) {
        participants.removeAll { $0.value == nil }
        participants.append(WeakParticipant(participant))
    }
    static func detach(_ participant: any InkuEditorCompositionParticipant) {
        participants.removeAll { $0.value == nil || $0.value === participant }
    }
    static func commitAll() {
        participants.removeAll { $0.value == nil }
        for participant in participants { participant.value?.commitComposition() }
    }
}

@MainActor
struct BatchInputEditor: View {
    @Binding var text: String
    var isEditable = true
    var accessibilityLabel: String
    var onComposingChanged: ((Bool) -> Void)? = nil

    var body: some View {
        var style = InkuEditorStyle.batch
        style.emptyLineCount = 3
        return InkuTextEditor(text: $text, isEditable: isEditable, accessibilityLabel: accessibilityLabel, style: style,
                              onComposingChanged: onComposingChanged)
    }
}

@MainActor
struct InkuTextEditor: View {
    @Binding var text: String
    var isEditable = true
    var accessibilityLabel: String
    var style = InkuEditorStyle.batch
    var marks: (String) -> [InkuEditorMark] = InkuEditorMark.descriptionLabels
    var marksKey: InkuEditorMarksKey = .description
    var insertion: Binding<InkuEditorInsertion?>? = nil
    var reveal: Binding<InkuEditorReveal?>? = nil
    /// Web `numericRangeEditing`: the core's range table folds matching numeric places; nil leaves the text open.
    var rangeTable: [CompositionRanges.Entry]? = nil
    var placementDraft: PlacementDraft? = nil
    var placementWorkID: String? = nil
    var onRangeStatus: ((RangeEditorStatus) -> Void)? = nil
    /// Web `ddlCompletions`: saijiki words and macro names offered while typing; nil offers nothing.
    var completions: DdlCompletions? = nil
    var onCharacterHover: ((Int?, Int?) -> Void)? = nil
    var growsToFit = false
    /// A new value puts the keyboard's focus here.
    var focusRequest: UUID? = nil
    var onComposingChanged: ((Bool) -> Void)? = nil
    @Environment(DisplaySettings.self) private var display
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.inkuTooltipsCovered) private var covered
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        BatchNativeInputEditor(text: $text, isEditable: isEditable && isEnabled && !covered,
                               accessibilityLabel: accessibilityLabel,
                               textScale: display.preferences.textScale, colorScheme: colorScheme,
                               style: style, marks: marks, marksKey: marksKey, covered: covered, insertion: insertion, reveal: reveal,
                               rangeTable: rangeTable, placementDraft: placementDraft, placementWorkID: placementWorkID,
                               badges: PlacementCaption.captions(placementDraft, source: text, owner: placementWorkID, display: display),
                               onRangeStatus: onRangeStatus, completions: completions, onCharacterHover: onCharacterHover,
                               growsToFit: growsToFit, focusRequest: focusRequest, onComposingChanged: onComposingChanged)
            .clipped()
    }
}

/// Offsets address the original UTF-16 storage; the batch parser owns the line count.
struct BatchEditorLineIndex {
    let source: String
    let starts: [Int]
    let count: Int

    init(_ text: String, reusing previous: BatchEditorLineIndex? = nil, edit: InkuEditorPaintEdit? = nil) {
        if edit == nil, let previous, previous.source.utf8.elementsEqual(text.utf8) { self = previous; return }
        source = text
        var common: Int
        if let edit, previous != nil {
            common = edit.range.location
        } else {
            let old = previous.map { Array($0.source.utf16) } ?? []
            let new = Array(text.utf16)
            common = 0
            while common < min(old.count, new.count), old[common] == new[common] { common += 1 }
        }
        let firstChangedLine = previous.map { max(0, $0.line(containing: common) - 1) } ?? 0
        let start = previous?.starts[firstChangedLine] ?? 0
        var offsets = previous.map { Array($0.starts.prefix(firstChangedLine)) } ?? []
        offsets.append(start)
        var offset = start
        var previousWasCR = false
        let startIndex = String.Index(utf16Offset: start, in: text)
        for scalar in text[startIndex...].unicodeScalars {
            offset += scalar.value > 0xffff ? 2 : 1
            if previousWasCR && scalar.value == 0x0a {
                offsets[offsets.count - 1] = offset
                previousWasCR = false
                continue
            }
            switch scalar.value {
            case 0x0a, 0x0d, 0x85, 0x2028, 0x2029: offsets.append(offset)
            default: break
            }
            previousWasCR = scalar.value == 0x0d
        }
        starts = offsets
        count = offsets.count
    }

    func line(containing offset: Int) -> Int {
        var lower = 0
        var upper = starts.count
        while lower < upper {
            let middle = (lower + upper) / 2
            if starts[middle] <= offset { lower = middle + 1 } else { upper = middle }
        }
        return max(0, lower - 1)
    }
}

func batchNumberLine(_ number: Int, font: CTFont, color: CGColor) -> CTLine {
    let attributes: [NSAttributedString.Key: Any] = [
        NSAttributedString.Key(kCTFontAttributeName as String): font,
        NSAttributedString.Key(kCTForegroundColorAttributeName as String): color,
    ]
    return CTLineCreateWithAttributedString(NSAttributedString(string: String(number), attributes: attributes))
}

func batchDrawNumber(_ line: CTLine, baseline: CGPoint, context: CGContext) {
    context.saveGState()
    context.translateBy(x: baseline.x, y: baseline.y)
    context.scaleBy(x: 1, y: -1)
    context.textMatrix = .identity
    context.textPosition = .zero
    CTLineDraw(line, context)
    context.restoreGState()
}
