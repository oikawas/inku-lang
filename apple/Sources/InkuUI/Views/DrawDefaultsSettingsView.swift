import SwiftUI
import InkuHost

@MainActor struct DrawDefaultsSettingsView: View {
    @Bindable var model: AppModel
    @State private var draft: [String: DrawOptions] = [:]
    @State private var pickerTab: String?
    @State private var lastEditedTab: String?
    @State private var validationFailed = false
    @State private var providers: [ProviderSettings] = []
    @State private var hostSettings: HostSettings?
    @State private var loaded = false
    @Environment(\.inkuPhoneLayout) private var phone
    /// The iPhone draws one work at a time, from words or from a photo; the batches' saved defaults stay.
    static func tabs(phone: Bool) -> [String] { phone ? ["describe", "image"] : ["describe", "image", "batch_text", "batch_image"] }
    private var tabs: [String] { Self.tabs(phone: phone) }
    static func optionKeys(tab: String) -> [String] {
        let image = tab == "image" || tab == "batch_image"
        return DrawOptionsCore.keys.filter { !image || !["route", "sketch", "composition", "kotei", "placement", "wild"].contains($0) }
    }
    private func imageTab(_ tab: String) -> Bool { tab == "image" || tab == "batch_image" }
    private func copy(_ key: String, _ fallback: String) -> String { model.display.webCopy(key, fallback) }
    private func binding<T>(_ tab: String, _ path: WritableKeyPath<DrawOptions, T>) -> Binding<T> {
        Binding(get: { options(tab)[keyPath: path] }, set: { value in
            if draft[tab] == nil { draft[tab] = options(tab) }
            draft[tab]?[keyPath: path] = value
            commit(tab)
        })
    }
    private func options(_ tab: String) -> DrawOptions {
        draft[tab] ?? model.drawDefaults[tab] ?? DrawOptionsCore.release[tab] ?? .empty
    }
    private func tabTitle(_ tab: String) -> String {
        switch tab {
        case "describe": copy("drawDefaultsDescribe", "記述")
        case "image": copy("drawDefaultsImage", "画像")
        case "batch_text": copy("drawDefaultsBatchText", "記述のバッチ")
        default: copy("drawDefaultsBatchImage", "画像フォルダ")
        }
    }
    private func hint(_ tab: String) -> String {
        if phone {
            return imageTab(tab) ? model.display.label("「作る」のカメラで、写真から描くとき。", "Drawing from a photo taken with the camera in Create.")
                : model.display.label("「作る」に書いた言葉から描くとき。", "Drawing from the words written in Create.")
        }
        return switch tab {
        case "describe": copy("drawDefaultsHintDescribe", "「記述」タブで 1 作品を描くとき。")
        case "image": copy("drawDefaultsHintImage", "「画像」タブで 1 枚の画像から描くとき。")
        case "batch_text": copy("drawDefaultsHintBatchText", "「バッチ」タブで記述を 1 行ずつ描くとき。")
        default: copy("drawDefaultsHintBatchImage", "「バッチ」タブで画像フォルダの画像を順に描くとき。")
        }
    }
    var body: some View {
        // The presenters go on one section only. A modifier on a group of form sections is handed to every section,
        // and on an iPhone, where each tab is its own section, five sheets watched one state: the first choice of a
        // model opened one and another closed it at once (author 2026-11-09).
        //
        // On an iPhone the form makes a section only once it scrolls into view, so presenters on the last section did
        // nothing until it was seen: the model rows opened no sheet, and the first scroll down read the saved defaults
        // over the edits made above (author 2026-11-13). Each section now carries the read and the sheet of its own
        // tab, which only its own row opens.
        if phone {
            Section { saveExplanation }
            phoneSections
        } else {
            presenters(wideBody)
        }
    }

    /// The unsaved edits are read once, by whichever part shows first. On an iPhone the catalog and canvas lists are
    /// pages pushed over this one, and coming back appears again; reading the saved defaults then threw the other
    /// edits away (author 2026-11-09).
    private var loader: DrawDefaultsLoader {
        DrawDefaultsLoader(revision: model.providerSettingsRevision, load: {
            if !loaded { draft = model.drawDefaults; loaded = true }
        }, loadProviders: { await loadProviders() })
    }

    private func presenters<Content: View>(_ content: Content) -> some View {
        content
            .modifier(loader)
            .sheet(isPresented: Binding(get: { pickerTab != nil }, set: { if !$0 { pickerTab = nil } })) {
                if let tab = pickerTab { modelPicker(tab) }
            }
    }

