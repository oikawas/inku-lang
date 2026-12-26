import SwiftUI

extension DisplaySettings {
    /// Web label copy with a native fallback. Unlike `tooltip`, it stays visible when tooltips are off.
    func webCopy(_ key: String, _ fallback: String) -> String {
        ServerTips.text(key, language: preferences.language) ?? localized(fallback)
    }
}

// MARK: - Window size

private struct InkuWindowSizeKey: EnvironmentKey {
    static let defaultValue: CGSize? = nil
}

extension EnvironmentValues {
    /// The main window's content size. Web dialogs size against the viewport (`100vw`, `100dvh`).
    var inkuWindowSize: CGSize? {
        get { self[InkuWindowSizeKey.self] }
        set { self[InkuWindowSizeKey.self] = newValue }
    }
}

/// Web dialog box: `width: min(W, 100vw − inset)` and `height: min(H, 100dvh − inset)`.
/// A fraction stands for the `vw`/`vh` forms (`min(780px, 96vw)`).
struct InkuDialogSize: Equatable {
    var width: CGFloat
    var widthInset: CGFloat = 40
    var widthFraction: CGFloat = 1
    var height: CGFloat
    var heightInset: CGFloat = 40
    var heightFraction: CGFloat = 1

    func resolved(in window: CGSize) -> CGSize {
        CGSize(width: max(320, min(width, window.width * widthFraction - widthInset)),
               height: max(240, min(height, window.height * heightFraction - heightInset)))
    }

    /// DdlEditorDialog.svelte:206
    static let ddlEditor = InkuDialogSize(width: 1360, height: 940)
    /// ReplayComparisonModal.svelte:82 (`max-height: 100vh − 40px`)
    static let replay = InkuDialogSize(width: 1120, height: 880)
    /// WorkEditDialog.svelte:134 (`min(780px, 96vw)`, `max-height: 92vh`)
    static let workEdit = InkuDialogSize(width: 780, widthInset: 0, widthFraction: 0.96, height: 760, heightInset: 0, heightFraction: 0.92)
    /// LineagePanel.svelte:1029 okugaki-dialog (`min(760px, 96vw)`, `max-height: 90vh`)
    static let auxiliary = InkuDialogSize(width: 760, widthInset: 0, widthFraction: 0.96, height: 820, heightInset: 0, heightFraction: 0.9)
    /// refinement-workspace.css:13 menu-modal: a 24-point inset from each side of the window.
    static let comparison = InkuDialogSize(width: .infinity, widthInset: 48, height: .infinity, heightInset: 48)
    /// CanvasGenerationInfo.svelte:385 (`min(760px, 100% − 72px)`)
    static let generationInfo = InkuDialogSize(width: 760, widthInset: 72, height: 900, heightInset: 90)
    /// ColorCatalogModal.svelte:115 (`min(1180px, 100vw − 32px)`, `max-height: 92vh`)
    static let colorCatalog = InkuDialogSize(width: 1180, widthInset: 32, height: 900, heightInset: 0, heightFraction: 0.92)
    /// settings-modal.css:43 model mode (`min(820px, 100vw − 32px)` × `min(760px, 88vh)`)
    static let modelSelection = InkuDialogSize(width: 820, widthInset: 32, height: 760, heightInset: 0, heightFraction: 0.88)
    /// settings-modal.css:38-39
    static let settings = InkuDialogSize(width: 1240, widthInset: 48, height: 840, heightInset: 48)
    /// ExamplePicker.svelte (`min(680px, 96vw)`, `max-height: 86vh`)
    static let examples = InkuDialogSize(width: 680, widthInset: 0, widthFraction: 0.96, height: .infinity, heightInset: 0, heightFraction: 0.86)
    /// Native drawing log, sized like the settings modal.
    static let drawingLogs = InkuDialogSize(width: 1240, widthInset: 48, height: 840, heightInset: 48)
}

private struct InkuDialogFrame: ViewModifier {
    @Environment(\.inkuWindowSize) private var window
    @Environment(\.inkuPhoneLayout) private var phone
    let size: InkuDialogSize
    func body(content: Content) -> some View {
        if phone {
            // iPhone (ios-app step 7c): the sheet is the screen; the Web box would cut it.
            content.inkuPhoneSheet()
        } else if let window, window.width > 0 {
            let box = size.resolved(in: window)
            content.frame(width: box.width, height: box.height).inkuFittedSheet()
        } else {
            content
        }
    }
}

