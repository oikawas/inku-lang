import SwiftUI
import InkuHost

extension PhoneDrawGuide {
    /// One sentence for a step: what is true now (`done`) or what is missing.
    @MainActor func sentence(_ step: Step, _ display: DisplaySettings) -> String {
        let provider = facts.providerName
        switch (step.kind, step.done) {
        case (.chosen, true): return display.label("描くモデルが選ばれている", "A drawing model is chosen")
        case (.chosen, false): return display.label("描くモデルが選ばれていません", "No drawing model is chosen")
        case (.connection, true): return display.label("接続先 \(provider) がある", "Connection \(provider) exists")
        case (.connection, false): return display.label("\(facts.modelName) の接続先がありません", "\(facts.modelName) has no connection")
        case (.key, true): return display.label("\(provider) の API キーが入っている", "The \(provider) API key is saved")
        case (.key, false): return display.label("\(facts.modelName) の API キーがありません", "No API key for \(facts.modelName)")
        case (.signIn, true): return display.label("ChatGPT にサインインしている", "Signed in to ChatGPT")
        case (.signIn, false): return display.label("ChatGPT にサインインすると描けます", "Sign in to ChatGPT to draw")
        // What the step reads: the model is published (ChatGPT) or in the connection's list for this use, enabled.
        case (.model, true) where facts.chatGPT:
            return display.label("ChatGPT で公開している", "Published in ChatGPT")
        case (.model, false) where facts.chatGPT:
            return display.label("\(facts.modelName) を ChatGPT で公開していません", "\(facts.modelName) is not published in ChatGPT")
        case (.model, true):
            return purpose == .camera ? display.label("\(provider) の画像を読むモデルの一覧に入っている", "In \(provider)'s image models")
                                      : display.label("\(provider) の描画に使うモデルの一覧に入っている", "In \(provider)'s drawing models")
        case (.model, false):
            return purpose == .camera
                ? display.label("\(facts.modelName) は、\(provider) の画像を読むモデルの一覧にありません（モデル設定で外したか、画像を読めないモデルです）",
                                "\(facts.modelName) is not in \(provider)'s image models (turned off in the model settings, or it cannot read images)")
                : display.label("\(facts.modelName) は、\(provider) の描画に使うモデルの一覧にありません（モデル設定で外したか、描画に使えないモデルです）",
                                "\(facts.modelName) is not in \(provider)'s drawing models (turned off in the model settings, or it cannot draw)")
        }
    }

    /// The first thing missing, as the drawing field and the head of the guide say it.
    @MainActor func problemSentence(_ display: DisplaySettings) -> String {
        problem.map { sentence($0, display) } ?? ""
    }

    /// Where to make an API key, for the built-in connections only.
    static func keyPage(providerID: String) -> String? {
        switch providerID {
        case "openai": "platform.openai.com/api-keys"
        case "anthropic": "console.anthropic.com"
        case "gemini": "aistudio.google.com/apikey"
        case "nvidia": "build.nvidia.com"
        case "ollama-cloud": "ollama.com/settings/keys"
        default: nil
        }
    }
}

/// The iPhone's "描く準備": names the model the iPhone draws with, shows each step it needs, and offers the nearest fix.
@MainActor struct PhoneDrawGuideView: View {
    @Bindable var model: AppModel
    let purpose: PhoneDrawPurpose
    /// Drawing is possible: the caller goes back to what the person was doing.
    let onReady: () -> Void
    let onOpenSettings: (SettingsSection) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var guide: PhoneDrawGuide?
    @State private var keyEntry = false
    /// "ほかのモデルを選ぶ" opens the model list itself (author 2026-11-28: "モデル選択画面に遷移すべき").
    @State private var choosingModel = false
    @State private var working = false
    @State private var changedNote: String?
    @State private var errorMessage: String?

    private var display: DisplaySettings { model.display }
    private var camera: Bool { purpose == .camera }
    private var defaultReference: String {
        camera ? (model.drawDefaults["image"]?.models.vision ?? "") : (model.drawDefaults["describe"]?.models.stage1 ?? "")
    }

