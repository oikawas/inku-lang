import InkuHost
import InkuPersistence
import SwiftUI
#if os(macOS)
import AppKit
#endif

/// Web `RefinementCompositionFormView.svelte`: the target picture, the switch notice, the seven forms (name and
/// description, the work's own marked "current"), "one option" and "four options", the run's progress and lanes, and
/// the candidate grid with save and discard. The grid and saving are the model comparison's (`RefinementOptionsGrid`,
/// `saveComparisonCandidate`); no comparison logic is copied (SPEC.ja.md 663).
@MainActor
public struct CompositionFormView: View {
    @Bindable var model: AppModel
    @State var form: CompositionFormModel
    @State private var showModelPicker = false
    @State private var choiceContentHeight: CGFloat = 322
    @State private var namingProviders: [ProviderSettings] = []
    @State private var revealOptions = 0
    @FocusState private var thesisFocused: Bool
    @State private var closedByButton = false
    @Environment(\.dismiss) private var dismiss
    @Environment(\.inkuWindowSize) private var windowSize
    @Environment(\.inkuPhoneLayout) private var phone
    private let onCommitted: (SavedWork) -> Void
    /// Set when the dialog sits over the window instead of in a sheet (iPad), where `dismiss` does nothing.
    private let onClose: (@MainActor () -> Void)?

    public init(model: AppModel, work: SavedWork? = nil, onCommitted: @escaping (SavedWork) -> Void = { _ in },
                onClose: (@MainActor () -> Void)? = nil) {
        self.model = model
        self.onCommitted = onCommitted
        self.onClose = onClose
        _form = State(initialValue: CompositionFormModel(work: work))
    }

