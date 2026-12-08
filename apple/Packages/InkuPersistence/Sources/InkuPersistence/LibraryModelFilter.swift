import Foundation

// The library's model filter (I-773, the Web's of v2.15.527 / Build 1603: `web/src/lib/features/library/model-filter.ts`
// and Server `server/src/inku_server/persistence/model_filter.py`). A work is listed for a model when its instruction
// step (`stage1_model`) or its drawing step (`stage2_model`), without surrounding ` \t\r\n`, is exactly one of the
// chosen values; "no record" lists the works whose two columns are both null or blank. The values of one choice and
// "no record" are alternatives; the other filters (star, revision mark, search) still all apply. Not kept between
// launches, like the marks.

/// The values a model filter sends, as the Server's `ModelFilter`: trimmed of ` \t\r\n`, blanks and repeats dropped.
/// The values are kept sorted, so two filters for the same values are equal (Web `modelFilterKey`).
public struct LibraryModelFilter: Sendable, Hashable {
    /// The blank the Server strips (`MODEL_BLANK`): the same four characters in Swift and in the SQL.
    public static let blank = CharacterSet(charactersIn: " \t\r\n")

    public let models: [String]
    public let unrecorded: Bool

    /// The filter asked for, or nil when nothing narrows the listing (Server `ModelFilter.of`).
    public init?(models: [String] = [], unrecorded: Bool = false) {
        let values = Set(models.map(Self.value).filter { !$0.isEmpty })
        guard !values.isEmpty || unrecorded else { return nil }
        self.models = values.sorted { $0.utf16.lexicographicallyPrecedes($1.utf16) }
        self.unrecorded = unrecorded
    }

    /// A recorded model as the filter compares it.
    public static func value(_ model: String) -> String { model.trimmingCharacters(in: blank) }

    /// SQL for a column's model value: the column without surrounding ` \t\r\n`, '' when none. Counting and filtering
    /// both use it, so a value the counts list is a value the filter finds (Server `model_value_sql`).
    static func valueSQL(_ column: String) -> String {
        "coalesce(trim(\(column), ' ' || char(9) || char(13) || char(10)), '')"
    }

    /// The test on a listing row `h` and its arguments.
    func clause(row: String = "h") -> (sql: String, arguments: [String]) {
        let first = Self.valueSQL("\(row).stage1_model"), second = Self.valueSQL("\(row).stage2_model")
        var tests: [String] = []
        var arguments: [String] = []
        if !models.isEmpty {
            let marks = Array(repeating: "?", count: models.count).joined(separator: ", ")
            tests.append("\(first) IN (\(marks)) OR \(second) IN (\(marks))")
            arguments = models + models
        }
        if unrecorded { tests.append("(\(first) = '' AND \(second) = '')") }
        return ("(" + tests.joined(separator: " OR ") + ")", arguments)
    }
}

/// How many works used one model value (Server `HistoryModelCounter.model_counts`, one row).
public struct LibraryModelCount: Sendable, Equatable {
    public let model: String
    public let count: Int
    public init(model: String, count: Int) { self.model = model; self.count = count }
}

/// The counts behind the filter's choices: every value the works outside the trash recorded, and how many works recorded
/// none. A work whose two steps name two values counts once under each; one value for both counts once.
public struct LibraryModelCounts: Sendable, Equatable {
    public let models: [LibraryModelCount]
    public let unrecorded: Int
    public init(models: [LibraryModelCount], unrecorded: Int) { self.models = models; self.unrecorded = unrecorded }
}

/// One entry of the menu (Web `ModelFilterChoice`): the text it is chosen by, the values it sends and the works counted.
public struct LibraryModelFilterChoice: Sendable, Equatable, Identifiable {
    public let label: String
    public let filter: LibraryModelFilter
    public let count: Int
    public var id: LibraryModelFilter { filter }
    public init(label: String, filter: LibraryModelFilter, count: Int) {
        self.label = label; self.filter = filter; self.count = count
    }

    /// Web `modelFilterChoices`: one choice per display name, most works first, equal counts by display name in UTF-16
    /// code unit order (JavaScript `<`), then "no record" when any work has none. A choice's count adds its values'
    /// counts, so a work that recorded two values of one display name, one per step, adds twice (as on the Web).
    public static func choices(_ counts: LibraryModelCounts, displayName: (String) -> String,
                               unrecordedLabel: String) -> [LibraryModelFilterChoice] {
        var order: [String] = []
        var values: [String: [String]] = [:]
        var totals: [String: Int] = [:]
        for entry in counts.models {
            let value = LibraryModelFilter.value(entry.model)
            guard !value.isEmpty else { continue }
            let name = displayName(value)
            let label = name.isEmpty ? value : name
            if values[label] == nil { order.append(label) }
            if !(values[label] ?? []).contains(value) { values[label, default: []].append(value) }
            totals[label, default: 0] += entry.count
        }
        let named = order.compactMap { label in
            LibraryModelFilter(models: values[label] ?? []).map { LibraryModelFilterChoice(label: label, filter: $0, count: totals[label] ?? 0) }
        }.sorted { a, b in
            a.count != b.count ? a.count > b.count : a.label.utf16.lexicographicallyPrecedes(b.label.utf16)
        }
        guard counts.unrecorded > 0, let none = LibraryModelFilter(unrecorded: true) else { return named }
        return named + [LibraryModelFilterChoice(label: unrecordedLabel, filter: none, count: counts.unrecorded)]
    }

    /// The menu's entries: the choices, and the chosen filter with no count at the end when the choices lack it
    /// (the counts are on their way, or its last work has gone), so the menu can say what is on (Web `shown`).
    public static func shown(_ choices: [LibraryModelFilterChoice], selected: LibraryModelFilterChoice?) -> [LibraryModelFilterChoice] {
        guard let selected, !choices.contains(where: { $0.filter == selected.filter }) else { return choices }
        return choices + [LibraryModelFilterChoice(label: selected.label, filter: selected.filter, count: 0)]
    }
}
