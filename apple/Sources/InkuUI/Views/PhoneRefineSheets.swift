import InkuHost
import InkuPersistence
import SwiftUI

/// A refinement that asks a model, and the whole work it branches from.
struct PhoneRefineChoice: Identifiable {
    enum Kind { case composition, words, models }
    let id = UUID()
    let kind: Kind
    let work: SavedWork

    /// What a choice means, left out when it only says the name again.
    static func note(_ note: String, of name: String) -> String { note == name ? "" : note }
}

/// The iPhone's windows that only choose. Drawing closes them: the options wait as cards in the series and are saved
/// there (`PhoneSeriesRun`).
@MainActor
struct PhoneRefineSheet: View {
    let model: AppModel
    let choice: PhoneRefineChoice
    let series: String

    var body: some View {
        switch choice.kind {
        case .composition: PhoneCompositionSheet(model: model, series: series, work: choice.work)
        case .words: PhoneWordsSheet(model: model, series: series, work: choice.work)
        case .models: PhoneModelsSheet(model: model, series: series, work: choice.work)
        }
    }
}

/// The title and the cross above a window's choices, its buttons below them.
@MainActor
private struct PhoneRefineFrame<Choices: View, Buttons: View>: View {
    let model: AppModel
    let title: String
    let error: String?
    @ViewBuilder let choices: () -> Choices
    @ViewBuilder let buttons: () -> Buttons
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let error { Text(model.display.message(error)).inkuFont(14).foregroundStyle(.red) }
                    choices()
                }
                .frame(maxWidth: .infinity, alignment: .leading).padding(16)
            }
            .safeAreaInset(edge: .bottom) {
                HStack(spacing: 10) { buttons() }.padding(.horizontal, 16).padding(.vertical, 10).background(InkuColor.bg)
            }
            .navigationTitle(title)
            .inkuInlineNavigationTitle()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button { dismiss() } label: { Image(systemName: "xmark") }
                        .accessibilityLabel(model.display.localized("閉じる"))
                }
            }
        }
    }
}

@MainActor
private struct PhoneRefineButton: View {
    let title: String
    let enabled: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            InkuPaintLabel(title: title).frame(maxWidth: .infinity, minHeight: 44).contentShape(Rectangle())
        }
        .buttonStyle(.borderedProminent).disabled(!enabled)
    }
}

/// One of several choices: a mark, a figure or nothing, a name and what it means.
@MainActor
private struct PhoneChoiceRow: View {
    let selected: Bool
    var multiple = false
    var figure: String?
    let title: String
    var note = ""
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(alignment: .center, spacing: 10) {
                Image(systemName: selected ? (multiple ? "checkmark.square.fill" : "largecircle.fill.circle") : (multiple ? "square" : "circle"))
                    .foregroundStyle(selected ? Color.accentColor : .secondary)
                if let figure { CompositionFigure(id: figure).frame(width: 32, height: 32) }
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).inkuFont(14, weight: selected ? .semibold : .regular)
                    if !note.isEmpty { Text(note).inkuFont(12).foregroundStyle(.secondary) }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
            }
            .frame(minHeight: 44).contentShape(Rectangle())
        }
        .buttonStyle(.plain).accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// The model that draws it, with its picker.
@MainActor
private struct PhoneRefineModelRow: View {
    let model: AppModel
    @Binding var reference: String
    @State private var picking = false
    @Environment(\.inkuWindowSize) private var windowSize

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            DrawingConditionRow(display: model.display, label: model.display.webCopy("modelButton", "モデル"),
                value: model.refinementModelName(reference), help: "", showsPlan: reference.hasPrefix("chatgpt:")) { picking = true }
            if !model.refinementModelAvailable(reference) {
                Text(model.display.localized("描画モデルが未設定です。設定でAIサービスとモデルを選択してください。"))
                    .inkuFont(13).foregroundStyle(.secondary)
            }
        }
        .sheet(isPresented: $picking) {
            BatchModelPickerView(model: model, initialReference: reference, onSelection: { reference = $0 })
                .environment(\.inkuWindowSize, windowSize).inkuDialogFrame(.modelSelection)
        }
    }
}

// MARK: Composition

@MainActor
private struct PhoneCompositionSheet: View {
    let model: AppModel
    let series: String
    @State private var form: CompositionFormModel
    @Environment(\.dismiss) private var dismiss
    private var display: DisplaySettings { model.display }
    private var language: String { display.preferences.language }
    private var isThesis: Bool { form.change == .authorThesis || form.change == .proposedTheses }