    public var body: some View {
        Group {
            if let work = form.original {
                RefinementDialog(model: model, title: model.display.webCopy("workActionComposition", "構図と法則を変える"), work: work,
                    closeDisabled: form.running || form.hasUnsaved || model.isBusy, onClose: { closeWithButton() },
                    targetTitle: model.display.webCopy("refineTargetTitle", "推敲対象"), columnWidth: 388,
                    bottomControls: AnyView(controlsFooter), revealOptions: revealOptions) {
                    controls
                } options: {
                    RefinementOptionsGrid(model: model, options: form.candidates.map {
                        RefinementOption(id: $0.id, work: $0.work, label: $0.label, selected: $0.selected, saved: $0.savedWork != nil,
                            observation: $0.prepared)
                    }, previewID: form.previewID, maxColumns: 4, busy: form.running || model.isBusy,
                        placeholder: model.display.webCopy("refineCandidatePlaceholder", "左で選んで、案を作ると、ここに並びます。"),
                        errors: form.failures + [form.errorText].compactMap { $0 }, status: form.status,
                        compactPlaceholder: true,
                        targetWork: work, targetComposition: form.currentComposition, namesComposition: true, pairsOnPhone: true,
                        onPreview: { form.preview($0) }, onSelect: { form.selectCandidate($0, selected: $1) },
                        onDiscard: { closeWithButton() },
                        onSave: { Task {
                            if await form.saveSelected(app: model) {
                                if let latest = form.candidates.compactMap(\.savedWork).last { onCommitted(latest) }
                                closeWithButton()
                            }
                        } })
                }
            } else {
                VStack {
                    if let error = form.errorText { Text(model.display.message(error)).foregroundStyle(.red) }
                    else { ProgressView() }
                    Button(model.display.localized("閉じる")) { closeWithButton() }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .task { await form.initialize(app: model) }
        .task(id: model.providerSettingsRevision) { namingProviders = (await model.hostSettings()).providers }
        .sheet(isPresented: $showModelPicker) {
            BatchModelPickerView(model: model, initialReference: form.modelReference,
                onSelection: { form.modelReference = $0 })
                .environment(\.inkuWindowSize, windowSize).inkuDialogFrame(.modelSelection)
        }
        .interactiveDismissDisabled(form.running || form.hasUnsaved || model.isBusy)
        .onDisappear { if !closedByButton { Task { await form.stop(app: model); form.discardCandidates() } } }
    }

    /// The buttons tidy before the dialog goes away, so nothing changes while it leaves; a swipe still tidies in
    /// `onDisappear`. On iPad the dialog sits over the window (`ContentView.overlaidDialog`) and closes by `onClose`.
    private func closeWithButton() {
        form.discardCandidates()
        closedByButton = true
        if let onClose { onClose() } else { dismiss() }
    }

    private var controls: some View {
        @Bindable var form = form
        let language = model.display.preferences.language
        let isThesis = form.change == .authorThesis || form.change == .proposedTheses
        return VStack(alignment: .leading, spacing: 12) {
            if form.switchesComposition {
                Text(model.display.webCopy("compositionFormSwitchNotice", "言葉で描く＋構図ありに切り替えて描きます")).inkuFont(12)
            }
            if form.sourceIsLocked {
                Text(model.display.tooltip("編集した指示書で確定した作品です。記述を読み直す操作は使えません。", serverKey: "descriptionLockedReason"))
                    .inkuFont(12).foregroundStyle(.secondary)
            }
            Text(model.display.webCopy("compositionWhatToChange", "何を変えるか")).inkuFont(12, weight: .semibold)
            HStack(spacing: 0) {
                choiceButton(model.display.webCopy("compositionFormTerm", "画の型"), selected: form.change == .form) { form.change = .form }
                choiceButton(model.display.webCopy("compositionMainLawTerm", "主の法則"), selected: form.change == .mainLaw) { form.change = .mainLaw }
                choiceButton(model.display.webCopy("compositionThesisLabel", "命題"), selected: isThesis) { if !isThesis { form.change = .authorThesis } }
            }.padding(2).background(InkuColor.bg, in: RoundedRectangle(cornerRadius: 6))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(InkuColor.border2)).disabled(form.running || model.isBusy)
            // The column slides as one; on iPhone the list has a box of its own.
            if phone {
                ScrollView {
                    choices.background {
                        GeometryReader { geometry in
                            Color.clear
                                .onAppear { choiceContentHeight = geometry.size.height }
                                .onChange(of: geometry.size.height) { _, height in choiceContentHeight = height }
                        }
                    }
                }.frame(height: min(322, max(0, choiceContentHeight)))
                if form.change == .mainLaw { lawSentence }
            } else {
                choices
            }
        }
    }

    private var choices: some View {
        let language = model.display.preferences.language
        let groups = Dictionary(grouping: CompositionNames.mainLawIDs) { CompositionNames.lawFamily($0, language: language) }
        let families = CompositionNames.mainLawIDs.reduce(into: [String]()) { result, law in
            let family = CompositionNames.lawFamily(law, language: language)
            if !result.contains(family) { result.append(family) }
        }
        return VStack(alignment: .leading, spacing: 7) {
            if form.change == .form {
                ForEach(Array(CompositionForm.all.enumerated()), id: \.element) { index, id in formOption(id, index: index) }
            } else if form.change == .mainLaw {
                ForEach(families, id: \.self) { family in
                    HStack(alignment: .top, spacing: 6) {
                        Text(family).inkuFont(11).foregroundStyle(.secondary).frame(width: 54, alignment: .leading)
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 4), count: 4), spacing: 4) {
                            ForEach(groups[family] ?? [], id: \.self) { law in lawOption(law) }
                        }
                    }
                }
            } else {
                thesisChoice(.authorThesis, title: "compositionThesisWrite", fallback: "自分で命題を書く", note: "compositionThesisWriteNote")
                #if os(macOS)
                CompositionThesisEditor(text: Binding(get: { form.authorThesis }, set: { form.authorThesis = $0 }),
                    isEditable: !form.running && !model.isBusy, textScale: model.display.preferences.textScale,
                    accessibilityLabel: model.display.webCopy("compositionThesisWrite", "自分で命題を書く"),
                    onFocus: { form.change = .authorThesis })
                    .frame(height: 72).overlay(Rectangle().stroke(InkuColor.border2).allowsHitTesting(false))
                #else
                TextEditor(text: Binding(get: { form.authorThesis }, set: { text in
                    form.authorThesis = ThesisInput.limited(text)
                })).scrollIndicators(form.authorThesis.isEmpty ? .hidden : .automatic)
                .focused($thesisFocused).onChange(of: thesisFocused) { _, focused in
                    if focused { form.change = .authorThesis }
                }.inkuPhoneMinimumHeight(72).overlay(Rectangle().stroke(InkuColor.border2))
                    .disabled(form.running || model.isBusy)
                #endif
                thesisChoice(.proposedTheses, title: "compositionThesisPropose", fallback: "AI に別の命題を出させる", note: "compositionThesisProposeNote")
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
    }

    private var lawSentence: some View {
        HStack(spacing: 0) {
            Rectangle().fill(Color.accentColor).frame(width: 2)
            Text(CompositionNames.lawSummary(form.selectedMainLaw, language: model.display.preferences.language)).inkuFont(12).foregroundStyle(.secondary).padding(.horizontal, 10).padding(.vertical, 8).frame(maxWidth: .infinity, alignment: .leading)
        }.fixedSize(horizontal: false, vertical: true)
    }

    var controlsFooter: some View {
        let isThesis = form.change == .authorThesis || form.change == .proposedTheses
        let writtenThesis = form.authorThesis.trimmingCharacters(in: .whitespacesAndNewlines)
        let oneAllowed = !isThesis || (form.change == .authorThesis && !writtenThesis.isEmpty && writtenThesis.unicodeScalars.count <= 400)
        let fourAllowed = !isThesis || form.change == .proposedTheses
        let unavailable = !form.canGenerate || model.isBusy || !model.refinementModelAvailable(form.modelReference)
        let naming = ModelNaming(providers: namingProviders, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language)
        // One and four on a row of the same width; iPhone keeps them one under the other.
        let counts = phone ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
        return VStack(alignment: .leading, spacing: 8) {
            if !phone, form.change == .mainLaw { lawSentence }
            let keeps = isThesis ? "compositionThesisKeeps" : form.change == .mainLaw ? "compositionMainLawKeeps" : "compositionFormKeeps"
            let redecides = isThesis ? "compositionThesisRedecides" : form.change == .mainLaw ? "compositionMainLawRedecides" : "compositionFormRedecides"
            let keptText = form.change == .mainLaw ? form.currentForm.map {
                model.display.webCopyFormat(keeps, "記述・読み・記述が名指す物・画の型（%@）", CompositionNames.formName($0, language: model.display.preferences.language))
            } ?? model.display.label("記述・読み・記述が名指す物", "The description, the reading and the things the description names") : model.display.webCopy(keeps, "記述・読み・記述が名指す物")
            let redoneText = form.change == .mainLaw ? (form.currentForm == nil
                ? model.display.label("命題・画の型・ほかの法則・物の描き方・配色", "The thesis, the form, the other laws, how the things are drawn and the colors")
                : (ServerTips.template(redecides, language: model.display.preferences.language, argumentCount: 0) ?? model.display.label("命題・ほかの法則・物の描き方・配色", "The thesis, the other laws, how the things are drawn and the colors")))
                : model.display.webCopy(redecides, "画の型・法則・配色")
            Grid(alignment: .leading, horizontalSpacing: 10, verticalSpacing: 4) {
                GridRow { Text(model.display.webCopy("compositionKeepsTerm", "変わらないもの")).foregroundStyle(.tertiary); Text(keptText) }
                GridRow { Text(model.display.webCopy("compositionRedecidesTerm", "決め直すもの")).foregroundStyle(.tertiary); Text(redoneText) }
            }.inkuFont(12).foregroundStyle(.secondary).padding(10).frame(maxWidth: .infinity, alignment: .leading)
                .background(InkuColor.bg2).overlay(RoundedRectangle(cornerRadius: 6).stroke(InkuColor.border))
            HStack(spacing: 8) {
                Text(model.display.webCopy("modelButton", "モデル")).inkuFont(11).foregroundStyle(.tertiary)
                Text(form.modelReference.isEmpty || !model.refinementModelAvailable(form.modelReference)
                     ? model.refinementModelName(form.modelReference) : naming.displayName(form.modelReference))
                    .inkuFont(14).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                    .inkuTooltip(model.display.tooltipValue(form.modelReference.isEmpty || !model.refinementModelAvailable(form.modelReference)
                                                              ? model.refinementModelName(form.modelReference) : naming.displayName(form.modelReference)))
                Button(model.display.webCopy("editButton", "変更")) { showModelPicker = true }
                    .buttonStyle(InkuGhostButtonStyle()).disabled(form.running || model.isBusy)
            }
            counts {
                Button {
                    generate(count: 1)
                } label: { InkuPaintLabel(title: model.display.webCopy("refineSingleButton", "1案を作る")).frame(maxWidth: .infinity) }
                    .buttonStyle(CompositionPaintButtonStyle(outline: fourAllowed && !phone)).disabled(unavailable || !oneAllowed)
                Button {
                    generate(count: 4)
                } label: { InkuPaintLabel(title: model.display.webCopy("variationGridDefault", "4案を作る")).frame(maxWidth: .infinity) }
                    .buttonStyle(CompositionPaintButtonStyle()).disabled(unavailable || !fourAllowed)
            }
            if form.running {
                RunStatusView(display: model.display, label: form.status, stopping: form.stopping,
                    onStop: { Task { await form.stop(app: model) } }, journalModel: model, journalActive: !form.saving) {
                    if !form.saving { ProviderProgressView(model: model, embedded: true) }
                }
                if !form.saving {
                    VariationLanesView(display: model.display, states: form.laneStates.map {
                        switch $0 { case .waiting: .waiting; case .running: .running; case .done: .done }
                    }, labels: form.laneLabels, named: false)
                }
            }
        }
    }

    private func generate(count: Int) {
        revealOptions += 1
        Task {
            let previousID = form.candidates.first?.id
            await form.generate(app: model, count: count)
            if let firstID = form.candidates.first?.id, firstID != previousID {
                revealOptions += 1
            }
        }
    }

    private func choiceButton(_ title: String, selected: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) { Text(title).inkuFont(12, weight: selected ? .semibold : .regular).frame(maxWidth: .infinity).padding(.vertical, 5).background(selected ? InkuColor.bg2 : .clear, in: RoundedRectangle(cornerRadius: 4)) }
            .buttonStyle(.plain)
            .accessibilityAddTraits(selected ? [.isSelected] : [])
    }