extension View {
    /// Sizes a sheet with the Web formula for the same dialog. Without a known window it keeps its own size.
    func inkuDialogFrame(_ size: InkuDialogSize) -> some View { modifier(InkuDialogFrame(size: size)) }
}

// MARK: - Buttons

/// Web `.ghost-btn`: 12px, padding 4×10, 1px border2, radius 4, panel background (`+page.svelte` --btn-sm-*).
struct InkuGhostButtonStyle: ButtonStyle {
    var active = false
    var prominent = false
    var phoneTarget = false
    @Environment(\.isEnabled) private var isEnabled

    @ViewBuilder func makeBody(configuration: Configuration) -> some View {
        let plate = configuration.label
            .inkuFont(12)
            .lineLimit(1)
            .padding(.horizontal, 10).padding(.vertical, 4)
            .foregroundStyle(active || prominent ? Color.white : Color.primary.opacity(0.78))
            .background(RoundedRectangle(cornerRadius: 4, style: .continuous)
                .fill(active || prominent ? Color.accentColor : configuration.isPressed ? InkuColor.bg2 : InkuColor.panel))
            .overlay(RoundedRectangle(cornerRadius: 4, style: .continuous)
                .stroke(active || prominent ? Color.accentColor : InkuColor.border2))
            .opacity(isEnabled ? 1 : 0.55)
            .contentShape(Rectangle())
        if phoneTarget { plate.inkuPhoneTarget() } else { plate }
    }
}

/// Supplies a timeline date while drawing motion is enabled, or a still frame when paused.
struct DrawingMotionTimeline<Schedule: TimelineSchedule, Content: View>: View {
    let schedule: Schedule
    var paused = false
    @ViewBuilder let content: (Date?) -> Content
    @Environment(\.inkuDrawingMotion) private var showDrawingMotion

    var body: some View {
        if showDrawingMotion && !paused {
            TimelineView(schedule) { content($0.date) }
        } else {
            content(nil)
        }
    }
}

/// Web `StopButton.svelte`'s `stopPulse` (2.2 s, ease-in-out) with its light and dark `--stop-*` colors. Colors
/// are sRGB `[r, g, b, a]`.
public enum StopPulse {
    public struct Frame: Equatable {
        public let background: [Double]
        public let ring: [Double]
        public let spread: Double
        public let saturation: Double
    }
    struct Palette { let border, background, pulse, foreground, ring: [Double] }
    static let light = Palette(border: [154, 61, 61, 0.78], background: [154, 61, 61, 0.16], pulse: [154, 61, 61, 0.30],
                               foreground: [0x7f, 0x24, 0x1d, 1], ring: [154, 61, 61, 0.22])
    static let dark = Palette(border: [255, 130, 110, 0.88], background: [255, 112, 88, 0.20], pulse: [255, 126, 104, 0.42],
                              foreground: [0xff, 0xd6, 0xcc, 1], ring: [255, 126, 104, 0.28])
    static let track = MascotTrack(duration: 2.2, stops: [(0, [0], .easeInOut), (0.5, [1], .easeInOut), (1, [0], .easeInOut)])

    /// At 0 % the outer ring is `--stop-ring` at 40 % with no spread; at 50 % it is the full ring spread 5px.
    public static func frame(at time: Double, dark: Bool) -> Frame {
        let palette = dark ? Self.dark : Self.light
        let amount = track.sample(time)[0]
        // CSS interpolates colors premultiplied by alpha.
        let alpha = palette.background[3] + (palette.pulse[3] - palette.background[3]) * amount
        let background = (0..<3).map { index -> Double in
            let from = palette.background[index] * palette.background[3], to = palette.pulse[index] * palette.pulse[3]
            return alpha > 0 ? (from + (to - from) * amount) / alpha : 0
        } + [alpha]
        let ring = Array(palette.ring[0..<3]) + [palette.ring[3] * (0.4 + 0.6 * amount)]
        return Frame(background: background, ring: ring, spread: 5 * amount, saturation: 1 + 0.28 * amount)
    }

    static func color(_ value: [Double]) -> Color {
        Color(.sRGB, red: value[0] / 255, green: value[1] / 255, blue: value[2] / 255, opacity: value[3])
    }
}

/// Web `StopButton.svelte` as `RunStatus.svelte` sizes it: 13px weight 500, padding 7×14, a dot with a 3px ring,
/// a red frame that pulses. Turning drawing motion off holds the 0 % frame, as the mascots stop.
struct InkuStopButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View { InkuStopButtonFace(label: configuration.label) }
}