    init(model: AppModel, series: String, work: SavedWork) {
        self.model = model; self.series = series
        _form = State(initialValue: CompositionFormModel(work: work))
    }

    var body: some View {
        @Bindable var form = form
        PhoneRefineFrame(model: model, title: display.label("構図を変える", "Change the composition"), error: form.errorText) {
            if form.switchesComposition {
                Text(display.webCopy("compositionFormSwitchNotice", "言葉で描く＋構図ありに切り替えて描きます")).inkuFont(13).foregroundStyle(.secondary)
            }
            Picker(display.webCopy("compositionWhatToChange", "何を変えるか"), selection: Binding(
                get: { isThesis ? .authorThesis : form.change },
                set: { if $0 != .authorThesis || !isThesis { form.change = $0 } })) {
                Text(display.webCopy("compositionFormTerm", "画の型")).tag(CompositionFormModel.Change.form)
                Text(display.webCopy("compositionMainLawTerm", "主の法則")).tag(CompositionFormModel.Change.mainLaw)
                Text(display.webCopy("compositionThesisLabel", "命題")).tag(CompositionFormModel.Change.authorThesis)
            }
            .pickerStyle(.segmented)
            PhoneRefineModelRow(model: model, reference: $form.modelReference)
            VStack(alignment: .leading, spacing: 6) {
                switch form.change {
                case .form: forms
                case .mainLaw: laws
                case .authorThesis, .proposedTheses: theses
                }
            }
        } buttons: {
            drawButton(1, display.label("1 枚描く", "Draw one"))
            drawButton(4, display.label("4 枚描く", "Draw four"))
        }
        .task {
            await form.initialize(app: model)
            form.modelReference = model.drawDefaults["describe"]?.models.stage1 ?? ""
        }
    }

    private var forms: some View {
        ForEach(Array(CompositionForm.all.enumerated()), id: \.element) { index, id in
            PhoneChoiceRow(selected: form.selectedForm == id, figure: id,
                title: display.webCopy("compositionFormNames.\(index)", id)
                    + (id == form.currentForm ? " (" + display.webCopy("compositionFormCurrent", "今の形") + ")" : ""),
                note: PhoneRefineChoice.note(display.webCopy("compositionFormDescriptions.\(index)", ""),
                                             of: display.webCopy("compositionFormNames.\(index)", id))) { form.selectedForm = id }
        }
    }

    private var laws: some View {
        ForEach(CompositionNames.mainLawIDs, id: \.self) { law in
            PhoneChoiceRow(selected: form.selectedMainLaw == law, figure: law,
                title: CompositionNames.lawName(law, language: language)
                    + (law == form.currentMainLaw ? " (" + display.webCopy("compositionTargetNow", "今") + ")" : ""),
                note: CompositionNames.lawSummary(law, language: language)) { form.selectedMainLaw = law }
        }
    }

    @ViewBuilder private var theses: some View {
        PhoneChoiceRow(selected: form.change == .authorThesis, title: display.webCopy("compositionThesisWrite", "自分で命題を書く"),
                       note: display.webCopy("compositionThesisWriteNote", "")) { form.change = .authorThesis }
        if form.change == .authorThesis {
            TextEditor(text: Binding(get: { form.authorThesis }, set: { form.authorThesis = ThesisInput.limited($0) }))
                .inkuFont(16).frame(minHeight: 96).scrollContentBackground(.hidden).padding(6)
                .background(InkuColor.panel, in: RoundedRectangle(cornerRadius: 8))
                .accessibilityLabel(display.webCopy("compositionThesisWrite", "自分で命題を書く"))
        }
        PhoneChoiceRow(selected: form.change == .proposedTheses, title: display.webCopy("compositionThesisPropose", "AI に別の命題を出させる"),
                       note: display.webCopy("compositionThesisProposeNote", "")) { form.change = .proposedTheses }
    }

    private func drawButton(_ count: Int, _ title: String) -> some View {
        PhoneRefineButton(title: title, enabled: form.canGenerate && form.allows(count) && !model.phoneProgressIsActive
                          && model.refinementModelAvailable(form.modelReference)) {
            Task { await model.phoneSeriesRun.start(composition: form, count: count, series: series, app: model) }
            dismiss()
        }
    }
}

// MARK: Words

