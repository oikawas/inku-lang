import Foundation

/// Web `CanvasPanel.svelte`'s lineage tab: `canvasTabLineage` with "deepest-displayed", and its hint.
struct LineageTabText: Equatable {
    let label: String
    let tooltip: String

    init(language: String, hasWork: Bool, pending: Bool, maximum: Int?, current: Int?) {
        let title = ServerTips.text("canvasTabLineage", language: language) ?? "系譜"
        guard hasWork, !pending else {
            label = title
            tooltip = ServerTips.text("tooltipCanvasTabLineage", language: language) ?? ""
            return
        }
        let current = current ?? 1
        let maximum = max(maximum ?? 1, current)
        label = "\(title) \(maximum)-\(current)"
        let template = ServerTips.template("tooltipCanvasTabLineageGenerations", language: language, argumentCount: 4) ?? ""
        tooltip = String(format: template, String(maximum), String(current), String(maximum), String(current))
    }
}
