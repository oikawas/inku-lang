import InkuHost
import SwiftUI
import UniformTypeIdentifiers

@MainActor
struct DdlAuthoringEditorSheet: View {
    @Bindable var model: AppModel
    @Bindable var session: DdlEditingSession
    var onPendingReview: () -> Void = {}
    @Environment(\.inkuPhoneLayout) private var phone
    @Environment(\.dismiss) private var dismiss
    @State private var insertion: InkuEditorInsertion?
    @State private var rangeBlocked = false
    @State private var confirmingDiscard = false

    var body: some View {
        DdlEditorDialogLayout(model: model, title: model.display.localized("指示書エディタ"),
            subtitle: model.display.webCopy("ddlEditDialogSubtitle", "描画すると、選択した作品の子として系譜へ保存します。"),
            work: session.work ?? model.displayedWork, pluginWorkID: session.work?.id ?? model.displayedWork?.id,
            placement: session.placement, text: $session.draft, insertion: $insertion,
            disabled: model.isBusy, onClose: requestClose, onRangeBlocked: { rangeBlocked = $0 }, onDrawn: session.window.forget) {
            DdlDialogFooter {
                DdlDraftNotice(display: model.display, window: session.window, text: session.draft)
            } actions: {
                VStack(alignment: .trailing, spacing: 8) {
                    if let error = model.errorText {
                        Text(model.display.message(error)).inkuFont(12).foregroundStyle(.red).textSelection(.enabled)
                    }
                    DdlDraftRefusal(display: model.display, window: session.window)
                    if model.isBusy {
                        // DdlEditorDialog.svelte:219: the drawing indicator replaces the footer actions.
                        RunStatusView(display: model.display, label: model.status, variant: .inline,
                                      onStop: { Task { await model.cancel() } }, journalModel: model) { EmptyView() }
                    } else {
                        let layout = phone ? AnyLayout(WrappingHStack(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
                        layout {
                            if let target = session.discardTarget {
                                // DdlEditorDialog: back to saved instructions as one undoable step; the box keeps its draft.
                                Button(model.display.localized("編集を破棄")) { confirmingDiscard = true }
                                    .disabled(session.draft == target && session.placement.record == nil)
                                    .confirmationDialog(model.display.localized("この作品を描いたときの指示書に戻します。編集した内容は失われます。"),
                                                        isPresented: $confirmingDiscard, titleVisibility: .visible) {
                                        Button(model.display.localized("破棄する"), role: .destructive) {
                                            guard !model.isBusy else { return }
                                            session.placement.reset()
                                            session.window.forget()
                                            insertion = InkuEditorInsertion(text: target, replacesAll: true)
                                        }
                                        Button(model.display.localized("キャンセル"), role: .cancel) {}
                                    }
                            }
                            if !model.usesDrawDefaults { DdlSaveDraftButton(display: model.display, window: session.window, text: session.draft) }
                            Button(model.display.localized("キャンセル"), action: requestClose)
                                .keyboardShortcut(.cancelAction)
                                .inkuTooltip(tip("編集中の変更を破棄して閉じます。"))
                            Button {
                                let source = session.draft
                                Task {
                                    guard !rangeBlocked, session.draft.utf8.elementsEqual(source.utf8) else { return }
                                    if let work = session.work ?? model.displayedWork, !work.trashed {
                                        guard session.placement.ready(source, workID: work.id) else { return }
                                    }
                                    let previous = model.patchReview
                                    let previousIssues = model.completionIssues
                                    let previousExecution = model.completionNoticeExecutionID
                                    let saved = await session.commit(to: model)
                                    if saved { session.window.forget() }
                                    if model.shouldReturnToCreation(afterSaving: saved, previousReview: previous, previousIssues: previousIssues, previousNoticeExecutionID: previousExecution),
                                       saved || model.creationHolds(source) {
                                        if !saved { onPendingReview() }
                                        dismiss()
                                    }
                                }
                            } label: {
                                DdlSubmitLabel(display: model.display)
                            }
                            .buttonStyle(InkuPaintButtonStyle(block: false))
                            .disabled(!session.canSubmit(to: model) || rangeBlocked)
                            .keyboardShortcut(.defaultAction)
                            .inkuTooltip(tip("このDDLを確定して、新しい作品として描画します。"))
                        }
                    }
                }
            }
        }
        .interactiveDismissDisabled(model.isBusy || asksBeforeClosing)
        .inkuWindowWriting(model) { [session] in session.window.question(session.draft) == .none ? nil : .instructions }
    }

    private var asksBeforeClosing: Bool { !model.usesDrawDefaults && session.window.question(session.draft) != .none }

    private func requestClose() {
        guard !model.isBusy else { return }
        Task {
            guard await model.mayCloseEditor(session.window, text: { session.draft }), !model.isBusy else { return }
            session.cancel(); dismiss()
        }
    }

    private func tip(_ key: String) -> String {
        model.display.tooltip(key)
    }
}

/// The new-instructions dialog owns its input and imports until drawing succeeds.
@MainActor
struct NewDdlAuthoringSheet: View {
    @Bindable var model: AppModel
    var onPendingReview: () -> Void
    @Environment(DDLImportController.self) private var importer
    @Environment(\.dismiss) private var dismiss
    /// The window was opened on the instructions that belong to no work: they are drawn from their box.
    private let opensBox: Bool
    @State private var placement = PlacementDraft()
    @State private var draft: String
    @State private var window: DdlWindowDraft
    @State private var importedDocument: DDLPackageImport?
    @State private var showImport = false
    @State private var importTask: Task<Void, Never>?
    @State private var importing = false
    @State private var importError: String?
    @State private var insertion: InkuEditorInsertion?
    @State private var rangeBlocked = false

    init(model: AppModel, initialImport: DDLPackageImport? = nil, box: InstructionsBox? = nil, onPendingReview: @escaping () -> Void = {}) {
        self.model = model
        self.onPendingReview = onPendingReview
        opensBox = box != nil
        // A file or the box brings its own text: the draft does not take its place. The box is where its text is kept.
        let window = DdlWindowDraft(model.ddlDrafts, box == nil ? .new : nil, initial: box?.text ?? initialImport?.source ?? "",
                                    loads: initialImport == nil)
        _window = State(initialValue: window)
        _draft = State(initialValue: window.opened)
        _importedDocument = State(initialValue: box?.imported ?? initialImport)
    }

    var body: some View {
        DdlEditorDialogLayout(model: model, title: model.display.webCopy("ddlNewDialogTitle", "指示書から新規作成"),
            subtitle: model.display.webCopy("ddlNewDialogSubtitle", "指示書を直接書いて、独立した作品として描画します。"),
            work: nil, placement: placement, imported: importedDocument, text: $draft, insertion: $insertion, disabled: model.isBusy || importing,
            onClose: requestClose, onRangeBlocked: { rangeBlocked = $0 }) {
            DdlDialogFooter {
                HStack(spacing: 18) {
                    VStack(alignment: .leading, spacing: 5) {
                        Button(model.display.localized("DDLファイルを読み込む…"), systemImage: "doc.badge.arrow.up") { showImport = true }
                        let notice = importer.visibleMessage(app: model, imported: importedDocument)
                        if !notice.isEmpty {
                            Text(notice).inkuFont(12).foregroundStyle(.secondary).textSelection(.enabled)
                        }
                        if let importError {
                            Text(model.display.message(importError)).inkuFont(12).foregroundStyle(.red).textSelection(.enabled)
                        }
                        DdlDraftNotice(display: model.display, window: window, text: draft)
                    }
                }.disabled(model.isBusy || importing)
            } actions: {
                VStack(alignment: .trailing, spacing: 8) {
                    if let error = model.errorText {
                        Text(model.display.message(error)).inkuFont(12).foregroundStyle(.red).textSelection(.enabled)
                    }
                    DdlDraftRefusal(display: model.display, window: window)
                    HStack(spacing: 8) {
                        if importing {
                            ProgressView().controlSize(.small)
                            Button(model.display.localized("停止")) { importTask?.cancel() }
                        } else if model.isBusy {
                            RunStatusView(display: model.display, label: model.status, variant: .inline,
                                          onStop: { Task { await model.cancel() } }, journalModel: model) { EmptyView() }
                        } else {
                            if !model.usesDrawDefaults, window.target != nil {
                                DdlSaveDraftButton(display: model.display, window: window, text: draft)
                            }
                            Button(model.display.localized("キャンセル"), action: requestClose).keyboardShortcut(.cancelAction)
                            Button {
                                Task {
                                    let previous = model.patchReview
                                    let previousIssues = model.completionIssues
                                    let previousExecution = model.completionNoticeExecutionID
                                    let saved = await model.drawNewDDLForAuthor(draft, imported: importedDocument, placementDraft: placement.record,
                                                                                writing: opensBox ? .instructions : .newInstructions)
                                    if saved { window.forget() }
                                    if model.shouldReturnToCreation(afterSaving: saved, previousReview: previous, previousIssues: previousIssues, previousNoticeExecutionID: previousExecution),
                                       saved || model.creationHolds(draft) {
                                        if !saved { onPendingReview() }
                                        dismiss()
                                    }
                                }
                            } label: {
                                DdlSubmitLabel(display: model.display)
                            }
                            .buttonStyle(InkuPaintButtonStyle(block: false)).keyboardShortcut(.defaultAction)
                                .disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || rangeBlocked)
                        }
                    }
                }
            }
        }
        .interactiveDismissDisabled(model.isBusy || importing || asksBeforeClosing)
        .inkuWindowWriting(model) { [window] in window.question(window.text) == .none ? nil : .instructions }
        .onChange(of: draft, initial: true) { _, text in window.text = text }
        .fileImporter(isPresented: $showImport,
            allowedContentTypes: [.json, .plainText, UTType(filenameExtension: "ddl") ?? .text], allowsMultipleSelection: false) { result in
                switch result {
                case .success(let urls): if let url = urls.first { read(url) }
                case .failure(let error):
                    if (error as NSError).code != NSUserCancelledError { importError = error.localizedDescription }
                }
        }
        .onDisappear { importTask?.cancel() }
    }

    private var asksBeforeClosing: Bool { !model.usesDrawDefaults && window.question(draft) != .none }

    private func requestClose() {
        guard !model.isBusy, !importing else { return }
        Task {
            if await model.mayCloseEditor(window, text: { draft }), !model.isBusy, !importing { dismiss() }
        }
    }

    private func read(_ url: URL) {
        guard !importing, !model.isBusy else { return }
        importing = true
        importError = nil
        importTask = Task {
            defer { importing = false; importTask = nil }
            do {
                let worker = Task.detached(priority: .userInitiated) { try InkuSecurityScope.download(url); return try DDLPackageImport.read(url: url) }
                let document = try await withTaskCancellationHandler { try await worker.value } onCancel: { worker.cancel() }
                try Task.checkCancellation()
                placement.reset()
                importedDocument = document
                draft = document.source
            } catch is CancellationError { }
            catch { importError = DDLImportErrorText.message(error, display: model.display) }
        }
    }
}

/// "Save" keeps the text as a draft on this device; it draws nothing and makes no work.
@MainActor
private struct DdlSaveDraftButton: View {
    let display: DisplaySettings
    let window: DdlWindowDraft
    let text: String

    var body: some View {
        Button { window.save(text) } label: { InkuIconLabel(icon: .btnSave, title: display.webCopy("ddlSaveDraft", "保存")) }
            .disabled(window.target == nil || WritingBox.trimmed(text).isEmpty)
    }
}

@MainActor
private struct DdlDraftNotice: View {
    let display: DisplaySettings
    let window: DdlWindowDraft
    let text: String

    var body: some View {
        if let notice = window.notice(text) {
            Text(display.draftNotice(notice)).inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }
}

@MainActor
private struct DdlDraftRefusal: View {
    let display: DisplaySettings
    let window: DdlWindowDraft

    var body: some View {
        if window.refused { Text(display.draftRefusal).inkuFont(12).foregroundStyle(.red) }
    }
}

@MainActor
private struct DdlSubmitLabel: View {
    let display: DisplaySettings
    @Environment(\.inkuPhoneLayout) private var phone

    var body: some View {
        let title = Text(display.webCopy("submitBtn", "描画する"))
        if phone {
            title.lineLimit(1).fixedSize(horizontal: true, vertical: false).inkuPhoneTarget()
        } else {
            title
        }
    }
}