@MainActor
private struct PhoneWordsSheet: View {
    let model: AppModel
    let series: String
    @State private var edit: WorkEditModel
    @FocusState private var focused: Bool
    @Environment(\.dismiss) private var dismiss

    init(model: AppModel, series: String, work: SavedWork) {
        self.model = model; self.series = series
        _edit = State(initialValue: WorkEditModel(work: work, mode: .description))
    }

    var body: some View {
        @Bindable var edit = edit
        PhoneRefineFrame(model: model, title: model.display.label("言葉を変える", "Change the words"), error: edit.errorText) {
            TextEditor(text: $edit.draftText)
                .font(.system(size: 20 * model.display.preferences.textScale))
                .frame(minHeight: 200).scrollContentBackground(.hidden).padding(6)
                .background(InkuColor.panel, in: RoundedRectangle(cornerRadius: 8))
                .focused($focused).accessibilityLabel(model.display.localized("記述"))
            DescriptionMeterView(model: model, text: edit.draftText)
            PhoneRefineModelRow(model: model, reference: $edit.modelReference)
        } buttons: {
            PhoneRefineButton(title: model.display.label("描く", "Draw"), enabled: edit.canDraw && !model.phoneProgressIsActive
                              && !model.phoneNeedsReview && model.refinementModelAvailable(edit.modelReference)) {
                Task { await model.phoneSeriesRun.start(words: edit, series: series, app: model) }
                dismiss()
            }
        }
        .task {
            await edit.initialize(app: model)
            edit.modelReference = model.drawDefaults["describe"]?.models.stage1 ?? ""
        }
        .onAppear { focused = true }
    }
}

// MARK: Models

@MainActor
private struct PhoneModelsSheet: View {
    let model: AppModel
    let series: String
    @State private var comparison: ComparisonModel
    /// The connections that can draw now; nil until the keys are read.
    @State private var providers: [ProviderSettings]?
    @Environment(\.dismiss) private var dismiss
    private var display: DisplaySettings { model.display }

    init(model: AppModel, series: String, work: SavedWork) {
        self.model = model; self.series = series
        _comparison = State(initialValue: ComparisonModel(work: work, kind: .model))
    }

    var body: some View {
        PhoneRefineFrame(model: model, title: display.label("モデルを変える", "Change the model"), error: comparison.errorText) {
            if comparison.contextAvailable && providers?.isEmpty == true {
                Text(display.localized("選べるモデルがありません。設定 → モデル設定 で使用するモデルを選択してください。"))
                    .inkuFont(14).foregroundStyle(.secondary)
            }
            ForEach(providers ?? []) { provider in
                VStack(alignment: .leading, spacing: 4) {
                    Text(display.providerName(provider)).inkuFont(12).foregroundStyle(.secondary)
                    ForEach(SettingsModel.batchModels(for: provider, facts: model.routingFacts)) { entry in row(entry, provider: provider) }
                }
            }
        } buttons: {
            let count = comparison.modelReferences.count
            PhoneRefineButton(title: display.label("\(count) 枚描く", "Draw \(count)"),
                              enabled: comparison.canGenerate && !model.phoneProgressIsActive) {
                Task { await model.phoneSeriesRun.start(models: comparison, series: series, app: model) }
                dismiss()
            }
        }
        .task {
            await comparison.initialize(app: model)
            let usable = await model.phoneUsableProviders(comparison.modelProviders)
            providers = usable
            // A saved choice of a connection left out would be drawn unseen.
            for reference in display.preferences.comparisonModels ?? [] where usable.contains(where: { reference.hasPrefix($0.id + ":") }) {
                comparison.selectModel(reference, selected: true)
            }
        }
    }

    private func row(_ entry: ProviderModelSettings, provider: ProviderSettings) -> some View {
        let reference = provider.id + ":" + entry.id
        let selected = comparison.selectedModelReferences.contains(reference)
        let own = reference == comparison.targetModelReference || reference == comparison.original?.stage2Model
        return PhoneChoiceRow(selected: selected, multiple: true, title: entry.label.isEmpty ? entry.id : entry.label,
                              note: own ? display.localized("元の作品のモデル") : "") {
            comparison.selectModel(reference, selected: !selected)
            display.preferences.comparisonModels = comparison.modelReferences
        }
        .disabled(!selected && (!comparison.isModelChoice(reference) || comparison.modelReferences.count >= 4))
    }
}
