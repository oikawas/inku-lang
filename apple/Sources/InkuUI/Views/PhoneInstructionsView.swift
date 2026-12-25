import InkuHost
import InkuPersistence
import SwiftUI

/// A work's instructions over the whole iPhone screen, to read: the section titles large, the numbers faint, the
/// saijiki words coloured, each opening its explanation. `section` is a title (`InstructionSections.Phrase.section`)
/// to open at; without one, or when the instructions have no such title, the text opens at its head.
@MainActor
struct PhoneInstructionsView: View {
    let model: AppModel
    let work: SavedWork
    var section: String? = nil
    /// Opens the saijiki as the caller's page; without it, it opens over this one.
    var onSaijiki: (() -> Void)? = nil
    let onClose: () -> Void
    @State private var content = PhoneInstructionText()
    @State private var word: PhoneSaijikiWord?
    @State private var saijikiShown = false
    @State private var markedSection: Int?
    @State private var openedAtSection = false
    private var display: DisplaySettings { model.display }

    private struct Source: Equatable {
        let ddl: String
        let section: String?
        let saijiki: Int
    }

    var body: some View {
        VStack(spacing: 0) {
            PhoneReadingBar(title: display.localized("指示書"), display: display, onClose: onClose) {
                Button { if let onSaijiki { onSaijiki() } else { saijikiShown = true } } label: { Image(systemName: "book").inkuPhoneTarget() }
                    .accessibilityLabel(display.localized("歳時記を開く"))
            }
            ScrollViewReader { reader in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(content.rows) { row in
                            PhoneInstructionRow(row: row).equatable()
                                .background(row.section == markedSection ? Color.primary.opacity(0.1) : .clear)
                        }
                    }.padding(.top, 14).padding(.bottom, 80)
                }
                .environment(\.openURL, OpenURLAction { url in
                    word = content.word(for: url)
                    return .handled
                })
                .task(id: Source(ddl: work.ddl ?? "", section: section, saijiki: model.saijikiRevision)) { await read(reader) }
            }
        }
        .phoneReadingPage(display)
        .sheet(item: $word) { SaijikiView(model: model, phoneWord: $0) }
        .inkuPhoneCover(isPresented: $saijikiShown) { SaijikiView(model: model, onPhoneClose: { saijikiShown = false }) }
    }

    private func read(_ reader: ScrollViewProxy) async {
        let ddl = work.ddl ?? ""
        let table = SaijikiWordTable(saijiki: model.saijiki)
        content = PhoneInstructionText(ddl: ddl, highlighter: model.ddlHighlighter, table: table)
        // Back from a page over this one, the text stays where it was read.
        if !openedAtSection, let heading = content.heading(section) {
            openedAtSection = true
            markedSection = heading.section
            // The rows above a far heading are only measured on the way there, so the second jump lands on it.
            for _ in 0..<2 {
                await Task.yield()
                reader.scrollTo(heading.id, anchor: .top)
                try? await Task.sleep(for: .milliseconds(50))
            }
        }
        let calls = await model.pluginCalls(source: ddl, workID: work.id)
        guard !Task.isCancelled else { return }
        if !calls.isEmpty {
            let known = Set(model.pluginWords.map(\.id))
            let plugins = calls.reduce(into: [NSRange: String]()) { result, call in
                if call.status == "resolved", let id = call.qualifiedName, known.contains(id) { result[call.range] = id }
            }
            content = PhoneInstructionText(ddl: ddl, highlighter: model.ddlHighlighter.withCalls(calls), table: table, plugins: plugins)
        }
        guard markedSection != nil else { return }
        try? await Task.sleep(for: .milliseconds(900))
        guard !Task.isCancelled else { return }
        withAnimation(.easeOut(duration: 0.6)) { markedSection = nil }
    }
}

/// One line. It wraps to as many lines as the text size needs; nothing here has a fixed height.
private struct PhoneInstructionRow: View, Equatable {
    let row: PhoneInstructionText.Row
    @Environment(\.inkuTextScale) private var textScale
    @Environment(\.accessibilityDifferentiateWithoutColor) private var underlinesWords
    nonisolated static func == (a: Self, b: Self) -> Bool { a.row.id == b.row.id && a.row.text == b.row.text }

    var body: some View {
        Group {
            if row.title != nil {
                Text(row.text).inkuFont(18, weight: .semibold, design: .serif).lineSpacing(5 * textScale)
                    .padding(.bottom, 18).accessibilityAddTraits(.isHeader)
            } else {
                Text(sentence).inkuFont(InkuTypography.phoneReadingBody).lineSpacing(9 * textScale).padding(.bottom, 23)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.top, row.startsSection ? 20 : 0).padding(.horizontal, 24)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// Colour alone marks a word that opens; the system's "Differentiate Without Color" adds a line under it.
    private var sentence: AttributedString {
        guard underlinesWords else { return row.text }
        var text = row.text
        for run in row.text.runs where run.link != nil { text[run.range].underlineStyle = .single }
        return text
    }
}

/// The bar of a full-screen page to read: back, the page's name, and at most one button.
struct PhoneReadingBar<Trailing: View>: View {
    let title: String
    let display: DisplaySettings
    let onClose: () -> Void
    @ViewBuilder var trailing: Trailing

    var body: some View {
        HStack(spacing: 0) {
            Button(action: onClose) { Image(systemName: "chevron.left").inkuPhoneTarget() }
                .accessibilityLabel(display.localized("戻る"))
            Text(title).inkuFont(14, weight: .semibold).multilineTextAlignment(.center)
                .frame(maxWidth: .infinity).accessibilityAddTraits(.isHeader)
            // A stack of its own: a frame put on an empty view takes no room, and the name would leave the middle.
            ZStack { trailing }.frame(minWidth: 44, minHeight: 44)
        }.buttonStyle(.plain).padding(.horizontal, 8)
    }
}

extension View {
    /// The iPhone's text size and layout for a page of its own, whatever presents it.
    func phoneReadingPage(_ display: DisplaySettings) -> some View {
        frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .navigationBarBackButtonHidden(true)
            .inkuHidesNavigationBar()
            .inkuPhoneFrontText(true, textScale: display.preferences.textScale)
            .environment(\.inkuPhoneLayout, true)
            .environment(display)
    }
}
