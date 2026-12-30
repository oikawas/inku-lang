import Foundation
import InkuCore
import InkuHost

private final class CompositionScanCache: @unchecked Sendable {
    private let lock = NSLock()
    private var entries: [(Data, CompositionRanges.Syntax)] = []
    func get(_ key: Data) -> CompositionRanges.Syntax? {
        lock.lock(); defer { lock.unlock() }
        return entries.first { $0.0 == key }?.1
    }
    func put(_ key: Data, ranges: CompositionRanges.Syntax) {
        lock.lock(); defer { lock.unlock() }
        entries.removeAll { $0.0 == key }
        entries.insert((key, ranges), at: 0)
        if entries.count > 2 { entries.removeLast() }
    }
}

/// Web `composition-ranges.ts`: numeric places written as `name (horizontal a to b, vertical c to d)`, read as the
/// shared core's named ranges (`inku.composition-ranges.v1`). Positions are UTF-16 offsets, as in the Web.
public enum CompositionRanges {
    /// An exact rational in [0, 1]; denominators stay at most 10^6, so cross products fit in 64 bits.
    public struct Rational: Equatable, Sendable {
        public let numerator: Int64
        public let denominator: Int64
        public init(_ numerator: Int64, _ denominator: Int64) { self.numerator = numerator; self.denominator = denominator }
        var value: Double { Double(numerator) / Double(denominator) }
        static func < (a: Self, b: Self) -> Bool { a.numerator * b.denominator < b.numerator * a.denominator }
    }
    /// left, top, right, bottom.
    public typealias Bounds = [Rational]
    public struct Preview: Equatable, Sendable {
        public let bounds: [Double]
        public let invalid: Bool
    }
    public struct Entry: Equatable, Sendable {
        public let key: String
        public let words: [String: String]
        public let bounds: Bounds
        public let corner: Bool
    }
    public struct NumericRange: Equatable, Sendable {
        public var start: Int, end: Int, nameStart: Int, nameEnd: Int, bodyStart: Int, bodyEnd: Int
        public var name: String
        public var body: String
        public var bounds: Bounds?
        var index: Int?
        var marker: NSRange?
        package var matchesName = false
    }

    /// The core's table, read once.
    public static let table: [Entry] = read(InkuCore.compositionRanges())

    // Core has already parsed and reduced these numbers. Do not interpret digits in the author's text.
    private static func bounds(_ row: RangeFields) -> Bounds? {
        guard row.valid, let values = row.numbers, values.count == 4 else { return nil }
        let pairs = values.compactMap { value -> Rational? in
            let parts = value.split(separator: "/")
            guard let first = parts.first, let n = Int64(first),
                  let d = Int64(parts.count == 2 ? parts[1] : "1"), 0 <= n, n <= d, d > 0 else { return nil }
            return Rational(n, d)
        }
        return pairs.count == 4 ? [pairs[0], pairs[2], pairs[1], pairs[3]] : nil
    }

    public static func preview(_ bounds: Bounds, invalid: Bool = false) -> Preview { Preview(bounds: bounds.map(\.value), invalid: invalid) }

    public static func read(_ payload: Data) -> [Entry] {
        guard let value = try? JSONSerialization.jsonObject(with: payload) as? [String: Any],
              value["schema"] as? String == "inku.composition-ranges.v1", let items = value["ranges"] as? [Any] else { return [] }
        var result: [Entry] = []
        for item in items {
            guard let row = item as? [String: Any], let key = row["key"] as? String, let words = row["words"] as? [String: Any],
                  let ja = words["ja"] as? String, !ja.isEmpty, let en = words["en"] as? String, !en.isEmpty,
                  let corner = row["corner"] as? Bool, let bounds = row["bounds"] as? [[Any]], bounds.count == 4 else { return [] }
            var exact: Bounds = []
            for pair in bounds {
                guard pair.count == 2, let n = (pair[0] as? NSNumber)?.int64Value, let d = (pair[1] as? NSNumber)?.int64Value,
                      n >= 0, d > 0, n <= d else { return [] }
                exact.append(Rational(n, d))
            }
            guard exact[0] < exact[2], exact[1] < exact[3] else { return [] }
            result.append(Entry(key: key, words: ["ja": ja, "en": en], bounds: exact, corner: corner))
        }
        return result
    }

