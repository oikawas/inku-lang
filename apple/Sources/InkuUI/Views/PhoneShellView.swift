import SwiftUI

enum PhoneShellTab {
    static let creation = 0, library = 1, settings = 2, camera = 3
}

/// The library is always there; the settings and the workspace open over it.
@MainActor
struct PhoneShellView<Creation: View, Library: View, Settings: View>: View {
    @Bindable var model: AppModel
    @Binding var tab: Int
    /// The window has read its settings and its library.
    let ready: Bool
    let runStatus: String
    let onHome: () -> Void
    @ViewBuilder let creation: () -> Creation
    @ViewBuilder let library: () -> Library
    @ViewBuilder let settings: () -> Settings
    @State private var reviewOutcome: PhoneReviewSheet.Outcome?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var slide: AnyTransition {
        (reduceMotion ? AnyTransition.opacity : .move(edge: .trailing)).animation(.easeInOut(duration: 0.25))
    }

    var body: some View {
        ZStack {
            library().modifier(InkuCoveredView(covered: tab != PhoneShellTab.library))
            if tab == PhoneShellTab.creation {
                NavigationStack {
                    creation()
                        .inkuPhoneFrontText(true, textScale: model.display.preferences.textScale)
                        .toolbar {
                            ToolbarItem(placement: .navigation) {
                                Button(action: onHome) { Image(systemName: "chevron.left") }
                                    .accessibilityLabel(model.display.webCopy("historyLibraryTitle", "ライブラリ"))
                            }
                        }
                }
                .overlay(alignment: .leading) { PhoneBackEdge(action: onHome) }
                .background(InkuColor.bg)
                .transition(slide).zIndex(1)
            }
            if tab == PhoneShellTab.settings {
                settings()
                    .safeAreaInset(edge: .bottom, spacing: 0) {
                        PhoneRunBandView(model: model, status: runStatus) { band in
                            // Words and a photo draw on the library's page; the review is a window over any screen.
                            if band != .review && band != .otherRun { tab = PhoneShellTab.library }
                            model.openPhoneBand(band) { tab = PhoneShellTab.creation }
                        }
                        .inkuPhoneFrontText(true, textScale: model.display.preferences.textScale)
                    }
                    .background(InkuColor.bg)
                    .transition(slide).zIndex(1)
            }
        }
        .onChange(of: ready ? model.phoneWorkToView : nil) { _, id in
            if id != nil && tab != PhoneShellTab.library { tab = PhoneShellTab.library }
        }
        .onChange(of: tab) { _, tab in
            if tab != PhoneShellTab.library, let wait = model.phoneDrawingWait, wait.visible {
                wait.visible = false
            }
        }
        .sheet(isPresented: $model.phoneReviewShown, onDismiss: {
            // A page or a window opened while the review closes would be dropped.
            guard let outcome = reviewOutcome else { return }
            reviewOutcome = nil
            if tab != PhoneShellTab.library { tab = PhoneShellTab.library }
            switch outcome {
            case .work(let id): model.phoneWorkToView = id
            case .redraw: model.retryPhoneDrawing()
            }
        }) {
            PhoneReviewSheet(model: model) { reviewOutcome = $0 }
                .environment(model.display)
                .inkuPhoneFrontText(true, textScale: model.display.preferences.textScale)
        }
    }
}

/// A narrow edge surface outside the padded page content, extending through the safe areas.
struct PhoneBackEdge: View {
    let action: () -> Void
    var body: some View {
        Color.clear.frame(width: 20).frame(maxHeight: .infinity)
            .contentShape(Rectangle()).ignoresSafeArea(edges: .vertical)
            .gesture(DragGesture(minimumDistance: 30).onEnded { value in
                if value.translation.width > 60 && abs(value.translation.height) < abs(value.translation.width) { action() }
            })
            .accessibilityHidden(true)
    }
}

extension View {
    /// The swipe back of a page that draws its own bar. It starts below the bar, whose back button it would cover in part.
    func phoneBackEdge(_ action: @escaping () -> Void) -> some View {
        overlay(alignment: .leading) { PhoneBackEdge(action: action).padding(.top, 56) }
    }
}

/// The band under the iPhone's screens: what is being drawn, what was drawn, and what waits for the author.
@MainActor
struct PhoneRunBandView: View {
    let model: AppModel
    let status: String
    /// What to show instead of every band, for a screen that already says one of them.
    var bands: [PhoneRunBand]? = nil
    let onOpen: (PhoneRunBand) -> Void
    private var display: DisplaySettings { model.display }

    var body: some View {
        VStack(spacing: 0) {
            ForEach(bands ?? model.phoneBands, id: \.self) { band in
                switch band {
                case .drawing, .otherRun:
                    PhoneRunStatusRow(model: model, status: status) { onOpen(band) }
                case .refining:
                    PhoneRunStatusRow(model: model, status: model.phoneSeriesRun.progressText(display: display)) { onOpen(band) }
                case .refinementFailed(let reason):
                    row(reason, action: display.label("見る", "View"), band, onDismiss: { model.phoneSeriesRun.dismissProblem() })
                case .completed:
                    PhoneDrawingCompletionRow(display: display) { onOpen(band) }
                case .review:
                    row(display.localized("確かめることがあります。"), action: display.label("確かめる", "Review"), band)
                case .failed(let reason, let photo):
                    row(reason, action: photo ? display.label("描き直す", "Draw again") : display.localized("再試行"), band,
                        onDismiss: { model.dismissPhoneFailure() })
                }
            }
        }
    }

    private func row(_ text: String, action: String, _ band: PhoneRunBand, onDismiss: (() -> Void)? = nil) -> some View {
        HStack(spacing: 8) {
            Text(text).lineLimit(3).frame(maxWidth: .infinity, alignment: .leading)
            Button(action) { onOpen(band) }.frame(minWidth: 44, minHeight: 44)
            if let onDismiss {
                Button(action: onDismiss) { Image(systemName: "xmark").frame(minWidth: 44, minHeight: 44) }
                    .buttonStyle(.plain).accessibilityLabel(display.localized("閉じる"))
            }
        }.inkuFont(14).padding(.horizontal, 14).background(InkuColor.bg)
    }
}

@MainActor
struct PhoneRunStatusRow: View {
    @Bindable var model: AppModel
    let status: String
    let onOpen: () -> Void
    var body: some View {
        HStack(spacing: 10) {
            Button(action: onOpen) {
                HStack(spacing: 10) {
                    let kind = model.display.preferences.mascot == "yuragi" ? "yuragi" : "incu"
                    MascotView(kind: kind, accessibilityText: model.display.localized(kind == "yuragi" ? "Yuragiが描画中" : "Incuが描画中"))
                    Text(status.isEmpty ? model.display.localized("描画中") : model.display.message(status))
                        .inkuFont(12).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                }.frame(minHeight: 44).contentShape(Rectangle())
            }.buttonStyle(.plain)
            Button(role: .destructive) {
                Task {
                    if model.phoneDrawingWait?.running == true { await model.stopPhoneDrawing() }
                    else { await model.stopEveryRun() }
                }
            } label: {
                Label(model.display.localized("停止"), systemImage: "stop.fill").inkuFont(12).frame(minWidth: 44, minHeight: 44)
            }.buttonStyle(.bordered).controlSize(.small)
        }
        .padding(.horizontal, 14).padding(.vertical, 8).background(InkuColor.bg)
    }
}
