import Foundation
import InkuCore
import InkuHost

private final class CompositionScanCache: @unchecked Sendable {
    private let lock = NSLock()
    private var entries: [(Data, PlacementQuery.States)] = []
    func get(_ key: Data) -> PlacementQuery.States? {
        lock.lock(); defer { lock.unlock() }
        return entries.first { $0.0 == key }?.1
    }
    func put(_ key: Data, ranges: PlacementQuery.States) {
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
        static func same(_ a: Self, _ b: Self) -> Bool { a.numerator * b.denominator == b.numerator * a.denominator }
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
        public let lang: String
        public var bounds: Bounds?
        var index: Int?
        var matchesName = false
    }

    /// The core's table, read once.
    public static let table: [Entry] = read(InkuCore.compositionRanges())

    // Core has already parsed and reduced these numbers. Do not interpret digits in the author's text.
    private static func bounds(_ row: ExactJSON) -> Bounds? {
        guard row["valid"].bool == true, let values = row["numbers"].array, values.count == 4 else { return nil }
        let pairs = values.compactMap { value -> Rational? in
            guard let parts = value.string?.split(separator: "/"), let first = parts.first, let n = Int64(first),
                  let d = Int64(parts.count == 2 ? parts[1] : "1"), 0 <= n, n <= d, d > 0 else { return nil }
            return Rational(n, d)
        }
        return pairs.count == 4 ? [pairs[0], pairs[2], pairs[1], pairs[3]] : nil
    }

    public static func parseBody(_ body: String, lang: String) -> Bounds? {
        scan(lang == "ja" ? "右下（\(body)）に、円。" : "A circle at the bottom right (\(body)).").first?.bounds
    }

    public static func sameBounds(_ a: Bounds, _ b: Bounds) -> Bool { a.count == 4 && b.count == 4 && zip(a, b).allSatisfy { Rational.same($0, $1) } }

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

    static func syntax(_ text: String) -> PlacementQuery.States? {
        guard !text.isEmpty else { return nil }
        let key = text.utf8.count <= 64 * 1024 ? Data(text.utf8) : nil
        if let key, let cached = scanCache.get(key) { return cached }
        guard let result = try? PlacementQuery(source: text).states() else { return nil }
        if let key { scanCache.put(key, ranges: result) }
        return result
    }

    public static func scan(_ text: String) -> [NumericRange] {
        let ns = text as NSString
        return (syntax(text)?.ranges ?? []).compactMap { item in
            guard let body = PlacementQuery.span(item["body_span"], in: text) else { return nil }
            let full = PlacementQuery.span(item["span"], in: text) ?? body
            let index = item["index"].number.flatMap(Int.init)
            let quoted = item["quoted"].bool == true
            let words = PlacementQuery.span(item["words_span"], in: text)
            let name: NSRange
            if quoted, let words, words.location > 0, NSMaxRange(words) < ns.length {
                name = NSRange(location: words.location - 1, length: words.length + 2)
            } else {
                name = PlacementQuery.span(item["name_span"], in: text) ?? NSRange(location: full.location, length: 0)
            }
            let raw = ns.substring(with: body)
            return NumericRange(start: full.location, end: NSMaxRange(full), nameStart: name.location, nameEnd: NSMaxRange(name),
                bodyStart: body.location, bodyEnd: NSMaxRange(body), name: ns.substring(with: name),
                body: raw, lang: raw.contains("横") ? "ja" : "en", bounds: bounds(item), index: index,
                matchesName: item["matches_name"].bool == true)
        }
    }

    public static func matching(_ range: NumericRange, _ table: [Entry]) -> Entry? {
        guard range.matchesName, let bounds = range.bounds else { return nil }
        return table.first { $0.words[range.lang] == range.name && sameBounds($0.bounds, bounds) }
    }

    public static func edit(_ source: String, range: NumericRange, body: String, table: [Entry], opened: String? = nil, move: ((String, Int, String) -> ExactJSON?)? = nil) -> (source: String, range: NumericRange) {
        let typed = (source as NSString).replacingCharacters(in: NSRange(location: range.bodyStart, length: range.bodyEnd - range.bodyStart), with: body)
        var next = typed
        let rewrite = move ?? { try? PlacementQuery(source: $0).rewrite("move", index: $1, opened: $2) }
        if let index = range.index, let value = rewrite(typed, index, opened ?? source),
           let moved = value["source"].string, let result = scan(moved).first(where: { $0.index == index }) {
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
    var selectedPlacement: Int?
    public var hover: Int?
    public var focused = false
    public var preview: CompositionRanges.Preview?
    public var invalid = false
    /// Folded text: the numbers after a matching name, and an old composition mark.
    public var hidden: [NSRange] = []
    /// The place word of each matching range, shown with a dotted underline.
    public var names: [NSRange] = []

    public init() {}

    static func contains(_ range: CompositionRanges.NumericRange, _ selection: NSRange) -> Bool {
        selection.length == 0
            ? selection.location > range.start && selection.location < range.end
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
                    ? selection.location > row.span.location && selection.location < NSMaxRange(row.span)
                    : NSIntersectionRange(selection, row.span).length > 0)
                if inside { state.selectedPlacement = row.id }
                if row.quoted, row.words.length > 0 {
                    state.names.append(row.words)
                }
                if let fold = row.fold, !inside { state.hidden.append(fold) }
            }
            for range in syntax.ranges where range["matches_name"].bool == true {
                if let name = PlacementQuery.span(range["name_span"], in: text) { state.names.append(name) }
                if let marker = PlacementQuery.span(range["marker_span"], in: text),
                   state.active?.start != marker.location { state.hidden.append(marker) }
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