    private static let scanCache = CompositionScanCache()

    // The synchronous TextKit path needs spans and exact range fractions only. Keep the
    // configured record (including untouched numeric tokens) in PlacementQuery.
    struct Syntax: Sendable {
        struct Row: Sendable {
            let span, words: NSRange
            let fold: NSRange?
            let quoted: Bool
        }
        let rows: [Row]
        let ranges: [NumericRange]
        let placeNames: [NSRange]
    }
    private struct Span: Decodable {
        let utf16_start, utf16_end: Int
        func checked(_ text: String) -> NSRange? {
            guard utf16_start >= 0, utf16_end >= utf16_start, utf16_end <= text.utf16.count else { return nil }
            let span = NSRange(location: utf16_start, length: utf16_end - utf16_start)
            return Range(span, in: text) == nil ? nil : span
        }
    }
    private struct RangeFields: Decodable {
        let valid: Bool
        let index: Int?
        let numbers: [String]?
        let span, body_span, words_span, name_span, marker_span: Span?
        let quoted, matches_name: Bool?
    }
    private struct SyntaxFields: Decodable {
        struct Phrase: Decodable {
            let span, words_span: Span
            let quoted: Bool
            let fold_from: Int?
        }
        let schema: String
        let placements: [Phrase]
        let ranges: [RangeFields]
    }

    static func syntax(_ text: String) -> Syntax? {
        guard !text.isEmpty else { return nil }
        let key = text.utf8.count <= 256 * 1024 ? Data(text.utf8) : nil
        if let key, let cached = scanCache.get(key) { return cached }
        guard let data = try? JSONEncoder().encode(["source": text]),
              let reply = try? JSONDecoder().decode(SyntaxFields.self, from: InkuCore.placementStates(data)),
              reply.schema == "inku.placement-states.v1" else { return nil }
        let rows = reply.placements.compactMap { item -> Syntax.Row? in
            guard let span = item.span.checked(text), let words = item.words_span.checked(text) else { return nil }
            var fold: NSRange?
            if let start = item.fold_from, start >= span.location, start <= NSMaxRange(span) {
                fold = NSRange(location: start, length: NSMaxRange(span) - start)
            }
            return Syntax.Row(span: span, words: words, fold: fold, quoted: item.quoted)
        }
        let ns = text as NSString
        let ranges = reply.ranges.compactMap { item -> NumericRange? in
            guard let body = item.body_span?.checked(text) else { return nil }
            let full = item.span?.checked(text) ?? body
            let name: NSRange
            if item.quoted == true, let words = item.words_span?.checked(text), words.location > 0, NSMaxRange(words) < ns.length {
                name = NSRange(location: words.location - 1, length: words.length + 2)
            } else {
                name = item.name_span?.checked(text) ?? NSRange(location: full.location, length: 0)
            }
            let raw = ns.substring(with: body)
            return NumericRange(start: full.location, end: NSMaxRange(full), nameStart: name.location, nameEnd: NSMaxRange(name),
                bodyStart: body.location, bodyEnd: NSMaxRange(body), name: ns.substring(with: name),
                body: raw, bounds: bounds(item), index: item.index,
                marker: item.marker_span?.checked(text), matchesName: item.matches_name == true)
        }
        // The name span excludes quoted phrases. Matching the table controls folding only.
        let placeNames = reply.ranges.compactMap { item in
            item.quoted == true ? nil : item.name_span?.checked(text)
        }
        let result = Syntax(rows: rows, ranges: ranges, placeNames: placeNames)
        if let key { scanCache.put(key, ranges: result) }
        return result
    }

    public static func scan(_ text: String) -> [NumericRange] { syntax(text)?.ranges ?? [] }