    private func modelPicker(_ tab: String) -> some View {
        BatchModelPickerView(model: model, initialReference: imageTab(tab) ? options(tab).models.vision : options(tab).models.stage1,
            immediateSelection: true, purpose: imageTab(tab) ? "vision" : "llm", onSelection: { reference in
                // A tab without an unsaved edit yet starts from what is shown, as the other controls do;
                // before, the choice fell on nothing and was lost.
                if draft[tab] == nil { draft[tab] = options(tab) }
                if imageTab(tab) { draft[tab]?.models.vision = reference }
                else { draft[tab]?.models.stage1 = reference; draft[tab]?.models.stage2 = reference }
                commit(tab)
            })
    }

    /// iPhone (ios-app step 7d, the author's request): one control per row, each in the form a choice of its kind
    /// takes on iOS — a switch for on and off, a segmented control for the two ways of drawing, a list page for
    /// the catalogs and the canvases, and a row that opens the model choice. One tab is one section.
    private var phoneSections: some View {
        ForEach(tabs, id: \.self) { tab in
            Section {
                if Self.optionKeys(tab: tab).contains("route") {
                    VStack(alignment: .leading, spacing: 6) {
                        Text(copy("drawDefaultsRoute", "描き方"))
                        Picker(copy("drawDefaultsRoute", "描き方"), selection: binding(tab, \.route)) {
                            Text(copy("drawDefaultsRead", "言葉で描く")).tag("read_and_draw")
                            Text(copy("drawDefaultsStages", "型で描く")).tag("stages")
                        }.pickerStyle(.segmented).labelsHidden()
                    }
                    Toggle(copy("sketchLabel", "写生"), isOn: switchBinding(tab, \.sketch))
                    Toggle(copy("drawDefaultsComposition", "構図・法則・配色"), isOn: switchBinding(tab, \.composition))
                    notationPicker(tab)
                    // The process words (P9, 2026-12-06): set only here, for the two tabs that draw from words.
                    Toggle(copy("drawDefaultsKotei", "工程の語"), isOn: switchBinding(tab, \.kotei))
                    Toggle(copy("wildButton", "筆致制限を外す"), isOn: switchBinding(tab, \.wild))
                }
                catalogPicker(tab).inkuListPickerStyle()
                canvasPicker(tab).inkuListPickerStyle()
                Button { pickerTab = tab } label: {
                    HStack {
                        Text(imageTab(tab) ? copy("drawDefaultsVision", "画像を読むモデル") : copy("drawDefaultsModel", "描画モデル"))
                            .foregroundStyle(.primary).fixedSize()
                        Spacer()
                        // Two lines: at the iPhone settings' 17-point text a service and model name no longer fit one
                        // (2026-11-12, "NVIDIA NIM / google/gemma…").
                        Text(shownModelName(tab))
                            .foregroundStyle(.secondary).lineLimit(2).multilineTextAlignment(.trailing)
                        Image(systemName: "chevron.right").inkuFont(12).foregroundStyle(.tertiary)
                    }.contentShape(Rectangle())
                }.buttonStyle(.plain)
                // The sheet sits on the row that opens it: a modifier on a section is handed to each of its rows, and
                // six sheets on one press left the first press unanswered (screen check, Build 154). The row is on
                // screen when pressed, so its sheet is in place.
                .sheet(isPresented: Binding(get: { pickerTab == tab }, set: { if !$0 && pickerTab == tab { pickerTab = nil } })) {
                    modelPicker(tab)
                }
                .task(id: model.providerSettingsRevision) { await loadProviders() }
            } header: {
                if tab == tabs[0] { Text(tabTitle(tab)).modifier(loader) }
                else { Text(tabTitle(tab)) }
            } footer: {
                VStack(alignment: .leading, spacing: 4) {
                    Text(hint(tab))
                    saveMessage(tab)
                }
            }
            // The first read, on whichever row shows first (handed to every row; it reads once).
            .onAppear { if !loaded { draft = model.drawDefaults; loaded = true } }
        }
    }

    private var saveExplanation: some View {
        Text(phone ? model.display.label("変えるとすぐに保存し、次に「作る」で描く時から使います。", "Changes are saved at once and used the next time you draw with Create.")
             : model.display.localized("値を変えるとすぐに保存します。記述と記述のバッチは次に「新規作成」を押すと反映されます。"))
            .foregroundStyle(.secondary)
    }