private struct InkuStopButtonFace<Label: View>: View {
    let label: Label
    /// A still at this time, for snapshots.
    var still: Double?
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.inkuTooltipsCovered) private var covered
    @State private var start = Date()

    var body: some View {
        if let still { face(at: still) }
        else {
            // 30 frames a second as the mascots, still while covered (step 1c, A7): `.animation` drew every refresh.
            DrawingMotionTimeline(schedule: .periodic(from: start, by: 1.0 / 30.0), paused: covered) { date in
                face(at: date?.timeIntervalSince(start) ?? 0)
            }
        }
    }

    private func face(at time: Double) -> some View {
        let dark = colorScheme == .dark
        let palette = dark ? StopPulse.dark : StopPulse.light
        let frame = StopPulse.frame(at: time, dark: dark)
        let foreground = StopPulse.color(palette.foreground)
        return HStack(spacing: 8) {
            Circle().fill(foreground).frame(width: 8, height: 8)
                .background(Circle().strokeBorder(StopPulse.color(palette.ring), lineWidth: 3).padding(-3))
            label.inkuFont(13, weight: .medium).tracking(13 * 0.06).lineLimit(1)
        }
        .foregroundStyle(foreground)
        // The 1px border sits outside CSS padding.
        .padding(.horizontal, 15).padding(.vertical, 8)
        .background(RoundedRectangle(cornerRadius: 4).fill(StopPulse.color(frame.background)))
        .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(StopPulse.color(palette.border), lineWidth: 1))
        // An outer box-shadow: only outside the border box.
        .background {
            if frame.spread > 0 {
                RoundedRectangle(cornerRadius: 4 + frame.spread)
                    .strokeBorder(StopPulse.color(frame.ring), lineWidth: frame.spread).padding(-frame.spread)
            }
        }
        .saturation(frame.saturation)
        .opacity(isEnabled ? 1 : 0.55)
        .contentShape(Rectangle())
    }
}

/// Web `.paint-btn`, with the full-width `.block` variant used by drawing forms.
struct InkuPaintButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled
    var block: Bool
    init(block: Bool = true) { self.block = block }
    func makeBody(configuration: Configuration) -> some View {
        Group {
            if block {
                configuration.label.inkuFont(14, weight: .medium).frame(maxWidth: .infinity).padding(9)
            } else {
                configuration.label.inkuFont(14, weight: .medium)
                    .padding(.vertical, 8).padding(.horizontal, 18).frame(minWidth: 96)
            }
        }
            .foregroundStyle(Color.white.opacity(isEnabled ? 1 : 0.85))
            .background(RoundedRectangle(cornerRadius: 4, style: .continuous)
                .fill(isEnabled ? Color.accentColor.opacity(configuration.isPressed ? 0.8 : 1) : Color.secondary.opacity(0.55)))
            .contentShape(Rectangle())
    }
}

/// Web `PaintButton.svelte`: the `btn-paint` icon 8pt before the word, lifted 0.05em of the button's 14px because
/// the letters' centre sits above the line's middle; `offset` leaves the row's layout alone, like Web `top`. The icon
/// takes the button's word colour (white, or the paler white when disabled) and is hidden from VoiceOver.
struct InkuPaintLabel: View {
    let title: String
    @Environment(\.inkuTextScale) private var scale

    var body: some View {
        HStack(spacing: 8) {
            InkuIcon(name: .btnPaint).offset(y: -0.05 * 14 * scale)
            Text(title)
        }
    }
}

/// Web `has-icon` and the inline labels (`.condition-inline-label`, `.draw-label`, `.comp-grid dt`): the icon 5pt
/// before its word in the word's colour, or `dim` (Web `.dim`). Without an icon it is the word alone, so a shared row
/// keeps its look where the Web has no icon. The word stays the name; the icon is hidden from VoiceOver.
struct InkuIconLabel: View {
    let icon: InkuIconName?
    let title: String
    var dim = false

    var body: some View {
        if let icon {
            HStack(spacing: 5) { InkuIcon(name: icon, dim: dim); Text(title) }
        } else {
            Text(title)
        }
    }
}

/// Web `.canvas-icon-btn` (34px circle) and `.nav-circle` (38px): floating controls on the canvas.
struct InkuFloatingCircleButtonStyle: ButtonStyle {
    var diameter: CGFloat = 34
    var active = false
    var tint: Color? = nil
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.modifier(InkuFloatingCircleSurface(
            diameter: diameter, active: active, pressed: configuration.isPressed, tint: tint))
    }
}

