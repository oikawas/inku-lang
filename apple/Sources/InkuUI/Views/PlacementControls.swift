import SwiftUI
import InkuHost
import InkuPersistence

extension AppModel {
    private var placementModelLabel: String {
        modelDisplayName(nextDrawingModelReference, empty: display.localized("選択してください"))
    }

    fileprivate var placementCallLabel: String {
        display.webCopy("placementLlm", "LLM を呼びます") + " · " + placementModelLabel
    }

    func beforeReviewPlacementCount(source: String, workID: String) async throws -> Int {
        let saved = try await savedConfiguration(workID: workID)
        let query = try await placementQuery(source: source, workID: workID, draft: nil, saved: saved)
        return try await Task.detached(priority: .userInitiated) { try query.states().pending }.value
    }

    package func placementNotice(pending count: Int) -> String? {
        guard count > 0 else { return nil }
        let english = count == 1 ? "When you draw, the LLM places this edited or unplaced phrase."
            : "When you draw, the LLM places these \(count) edited or unplaced phrases."
        return placementCallLabel + "  " + display.label("描くと、言葉を直した句とまだ置いていない句（計 \(count) 件）を LLM が置きます。", english)
    }
}

/// Both the work menu and the phrase controls stage the same one-shot request.
@MainActor final class RepositionOffer: Identifiable {
    let id = UUID()
    let title: String
    let action: String
    let cancelLabel: String
    private var send: (@MainActor () async -> Void)?

