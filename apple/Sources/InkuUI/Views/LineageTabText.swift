struct LineageTabText: Equatable {
    let label: String
    let tooltip: String

    init(japanese: Bool, hasWork: Bool, pending: Bool, maximum: Int?, current: Int?) {
        let title = japanese ? "系譜" : "Lineage"
        let description = japanese ? "作品の派生関係を表示します。" : "Shows how this work was derived."
        guard hasWork, !pending else {
            label = title
            tooltip = description
            return
        }
        let current = current ?? 1
        let maximum = max(maximum ?? 1, current)
        let count = "\(maximum)-\(current)"
        label = "\(title) \(count)"
        tooltip = japanese
            ? "\(description)\(count) は、この系譜のいちばん深い世代が \(maximum)、表示中の作品が \(current) 世代目であることを表します（起点が 1）。"
            : "\(description) \(count) means the deepest generation in this lineage is \(maximum) and the displayed work is generation \(current) (the origin is 1)."
    }
}