    private func thesisChoice(_ choice: CompositionFormModel.Change, title: String, fallback: String, note: String) -> some View {
        Button { form.change = choice } label: {
            HStack(alignment: .top, spacing: 6) {
                Image(systemName: form.change == choice ? "largecircle.fill.circle" : "circle")
                VStack(alignment: .leading) {
                    Text(model.display.webCopy(title, fallback)).inkuFont(12, weight: .semibold)
                    Text(model.display.webCopy(note, "")).inkuFont(11).foregroundStyle(.secondary)
                }
            }.padding(.horizontal, 8).padding(.vertical, 5).frame(maxWidth: .infinity, alignment: .leading)
                .background(form.change == choice ? Color.accentColor.opacity(0.13) : .clear, in: RoundedRectangle(cornerRadius: 6))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(form.change == choice ? Color.accentColor : .clear))
        }.buttonStyle(.plain).disabled(form.running || model.isBusy)
    }

    private func lawOption(_ law: String) -> some View {
        let selected = form.selectedMainLaw == law
        return Button { form.selectedMainLaw = law } label: {
            VStack(spacing: 3) {
                CompositionFigure(id: law).frame(width: 28, height: 28)
                Text(CompositionNames.lawName(law, language: model.display.preferences.language)).inkuFont(11).lineLimit(2)
            }.frame(maxWidth: .infinity, minHeight: 64)
                .background(selected ? Color.accentColor.opacity(0.13) : .clear, in: RoundedRectangle(cornerRadius: 5))
                .overlay(RoundedRectangle(cornerRadius: 5).stroke(selected ? Color.accentColor : InkuColor.border))
                .overlay(alignment: .topTrailing) { if law == form.currentMainLaw { Text(model.display.webCopy("compositionTargetNow", "今")).inkuFont(10).padding(3) } }
        }.buttonStyle(.plain).disabled(form.running || model.isBusy)
            .inkuTooltip(model.display.tooltipValue(CompositionNames.lawSummary(law, language: model.display.preferences.language)))
            .accessibilityAddTraits(selected ? [.isSelected] : [])
    }

    /// One radio row: the form's name (with "current" on the work's own form) over its description.
    private func formOption(_ id: String, index: Int) -> some View {
        let selected = form.selectedForm == id
        let name = model.display.webCopy("compositionFormNames.\(index)", id)
        let current = id == form.currentForm ? " (" + model.display.webCopy("compositionFormCurrent", "今の形") + ")" : ""
        return Button { form.selectedForm = id } label: {
            HStack(alignment: .top, spacing: 6) {
                Image(systemName: selected ? "largecircle.fill.circle" : "circle").foregroundStyle(selected ? Color.accentColor : .secondary)
                CompositionFigure(id: id).frame(width: 28, height: 28)
                VStack(alignment: .leading, spacing: 2) {
                    Text(name + current).inkuFont(12, weight: .semibold)
                    Text(model.display.webCopy("compositionFormDescriptions.\(index)", "")).inkuFont(12).foregroundStyle(.secondary)
                }
                Spacer(minLength: 0)
            }.padding(.horizontal, 8).padding(.vertical, 5).frame(maxWidth: .infinity, alignment: .leading)
                .background(selected ? Color.accentColor.opacity(0.13) : .clear, in: RoundedRectangle(cornerRadius: 6))
                .overlay(RoundedRectangle(cornerRadius: 6).stroke(selected ? Color.accentColor : .clear)).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(form.running || model.isBusy)
        .accessibilityAddTraits(selected ? [.isSelected] : [])
    }
}

