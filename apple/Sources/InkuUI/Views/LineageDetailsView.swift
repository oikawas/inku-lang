import InkuHost
import InkuPersistence
import SwiftUI

/// The compact saved-facts table in Web LineagePanel, with the author's refine entrance retained.
@MainActor
struct LineageDetailsView: View {
    @Bindable var model: AppModel
    let item: LineageItem
    let operation: String
    let naming: ModelNaming
    @Bindable var note: LibraryNoteEditorModel
    let writingLocked: Bool
    let onAction: (SavedWork, String) -> Void
    let onClose: () -> Void
    @State private var information: SavedGenerationInformation?
    @State private var error: String?

    @Environment(\.inkuPhoneLayout) private var phone

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(model.display.localized("作品の詳細")).inkuFont(16, weight: .semibold)
                    Text(operation).inkuFont(12).foregroundStyle(.secondary)
                }
                Spacer()
                Button(action: onClose) {
                    Label { Text(model.display.localized("閉じる")) } icon: { InkuIcon(name: .btnClose) }
                        .labelStyle(.iconOnly).inkuPhoneTarget()
                }.keyboardShortcut(.cancelAction)
                .accessibilityLabel(model.display.localized("閉じる"))
            }.padding(20)
            Divider()
            ScrollView {
                if let work = item.work {
                    VStack(alignment: .leading, spacing: 12) {
                        Text(model.display.localized("記述")).foregroundStyle(.secondary)
                        ScrollView { Text(work.effectiveSourceText).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading) }
                            .frame(maxHeight: 135)
                        Grid(alignment: .leading, horizontalSpacing: 16, verticalSpacing: 8) {
                            hashRow("dh", item.node.descriptionHash ?? work.descriptionHash)
                            hashRow("rh", item.node.renderHash ?? work.renderHash)
                            if let notation = model.display.positionNotationLabel(work.positionNotation) {
                                row(model.display.webCopy("drawDefaultsPlacement", "位置の書き方"), notation)
                            }
                            row(model.display.webCopy("provenanceLabelRenderEngine", "描画エンジンの版"), work.renderEngineVersion)
                            row(model.display.webCopy("provenanceLabelTransformLayer", "DDLエンジンの版"), information?.presentation?.provenance?.ddlEngineVersion)
                            row(model.display.webCopy("appInfoBuildLabel", "ビルド"), Optional(RenderBuild.text(platform: work.renderPlatform, build: work.renderBuildNumber)).flatMap { $0.isEmpty ? nil : $0 })
                            row(model.display.webCopy("historyModelInterpretation", "指示書のモデル"), work.stage1Model.map(naming.displayName))
                            row(model.display.webCopy("historyModelCompletion", "補完のモデル"), work.stage2Model.map(naming.displayName))
                            row(model.display.label("seed", "Seeds"), [work.renderSeed, work.compositionSeed, work.interpretationSeed].map { $0 ?? "—" }.joined(separator: " / "))
                            if let edge = information?.edge, !model.usesDrawDefaults {
                                row(model.display.localized("派生"), derivationText(edge, display: model.display),
                                    whole: derivationWhole(edge, display: model.display))
                            } else { row(model.display.localized("派生"), operation) }
                            if let detail = compositionDerivationDetail(information?.edge, display: model.display) {
                                row(model.display.label("変更", "Change"), detail)
                            }
                            if let edge = information?.edge, let metadata = try? ExactJSON(data: Data(edge.metadataJSON.utf8)),
                               let kind = metadata["ai_move"]["kind"].string, ["laws", "juxtaposition", "chunks"].contains(kind) {
                                let move = metadata["ai_move"]
                                let kindName = model.display.webCopy(kind == "chunks" ? "aiRefineKindChunks" : kind == "laws" ? "aiRefineKindLaws" : "aiRefineKindJuxtaposition", kind)
                                let detail = chunkMoveText(move["chunks"], display: model.display) ?? move["juxtaposition"]["sentence"].string ?? move["laws"]["main_law"].string
                                let turn = move["turn"].number.map { model.display.webCopyFormat("aiRefineTurn", "手番 %@", $0) }
                                row(model.display.label("AIの手", "AI move"), [turn, kindName, detail].compactMap { $0 }.joined(separator: " · "))
                                if let reason = (move["chunks"]["reason"].string ?? move["laws"]["reason"].string ?? move["juxtaposition"]["reason"].string)?.trimmingCharacters(in: .whitespacesAndNewlines), !reason.isEmpty { row(model.display.label("手の理由", "Why this move"), reason) }
                                if let share = move["visible"]["share"].number.flatMap(Double.init) { row(model.display.label("親との差", "Change from the parent"), "\(Int((share * 100).rounded()))%") }
                            }
                        }.frame(maxWidth: .infinity, alignment: .leading)
                        Divider()
                        Text(model.display.localized("作品へのコメント")).foregroundStyle(.secondary)
                        TextEditor(text: Binding(get: { note.text }, set: { note.text = LibraryNoteEditorModel.limited($0) }))
                            .inkuPhoneMinimumHeight(70).border(InkuColor.border)
                            .disabled(note.state.annotation == nil || note.saving || writingLocked || work.trashed)
                            .accessibilityLabel(model.display.localized("作品へのコメント"))
                        HStack {
                            // LineagePanel.svelte WorkActionMenu: btn-refine.
                            Menu {
                                SavedWorkRefinementActions(model: model, work: work, onAction: onAction, writingLocked: writingLocked, offersGrab: true)
                            } label: { InkuMenuIcon.label(model.display.localized("推敲する"), .btnRefine) }.disabled(writingLocked || work.trashed)
                            Spacer()
                            Button(model.display.localized(note.saving ? "保存中…" : "保存")) { Task { await save(work) } }
                                .disabled(!note.canSave || note.text.trimmingCharacters(in: .whitespacesAndNewlines) == note.savedText.trimmingCharacters(in: .whitespacesAndNewlines) || writingLocked || work.trashed)
                        }
                        if let error = note.errorText ?? error { Text(error).foregroundStyle(.red).textSelection(.enabled) }
                    }.inkuFont(13).padding(20)
                } else {
                    Text(model.display.localized("元の節点と接続を保持しています。作品本文は削除されています。"))
                        .foregroundStyle(.secondary).padding(20)
                }
            }
        }
        // The Mac's window sizes; iOS sheets take the screen's width (an iPhone is narrower than 480, step 7b).
        .inkuDialogFrame(minWidth: 480, idealWidth: 640, minHeight: 420, idealHeight: 620)
        .task(id: item.work?.id) {
            guard let work = item.work else { return }
            await model.loadWorkActionState(work)
            do {
                let saved = try await model.savedGenerationInformation(work: work)
                guard !Task.isCancelled else { return }
                information = saved; note.receive(workID: work.id, state: .available(saved.annotation))
            } catch {
                self.error = error.localizedDescription
                note.receive(workID: work.id, state: .unavailable)
            }
        }
    }

    /// `whole` is the value uncut, where the row cuts it.
    private func row(_ label: String, _ value: String?, whole: String = "") -> some View {
        GridRow {
            Text(label).foregroundStyle(.secondary).frame(minWidth: phone ? nil : 135, alignment: .leading)
            Text(value ?? "—").textSelection(.enabled).inkuTooltip(model.display.tooltipValue(whole), focus: .none)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func hashRow(_ prefix: String, _ hash: String?) -> some View {
        GridRow {
            Text(hash.flatMap { value in value.firstIndex(of: ":").map { String(value[..<$0]) } } ?? prefix)
                .foregroundStyle(.secondary).frame(minWidth: phone ? nil : 135, alignment: .leading)
            HStack(spacing: 10) {
                Text(hash.flatMap { $0.isEmpty ? nil : "…" + SavedWorkFacts.hashDigest($0).suffix(4) } ?? "—").monospaced()
                if let hash, !hash.isEmpty {
                    Button(model.display.localized(model.library.copiedHash == hash ? "コピーしました" : "コピー")) { model.library.copyHash(hash) }
                        .inkuTooltip(model.display.tooltip("描画ハッシュ全体をコピー", serverKey: "historyHashCopyTitle"))
                }
            }
        }
    }

    private func save(_ work: SavedWork) async {
        _ = await note.save { id, text in
            await model.library.saveNote(id: id, note: text.trimmingCharacters(in: .whitespacesAndNewlines))
            if let error = model.library.errorText { throw HostError(error) }
            return try await model.auxiliaryDatabase().libraryAnnotation(id: id)
        }
    }
}
