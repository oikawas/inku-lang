import SwiftUI
import InkuHost
import InkuPersistence

/// Both the work menu and the phrase controls stage the same one-shot request.
@MainActor final class RepositionOffer: Identifiable {
    let id = UUID()
    let title: String
    let action: String
    let cancelLabel: String
    private var send: (@MainActor () async -> Void)?

    convenience init(model: AppModel, draft: PlacementDraft, work: SavedWork, source: String, indices: [Int],
                     finished: (() -> Void)? = nil) {
        self.init(model: model, draft: draft, work: work, source: source,
                  action: model.display.webCopy("placementAgain", "置き直す")) {
            if await model.drawEditedDDL(work: work, source: source, presentation: finished == nil ? .workspace : .editor,
                                         placementDraft: draft.record, reposition: indices) { finished?() }
        }
    }

    /// Drawing edited range words uses the ordinary draw route, never a forced reposition.
    static func draw(model: AppModel, draft: PlacementDraft, work: SavedWork?, source: String,
                     submit: @escaping @MainActor () async -> Void) -> RepositionOffer? {
        guard let work, !work.trashed else { Task { await submit() }; return nil }
        guard draft.ready(source, workID: work.id), let states = draft.states else { return nil }
        guard states.pending > 0, states.rows.contains(where: {
            !$0.quoted && $0.hasPlacementWords && $0.state == "words_changed"
        }) else { Task { await submit() }; return nil }
        return RepositionOffer(model: model, draft: draft, work: work, source: source,
                               action: model.display.webCopy("submitBtn", "描画する"), submit: submit)
    }

    private init(model: AppModel, draft: PlacementDraft, work: SavedWork, source: String, action: String,
                 submit: @escaping @MainActor () async -> Void) {
        let display = model.display
        let reference = model.nextDrawingModelReference
        let name = model.modelDisplayName(reference, empty: display.localized("選択してください"))
        title = display.webCopy("placementLlm", "LLM を呼びます") + " · " + name
        self.action = action
        cancelLabel = display.localized("キャンセル")
        let record = draft.record
        let query = draft.query
        send = {
            guard draft.editable, draft.ready(source, workID: work.id), draft.query == query,
                  draft.record == record, model.nextDrawingModelReference == reference else { return }
            if draft === model.placementBox {
                guard model.selectedWorkID == work.id, !model.ddlBoxRangeBlocked,
                      model.ddlBoxText(for: work).utf8.elementsEqual(source.utf8) else { return }
            }
            await submit()
        }
    }

    func cancel() { send = nil }

    func confirm() async {
        let request = send
        send = nil
        await request?()
    }

    var alert: Alert {
        Alert(title: Text(title), primaryButton: .default(Text(action)) { Task { await self.confirm() } },
              secondaryButton: .cancel(Text(cancelLabel)) { self.cancel() })
    }
}