#if os(macOS)
/// A native text area with an overlay scroller: no reserved gutter when its text fits.
private struct CompositionThesisEditor: NSViewRepresentable {
    @Binding var text: String
    let isEditable: Bool
    let textScale: Double
    let accessibilityLabel: String
    let onFocus: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        scroll.borderType = .noBorder
        scroll.scrollerStyle = .overlay
        scroll.autohidesScrollers = true
        scroll.hasVerticalScroller = true
        scroll.hasHorizontalScroller = false
        if let editor = scroll.documentView as? NSTextView {
            editor.isRichText = false
            editor.importsGraphics = false
            editor.allowsUndo = true
            editor.isHorizontallyResizable = false
            editor.textContainer?.widthTracksTextView = true
            editor.delegate = context.coordinator
        }
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let editor = scroll.documentView as? NSTextView else { return }
        context.coordinator.parent = self
        editor.isEditable = isEditable
        editor.font = .systemFont(ofSize: 13 * textScale)
        editor.setAccessibilityLabel(accessibilityLabel)
        if editor.string != text && !editor.hasMarkedText() { editor.string = text }
    }

    @MainActor final class Coordinator: NSObject, NSTextViewDelegate {
        var parent: CompositionThesisEditor?

        func textDidBeginEditing(_ notification: Notification) { parent?.onFocus() }

        func textDidChange(_ notification: Notification) {
            guard let editor = notification.object as? NSTextView, !editor.hasMarkedText(), let parent else { return }
            let limited = ThesisInput.limited(editor.string)
            if editor.string != limited {
                let location = min(editor.selectedRange().location, (limited as NSString).length)
                editor.string = limited
                editor.setSelectedRange(NSRange(location: location, length: 0))
            }
            parent.text = limited
        }
    }
}
#endif

