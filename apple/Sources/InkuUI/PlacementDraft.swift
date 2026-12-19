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

    private(set) var resetRevision = 0

    func reset() {
        // A discard can restore the same text before SwiftUI observes an intermediate edit.
        resetRevision &+= 1
        editable = false
        record = nil
        visible = false
        selected = nil
        failure = false
        query = nil
        states = nil
        owner = nil
        opened = [:]
    }

    func read(_ input: PlacementQuery, workID: String?, states next: PlacementQuery.States) {
        if owner != nil && owner != workID { reset() }
        if query?.source.utf8.elementsEqual(input.source.utf8) != true { opened = [:] }
        if let selected, let old = states?.rows.first(where: { $0.id == selected }) {
            self.selected = next.rows.first { $0.span.location == old.span.location && $0.kind == old.kind }?.id
        }
        owner = workID
        query = input
        states = next
        failure = false
    }

    func ready(_ source: String, workID: String?) -> Bool {
        owner == workID && !failure && query?.source.utf8.elementsEqual(source.utf8) == true
    }

    /// Web shows the canvas toggle for named placements or a turn mark belonging to this work.
    func showsCanvasControl(workID: String?) -> Bool {
        guard let workID, owner == workID, !failure else { return false }
        return states?.rows.contains { $0.hasPlacementWords || $0.raw["overlay"]["shape"].string == "turn" } == true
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

    func select(span: NSRange, source: String) {
        guard query?.source.utf8.elementsEqual(source.utf8) == true else { return }
        selected = states?.rows.first { $0.span == span }?.id
    }

    func followNumbers(_ text: String, bodyStart: Int, opened: String, workID: String?) -> ExactJSON? {
        guard let query, owner == workID, !failure else { return nil }
        do {
            let context = query.input
            let input = PlacementQuery(source: text, config: context.object?["config"],
                record: try record.map { try ExactJSON(data: $0) } ?? context.object?["placement_record"],
                completion: context.object?["completion_ranges"], context: context)
            let ranges = try input.states().ranges
            guard let range = ranges.first(where: { PlacementQuery.span($0["body_span"], in: text)?.location == bodyStart }),
                  range["valid"].bool == true, let index = range["index"].number.flatMap(Int.init) else { return nil }
            let value = try input.rewrite("move", index: index, opened: opened)
            if let updated = value.object?["placement_record"] { record = updated.data }
            return value
        } catch { failure = true; return nil }
    }

    func move(_ row: PlacementQuery.Row, drag: [Double]) throws -> ExactJSON {
        guard let query, editable, states?.rows.first(where: { $0.id == row.id })?.span == row.span else { throw HostError("invalid_placement_request") }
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
