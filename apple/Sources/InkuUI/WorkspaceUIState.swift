import CoreGraphics
import Foundation
import Observation

/// The workspace canvas's zoom and pan, kept while its view is rebuilt (Web `canvasViewport` lives on the page).
/// `svgKey` names the picture it belongs to; another picture starts fitted.
struct CanvasViewport: Equatable {
    var scale: CGFloat = 1
    var offset = CGSize.zero
    var svgKey = 0
}

/// Screen choices owned above the views, so rebuilding a view does not reset a tab or an open panel.
/// Web keeps the same choices on the page root (`+page.svelte` leftPanelCollapsed, outputTab, settings.opened).
@MainActor @Observable
final class WorkspaceUIState {
    @ObservationIgnored private let onpuPlayer: any OnpuAudioPlaying
    @ObservationIgnored private var onpuPreparation: Task<Void, Never>?
    @ObservationIgnored private var onpuRequest = UUID()
    private(set) var onpuWorkID: String?
    private(set) var onpuPreparing = false
    private(set) var onpuStopping = false
    var onpuPlaying: Bool { onpuWorkID != nil }

    init(onpuPlayer: any OnpuAudioPlaying = OnpuPlayer()) {
        self.onpuPlayer = onpuPlayer
    }

    func toggleOnpu(workID: String, canStart: Bool,
                    prepare: @escaping @MainActor @Sendable () async throws -> Data,
                    onError: @escaping @MainActor @Sendable (String) -> Void) {
        if onpuWorkID == workID {
            if onpuPreparing { cutOnpu() }
            else if !onpuStopping {
                onpuStopping = true
                onpuPlayer.fadeOut()
            }
            return
        }
        guard canStart else { return }
        cutOnpu()
        let request = onpuRequest
        onpuWorkID = workID
        onpuPreparing = true
        onpuPreparation = Task { [weak self] in
            do {
                let bytes = try await prepare()
                guard let self, self.onpuRequest == request, !Task.isCancelled else { return }
                self.onpuPreparation = nil
                self.onpuPlayer.play(bytes) { [weak self] event in
                    guard let self, self.onpuRequest == request else { return }
                    switch event {
                    case .playing: self.onpuPreparing = false
                    case .stopped, .interrupted: self.clearOnpu()
                    case .incompatible:
                        self.clearOnpu()
                        onError("音譜の版が変わりました。")
                    case .failed:
                        self.clearOnpu()
                        onError("このアプリでは音を鳴らせませんでした。")
                    }
                }
            } catch {
                guard let self, self.onpuRequest == request, !Task.isCancelled else { return }
                self.clearOnpu()
                onError("この作品からは音譜を作れません。")
            }
        }
    }

    func followOnpu(workID: String?) {
        if onpuPlaying, onpuWorkID != workID { cutOnpu() }
    }

    func cutOnpu() {
        if onpuPlaying { onpuPlayer.cut() }
        clearOnpu()
    }

    func developerModeChanged(enabled: Bool) {
        if !enabled { cutOnpu() }
    }

    private func clearOnpu() {
        onpuRequest = UUID()
        onpuPreparation?.cancel()
        onpuPreparation = nil
        onpuWorkID = nil
        onpuPreparing = false
        onpuStopping = false
    }

    /// AppRail.svelte `expanded`: 44pt rail, 164pt when expanded.
    var railExpanded = false
    /// `+page.svelte` leftPanelCollapsed, toggled by the 18pt bar beside the input panel.
    var leftPanelCollapsed = false
    /// CanvasPanel `outputTab`: "artwork" or "lineage".
    var workspaceTab = "artwork"
    /// The iPhone's camera started a drawing: the 制作 tab's panel goes down to the image run row once it shows.
    var scrollToImageRun = false
    /// `+page.svelte` canvasViewMode: the work tab shows the experimental 3D view instead of the picture. For the
    /// session only, as on the Web; it starts in 2D.
    var canvasThreeDimensional = false
    /// The 3D view's full screen: the canvas area alone fills the window, which goes full screen.
    var canvasFullScreen = false
    /// The window was full screen before, so leaving the canvas full screen keeps the window's.
    var canvasFullScreenKeepsWindow = false
    /// The window the canvas full screen was entered in.
    @ObservationIgnored var canvasFullScreenWindow: InkuWindow?
    /// HistoryManager `active`: the library covers the whole window.
    var libraryOpen = false
    var settingsOpen = false
    var settingsSection = SettingsSection.display
    /// The iPhone's settings tab: the section page pushed over the list (ios-app step 7b). Opening the settings at a
    /// named section pushes it; the tab alone shows the list. The Mac and iPad show the section beside the list.
    var settingsPhonePage: SettingsSection?

    /// Opens the settings at a section (a guidance button, the demo banner).
    func showSettings(_ section: SettingsSection) {
        settingsSection = section
        settingsPhonePage = section
        settingsOpen = true
    }
    /// CanvasGenerationInfo drawer over the canvas.
    var generationInfoOpen = false
    var refinementMenuWorkID: String?
    /// SaijikiDrawer at the window's right edge.
    var saijikiOpen = false
    /// Kept for the session only, as the Web keeps them: zoom, the batch panel's sections and tab, the drawer's tab.
    var canvasViewport = CanvasViewport()
    var batchResultsExpanded = false
    var batchIssuesExpanded = false
    var generationInfoTab = "details"
    /// The next drawing model's service needs an API key that is not stored (first launch guidance).
    var drawingKeyMissing = false
}
