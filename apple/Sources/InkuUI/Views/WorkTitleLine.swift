import InkuPersistence
import Observation
import SwiftUI

/// The title being typed, and the work it is for (Web `work-title/edit.svelte.ts`). It belongs to that work and not to
/// the picture on the canvas: another picture leaves the text and its work as they are, so it is neither lost nor saved
/// to the wrong work.
@MainActor
@Observable
final class WorkTitleEdit {
    private(set) var workID: String?
    /// What the work says, to tell it from the one on the canvas.
    private(set) var of = ""
    var draft = ""
    private(set) var saving = false
    private(set) var error: LibraryModel.TitleSave?
    /// What was saved last: a work shown from a copy does not carry it back.
    private(set) var saved: (id: String, title: String?)?
    private var opened = ""

    /// False while another work's title is being typed: it is not replaced.
    @discardableResult
    func open(workID: String, title: String?, of: String) -> Bool {
        guard self.workID == nil else { return false }
        self.workID = workID; self.of = of
        opened = title ?? ""; draft = opened
        error = nil
        return true
    }

    func close() {
        workID = nil; of = ""; draft = ""; opened = ""; error = nil
    }

    /// The work on the canvas is this one now. An editor with nothing typed goes with its work.
    func follow(_ workID: String?) {
        if self.workID != workID, !saving, WritingBox.trimmed(draft) == WritingBox.trimmed(opened) { close() }
    }

    func forgetSaved() { saved = nil }

    var writing: WritingBox { WritingBox(text: workID == nil ? nil : draft, settled: opened, drawing: saving) }

    func save(_ send: (_ id: String, _ title: String) async -> LibraryModel.TitleSave) async {
        guard let id = workID, !saving else { return }
        saving = true; error = nil
        let answer = await send(id, draft)
        saving = false
        if case .saved(let title) = answer {
            saved = (id, title)
            close()
        } else { error = answer }
    }
}

/// Web `WorkTitleLine.svelte`: the work's title over the thesis line on the Work tab. A title is optional: the line
/// shows "Add a title" when there is none. Pressing it opens one line; Enter saves, Escape cancels, and saving it
/// empty removes the title. The core's `work_title` rule decides what is kept (`InkuDatabase.setTitle`); this view
/// only shows the answer. A title still being typed when the picture is replaced stays, named as the previous work's,
/// over the line of the work now shown. The iPhone opens the same line as a form in a sheet, one control a row.
@MainActor
struct WorkTitleLine: View {
    @Bindable var model: AppModel
    @Bindable var edit: WorkTitleEdit
    /// The work on the canvas; nil leaves only the title being typed for another.
    let work: SavedWork?
    /// A title is not begun while something is drawn; one begun before is finished.
    var locked = false
    @Environment(\.inkuPhoneLayout) private var phone
    @FocusState private var focused: Bool

    private var display: DisplaySettings { model.display }
    private var shown: String? {
        if let saved = edit.saved, saved.id == work?.id { return saved.title }
        return work?.title
    }
    private var editing: Bool { edit.workID != nil }
    private var forPrevious: Bool { editing && edit.workID != work?.id }
    private var label: String {
        forPrevious ? display.webCopy("workTitlePreviousLabel", "前の作品の作品名") : display.webCopy("workTitleLabel", "作品名")
    }
    private var error: String? {
        switch edit.error {
        case .refused(.tooLong): display.webCopy("workTitleTooLong", "作品名は100字までです")
        case .refused(.controlCharacter): display.webCopy("workTitleOneLine", "作品名は1行で書きます")
        case .failed: display.webCopy("workTitleFailed", "作品名を保存できませんでした")
        default: nil
        }
    }
    /// Web `maxlength = MAX_WORK_TITLE_CHARS + 20`: room for a pasted title the error can still name.
    private static let inputLimit = 120