@MainActor struct PlacementControls: View {
    @State private var repositionOffer: RepositionOffer?
    let model: AppModel
    let work: SavedWork?
    let draft: PlacementDraft
    @Binding var text: String
    let blocked: Bool
    var imported: DDLPackageImport?
    var finished: (() -> Void)?
    private var display: DisplaySettings { model.display }
    private var llm: String { display.webCopy("placementLlm", "LLM を呼びます") }
    private var revision: [String] {
        [work?.id ?? "", model.placementRecordKey, model.language, model.canvasID, model.catalogID,
         model.nextDrawingModelReference, String(model.wild), String(blocked), String(draft.record?.hashValue ?? 0),
         String(Data(text.utf8).hashValue), text]
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if draft.failure {
                Text(display.webCopy("placementFailed", "置きを更新できませんでした。")).foregroundStyle(.red)
            }
            if let states = draft.states, draft.query?.source.utf8.elementsEqual(text.utf8) == true,
               draft.owner == work?.id, !states.rows.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        if states.rows.contains(where: { $0.hasMark }) {
                            Button { draft.visible.toggle() } label: {
                                Label(display.webCopy("placementShow", "置きを見せる"), systemImage: draft.visible ? "eye.fill" : "eye")
                            }.foregroundStyle(draft.visible ? Color.accentColor : .secondary)
                        }
                        ForEach(states.rows.filter(\.hasPlacementWords)) { row in
                            HStack(spacing: 5) {
                                Button(row.label) { draft.select(row) }
                                    .foregroundStyle(row.id == draft.selected ? Color.accentColor : .primary)
                                ForEach(row.tags, id: \.self) { tag in badge(tag, row: row) }
                                if (work != nil && row.state == "placed") || row.state == "unrecorded" || row.flags.contains("reference_moved") {
                                    Menu {
                                        if row.state == "placed" || row.state == "unrecorded" { reposition([row.id]) }
                                        if row.state == "unrecorded" || row.flags.contains("reference_moved") {
                                            Button(display.webCopy("placementBind", "結び直す")) { rewrite("bind", row.id) }
                                        }
                                    } label: { Image(systemName: "ellipsis.circle").accessibilityLabel(row.label) }
                                }
                            }.padding(4).background(.quaternary, in: RoundedRectangle(cornerRadius: 5))
                        }
                        if work != nil, states.rows.contains(where: \.hasPlacementWords) {
                            Menu(display.webCopy("placementAll", "すべての句")) {
                                reposition([])
                                if states.rows.contains(where: { $0.flags.contains("off_law") }) {
                                    Button(display.webCopy("placementFit", "法則に合わせ直す")) { rewrite("refit", nil) }
                                }
                            }
                        }
                    }.buttonStyle(.borderless)
                }.fixedSize(horizontal: false, vertical: true).disabled(blocked || model.isBusy || !draft.editable)
                if states.pending > 0 {
                    let n = states.pending
                    let english = n == 1 ? "When you draw, the LLM places this edited or unplaced phrase."
                        : "When you draw, the LLM places these \(n) edited or unplaced phrases."
                    Text(llm + "  " + display.label("描くと、言葉を直した句とまだ置いていない句（計 \(n) 件）を LLM が置きます。", english))
                        .foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true)
                }
            }
        }.inkuFont(12)
        .alert(item: $repositionOffer) { $0.alert }
        .task(id: revision) {
            if let owner = draft.owner, owner != work?.id { draft.reset() }
            draft.editable = false
            guard !blocked else { return }
            let source = text
            do {
                try await Task.sleep(for: .milliseconds(140))
                let saved: SavedAuthoringContext?
                if let work, work.id != model.selectedWorkID {
                    saved = try await model.savedConfiguration(workID: work.id)
                } else { saved = nil }
                guard !Task.isCancelled, source.utf8.elementsEqual(text.utf8) else { return }
                let record = draft.record
                let input = try await model.placementQuery(source: source, workID: work?.id, draft: record, saved: saved, imported: imported)
                try Task.checkCancellation()
                let states = try await Task.detached(priority: .userInitiated) { try input.states() }.value
                guard !Task.isCancelled, record == draft.record, source.utf8.elementsEqual(text.utf8) else { return }
                draft.read(input, workID: work?.id, states: states)
                draft.editable = true
            } catch { if !Task.isCancelled { draft.failure = !source.isEmpty } }
        }
    }

    private func rewrite(_ operation: String, _ index: Int?) {
        draft.perform(operation, index: index, source: text) { text = $0 }
    }

    @ViewBuilder private func reposition(_ indices: [Int]) -> some View {
        if let work {
            let name = model.modelDisplayName(model.nextDrawingModelReference, empty: display.localized("選択してください"))
            Button(display.webCopy("placementAgain", "置き直す") + " · " + llm + " · " + name) {
                repositionOffer = RepositionOffer(model: model, draft: draft, work: work, source: text,
                                                  indices: indices, finished: finished)
            }
        }
    }

    @ViewBuilder private func badge(_ tag: String, row: PlacementQuery.Row) -> some View {
        switch tag {
        case "numbers_changed":
            Menu(display.webCopy("placementMoved", "言葉から離れた")) {
                Button(display.webCopy("placementBind", "結び直す")) { rewrite("bind", row.id) }
            }
        case "off_law":
            Menu(display.webCopy("placementOff", "法則から外れた")) {
                Button(display.webCopy("placementFit", "法則に合わせ直す")) { rewrite("refit", row.id) }
            }
        case "reference_moved":
            Menu(display.webCopy("placementReference", "参照先が動いた")) { reposition([row.id]) }
        case "law_fitted": Text(display.webCopy("placementFitted", "法則が合わせた"))
        case "words_changed": Text(display.webCopy("placementWordsTag", "言葉を直した")).foregroundStyle(.orange)
        case "unplaced": Text(display.webCopy("placementEmpty", "まだ置いていない")).foregroundStyle(.orange)
        default: EmptyView()
        }
    }
}
