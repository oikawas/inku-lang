import InkuHost
import SwiftUI

/// The heights of what is pressed in the band and the list: a hand's own on the iPad (Web `pointer: coarse`).
private enum GrabControlSize {
    #if os(iOS)
    static let button: CGFloat = 40
    #else
    static let button: CGFloat = 30
    #endif
}

/// Under the picture while its things are moved (Web `GrabBand.svelte`): what it came to, what moves together, a way
/// without the picture, and to keep the picture or not.
@MainActor
struct GrabBandView: View {
    let session: GrabSession
    let display: DisplaySettings
    /// The band's width, for the list in it.
    let width: CGFloat
    /// The list stands beside the picture, not here.
    let listBeside: Bool
    /// Something is drawn: the moves stay, but cannot be kept yet.
    let locked: Bool
    let onQuit: () -> Void

    /// What there is to say; the hint is not one of it.
    static func said(_ session: GrabSession, display: DisplaySettings) -> String {
        if let notice = session.notice { return GrabCopy.text(notice, display: display) }
        if session.isKeeping { return display.webCopy("grabKeeping", "") }
        if session.slow { return display.webCopy("grabDrawing", "") }
        return session.result.map { GrabCopy.text($0, display: display) } ?? ""
    }

    private var showsScope: Bool {
        session.showsScope && (!session.listOpen || session.chosen?.id == session.held?.unit.id)
    }