private struct CompositionPaintButtonStyle: ButtonStyle {
    /// The frame alone: one option beside four, the usual choice.
    var outline = false
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.colorScheme) private var colorScheme

    func makeBody(configuration: Configuration) -> some View {
        let dark = colorScheme == .dark
        let background = isEnabled ? (dark ? Color(red: 111/255, green: 146/255, blue: 189/255) : Color(red: 26/255, green: 25/255, blue: 23/255))
            : (dark ? Color(red: 76/255, green: 82/255, blue: 88/255) : Color(red: 128/255, green: 122/255, blue: 112/255))
        let foreground = isEnabled ? (dark ? Color(red: 17/255, green: 21/255, blue: 26/255) : .white)
            : (dark ? Color(red: 210/255, green: 215/255, blue: 220/255) : Color(red: 247/255, green: 243/255, blue: 235/255))
        if outline {
            configuration.label.inkuFont(14, weight: .medium).padding(9)
                .foregroundStyle(Color.primary.opacity(isEnabled ? 1 : 0.45))
                .background(configuration.isPressed ? InkuColor.bg2 : InkuColor.panel, in: RoundedRectangle(cornerRadius: 5))
                .overlay(RoundedRectangle(cornerRadius: 5).stroke(InkuColor.border2)).contentShape(Rectangle())
        } else {
        configuration.label.inkuFont(14, weight: .medium).padding(9)
            .foregroundStyle(foreground).background(background.opacity(configuration.isPressed ? 0.8 : 1), in: RoundedRectangle(cornerRadius: 5))
        }
    }
}
