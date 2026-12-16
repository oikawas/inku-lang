import Foundation
import InkuCore

/// A single immutable editor revision. The UI never reconstructs a record from labels or rounded coordinates.
public struct PlacementQuery: Sendable, Equatable {
    public let source: String
    public let input: ExactJSON

    public init(source: String, config: ExactJSON? = nil, record: ExactJSON? = nil,
                completion: ExactJSON? = nil, context: ExactJSON = .null) {
        self.source = source
        var input = ExactJSON.object(["source": .string(source)])
        if let config { input["config"] = config }
        if let record { input["placement_record"] = record }
        if let completion { input["completion_ranges"] = completion }
        for key in ["laws_basis", "description_ddl", "migration_placement"] where context[key].object != nil {
            input[key] = context[key]
        }
        self.input = input
    }

    public struct Row: Sendable, Equatable, Identifiable {
        public let id: Int
        public let span, words: NSRange
        public let numbers: [NSRange]
        public let fold: NSRange?
        public let state, kind, label: String
        public let quoted: Bool
        public let flags: [String]
        public let raw: ExactJSON
        public var recordedBy: String? { raw["recorded"]["by"].string }
        public var hasPlacementWords: Bool { quoted || (kind == "range" && !(raw["words"].string ?? "").isEmpty) }
        public var hasMark: Bool { (kind != "range" || hasPlacementWords) && raw["overlay"].object != nil }
        public var tags: [String] {
            guard hasPlacementWords else { return [] }
            return (["placed", "unrecorded"].contains(state) ? [] : [state]) + flags.filter { $0 != "clamped" }
        }
    }

    public struct States: Sendable, Equatable {
        public let rows: [Row]
        public let pending: Int
        public let ranges: [ExactJSON]
    }

    public static func span(_ value: ExactJSON, in source: String) -> NSRange? {
        guard let a = value["utf16_start"].number.flatMap(Int.init),
              let b = value["utf16_end"].number.flatMap(Int.init), a >= 0, b >= a, b <= source.utf16.count else { return nil }
        let range = NSRange(location: a, length: b - a)
        return Range(range, in: source) == nil ? nil : range
    }

    public func states() throws -> States {
        let output = try ExactJSON(data: InkuCore.placementStates(input.data))
        let failure = HostError("invalid_placement_response")
        guard output["schema"].string == "inku.placement-states.v1",
              let pending = output["pending"].number.flatMap(Int.init), pending >= 0,
              let ranges = output["ranges"].array, let placements = output["placements"].array else { throw failure }
        let rows = try placements.enumerated().map { index, row -> Row in
            guard row["index"].number == String(index), let span = Self.span(row["span"], in: source),
                  let words = Self.span(row["words_span"], in: source),
                  let state = row["state"].string, let kind = row["kind"].string, let quoted = row["quoted"].bool,
                  let flags = row["flags"].array, let label = row["label"].string,
                  let values = row["number_spans"].array else { throw failure }
            let numbers = values.compactMap { Self.span($0, in: source) }
            guard numbers.count == values.count else { throw failure }
            var fold: NSRange?
            if let start = row["fold_from"].number.flatMap(Int.init) {
                guard start >= span.location, start <= NSMaxRange(span) else { throw failure }
                fold = NSRange(location: start, length: NSMaxRange(span) - start)
            }
            return Row(id: index, span: span, words: words, numbers: numbers, fold: fold, state: state,
                       kind: kind, label: label, quoted: quoted, flags: flags.compactMap(\.string), raw: row)
        }
        guard pending <= rows.count, pending == 0 || rows.contains(where: \.hasPlacementWords) else { throw failure }
        return States(rows: rows, pending: pending, ranges: ranges)
    }

    public func rewrite(_ operation: String, index: Int? = nil, opened: String? = nil,
                        drag: [Double]? = nil, numbers: [String]? = nil) throws -> ExactJSON {
        var request = input
        request["operation"] = .string(operation)
        if let index { request["index"] = .number(String(index)) }
        if let opened { request["opened_source"] = .string(opened) }
        if let drag {
            guard drag.count == 6, drag.allSatisfy(\.isFinite) else { throw HostError("invalid_placement_request") }
            request["drag"] = .array(drag.map { .number(String($0)) })
        }
        if let numbers { request["numbers"] = .array(numbers.map(ExactJSON.string)) }
        let result = try ExactJSON(data: InkuCore.placementRewrite(request.data))
        guard result["schema"].string == "inku.placement-rewrite.v1",
              result["source"].string != nil || result["placement_record"].object != nil,
              result["placement_record"] == .null || (result["placement_record"]["schema"].string == "inku.placement-record.v1"
                && result["placement_record"]["placements"].array != nil) else { throw HostError("invalid_placement_response") }
        return result
    }
}