    public static func edit(_ source: String, range: NumericRange, body: String, table: [Entry], opened: String? = nil, move: ((String, Int, String) -> ExactJSON?)? = nil) -> (source: String, range: NumericRange) {
        let typed = (source as NSString).replacingCharacters(in: NSRange(location: range.bodyStart, length: range.bodyEnd - range.bodyStart), with: body)
        var next = typed
        let value: ExactJSON?
        if let move {
            // The configured reader resolves this body position to its own index.
            value = move(typed, range.bodyStart, opened ?? source)
        } else if let index = range.index {
            value = try? PlacementQuery(source: typed).rewrite("move", index: index, opened: opened ?? source)
        } else { value = nil }
        if let moved = value?["source"].string, let result = scan(moved).first(where: { $0.start == range.start }) {
            next = (typed as NSString).replacingCharacters(in: NSRange(location: range.nameStart, length: range.nameEnd - range.nameStart), with: result.name)
        }
        var invalid = range
        invalid.bounds = nil
        return (next, scan(next).first(where: { $0.start == range.start }) ?? invalid)
    }
}

/// Web `codemirror-ranges.ts`: which ranges an editor folds, which one is open, the frame it shows, and whether
/// leaving an edited range should rename it. Pure, so the rules are checked without a text view.
public struct RangeEditorState: Equatable, Sendable {
    public var ranges: [CompositionRanges.NumericRange] = []
    public var active: CompositionRanges.NumericRange?
    public var pendingName = false
    var openedSource: String?
    var selectedPlacement: NSRange?
    public var hover: Int?
    public var focused = false
    public var preview: CompositionRanges.Preview?
    public var invalid = false
    /// Folded text: the numbers after a matching name, and an old composition mark.
    public var hidden: [NSRange] = []
    /// The place word of each matching range, shown with a dotted underline.
    public var names: [NSRange] = []

    public init() {}

    /// Resolve before native selection moves. Only the caret determines what stays open.
    func phraseCaret(at index: Int, text: String) -> Int? {
        let name = names.first { NSLocationInRange(index, $0) }
        // Edited numbers can stop matching their name before follow-on-leave runs.
        let editedName = pendingName && active.map { index >= $0.nameStart && index < $0.nameEnd } == true
        guard name != nil || editedName, let syntax = CompositionRanges.syntax(text) else { return nil }
        let spans = syntax.rows.map(\.span) + ranges.map { NSRange(location: $0.start, length: $0.end - $0.start) }
        guard let span = spans.first(where: { NSLocationInRange(index, $0) }) else { return nil }
        if selectedPlacement != span && active?.start != span.location {
            return NSMaxRange((text as NSString).rangeOfComposedCharacterSequence(at: index))
        }
        return Self.caretOutsidePhrases(before: span.location, spans: spans)
    }

    // The end belongs to the preceding phrase, even when two phrases touch.
    static func caretOutsidePhrases(before start: Int, spans: [NSRange]) -> Int {
        var caret = start
        while let previous = spans.first(where: { $0.location < caret && caret <= NSMaxRange($0) }) {
            caret = previous.location
        }
        return caret
    }

    static func contains(_ range: CompositionRanges.NumericRange, _ selection: NSRange) -> Bool {
        // At the closing edge, Backspace would delete a folded character.
        selection.length == 0
            ? selection.location > range.start && selection.location <= range.end
            : selection.location < range.end && NSMaxRange(selection) > range.start
    }