    var body: some View {
        NavigationStack {
            List {
                if let guide { content(guide) }
            }
            .navigationTitle(display.label("描く準備", "Ready to draw"))
            .inkuInlineNavigationTitle()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button { dismiss() } label: { Image(systemName: "xmark") } }
            }
            // Runs on appear, including after a pushed page is popped, and when the connections or the default change.
            .task(id: "\(model.providerSettingsRevision):\(defaultReference)") { await refresh() }
            .sheet(isPresented: $choosingModel, onDismiss: { Task { await refresh() } }) {
                BatchModelPickerView(model: model, initialReference: defaultReference, immediateSelection: true,
                                     title: camera ? display.label("画像を読むモデルを選ぶ", "Choose the image model")
                                                   : display.label("描くモデルを選ぶ", "Choose the drawing model"),
                                     purpose: camera ? "vision" : "llm") { reference in
                    try model.setPhoneDrawModel(reference, purpose: purpose)
                    changedNote = display.label("描くときのデフォルトを \(model.modelDisplayName(reference)) に替えました",
                                                "Changed the drawing default to \(model.modelDisplayName(reference))")
                }
                .inkuPhoneFrontText(true, textScale: display.preferences.textScale)
            }
            .sheet(isPresented: $keyEntry, onDismiss: { Task { await refresh() } }) {
                if let guide {
                    PhoneDrawKeySheet(model: model, providerID: guide.facts.providerID ?? "", providerName: guide.facts.providerName)
                        .inkuPhoneFrontText(true, textScale: display.preferences.textScale)
                }
            }
        }
    }

    private func refresh() async { guide = await model.phoneDrawGuide(purpose: purpose) }

    @ViewBuilder private func content(_ guide: PhoneDrawGuide) -> some View {
        Section {
            if guide.ready {
                Label(display.label("描けます", "Ready to draw"), systemImage: "checkmark.circle.fill")
                    .foregroundStyle(.green).font(.headline)
                Button {
                    dismiss(); onReady()
                } label: {
                    Text(camera ? display.label("撮影する", "Take a photo") : display.label("描く欄に戻る", "Back to the drawing field"))
                        .frame(maxWidth: .infinity)
                }.buttonStyle(.borderedProminent)
            } else {
                Label(display.label("まだ描けません", "Not ready to draw yet"), systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.orange).font(.headline)
                Text(guide.problemSentence(display)).foregroundStyle(.secondary)
            }
            if let changedNote { Text(changedNote).font(.footnote).foregroundStyle(.secondary) }
            if let errorMessage { Text(errorMessage).font(.footnote).foregroundStyle(.red) }
        }
        if let shortcut = guide.shortcut { shortcutSection(shortcut) }
        Section(camera ? display.label("今の画像を読むモデル", "Current image model") : display.label("今の描くモデル", "Current drawing model")) {
            if guide.facts.reference.isEmpty {
                Text(display.label("選ばれていません", "Not chosen")).foregroundStyle(.secondary)
            } else {
                VStack(alignment: .leading, spacing: 2) {
                    Text(guide.facts.modelName)
                    Text(guide.facts.reference).font(.caption.monospaced()).foregroundStyle(.secondary).textSelection(.enabled)
                }
            }
            ForEach(guide.steps, id: \.kind) { step in
                VStack(alignment: .leading, spacing: 6) {
                    Label {
                        Text(guide.sentence(step, display))
                    } icon: {
                        Image(systemName: step.done ? "checkmark.circle.fill" : "xmark.circle.fill")
                            .foregroundStyle(step.done ? .green : .red)
                    }
                    if step.kind == guide.problem?.kind { fix(step, guide) }
                }
            }
        }
        Section {
            Button(display.label("ほかのモデルを選ぶ", "Choose another model")) { choosingModel = true }
            Button(display.label("モデル設定をすべて開く", "Open all model settings")) {
                dismiss(); onOpenSettings(.models)
            }.font(.footnote)
        }
    }

    private func shortcutSection(_ shortcut: PhoneDrawGuide.Shortcut) -> some View {
        Section(display.label("すぐ描けます", "Draw right away")) {
            VStack(alignment: .leading, spacing: 2) {
                Text(shortcut.modelName)
                if !shortcut.fetchesCatalog {
                    Text(shortcut.reference).font(.caption.monospaced()).foregroundStyle(.secondary)
                }
                Text(shortcut.fetchesCatalog
                     ? display.label("サインイン済み。モデルの一覧を取り直して使います。", "Signed in. The model list is fetched again first.")
                     : shortcut.publishes ? display.label("サインイン済み。公開して使います。", "Signed in. It will be published and used.")
                                          : display.label("サインイン済み。", "Signed in."))
                    .font(.footnote).foregroundStyle(.secondary)
            }
            HStack {
                Button(display.label("このモデルで描く", "Draw with this model")) { Task { await use(shortcut) } }
                    .disabled(working || model.isBusy)
                if working { Spacer(); ProgressView() }
            }
        }
    }

    private func use(_ shortcut: PhoneDrawGuide.Shortcut) async {
        working = true; errorMessage = nil; changedNote = nil
        defer { working = false }
        do {
            let reference = try await model.usePhoneDrawShortcut(shortcut, purpose: purpose)
            let name = shortcut.fetchesCatalog ? model.modelDisplayName(reference) : shortcut.modelName
            changedNote = display.label("描くときのデフォルトを \(name) に替えました",
                                        "Changed the drawing default to \(name)")
        } catch { errorMessage = model.failureMessage(error) }
        await refresh()
    }

    /// One fix, on the first step not done only.
    @ViewBuilder private func fix(_ step: PhoneDrawGuide.Step, _ guide: PhoneDrawGuide) -> some View {
        switch step.kind {
        case .key:
            Button(display.label("\(guide.facts.providerName) の API キーを入れる", "Enter the \(guide.facts.providerName) API key")) {
                keyEntry = true
            }
            if let page = PhoneDrawGuide.keyPage(providerID: guide.facts.providerID ?? "") {
                Text(display.label("キーは \(page) で作れます。", "Make a key at \(page).")).font(.footnote).foregroundStyle(.secondary)
            }
        case .signIn:
            NavigationLink(display.label("ChatGPT にサインインする", "Sign in to ChatGPT")) {
                Form { ChatGPTPlanSettingsView(model: model) {} }.formStyle(.grouped)
                    .navigationTitle("ChatGPT").inkuInlineNavigationTitle()
            }
        case .chosen, .connection, .model:
            Button(display.label("ほかのモデルを選ぶ", "Choose another model")) { choosingModel = true }
        }
    }
}

