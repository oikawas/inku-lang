import SwiftUI

/// Web DrawConditions: the selected route, optional stages, and their flow.
@MainActor struct DrawConditionsView: View {
    @Bindable var model: AppModel
    let sketch: String
    let onSketch: (String) -> Void
    var wild: Bool? = nil
    var frozenRoute: String? = nil
    var frozenComposition: Bool? = nil
    @Environment(\.inkuPhoneLayout) private var phone
    private var display: DisplaySettings { model.display }
    private var route: String { frozenRoute ?? model.drawRoute }
    private var composition: Bool { frozenComposition ?? model.descriptionComposition }
    var body: some View {
        Grid(alignment: .leading, horizontalSpacing: 10, verticalSpacing: 8) {
            GridRow {
                drawLabel(display.label("描き方", "Drawing"))
                HStack(spacing: 2) {
                    routeButton("read_and_draw", display.label("言葉で描く", "In words"))
                    routeButton("stages", display.label("型で描く", "With a plan"))
                }
                .padding(2).background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 7))
                .overlay(RoundedRectangle(cornerRadius: 7).stroke(InkuColor.border2))
                .inkuTooltip(display.preferences.showTooltips ? display.webCopy("tooltipInputRoute", "") : "")
            }
            GridRow {
                drawLabel(display.label("通す段", "Steps"))
                WrappingHStack(spacing: 6) {
                    DrawSwitchChip(title: display.label("写生", "Sketch from life"), on: sketch == "on") { onSketch(sketch == "on" ? "off" : "on") }
                        .accessibilityIdentifier("ui.conditions.sketch")
                        .inkuTooltip(display.preferences.showTooltips ? display.webCopy("tooltipInputSketch", "") : "")
                    DrawSwitchChip(title: display.label("構図・法則・配色", "Composition, laws, colors"), on: route == "stages" || composition, locked: route == "stages") { model.descriptionComposition.toggle() }
                        .inkuTooltip(display.preferences.showTooltips ? display.webCopy("tooltipInputComposition", "") : "")
                }
            }
            GridRow {
                drawLabel(display.label("流れ", "Flow"))
                HStack {
                    drawingFlow
                    Spacer(minLength: 0)
                    if wild == true { Text(display.webCopy("wildButton", "筆致制限を外す")).inkuFont(11).foregroundStyle(.secondary) }
                }
            }
        }
    }

    private func drawLabel(_ text: String) -> some View {
        Text(text).inkuFont(11).foregroundStyle(.tertiary)
    }
    private func routeButton(_ route: String, _ title: String) -> some View {
        let selected = self.route == route
        let fill: Color = selected ? (phone ? .accentColor : InkuColor.bg2) : .clear
        return Button { model.selectDrawRoute(route) } label: {
            Text(title).inkuFont(12, weight: selected ? .semibold : .regular)
                .foregroundStyle(phone && selected ? Color.white : Color.primary)
                .frame(maxWidth: .infinity).inkuPhoneMinimumHeight(26)
                .background(fill, in: RoundedRectangle(cornerRadius: 5))
                .inkuPhoneTarget()
        }.buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }
    private var drawingFlow: some View {
        let steps = DrawPresentation.flow(route: route, sketch: sketch == "on", composition: composition, japanese: display.preferences.language != "en")
        return WrappingHStack(spacing: 4) {
            ForEach(Array(steps.enumerated()), id: \.offset) { index, step in
                HStack(spacing: 4) {
                    if index > 0 { Text("›").foregroundStyle(.tertiary) }
                    Text(step.label).foregroundStyle(step.kind == "switch" ? Color.accentColor : step.kind == "end" ? Color.secondary : Color.primary)
                }.inkuFont(11)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(display.label("通る段", "Steps the run passes") + ": " + steps.map(\.label).joined(separator: ", "))
    }

}

/// The shared switch used for optional steps and drawing options, as on the Web.
struct DrawSwitchChip: View {
    let title: String
    let on: Bool
    var locked = false
    let action: () -> Void

    var body: some View {
        Button { if !locked { action() } } label: {
            HStack(spacing: 6) {
                Image(systemName: locked ? "lock" : on ? "checkmark" : "circle").foregroundStyle(on ? Color.accentColor : Color.secondary)
                Text(title)
            }.inkuFont(12).padding(.horizontal, 9).inkuPhoneMinimumHeight(26)
                .background(on ? Color.accentColor.opacity(0.12) : Color.clear, in: Capsule())
                .overlay(Capsule().stroke(on ? Color.accentColor : InkuColor.border2))
                .inkuPhoneTarget()
        }.buttonStyle(.plain).accessibilityAddTraits(on ? .isSelected : [])
    }
}