    public static func derive(text: String, selection: NSRange, focused: Bool, hover: Int?, previous: RangeEditorState?,
                              table: [CompositionRanges.Entry]) -> RangeEditorState {
        var state = RangeEditorState()
        state.ranges = CompositionRanges.scan(text)
        state.focused = focused; state.hover = hover
        state.active = focused ? state.ranges.first { contains($0, selection) } : nil
        if let active = state.active, active.bounds == nil, var previous = previous?.active, previous.bodyStart == active.bodyStart {
            previous.bounds = nil
            state.active = previous
        }
        state.pendingName = state.active != nil && previous?.active?.start == state.active?.start && previous?.pendingName == true
        let shown = state.active ?? state.ranges.first { $0.start == hover }
        if let bounds = shown?.bounds { state.preview = CompositionRanges.preview(bounds) }
        else if let shown, let old = previous?.active,
                old.start == shown.start || (shown.bounds == nil && old.bodyStart == shown.bodyStart), let last = previous?.preview {
            state.preview = .init(bounds: last.bounds, invalid: true)
        }
        state.invalid = state.ranges.contains { $0.bounds == nil }
        if let active = state.active {
            state.openedSource = previous?.active?.start == active.start ? previous?.openedSource ?? text : text
        }
        if let syntax = CompositionRanges.syntax(text) {
            for row in syntax.rows {
                let inside = focused && (selection.length == 0
                    ? selection.location > row.span.location && selection.location <= NSMaxRange(row.span)
                    : NSIntersectionRange(selection, row.span).length > 0)
                if inside { state.selectedPlacement = row.span }
                if row.quoted, row.words.length > 0 {
                    state.names.append(row.words)
                }
                if let fold = row.fold, !inside { state.hidden.append(fold) }
            }
            for range in syntax.ranges where range.matchesName {
                state.names.append(NSRange(location: range.nameStart, length: range.nameEnd - range.nameStart))
                if let marker = range.marker, state.active?.start != marker.location { state.hidden.append(marker) }
            }
        }
        // A temporarily broken axis or parenthesis stays an invalid edit until the caret leaves it:
        // keep the last valid frame, never invent bounds.
        if state.active == nil, let last = previous?.active, focused, last.end > last.start, contains(last, selection) {
            var broken = last; broken.bounds = nil
            state.openedSource = previous?.openedSource
            state.active = broken; state.pendingName = previous?.pendingName ?? false; state.invalid = true
            state.preview = previous?.preview.map { .init(bounds: $0.bounds, invalid: true) }
        }
        return state
    }

    /// Web `pendingNameAfter`: editing the numbers asks for the name to follow on leaving; editing the words cancels it.
    public func pendingName(afterEditing edit: NSRange) -> Bool {
        guard let range = active else { return false }
        let from = edit.location, to = NSMaxRange(edit)
        func touches(_ start: Int, _ end: Int, includeEnd: Bool = false) -> Bool {
            from == to ? from >= start && (from < end || (includeEnd && from == end)) : from < end && to > start
        }
        if touches(range.nameStart, range.nameEnd) { return false }
        return pendingName || touches(range.bodyStart, range.bodyEnd, includeEnd: true)
    }

    /// This state with its open range moved by an edit made before or inside it.
    public func mapped(edit: NSRange, replacementLength: Int) -> RangeEditorState {
        guard var range = active else { return self }
        // Discard and whole-phrase replacements remove the old edit. Mapping both ends
        // into the replacement would treat the entire restored document as a broken range.
        if edit.location <= range.start, NSMaxRange(edit) >= range.end {
            return RangeEditorState()
        }
        let delta = replacementLength - edit.length
        func map(_ position: Int, side: Int) -> Int {
            if position < edit.location || (position == edit.location && side < 0) { return position }
            if position >= NSMaxRange(edit) { return position + delta }
            return edit.location + (side < 0 ? 0 : replacementLength)
        }
        range.start = map(range.start, side: -1); range.end = map(range.end, side: 1)
        range.nameStart = map(range.nameStart, side: -1); range.nameEnd = map(range.nameEnd, side: 1)
        range.bodyStart = map(range.bodyStart, side: -1); range.bodyEnd = map(range.bodyEnd, side: 1)
        var next = self; next.active = range
        return next
    }

    /// Web `followNameOnLeaving`: when the caret leaves a range whose numbers were edited, its name follows them.
    /// Returns the name's span and the new name, or nil when nothing should change.
    public func followedName(text: String, selection: NSRange, focused: Bool, table: [CompositionRanges.Entry], move: ((String, Int, String) -> ExactJSON?)? = nil) -> (range: NSRange, name: String)? {
        guard let previous = active, pendingName else { return nil }
        guard let range = CompositionRanges.scan(text).first(where: { $0.start == previous.start }), range.bounds != nil,
              !(focused && Self.contains(range, selection)) else { return nil }
        let edited = CompositionRanges.edit(text, range: range, body: range.body, table: table, opened: openedSource, move: move)
        let ns = text as NSString, nextNS = edited.source as NSString
        let current = ns.substring(with: NSRange(location: range.nameStart, length: range.nameEnd - range.nameStart))
        let name = nextNS.substring(with: NSRange(location: edited.range.nameStart, length: edited.range.nameEnd - edited.range.nameStart))
        return name == current ? nil : (NSRange(location: range.nameStart, length: range.nameEnd - range.nameStart), name)
    }
}
