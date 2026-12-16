import Foundation
import InkuHost
import Observation

/// An editor owns a draft. Only the core record crosses the boundary to a new drawing.
@MainActor @Observable final class PlacementDraft {
    var record: Data?
    var visible = false
    var selected: Int?
    var reveal: InkuEditorReveal?
    var failure = false
    var editable = false
    private(set) var query: PlacementQuery?
    private(set) var states: PlacementQuery.States?
    private(set) var owner: String?
    private var opened: [Int: String] = [:]

    func reset() {
        record = nil
        visible = false
        selected = nil
        failure = false
        query = nil
        states = nil
        owner = nil
        opened = [:]
    }

    func read(_ input: PlacementQuery, workID: String?) throws {
        let next = try input.states()
        if query?.source.utf8.elementsEqual(input.source.utf8) != true { opened = [:] }
        if let selected, !next.rows.indices.contains(selected) { self.selected = nil }
        owner = workID
        query = input
        states = next
        failure = false
    }

    func select(_ row: PlacementQuery.Row) {
        if selected != row.id { selected = row.id }
        if let source = query?.source {
            let line = BatchEditorLineIndex(source).line(containing: row.span.location)
            if reveal?.line != line { reveal = InkuEditorReveal(line: line) }
        }
    }

    var highlight: NSRange? {
        guard let selected, let rows = states?.rows, rows.indices.contains(selected) else { return nil }
        return rows[selected].span
    }

    func followNumbers(_ text: String, index: Int, opened: String) -> ExactJSON? {
        do {
            let context = query?.input
            let input = PlacementQuery(source: text, config: context?.object?["config"],
                record: try record.map { try ExactJSON(data: $0) } ?? context?.object?["placement_record"],
                completion: context?.object?["completion_ranges"], context: context ?? .null)
            let value = try input.rewrite("move", index: index, opened: opened)
            if let updated = value.object?["placement_record"] { record = updated.data }
            return value
        } catch { failure = true; return nil }
    }

    func move(_ row: PlacementQuery.Row, drag: [Double]) throws -> ExactJSON {
        guard let query, editable else { throw HostError("invalid_placement_request") }
        return try query.rewrite("move", index: row.id, opened: row.kind == "range" ? opened[row.id] ?? query.source : nil, drag: drag)
    }

    func apply(_ result: ExactJSON, index: Int?, source: String, write: (String) -> Void) throws {
        guard let query, query.source.utf8.elementsEqual(source.utf8), editable else { throw HostError("invalid_placement_request") }
        let next = result["source"].string ?? source
        let updated = result.object?["placement_record"]
        let input = PlacementQuery(source: next, config: query.input.object?["config"],
            record: updated ?? query.input.object?["placement_record"], completion: query.input.object?["completion_ranges"], context: query.input)
        let states = try input.states()
        if let index, let row = self.states?.rows.first(where: { $0.id == index }), row.kind == "range" {
            opened = [index: opened[index] ?? source]
        } else { opened = [:] }
        self.states = states
        self.query = input
        if let updated { record = updated.data }
        selected = index
        failure = false
        if !source.utf8.elementsEqual(next.utf8) { write(next) }
    }

    func perform(_ operation: String, index: Int?, source: String, write: (String) -> Void) {
        do {
            guard let query else { throw HostError("invalid_placement_request") }
            try apply(query.rewrite(operation, index: index), index: index, source: source, write: write)
        } catch { failure = true }
    }
}