struct InkuFloatingCircleSurface: ViewModifier {
    let diameter: CGFloat
    var active = false
    var pressed = false
    var tint: Color? = nil
    @Environment(\.isEnabled) private var isEnabled

    func body(content: Content) -> some View {
        content
            .inkuFont(diameter > 34 ? 20 : 15)
            .foregroundStyle(isEnabled ? (tint ?? Color.primary) : Color.secondary.opacity(0.7))
            .frame(width: diameter, height: diameter)
            .background(Circle().fill(pressed || active ? InkuColor.panel : InkuColor.floating))
            .overlay(Circle().stroke(active ? Color.accentColor.opacity(0.45) : InkuColor.border2))
            .shadow(color: .black.opacity(0.1), radius: 3, y: 1)
            .opacity(isEnabled ? 1 : 0.8)
            .contentShape(Circle())
    }
}

/// Web `.nav-latest`: 24px pill, 11px, min width 42.
struct InkuFloatingPillButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .inkuFont(11)
            .lineLimit(1)
            .padding(.horizontal, 8)
            .frame(minWidth: 42, minHeight: 24)
            .foregroundStyle(isEnabled ? Color.primary : Color.secondary.opacity(0.7))
            .background(Capsule().fill(configuration.isPressed ? InkuColor.panel : InkuColor.floating))
            .overlay(Capsule().stroke(InkuColor.border2))
            .shadow(color: .black.opacity(0.1), radius: 3, y: 1)
            .contentShape(Capsule())
            .inkuPhoneTarget()
    }
}

// MARK: - Tabs

/// Web InputPanel `.panel-tab`: equal halves, 12px, min height 38, selected with a 2px accent underline. The tab's
/// icon (Web `TAB_ICON`) stands 6pt before its word, `dim` unless the tab is selected or running.
struct InkuPanelTab: View {
    let title: String
    let selected: Bool
    var running = false
    var progress = ""
    var icon: InkuIconName? = nil
    let action: () -> Void
    @Environment(\.inkuTooltipsCovered) private var covered
    @State private var start = Date()

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                if let icon { InkuIcon(name: icon, dim: !selected && !running) }
                Text(title).lineLimit(1)
                if !progress.isEmpty {
                    Text(progress).inkuFont(11).monospacedDigit().foregroundStyle(.secondary).lineLimit(1)
                }
                if running {
                    // The running marks move 30 frames a second, and stop while covered or with drawing motion off
                    // (step 1c, A7: a bare `.animation` timeline drew every refresh, covered or not).
                    DrawingMotionTimeline(schedule: .periodic(from: start, by: 1.0 / 30.0), paused: covered) { date in
                        let phase = date?.timeIntervalSinceReferenceDate ?? 0
                        let pulse = (1 + cos(phase * 2 * .pi)) / 2
                        Circle().fill(Color.accentColor).frame(width: 6, height: 6)
                            .scaleEffect(0.7 + 0.3 * pulse)
                            .opacity(0.4 + 0.6 * pulse)
                            .shadow(color: Color.accentColor.opacity(0.35), radius: 3)
                    }.frame(width: 6, height: 6)
                }
            }
            .inkuFont(12)
            .foregroundStyle(selected || running ? Color.primary : Color.secondary)
            .frame(maxWidth: .infinity, minHeight: 38).inkuPhoneTarget()
            .background(running ? Color.accentColor.opacity(0.08) : Color.clear)
            .overlay(alignment: .bottom) {
                if running {
                    DrawingMotionTimeline(schedule: .periodic(from: start, by: 1.0 / 30.0), paused: covered) { date in
                        GeometryReader { geometry in
                            // Still, the light rests at the middle of the tab.
                            let phase = date.map { $0.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.1) / 1.1 } ?? 0.5
                            LinearGradient(colors: [.clear, .accentColor, .clear], startPoint: .leading, endPoint: .trailing)
                                .frame(width: geometry.size.width * 1.8)
                                .offset(x: geometry.size.width * (1 - 2.8 * phase))
                        }.clipped()
                    }.frame(height: 2).padding(.horizontal, 12)
                } else if selected {
                    Rectangle().fill(Color.accentColor).frame(height: 2)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// Web CanvasPanel `.rtab`: 13px text tab, padding 9×16, selected with a 2px underline and weight 500.
struct InkuTextTab: View {
    let title: String
    let selected: Bool
    var compact = false
    let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button(action: action) {
            Text(title)
                .inkuFont(13, weight: selected ? .medium : .regular)
                .lineLimit(1)
                .foregroundStyle(selected ? Color.primary : Color.secondary)
                .padding(.horizontal, compact ? 12 : 16).padding(.vertical, 9)
                .overlay(alignment: .bottom) {
                    Rectangle().fill(selected ? Color.primary : Color.clear).frame(height: 2)
                }
                .opacity(isEnabled ? 1 : 0.35)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The input panel's 描き方 switch (Web DrawConditions `.route-segments`): buttons 2pt apart in a framed track,
/// padding 2, the window background, radius 7 and the `border2` line. The library's three switches share it
/// (Web `.library-segments`, Build 1583).
struct InkuSegmentTrack<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        HStack(spacing: 2) { content }
            .padding(2).background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 7))
            .overlay(RoundedRectangle(cornerRadius: 7).stroke(InkuColor.border2))
    }
}