    var body: some View {
        VStack(spacing: 0) {
            if editing && !phone { editingLine }
            if let shown, !editing || forPrevious || phone { titleLine(shown) }
            else if work != nil && (!editing || phone) { addLine }
        }
        .onChange(of: work?.id, initial: true) { _, id in edit.follow(id) }
        .onChange(of: work?.title) { edit.forgetSaved() }
        .sheet(isPresented: Binding(get: { editing && phone }, set: { if !$0 { edit.close() } })) {
            form.environment(\.inkuPhoneLayout, true).inkuPopoverContent()
        }
    }

    // MARK: Lines (Web `.work-title-line`)

    private func titleLine(_ title: String) -> some View {
        line {
            Text(display.webCopy("workTitleLabel", "作品名")).inkuFont(11).foregroundStyle(.secondary)
            // Beside another work's editor the title is only read.
            Button(action: open) {
                Text(title).inkuFont(14, weight: .semibold).foregroundStyle(.primary).lineLimit(1).truncationMode(.tail)
                    .frame(maxWidth: .infinity, alignment: .leading).inkuPhoneTarget()
            }
            .buttonStyle(.plain).disabled(locked || editing)
            .inkuTooltip(display.tooltipValue(title + " — " + display.webCopy("workTitleEdit", "作品名を直す")))
        }
    }

    private var addLine: some View {
        line {
            Button(action: open) {
                Text(display.webCopy("workTitleAdd", "作品名を付ける")).inkuFont(12).foregroundStyle(.secondary).inkuPhoneTarget()
            }
            .buttonStyle(.plain).disabled(locked)
            Spacer(minLength: 0)
        }
    }

    private var editingLine: some View {
        line {
            Text(label).inkuFont(11).foregroundStyle(.secondary)
            if forPrevious, !edit.of.isEmpty {
                Text(edit.of).inkuFont(12).foregroundStyle(.secondary).lineLimit(1).truncationMode(.tail)
                    .frame(maxWidth: 200, alignment: .leading).fixedSize(horizontal: false, vertical: true)
            }
            field
            Button(display.webCopy("workTitleSave", "保存")) { Task { await save() } }
                .buttonStyle(InkuGhostButtonStyle()).disabled(edit.saving)
            Button(display.webCopy("workTitleCancel", "取り消す")) { edit.close() }
                .buttonStyle(InkuGhostButtonStyle()).disabled(edit.saving)
            if let error { Text(error).inkuFont(11).foregroundStyle(.red).accessibilityAddTraits(.updatesFrequently) }
        }
    }

    private var field: some View {
        TextField(display.webCopy("workTitlePlaceholder", "作品名（100字まで）"), text: $edit.draft)
            .textFieldStyle(.roundedBorder).inkuFont(13)
            .focused($focused).disabled(edit.saving)
            .accessibilityLabel(label)
            .onSubmit { Task { await save() } }
            .onKeyPress(.escape) { edit.close(); return .handled }
            .onChange(of: edit.draft) { _, draft in if draft.count > Self.inputLimit { edit.draft = String(draft.prefix(Self.inputLimit)) } }
    }

    private func line<Content: View>(@ViewBuilder _ content: () -> Content) -> some View {
        HStack(spacing: 10) { content() }
            .padding(.leading, phone ? 0 : 16).padding(.vertical, 6)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(InkuColor.bg)
            .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    // MARK: iPhone form

    private var form: some View {
        Form {
            Section(display.webCopy("workTitleLabel", "作品名")) {
                field.textFieldStyle(.plain).inkuPhoneTarget()
                if let error { Text(error).inkuFont(12).foregroundStyle(.red) }
            }
            Section {
                Button(display.webCopy("workTitleSave", "保存")) { Task { await save() } }
                    .disabled(edit.saving).inkuPhoneTarget()
                Button(display.webCopy("workTitleCancel", "取り消す"), role: .cancel) { edit.close() }
                    .disabled(edit.saving).inkuPhoneTarget()
            }
        }
        .interactiveDismissDisabled(edit.saving)
    }

    // MARK: Actions

    private func open() {
        guard !locked, let work, edit.open(workID: work.id, title: shown, of: work.effectiveSourceText) else { return }
        focused = true
    }

    private func save() async {
        await edit.save { await model.library.saveTitle(id: $0, title: $1) }
    }
}