    init(model: AppModel, draft: PlacementDraft, work: SavedWork, source: String, indices: [Int],
         finished: (() -> Void)? = nil) {
        let display = model.display
        let reference = model.nextDrawingModelReference
        title = model.placementCallLabel
        action = display.webCopy("placementAgain", "置き直す")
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
            if await model.drawEditedDDL(work: work, source: source, presentation: finished == nil ? .workspace : .editor,
                                         placementDraft: record, reposition: indices) { finished?() }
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

/// The editor owns this task. The controls can be empty or outside the phone scroll
/// viewport while a range is invalid, including during a whole-document restore.
@MainActor struct PlacementRefresh: ViewModifier {
    let model: AppModel
    let work: SavedWork?
    let draft: PlacementDraft
    @Binding var text: String
    let blocked: Bool
    var imported: DDLPackageImport?
    var enabled = true

    func body(content: Content) -> some View {
        // Capture the source and record with the task identity. A restore can update
        // text, validation and the draft in separate SwiftUI transactions.
        let source = text
        let record = draft.record
        let reset = draft.resetRevision
        let revision = [work?.id ?? "", model.placementRecordKey, model.language, model.canvasID, model.catalogID,
                        model.nextDrawingModelReference, String(model.wild), String(enabled), String(blocked),
                        String(record?.hashValue ?? 0), String(reset), String(Data(source.utf8).hashValue), source]
        return content.task(id: revision) {
            guard enabled else { return }
            if let owner = draft.owner, owner != work?.id {
                draft.reset()
                return // resetRevision starts the query for the new owner.
            }
            draft.editable = false
            guard !blocked else { return }
            @MainActor func current() -> Bool {
                !Task.isCancelled && reset == draft.resetRevision && record == draft.record
                    && source.utf8.elementsEqual(text.utf8)
            }
            do {
                try await Task.sleep(for: .milliseconds(140))
                guard current() else { return }
                let saved: SavedAuthoringContext?
                if let work, work.id != model.selectedWorkID {
                    saved = try await model.savedConfiguration(workID: work.id)
                } else { saved = nil }
                guard current() else { return }
                let input = try await model.placementQuery(source: source, workID: work?.id, draft: record, saved: saved, imported: imported)
                try Task.checkCancellation()
                let states = try await Task.detached(priority: .userInitiated) { try input.states() }.value
                guard current() else { return }
                draft.read(input, workID: work?.id, states: states)
                draft.editable = true
            } catch { if current() { draft.failure = !source.isEmpty } }
        }
    }
}

@MainActor struct PlacementControls: View {
    @Environment(\.inkuPhoneLayout) private var phone
    @State private var repositionOffer: RepositionOffer?
    let model: AppModel
    let work: SavedWork?
    let draft: PlacementDraft
    @Binding var text: String
    let blocked: Bool
    var finished: (() -> Void)?
    private var display: DisplaySettings { model.display }
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if draft.failure {
                Text(display.webCopy("placementFailed", "置きを更新できませんでした。")).foregroundStyle(.red)
            }
            if let states = draft.states, draft.query?.source.utf8.elementsEqual(text.utf8) == true,
               draft.owner == work?.id, !states.rows.isEmpty {
                commands(states).buttonStyle(.borderless)
                    .fixedSize(horizontal: false, vertical: true)
                    .disabled(blocked || model.isBusy || !draft.editable)
                if let notice = model.placementNotice(pending: states.pending) {
                    Text(notice)
                        .foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true)
                }
            }
        }.inkuFont(12)
        .alert(item: $repositionOffer) { $0.alert }
    }

    @ViewBuilder private func commands(_ states: PlacementQuery.States) -> some View {
        if phone {
            VStack(alignment: .leading, spacing: 2) {
                HStack {
                    visibility(states)
                    Spacer(minLength: 4)
                    allPhrases(states)
                }
                // Keep the editor reachable when many phrases share a short keyboard viewport.
                ViewThatFits(in: .vertical) {
                    VStack(alignment: .leading, spacing: 2) { phrases(states) }
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 2) { phrases(states) }
                    }.frame(height: 110)
                }.frame(maxHeight: 110)
            }
        } else {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    visibility(states)
                    phrases(states)
                    allPhrases(states)
                }
            }
        }
    }

    @ViewBuilder private func visibility(_ states: PlacementQuery.States) -> some View {
        if states.rows.contains(where: { $0.hasMark }) {
            Button { draft.visible.toggle() } label: {
                Label(display.webCopy("placementShow", "置きを見せる"), systemImage: draft.visible ? "eye.fill" : "eye")
                    .frame(minHeight: phone ? 44 : nil).contentShape(Rectangle())
            }.foregroundStyle(draft.visible ? Color.accentColor : .secondary)
        }
    }

    private func phrases(_ states: PlacementQuery.States) -> some View {
        let layout = phone ? AnyLayout(WrappingHStack(spacing: 5)) : AnyLayout(HStackLayout(spacing: 5))
        return ForEach(states.rows.filter(\.hasPlacementWords)) { row in
            layout {
                Button { draft.select(row) } label: {
                    Text(row.label).lineLimit(1).frame(maxWidth: phone ? 160 : nil, minHeight: phone ? 44 : nil)
                        .contentShape(Rectangle())
                }.foregroundStyle(row.id == draft.selected ? Color.accentColor : .primary)
                ForEach(row.tags, id: \.self) { tag in badge(tag, row: row) }
                if (work != nil && row.state == "placed") || row.state == "unrecorded" || row.flags.contains("reference_moved") {
                    Menu {
                        if row.state == "placed" || row.state == "unrecorded" { reposition([row.id]) }
                        if row.state == "unrecorded" || row.flags.contains("reference_moved") {
                            Button(display.webCopy("placementBind", "結び直す")) { rewrite("bind", row.id) }
                        }
                    } label: {
                        Image(systemName: "ellipsis.circle")
                            .frame(minWidth: phone ? 44 : nil, minHeight: phone ? 44 : nil)
                            .contentShape(Rectangle()).accessibilityLabel(row.label)
                    }
                }
            }.padding(4).background(.quaternary, in: RoundedRectangle(cornerRadius: 5))
        }
    }

    @ViewBuilder private func allPhrases(_ states: PlacementQuery.States) -> some View {
        if work != nil, states.rows.contains(where: \.hasPlacementWords) {
            Menu {
                reposition([])
                if states.rows.contains(where: { $0.flags.contains("off_law") }) {
                    Button(display.webCopy("placementFit", "法則に合わせ直す")) { rewrite("refit", nil) }
                }
            } label: {
                Text(display.webCopy("placementAll", "すべての句")).frame(minHeight: phone ? 44 : nil).contentShape(Rectangle())
            }
        }
    }

    private func rewrite(_ operation: String, _ index: Int?) {
        draft.perform(operation, index: index, source: text) { text = $0 }
    }

    @ViewBuilder private func reposition(_ indices: [Int]) -> some View {
        if let work {
            Button(display.webCopy("placementAgain", "置き直す") + " · " + model.placementCallLabel) {
                repositionOffer = RepositionOffer(model: model, draft: draft, work: work, source: text,
                                                  indices: indices, finished: finished)
            }
        }
    }

    @ViewBuilder private func badge(_ tag: String, row: PlacementQuery.Row) -> some View {
        switch tag {
        case "numbers_changed":
            Menu {
                Button(display.webCopy("placementBind", "結び直す")) { rewrite("bind", row.id) }
            } label: {
                HStack(spacing: 4) {
                    Text(display.webCopy("placementMoved", "言葉から離れた"))
                    if phone { Image(systemName: "ellipsis.circle") }
                }.frame(minHeight: phone ? 44 : nil).contentShape(Rectangle())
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
