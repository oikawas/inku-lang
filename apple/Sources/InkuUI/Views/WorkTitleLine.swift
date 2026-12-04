import InkuPersistence
import SwiftUI

/// Web `WorkTitleLine.svelte`: the work's title over the thesis line on the Work tab. A title is optional: the line
/// shows "Add a title" when there is none. Pressing it opens one line; Enter saves, Escape cancels, and saving it
/// empty removes the title. The core's `work_title` rule decides what is kept (`InkuDatabase.setTitle`); this view
/// only shows the answer. The iPhone opens the same line as a form in a sheet, one control a row.
@MainActor
struct WorkTitleLine: View {
    @Bindable var model: AppModel
    let work: SavedWork
    @Environment(\.inkuPhoneLayout) private var phone
    @State private var editing = false
    @State private var draft = ""
    @State private var saving = false
    @State private var error: String?
    /// What this line saved, until the work on screen changes: a previewed work is not reloaded by a save.
    @State private var saved: (id: String, title: String?)?
    @FocusState private var focused: Bool

    private var display: DisplaySettings { model.display }
    private var locked: Bool { model.isBrowsingLocked }
    private var shown: String? {
        if let saved, saved.id == work.id { return saved.title }
        return work.title
    }
    /// Web `maxlength = MAX_WORK_TITLE_CHARS + 20`: room for a pasted title the error can still name.
    private static let inputLimit = 120

    var body: some View {
        Group {
            if editing && !phone { editingLine }
            else if let shown { titleLine(shown) }
            else { addLine }
        }
        .onChange(of: work.id) { editing = false; error = nil }
        .onChange(of: work.title) { saved = nil }
        .sheet(isPresented: Binding(get: { editing && phone }, set: { if !$0 { editing = false; error = nil } })) {
            form.environment(\.inkuPhoneLayout, true).inkuPopoverContent()
        }
    }

    // MARK: Lines (Web `.work-title-line`)

    private func titleLine(_ title: String) -> some View {
        line {
            Text(display.webCopy("workTitleLabel", "作品名")).inkuFont(11).foregroundStyle(.secondary)
            Button(action: open) {
                Text(title).inkuFont(14, weight: .semibold).foregroundStyle(.primary).lineLimit(1).truncationMode(.tail)
                    .frame(maxWidth: .infinity, alignment: .leading).inkuPhoneTarget()
            }
            .buttonStyle(.plain).disabled(locked)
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
            Text(display.webCopy("workTitleLabel", "作品名")).inkuFont(11).foregroundStyle(.secondary)
            field
            Button(display.webCopy("workTitleSave", "保存")) { Task { await save() } }
                .buttonStyle(InkuGhostButtonStyle()).disabled(saving)
            Button(display.webCopy("workTitleCancel", "取り消す")) { close() }
                .buttonStyle(InkuGhostButtonStyle()).disabled(saving)
            if let error { Text(error).inkuFont(11).foregroundStyle(.red).accessibilityAddTraits(.updatesFrequently) }
        }
    }

    private var field: some View {
        TextField(display.webCopy("workTitlePlaceholder", "作品名（100字まで）"), text: $draft)
            .textFieldStyle(.roundedBorder).inkuFont(13)
            .focused($focused).disabled(saving)
            .accessibilityLabel(display.webCopy("workTitleLabel", "作品名"))
            .onSubmit { Task { await save() } }
            .onKeyPress(.escape) { close(); return .handled }
            .onChange(of: draft) { if draft.count > Self.inputLimit { draft = String(draft.prefix(Self.inputLimit)) } }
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
                    .disabled(saving).inkuPhoneTarget()
                Button(display.webCopy("workTitleCancel", "取り消す"), role: .cancel) { close() }
                    .disabled(saving).inkuPhoneTarget()
            }
        }
        .interactiveDismissDisabled(saving)
    }

    // MARK: Actions (Web `open`, `save`)

    private func open() {
        guard !locked else { return }
        draft = shown ?? ""
        error = nil
        editing = true
        focused = true
    }

    private func close() { editing = false; error = nil }

    private func save() async {
        guard !saving else { return }
        saving = true
        defer { saving = false }
        let id = work.id
        switch await model.library.saveTitle(id: id, title: draft) {
        case .saved(let title):
            saved = (id, title)
            if work.id == id { editing = false }
        case .refused(.tooLong): error = display.webCopy("workTitleTooLong", "作品名は100字までです")
        case .refused(.controlCharacter): error = display.webCopy("workTitleOneLine", "作品名は1行で書きます")
        case .failed: error = display.webCopy("workTitleFailed", "作品名を保存できませんでした")
        }
    }
}