/// One button of an `InkuSegmentTrack`: 12pt in the primary colour, radius 5; the chosen one is filled with `bg2`
/// (the accent with white text on iPhone) and semibold. `fillsWidth` shares the track's width out evenly, as the
/// 描き方 switch does in its grid cell; otherwise the button fits its word with 8pt either side (Web `padding: 0 8px`).
/// With an `icon` (the library's switches, Web Build 1584 `<InkuIcon>` in `.library-segments button`), the icon
/// sits 5pt before the word in the word's colour; only the word turns semibold. The 描き方 switch passes its route's
/// icon (Web DrawConditions `ROUTE_ICON`).
struct InkuSegmentButton: View {
    let title: String
    let selected: Bool
    var fillsWidth = true
    var icon: InkuIconName? = nil
    let action: () -> Void
    @Environment(\.inkuPhoneLayout) private var phone

    var body: some View {
        let fill: Color = selected ? (phone ? .accentColor : InkuColor.bg2) : .clear
        Button(action: action) {
            label
                .foregroundStyle(phone && selected ? Color.white : Color.primary)
                .modifier(InkuSegmentWidth(fillsWidth: fillsWidth)).inkuPhoneMinimumHeight(26)
                .background(fill, in: RoundedRectangle(cornerRadius: 5))
                .modifier(InkuSegmentHitArea(whole: !fillsWidth))
                .inkuPhoneTarget()
        }.buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }

    /// The word alone where no icon is given.
    @ViewBuilder private var label: some View {
        let word = Text(title).inkuFont(12, weight: selected ? .semibold : .regular)
        if let icon {
            HStack(spacing: 5) { InkuIcon(name: icon); word }
        } else {
            word
        }
    }
}

private struct InkuSegmentWidth: ViewModifier {
    let fillsWidth: Bool

    @ViewBuilder func body(content: Content) -> some View {
        if fillsWidth {
            content.frame(maxWidth: .infinity)
        } else {
            content.lineLimit(1).fixedSize().padding(.horizontal, 8)
        }
    }
}

/// A fitted button answers a press anywhere in its 26pt face, chosen or not, as the library's old tabs did.
private struct InkuSegmentHitArea: ViewModifier {
    let whole: Bool

    @ViewBuilder func body(content: Content) -> some View {
        if whole { content.contentShape(RoundedRectangle(cornerRadius: 5)) } else { content }
    }
}

/// Web connected small buttons: 12px, padding 4×10, one border; the selected one takes the panel and weight 500.
struct InkuSegmentedButtons<Value: Hashable>: View {
    let options: [(Value, String)]
    @Binding var selection: Value
    /// One bubble per choice, as Web SketchSelect's `title` on each segment.
    var tooltips: [String] = []
    /// Web `has-icon` segments (the lineage's 縦・横): an icon 5pt before each word, in the word's colour. None by default.
    var icons: [InkuIconName] = []

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(options.enumerated()), id: \.offset) { index, option in
                Button { selection = option.0 } label: {
                    InkuIconLabel(icon: icons.indices.contains(index) ? icons[index] : nil, title: option.1)
                        .inkuFont(12, weight: selection == option.0 ? .medium : .regular)
                        .lineLimit(1)
                        .foregroundStyle(selection == option.0 ? Color.primary : Color.secondary)
                        .padding(.horizontal, 10).padding(.vertical, 4)
                        .background(selection == option.0 ? InkuColor.panel : Color.clear)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(selection == option.0 ? .isSelected : [])
                .inkuTooltip(tooltips.indices.contains(index) ? tooltips[index] : "")
                if index < options.count - 1 { Rectangle().fill(InkuColor.border2).frame(width: 1) }
            }
        }
        .fixedSize()
        .background(InkuColor.bg2)
        .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 4, style: .continuous).stroke(InkuColor.border2))
    }
}