    @ViewBuilder private func saveMessage(_ tab: String) -> some View {
        if lastEditedTab == tab, validationFailed || model.display.drawDefaultsSaveFailed {
            VStack(alignment: .leading, spacing: 4) {
                Text(copy("drawDefaultsSaveFailed", "デフォルトを保存できませんでした。")).foregroundStyle(.red)
                Button { commit(tab) } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("もう一度保存")) }
                    .buttonStyle(.borderless)
            }
        }
    }

    private func commit(_ tab: String) {
        lastEditedTab = tab
        do { try model.saveDrawDefaults(draft); validationFailed = false }
        catch { validationFailed = true }
    }

    private func switchBinding(_ tab: String, _ path: WritableKeyPath<DrawOptions, String>) -> Binding<Bool> {
        let value = binding(tab, path)
        return Binding(get: { value.wrappedValue == "on" }, set: { value.wrappedValue = $0 ? "on" : "off" })
    }

    private func notationPicker(_ tab: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(copy("drawDefaultsPlacement", "位置の書き方"))
            Picker(copy("drawDefaultsPlacement", "位置の書き方"), selection: binding(tab, \.placement)) {
                Text(copy("placementWords", "言葉と数")).tag("words")
                Text(copy("placementNumbers", "数だけ")).tag("numbers")
            }.pickerStyle(.menu).labelsHidden()
            Text(copy("drawDefaultsPlacementHint", "「言葉で描く」で使う位置の書き方です。"))
                .inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
    }

    private func catalogPicker(_ tab: String) -> some View {
        Picker(copy("colorCatalogButton", "色カタログ"), selection: Binding(get: {
            let catalog = options(tab).catalog
            return catalog.mode == "auto" ? "auto" : catalog.id
        }, set: { value in
            if draft[tab] == nil { draft[tab] = options(tab) }
            draft[tab]?.catalog.mode = value == "auto" ? "auto" : "fixed"
            if value != "auto" { draft[tab]?.catalog.id = value }
            commit(tab)
        })) {
            Text(copy("colorCatalogAuto", "記述から自動選択")).tag("auto")
            ForEach(model.catalogs) { Text($0.name).tag($0.id) }
        }
    }

    private func canvasPicker(_ tab: String) -> some View {
        Picker(copy("drawDefaultsCanvas", "キャンバス"), selection: binding(tab, \.canvasAspect)) {
            if imageTab(tab) { Text(copy("imageCanvasAspect", "画像に合わせる")).tag("image") }
            ForEach(model.canvases) { Text($0.name).tag($0.id) }
        }
    }

    private var wideBody: some View {
        Section {
            saveExplanation
            ForEach(tabs, id: \.self) { tab in
                VStack(alignment: .leading, spacing: 8) {
                    Text(tabTitle(tab)).inkuFont(14, weight: .semibold)
                    Text(hint(tab)).inkuFont(12).foregroundStyle(.secondary)
                    if Self.optionKeys(tab: tab).contains("route") {
                        Picker(copy("drawDefaultsRoute", "描き方"), selection: binding(tab, \.route)) {
                            Text(copy("drawDefaultsRead", "言葉で描く")).tag("read_and_draw")
                            Text(copy("drawDefaultsStages", "型で描く")).tag("stages")
                        }
                        togglePicker(copy("sketchLabel", "写生"), tab: tab, path: \.sketch)
                        togglePicker(copy("drawDefaultsComposition", "構図・法則・配色"), tab: tab, path: \.composition)
                        notationPicker(tab)
                        togglePicker(copy("drawDefaultsKotei", "工程の語"), tab: tab, path: \.kotei)
                        togglePicker(copy("wildButton", "筆致制限を外す"), tab: tab, path: \.wild)
                    }
                    catalogPicker(tab)
                    canvasPicker(tab)
                    HStack {
                        Text(imageTab(tab) ? copy("drawDefaultsVision", "画像を読むモデル") : copy("drawDefaultsModel", "描画モデル"))
                        Spacer()
                        Text(shownModelName(tab))
                            .foregroundStyle(.secondary)
                        Button(copy("editButton", "変更")) { pickerTab = tab }
                    }
                    saveMessage(tab)
                    // DrawDefaultsSettings.svelte: what belongs to one tab only, under that tab.
                    if tab == "image" { imageProvenance } else if tab == "batch_text" { batchRetry }
                }.padding(.vertical, 8)
            }
            VStack(alignment: .leading, spacing: 8) {
                Text(copy("workTitleLabel", "作品名")).inkuFont(14, weight: .semibold)
                Text(copy("autoTitleHint", "記述から新しく描く作品に、描く前に記述から作品名を付けます（LLMを1回呼びます）。推敲で作った作品は親の作品名を引き継ぎます。"))
                    .inkuFont(12).foregroundStyle(.secondary)
                Picker(copy("autoTitleLabel", "作品名を自動で付ける"), selection: autoTitleBinding) {
                    Text(copy("drawDefaultsOff", "オフ")).tag(false)
                    Text(copy("drawDefaultsOn", "オン")).tag(true)
                }
            }.padding(.vertical, 8)
        }
    }

    /// ImageProvenanceSettings.svelte.
    private var imageProvenance: some View {
        let display = model.display
        return VStack(alignment: .leading, spacing: 8) {
            Text(copy("imageProvenanceLabel", "来歴")).inkuFont(13, weight: .semibold)
            Text(copy("settingsImageProvenanceDescription", "画像を選ぶと、来歴の欄に次の内容が入ります。入った文は描く前に書き換えられます。"))
                .inkuFont(12).foregroundStyle(.secondary)
            Toggle(copy("settingsImageProvenanceFileName", "ファイル名を来歴に入れる"), isOn: Binding(
                get: { display.preferences.imageIncludeFileName ?? true },
                set: { display.preferences.imageIncludeFileName = $0 }))
            Toggle(copy("settingsImageProvenanceExif", "Exifを来歴に入れる"), isOn: Binding(
                get: { display.preferences.imageIncludeExif ?? true },
                set: { display.preferences.imageIncludeExif = $0 }))
            Text(copy("settingsImageProvenanceExifNote", "撮影した位置（GPS）は入れません。来歴は作品と一緒に保存され、共有した相手にも見えます。"))
                .inkuFont(12).foregroundStyle(.secondary)
        }.padding(.top, 8)
    }

    /// BatchRetrySettings.svelte.
    private var batchRetry: some View {
        @Bindable var display = model.display
        return VStack(alignment: .leading, spacing: 8) {
            Text(copy("settingsBatchRetryLabel", "バッチの再試行")).inkuFont(13, weight: .semibold)
            Text(copy("settingsBatchRetryDescription", "バッチが一巡したあと、失敗した行だけをもう一度描きます。0なら再試行しません。中断したときは再試行しません。"))
                .inkuFont(12).foregroundStyle(.secondary)
            HStack {
                Text(copy("settingsBatchRetryCount", "再試行の回数"))
                Spacer()
                Stepper(value: $display.preferences.batchRetries, in: 0...5) {
                    Text("\(display.preferences.batchRetries)").monospacedDigit()
                }.fixedSize()
            }
        }.padding(.top, 8)
    }

    /// Web `autoTitleSettings.setEnabled`: saved at once, off by default.
    private var autoTitleBinding: Binding<Bool> {
        Binding(get: { model.display.preferences.autoTitle }, set: { model.display.preferences.autoTitle = $0 })
    }

    /// The model the tab draws with: its unsaved edit, or else the saved or release default the other rows show.
    private func shownModel(_ tab: String) -> String {
        let models = options(tab).models
        return (imageTab(tab) ? models.vision : models.stage1) ?? ""
    }

    private func modelName(_ reference: String) -> String {
        ModelNaming(providers: providers, stageProvider: model.stageDefaultProviderID, language: model.display.preferences.language).displayName(reference)
    }

    /// Android `drawDefaultModelName` (author 2026-11-27: "core ＋使えなければ未設定"): the tab's model, or "Not set"
    /// when this device cannot choose it for the tab's purpose (iPad Build 418 showed "SIWC / gpt-6.2-sol" with no
    /// ChatGPT model published).
    private func shownModelName(_ tab: String) -> String {
        let reference = shownModel(tab)
        guard let hostSettings else { return modelName(reference) }
        guard !reference.isEmpty, SettingsModel.isRegisteredModelAvailable(reference, purpose: imageTab(tab) ? "vision" : "llm",
                                                                         settings: hostSettings, facts: model.routingFacts) else {
            return model.display.localized("未設定")
        }
        return modelName(reference)
    }

    private func loadProviders() async {
        let settings = await model.hostSettings()
        hostSettings = settings
        providers = settings.providers
    }
    private func togglePicker(_ title: String, tab: String, path: WritableKeyPath<DrawOptions, String>) -> some View {
        Picker(title, selection: binding(tab, path)) {
            Text(copy("drawDefaultsOff", "オフ")).tag("off")
            Text(copy("drawDefaultsOn", "オン")).tag("on")
        }
    }
}

/// The page's first read and its services' names, on whichever part of the page shows first.
private struct DrawDefaultsLoader: ViewModifier {
    let revision: Int
    let load: () -> Void
    let loadProviders: () async -> Void

    func body(content: Content) -> some View {
        content
            .onAppear(perform: load)
            .task(id: revision) { await loadProviders() }
    }
}
