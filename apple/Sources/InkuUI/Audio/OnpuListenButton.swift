import InkuPersistence
import SwiftUI

@MainActor
struct OnpuListenButton: View {
    let model: AppModel
    let ui: WorkspaceUIState
    let work: SavedWork?
    let saved: Bool
    let disabled: Bool
    let inMenu: Bool

    private var active: Bool { ui.onpuPlaying && ui.onpuWorkID == work?.id }
    private var title: String { model.display.localized(active ? "止める" : "聴く") }
    private var symbol: String { active ? "stop.fill" : "play.fill" }

    private var help: String {
        if active {
            return model.display.tooltipValue(model.display.localized(ui.onpuPreparing ? "音譜を用意しています…" : "音譜を止める"))
        }
        if work?.trashed == true { return model.display.tooltipValue(model.display.localized("ごみ箱の作品は聴けません。")) }
        if disabled { return model.display.tooltipValue(model.display.localized("描いている間は聴けません。")) }
        if !saved { return model.display.tooltipValue(model.display.localized("聴くには、先に作品を保存してください。")) }
        return model.display.tooltipValue(model.display.localized("この作品の音譜を聴く")) // tooltipCanvasListen
    }

    var body: some View {
        if inMenu { button }
        else { button.buttonStyle(InkuFloatingCircleButtonStyle(active: active)) }
    }

    private var button: some View {
        Button { if let work { ui.listen(to: work, model: model, canStart: saved && !disabled) } } label: {
            if inMenu { Label(title, systemImage: symbol) }
            else { Image(systemName: symbol) }
        }
        .accessibilityLabel(title)
        .disabled(active ? ui.onpuStopping : !saved || work == nil || disabled)
        .inkuTooltip(help)
    }
}

extension WorkspaceUIState {
    func listen(to work: SavedWork, model: AppModel, canStart: Bool) {
        guard model.developerModeEnabled else { return }
        let id = work.id
        toggleOnpu(workID: id, canStart: canStart && !work.trashed,
                   prepare: { try await model.savedOnpu(workID: id) },
                   onError: { model.errorText = model.display.localized($0) })
    }
}