/// A small sheet for one connection's API key (the key of the model being fixed, not the whole settings page).
@MainActor private struct PhoneDrawKeySheet: View {
    @Bindable var model: AppModel
    let providerID: String
    let providerName: String
    @Environment(\.dismiss) private var dismiss
    @State private var key = ""
    @State private var settings = SettingsModel()
    @State private var saving = false
    @State private var errorMessage: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    SecureField(model.display.label("API キー", "API key"), text: $key).autocorrectionDisabled()
                    if let page = PhoneDrawGuide.keyPage(providerID: providerID) {
                        Text(model.display.label("キーは \(page) で作れます。", "Make a key at \(page).")).font(.footnote).foregroundStyle(.secondary)
                    }
                    if let errorMessage { Text(errorMessage).font(.footnote).foregroundStyle(.red) }
                } header: { Text(model.display.label("\(providerName) の API キー", "\(providerName) API key")) }
            }
            .inkuInlineNavigationTitle()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(model.display.label("閉じる", "Close")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(model.display.label("保存", "Save")) { Task { await save() } }
                        .disabled(saving || key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
    }

    private func save() async {
        saving = true; errorMessage = nil
        defer { saving = false }
        do {
            try await settings.saveProviderCredential(providerID: providerID, key: key, model: model)
            dismiss()
        } catch { errorMessage = model.failureMessage(error) }
    }
}
