import InkuHost
import SwiftUI

/// Every model screen uses the catalog's label order, titles and fold rule.
@MainActor
struct ModelCatalogGroupsView<Row: View>: View {
    let models: [ProviderModelSettings]
    @Bindable var display: DisplaySettings
    var columns: [GridItem]? = nil
    @ViewBuilder var row: (ProviderModelSettings) -> Row
    @State private var expanded: Set<String> = []

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            rows(models.filter { $0.modelFold == nil })
            ForEach(ModelCatalogLabels.definitions) { definition in
                let folded = models.filter { $0.modelFold == definition.id }
                if !folded.isEmpty {
                    DisclosureGroup(isExpanded: Binding(
                        get: { expanded.contains(definition.id) },
                        set: { if $0 { expanded.insert(definition.id) } else { expanded.remove(definition.id) } })) {
                        rows(folded).padding(.top, 8)
                    } label: {
                        Text("\(definition.name(language: display.preferences.language)) (\(folded.count))")
                            .inkuFont(13, weight: .medium)
                            .foregroundStyle(definition.publishable ? Color.secondary : Color.orange)
                    }
                    .accessibilityIdentifier("model-fold-" + definition.id)
                }
            }
        }
    }

    @ViewBuilder private func rows(_ entries: [ProviderModelSettings]) -> some View {
        if let columns {
            LazyVGrid(columns: columns, alignment: .leading, spacing: 7) {
                ForEach(entries) { row($0) }
            }
        } else {
            LazyVStack(alignment: .leading, spacing: 10) {
                ForEach(entries) { row($0) }
            }
        }
    }
}

@MainActor
/// The status badges of a model row (2026-12-05). Measured is a filled capsule in the accent colour
/// with a check; Unmeasured is an unfilled capsule with a dashed secondary outline and an empty
/// circle; Paid plan only is an orange outline; End of life is a red outline. All share one height,
/// text size and corner shape, and use system colours so light and dark follow the appearance.
struct ModelLabelsView: View {
    let labels: [ModelCatalogLabelDefinition]
    @Bindable var display: DisplaySettings
    var endOfLifeDate: String? = nil

    var body: some View {
        ModelBadgeFlow(spacing: 4) {
            ForEach(labels) { label in badge(label) }
        }
    }

    private func color(_ label: ModelCatalogLabelDefinition) -> Color {
        if !label.publishable { return .red }
        switch label.id {
        case "measured": return .accentColor
        case "subscription": return .orange
        default: return .secondary
        }
    }

    private func badge(_ label: ModelCatalogLabelDefinition) -> some View {
        let tint = color(label)
        let dashed = label.id == "unmeasured"
        let mark = ["measured": "✓", "unmeasured": "○", "subscription": "◆"][label.id] ?? "×"
        let name = label.name(language: display.preferences.language) + (label.id == "eol" ? endOfLifeDate.map { " (\($0))" } ?? "" : "")
        return HStack(spacing: 4) {
            Text(mark).inkuFont(10)
            Text(name).inkuFont(11, weight: dashed ? .regular : .semibold)
        }
        .foregroundStyle(tint)
        .padding(.horizontal, 8).frame(minHeight: 20)
        .background(Capsule().fill(label.id == "measured" ? tint.opacity(0.12) : Color.clear))
        .overlay(Capsule().strokeBorder(tint.opacity(dashed ? 0.6 : 1), style: StrokeStyle(lineWidth: 1, dash: dashed ? [4, 3] : [])))
        .fixedSize()
        .accessibilityElement(children: .combine)
    }
}

/// A row of badges that wraps within the proposed width.
private struct ModelBadgeFlow: Layout {
    var spacing: CGFloat
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(width: proposal.width ?? .infinity, subviews: subviews).size
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (index, point) in arrange(width: bounds.width, subviews: subviews).points.enumerated() {
            subviews[index].place(at: CGPoint(x: bounds.minX + point.x, y: bounds.minY + point.y), anchor: .topLeading, proposal: .unspecified)
        }
    }
    private func arrange(width: CGFloat, subviews: Subviews) -> (points: [CGPoint], size: CGSize) {
        var points: [CGPoint] = [], x: CGFloat = 0, y: CGFloat = 0, rowHeight: CGFloat = 0, used: CGFloat = 0
        for view in subviews {
            let size = view.sizeThatFits(.unspecified)
            if x > 0, x + size.width > width { x = 0; y += rowHeight + spacing; rowHeight = 0 }
            points.append(CGPoint(x: x, y: y))
            x += size.width + spacing; used = max(used, x - spacing); rowHeight = max(rowHeight, size.height)
        }
        return (points, CGSize(width: used, height: y + rowHeight))
    }
}
