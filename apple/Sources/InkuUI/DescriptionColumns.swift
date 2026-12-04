import Foundation

/// How one description's works are laid out (Web `features/library/description-columns.ts`): in columns by form,
/// in columns by drawing model, or in one newest-first run. Remembered like the grouping; an unknown value is the form.
public enum DescriptionOrder: String, Sendable, CaseIterable {
    case composition, model, chronological

    /// Web `descriptionOrderOf`: a stored order, or the default (composition) for anything unknown.
    public static func of(_ value: String?) -> DescriptionOrder { value.flatMap(DescriptionOrder.init(rawValue:)) ?? .composition }
}

/// What the column rules read from a work: Web `Work` (`id`, `at`, `stage2_model`) and its shown record's form.
struct DescriptionEntry: Equatable, Sendable {
    var id: String
    var at: Int64
    var form: String?
    var model: String?
}

/// One column: its key (a form or a model; nil is "no record") and the work ids in it.
struct DescriptionColumn: Equatable, Sendable {
    var key: String?
    var ids: [String]
}

enum DescriptionColumns {
    /// JavaScript's default string order (UTF-16 code units), which Web's `.sort()` and `<` use.
    private static func before(_ a: String, _ b: String) -> Bool { a.utf16.lexicographicallyPrecedes(b.utf16) }

    /// Oldest first; equal times keep the given order (JavaScript's sort is stable).
    private static func oldestFirst(_ entries: [DescriptionEntry]) -> [String] {
        entries.enumerated().sorted { ($0.element.at, $0.offset) < ($1.element.at, $1.offset) }.map(\.element.id)
    }

    private static func grouped(_ entries: [DescriptionEntry], by key: (DescriptionEntry) -> String?) -> [String?: [DescriptionEntry]] {
        var result: [String?: [DescriptionEntry]] = [:]
        for entry in entries { result[key(entry), default: []].append(entry) }
        return result
    }

    /// Web `descriptionColumns`: known forms in table order, then other forms by text, then no record. Oldest first in a column.
    static func byForm(_ entries: [DescriptionEntry], knownForms: [String]) -> [DescriptionColumn] {
        let byForm = grouped(entries) { $0.form }
        let order: [String?] = knownForms.filter { byForm[$0] != nil }
            + byForm.keys.compactMap { $0 }.filter { !knownForms.contains($0) }.sorted(by: before)
            + (byForm[nil] != nil ? [nil] : [])
        return order.map { DescriptionColumn(key: $0, ids: oldestFirst(byForm[$0] ?? [])) }
    }

    /// Web `descriptionModelColumns`: most works first, equal counts by model text, no record last. Oldest first in a column.
    static func byModel(_ entries: [DescriptionEntry]) -> [DescriptionColumn] {
        let byModel = grouped(entries) { entry in
            guard let model = entry.model, !model.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
            return model
        }
        let named = byModel.keys.compactMap { $0 }.sorted { a, b in
            let (x, y) = (byModel[a]?.count ?? 0, byModel[b]?.count ?? 0)
            return x != y ? x > y : before(a, b)
        }
        let order: [String?] = named + (byModel[nil] != nil ? [nil] : [])
        return order.map { DescriptionColumn(key: $0, ids: oldestFirst(byModel[$0] ?? [])) }
    }

    /// Web `descriptionTimeline`: all of a description's works in one run, newest first, equal times by id.
    static func timeline(_ entries: [DescriptionEntry]) -> [String] {
        entries.sorted { a, b in
            if a.at != b.at { return a.at > b.at }
            return a.id.compare(b.id, locale: Locale(identifier: "en")) == .orderedAscending
        }.map(\.id)
    }

    /// Web `modelHeadParts`: a model's display text ("Provider / model") split for a two-line column head.
    static func modelHeadParts(_ display: String) -> (model: String, provider: String?) {
        guard let range = display.range(of: " / ") else { return (display, nil) }
        let model = display[range.upperBound...].trimmingCharacters(in: .whitespacesAndNewlines)
        let provider = display[..<range.lowerBound].trimmingCharacters(in: .whitespacesAndNewlines)
        return (model.isEmpty ? display : model, provider.isEmpty ? nil : provider)
    }

    /// The ids of the works in the order the chosen layout shows them (columns left to right, top to bottom).
    static func orderedIDs(_ entries: [DescriptionEntry], order: DescriptionOrder, knownForms: [String]) -> [String] {
        switch order {
        case .composition: byForm(entries, knownForms: knownForms).flatMap(\.ids)
        case .model: byModel(entries).flatMap(\.ids)
        case .chronological: timeline(entries)
        }
    }
}