    var body: some View {
        let said = Self.said(session, display: display)
        VStack(alignment: .leading, spacing: 8) {
            if session.listOpen && !listBeside { GrabListView(session: session, display: display, beside: false, stacked: width <= 440) }
            GrabBandLayout(showsScope: showsScope, scale: display.preferences.textScale) {
                Text(said.isEmpty && session.phase == .on && session.canMove ? display.webCopy("grabHint", "") : said)
                    .inkuFont(12, weight: session.notice == nil ? .regular : .semibold)
                    .foregroundStyle(session.notice == nil ? Color.secondary : Color.primary)
                    .lineLimit(2).fixedSize(horizontal: false, vertical: true)
                scope.opacity(showsScope ? 1 : 0).disabled(!showsScope).accessibilityHidden(!showsScope)
                buttons
            }
        }
        .padding(.horizontal, 16).padding(.vertical, 8)
        .frame(maxWidth: .infinity)
        .background(InkuColor.bg)
        .overlay(alignment: .top) { Rectangle().fill(InkuColor.border).frame(height: 1) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(display.webCopy("grabMoveThing", ""))
        .onChange(of: said) { _, said in
            if !said.isEmpty { AccessibilityNotification.Announcement(said).post() }
        }
    }

    private var scope: some View {
        InkuSegmentTrack {
            choice("grabWithOverlaps", together: true)
            choice("grabOnlyThis", together: false)
        }.fixedSize()
    }

    private func choice(_ key: String, together: Bool) -> some View {
        let selected = session.held?.together == together
        return Button { session.setTogether(together) } label: {
            // The chosen word is wider; its room is kept, so nothing moves with the choice.
            ZStack {
                Text(display.webCopy(key, "")).inkuFont(12, weight: .semibold).hidden()
                Text(display.webCopy(key, "")).inkuFont(12, weight: selected ? .semibold : .regular)
            }
            .lineLimit(1).padding(.horizontal, 8).frame(minHeight: GrabControlSize.button - 4)
            .background(selected ? InkuColor.bg2 : .clear, in: RoundedRectangle(cornerRadius: 5))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain).disabled(!session.ready)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var buttons: some View {
        WrappingHStack(spacing: 8) {
            if session.stalled { button("grabAgain") { session.again() } }
            // Its place is kept while the things are read, so the picture does not change its size after.
            if session.canMove || session.phase == .entering {
                button("grabChooseFromList") { session.showList(!session.listOpen) }
                    .disabled(!session.canMove || session.isKeeping)
                    .accessibilityAddTraits(session.listOpen ? .isSelected : [])
            }
            button("grabCancel", action: onQuit).disabled(session.isKeeping)
            button("grabKeep", prominent: true) { session.keep() }
                .disabled(!session.canKeep || locked)
                .inkuTooltip(locked && !session.isKeeping ? display.tooltipValue(GrabBlock.drawing.text(display)) : "")
        }
    }

    private func button(_ key: String, prominent: Bool = false, action: @escaping () -> Void) -> some View {
        // The style pads the word by 4 above and below.
        Button(action: action) { Text(display.webCopy(key, "")).frame(minHeight: GrabControlSize.button - 8) }
            .buttonStyle(InkuGhostButtonStyle(prominent: prominent))
    }
}

/// The words, the two choices and the buttons in one line where they fit, else the buttons under the others. Which it is
/// does not depend on the words, nor on whether the choices are shown: the picture keeps its size while a thing is moved.
struct GrabBandLayout: Layout {
    let showsScope: Bool
    let scale: CGFloat
    private let gap: CGFloat = 12

    private func arrange(_ width: CGFloat, _ subviews: Subviews) -> (frames: [CGRect], height: CGFloat) {
        let words = subviews[0], scope = subviews[1].sizeThatFits(.unspecified), buttons = subviews[2].sizeThatFits(.unspecified)
        // Two lines of words.
        let least = max(36 * scale, scope.height)
        func said(_ width: CGFloat, _ height: CGFloat) -> CGRect {
            let size = words.sizeThatFits(ProposedViewSize(width: max(0, width), height: nil))
            return CGRect(x: 0, y: (height - size.height) / 2, width: max(0, width), height: size.height)
        }
        let one = width - gap - buttons.width
        if one - gap - scope.width >= 200 * scale {
            let height = max(least, buttons.height)
            return ([said(showsScope ? one - gap - scope.width : one, height),
                     CGRect(x: one - scope.width, y: (height - scope.height) / 2, width: scope.width, height: scope.height),
                     CGRect(x: width - buttons.width, y: (height - buttons.height) / 2, width: buttons.width, height: buttons.height)], height)
        }
        let beside = width - gap - scope.width >= 90 * scale
        let words2 = said(showsScope && beside ? width - gap - scope.width : width, least)
        var y = least + 8
        var choices = CGRect(x: width - scope.width, y: (least - scope.height) / 2, width: scope.width, height: scope.height)
        if !beside { choices = CGRect(x: 0, y: y, width: scope.width, height: scope.height); y += scope.height + 8 }
        let wrapped = subviews[2].sizeThatFits(ProposedViewSize(width: width, height: nil))
        let room = min(width, wrapped.width)
        return ([words2, choices, CGRect(x: width - room, y: y, width: room, height: wrapped.height)], y + wrapped.height)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width.map { $0.isFinite ? $0 : 680 } ?? 680
        return CGSize(width: width, height: arrange(width, subviews).height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (view, frame) in zip(subviews, arrange(bounds.width, subviews).frames) {
            view.place(at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY), proposal: ProposedViewSize(frame.size))
        }
    }
}

/// The things of the picture and the nine places, to move one without the picture (Web `GrabList.svelte`). Beside the
/// picture where there is room; else low, in the band, with the things in one line.
@MainActor
struct GrabListView: View {
    let session: GrabSession
    let display: DisplaySettings
    let beside: Bool
    /// In a narrow band the places stand under the things.
    var stacked = false

    /// The three pads with their gaps, the padding and the line at the left.
    static let besideWidth: CGFloat = 242 + 2 * 14 + 1
    /// Beside a wide picture; also beside a narrower one in a low window, where the band would take the picture's height.
    static func standsBeside(_ panel: CGSize) -> Bool { panel.width > 760 || (panel.width > 520 && panel.height < 480) }

    private var chosen: GrabUnit? { session.units.first { $0.id == session.chosen?.id } }

    private static func name(_ unit: GrabUnit) -> String { unit.title.flatMap { $0.isEmpty ? nil : $0 } ?? unit.text }

    private func now(_ unit: GrabUnit) -> String? {
        GrabPlace.of(unit.alone.box).map { display.webCopyFormat("placeNow", "今: %@", $0.name(language: display.preferences.language)) }
    }

    var body: some View {
        if beside {
            VStack(alignment: .leading, spacing: 12) {
                VStack(alignment: .leading, spacing: 6) {
                    head("placeThingsHead")
                    ScrollView {
                        VStack(spacing: 0) { ForEach(session.units) { thing($0) } }
                    }
                }
                .frame(minHeight: 60)
                VStack(alignment: .leading, spacing: 6) {
                    head("placePlacesHead")
                    pads
                }
            }
            .padding(.horizontal, 14).padding(.vertical, 12)
            .frame(width: Self.besideWidth)
            .frame(maxHeight: .infinity, alignment: .top)
            .background(InkuColor.bg)
            .overlay(alignment: .leading) { Rectangle().fill(InkuColor.border).frame(width: 1) }
        } else {
            let layout = stacked ? AnyLayout(VStackLayout(alignment: .center, spacing: 8)) : AnyLayout(HStackLayout(alignment: .top, spacing: 12))
            layout {
                VStack(alignment: .leading, spacing: 4) {
                    head("placeThingsHead")
                    Picker(display.webCopy("placeThingsHead", ""), selection: Binding(
                        get: { chosen?.id }, set: { id in session.choose(session.units.first { $0.id == id }) })) {
                        ForEach(session.units) { Text(GrabCopy.cut(Self.name($0))).tag(Int?.some($0.id)) }
                    }
                    .labelsHidden().pickerStyle(.menu)
                    .frame(minHeight: GrabControlSize.button)
                    Text(chosen.flatMap(now) ?? " ").inkuFont(11).foregroundStyle(.secondary).lineLimit(1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                pads
            }
        }
    }

    private func head(_ key: String) -> some View { Text(display.webCopy(key, "")).inkuFont(12, weight: .semibold) }

    private func thing(_ unit: GrabUnit) -> some View {
        let on = unit.id == chosen?.id
        return Button { session.choose(unit) } label: {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Image(systemName: on ? "largecircle.fill.circle" : "circle").inkuFont(12)
                    .foregroundStyle(on ? Color.accentColor : Color.secondary)
                VStack(alignment: .leading, spacing: 1) {
                    Text(Self.name(unit)).inkuFont(12).lineLimit(1).truncationMode(.tail)
                    if let now = now(unit) { Text(now).inkuFont(11).foregroundStyle(.secondary).lineLimit(1) }
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8).padding(.vertical, 5)
            .frame(maxWidth: .infinity, minHeight: GrabControlSize.button)
            .background(on ? Color.accentColor.opacity(0.1) : .clear, in: RoundedRectangle(cornerRadius: 4))
            .overlay(RoundedRectangle(cornerRadius: 4).strokeBorder(on ? Color.accentColor : .clear))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain).accessibilityAddTraits(on ? .isSelected : [])
    }

    // MARK: The nine places

    private var pads: some View {
        HStack(alignment: .top, spacing: 16) {
            pad("placePadGolden", 84, [.goldenUL, .goldenUR, .goldenLL, .goldenLR], lines: [0.382, 0.618])
            pad("placePadThirds", 84, [.thirdTop, .thirdLeft, .thirdRight, .thirdBottom])
            pad("placePadCenter", 42, [.center]).padding(.top, 21)
        }.fixedSize()
    }

    private func pad(_ key: String, _ size: CGFloat, _ places: [GrabPlace], lines: [CGFloat] = []) -> some View {
        VStack(spacing: 6) {
            ZStack {
                RoundedRectangle(cornerRadius: 3).stroke(InkuColor.border2)
                Path { path in
                    for line in lines {
                        path.move(to: CGPoint(x: size * line, y: 0)); path.addLine(to: CGPoint(x: size * line, y: size))
                        path.move(to: CGPoint(x: 0, y: size * line)); path.addLine(to: CGPoint(x: size, y: size * line))
                    }
                }.stroke(InkuColor.border2)
                ForEach(places, id: \.self) { place($0, size) }
            }.frame(width: size, height: size)
            // In the band, as low as it can be: a place says itself which it is.
            if beside {
                Text(display.webCopy(key, "")).inkuFont(11).foregroundStyle(.secondary)
                    .multilineTextAlignment(.center).lineLimit(2).minimumScaleFactor(0.7).frame(width: size)
            }
        }
    }

    private func place(_ place: GrabPlace, _ size: CGFloat) -> some View {
        let target = place.target, now = chosen.flatMap { GrabPlace.of($0.alone.box) } == place
        let stuck = !now && chosen.map { session.reach($0, to: place) == .stuck } ?? false
        let face = RoundedRectangle(cornerRadius: target.x != nil && target.y != nil ? 9 : 3)
        let title = Self.title(place, chosen: chosen, session: session, display: display)
        return Button { if let chosen { session.place(chosen, at: place) } } label: {
            face.fill(now ? Color.secondary : InkuColor.bg)
                .overlay(face.strokeBorder(now ? Color.secondary : Color.primary.opacity(0.78), style: StrokeStyle(lineWidth: 1.5, dash: stuck ? [3, 2] : [])))
                .frame(width: target.x == nil ? size - 12 : target.y == nil ? 7 : 18, height: target.y == nil ? size - 12 : target.x == nil ? 7 : 18)
                .opacity(stuck ? 0.35 : 1)
                // A line is thin to press.
                .padding(target.x == nil ? .vertical : .horizontal, target.x == nil || target.y == nil ? 3 : 0)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(chosen == nil || !session.ready || stuck)
        .accessibilityLabel(title)
        .inkuTooltip(display.tooltipValue(title))
        .position(x: size * (target.x ?? 0.5), y: size * (target.y ?? 0.5))
    }

    /// The place's name, and what going there comes to.
    static func title(_ place: GrabPlace, chosen: GrabUnit?, session: GrabSession, display: DisplaySettings) -> String {
        let name = place.name(language: display.preferences.language)
        guard let chosen else { return name }
        if GrabPlace.of(chosen.alone.box) == place {
            let now = display.webCopy("compositionTargetNow", "今")
            return name + display.label("（\(now)）", " (\(now))")
        }
        switch session.reach(chosen, to: place) {
        case .stuck: return name + ": " + GrabCopy.text(.cannotPlace, display: display)
        case .short: return name + display.webCopy("placeClamped", "（画面の端で止まる）")
        case .ok: return name
        }
    }
}

extension View {
    /// Escape while things are moved, wherever the keyboard is but in a field, a menu or a window of its own.
    @ViewBuilder func grabEscape(isActive: Bool, _ action: @escaping () -> Void) -> some View {
        #if os(macOS)
        background { if isActive { MacGrabEscape(action: action) } }
        #else
        background {
            if isActive {
                Button("", action: action).keyboardShortcut(.escape, modifiers: [])
                    .frame(width: 0, height: 0).opacity(0).accessibilityHidden(true)
            }
        }
        #endif
    }
}
