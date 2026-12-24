import InkuPersistence
import SwiftUI

/// The exhibit: the picture over the whole screen and the work's own music. The page only opens it, so what is shown
/// here can change without the page.
@MainActor
struct PhoneExhibitView: View {
    let model: AppModel
    let work: SavedWork
    let onClose: () -> Void
    /// Why there is no music, as a localization key.
    @State private var failure: String?
    @Environment(WorkspaceUIState.self) private var ui: WorkspaceUIState?
    private var display: DisplaySettings { model.display }
    private var sounding: Bool { ui?.onpuWorkID == work.id }
    /// A drawing and the music use the same host.
    private var canStart: Bool { !model.isBusy && !model.isBrowsingLocked && !work.trashed }

    var body: some View {
        GeometryReader { geometry in
            let landscape = geometry.size.width > geometry.size.height
            let layout = landscape ? AnyLayout(HStackLayout(spacing: 12)) : AnyLayout(VStackLayout(spacing: 12))
            layout {
                ArtworkCanvas(svg: work.svg, renderer: model.displayRenderer, style: .viewer, showsZoomControls: false,
                              aspectRatio: work.renderCanvasAspectRatio)
                    .allowsHitTesting(false)
                controls(landscape: landscape).frame(width: landscape ? 180 : nil).padding(landscape ? .trailing : .horizontal, landscape ? 12 : 22)
                    .padding(.bottom, 12)
            }
        }
        .background { Color.black.ignoresSafeArea() }
        .foregroundStyle(.white)
        .inkuKeepsScreenOn(while: sounding)
        .onAppear { if !sounding { toggleSound() } }
        .onDisappear { stop() }
    }

    private func controls(landscape: Bool) -> some View {
        VStack(spacing: 12) {
            if let reason = failure ?? (canStart || sounding ? nil : "描いている間は聴けません。") {
                Text(display.localized(reason)).inkuFont(InkuTypography.phoneReadingCaption).foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
            }
            let layout = landscape ? AnyLayout(VStackLayout(spacing: 12)) : AnyLayout(HStackLayout(spacing: 12))
            layout {
                button(display.label("終了", "Close")) { stop(); onClose() }
                button(sounding ? display.label("音を止める", "Stop sound") : display.label("音を流す", "Play sound"), action: toggleSound)
                    .disabled(sounding ? ui?.onpuStopping == true : ui == nil || !canStart)
            }
        }
    }

    private func button(_ title: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title).inkuFont(InkuTypography.phoneReadingBody).lineLimit(1).minimumScaleFactor(0.6)
                .frame(maxWidth: .infinity, minHeight: 52).padding(.horizontal, 12)
                .background(Color.white.opacity(0.16), in: Capsule()).contentShape(Capsule())
        }.buttonStyle(.plain)
    }

    private func toggleSound() {
        failure = nil
        ui?.toggleOnpu(workID: work.id, canStart: canStart, prepare: { [model, id = work.id] in try await model.savedOnpu(workID: id) },
                       onError: { failure = $0 })
    }

    private func stop() { if sounding { ui?.cutOnpu() } }
}
