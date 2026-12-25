import InkuExport
import SwiftUI

extension DisplayPreferences {
    var exportDefaults: ExportConfiguration {
        if let exportConfiguration { return exportConfiguration.normalized() }
        var options = ExportOptions()
        options.pixelHeight = exportHeight; options.svgProfile = exportProfile
        return ExportConfiguration(options: options, resolution: exportHeight).normalized()
    }

    public var animationDefaults: ExportConfiguration {
        if let animationExportConfiguration { return animationExportConfiguration.normalized() }
        var value = exportDefaults
        if value.options.format != .apng && value.options.format != .gif { value.options.format = .apng }
        if exportConfiguration == nil { value.resolution = 1080 }
        return value.normalized()
    }
}

@MainActor
struct ExportSettingsView: View {
    @Bindable var model: AppModel
    @Environment(InkuFileDialogs.self) private var fileDialogs: InkuFileDialogs?
    @State private var configuration: ExportConfiguration
    @State private var animationConfiguration: ExportConfiguration
    @State private var templates: [ExportTemplate]
    @State private var savedTemplates: [ExportTemplate]
    @State private var page: String
    @Environment(\.inkuPhoneLayout) private var phone
    @State private var animationMode = "layer"
    @State private var templateError: String?
    @State private var pendingSavedTemplateID: String?
    @State private var authorDraft: String

    init(model: AppModel, openingClipboard: Bool = false) {
        self.model = model
        _page = State(initialValue: openingClipboard ? "clipboard" : "destination")
        _configuration = State(initialValue: model.display.preferences.exportDefaults)
        _animationConfiguration = State(initialValue: model.display.preferences.animationDefaults)
        _authorDraft = State(initialValue: model.display.preferences.exportDefaults.options.watermark.author)
        _templates = State(initialValue: ExportTemplate.normalized(model.display.preferences.exportTemplates))
        _savedTemplates = State(initialValue: ExportTemplate.normalized(model.display.preferences.exportTemplates))
    }

    /// The status bar PNG menu and the macOS wording exist only on the Mac; iPhone and iPad name the export screen instead.
    var templatesDescription: String {
        if let phone = Self.phoneWording(isMac: Self.isMac) { return model.display.label(phone.templatesJA, phone.templatesEN) }
        return model.display.webCopy("settingsExportTemplatesDescription", "ステータスバーのPNGメニューに表示する保存形式を管理します。Y軸の高さをピクセル数で指定します。")
    }

    var additionalSettingsTitle: String {
        if let phone = Self.phoneWording(isMac: Self.isMac) { return model.display.label(phone.additionalJA, phone.additionalEN) }
        return model.display.label("macOSの補助設定", "Additional macOS settings")
    }

    #if os(macOS)
    nonisolated static let isMac = true
    #else
    nonisolated static let isMac = false
    #endif

    nonisolated static func phoneWording(isMac: Bool) -> (templatesJA: String, templatesEN: String, additionalJA: String, additionalEN: String)? {
        isMac ? nil : ("書き出し画面に表示するPNGの保存形式を管理します。Y軸の高さをピクセル数で指定します。",
                       "Manage the PNG save formats shown on the export screen. The y-axis height is specified in pixels.",
                       "書き出しの追加設定", "Additional export settings")
    }

    /// The iPhone shares a picture as a card and writes no other file: it has these two pages, one under the other.
    private func shows(_ name: String) -> Bool { phone ? ["card", "watermark"].contains(name) : page == name }

    var body: some View {
        @Bindable var display = model.display
        return Group {
            if !phone {
            Section {
                InkuSegmentedButtons(options: [("destination", model.display.webCopy("settingsExportNavDestination", "保存先")), ("png", model.display.webCopy("settingsExportNavPng", "PNG")),
                                               ("animation", model.display.webCopy("settingsExportNavAnimation", "アニメーション")), ("card", model.display.webCopy("settingsExportNavCard", "共有カード")),
                                               ("watermark", model.display.label("電子透かし", "Watermark")), ("clipboard", model.display.webCopy("settingsTabClipboard", "クリップボード"))],
                                     selection: $page)
            }
            }
            if shows("destination") {
            Section(model.display.localized("保存先")) {
                Text(configuration.destinationName.map { model.display.localizedFormat("保存先: %@", $0) } ?? model.display.localized("書き出すときに保存先を選択します。"))
                    .foregroundStyle(.secondary)
                HStack {
                    Button(model.display.localized("保存先フォルダーを選択…")) { chooseDestination() }
                    if configuration.destinationBookmark != nil {
                        Button(model.display.localized("解除")) { configuration.destinationBookmark = nil; configuration.destinationName = nil }
                    }
                }
            }
            }
            if shows("png") {
            Section(model.display.webCopy("settingsExportTemplatesTitle", "PNG保存テンプレート")) {
                Text(templatesDescription)
                    .inkuFont(13).foregroundStyle(.secondary)
                ForEach($templates) { $template in
                    VStack(alignment: .leading, spacing: 8) {
                        TextField(model.display.webCopy("settingsExportTemplateName", "テンプレート名"), text: $template.name)
                            .onSubmit { submitTemplate(template) }
                        TextField(model.display.webCopy("settingsExportTemplateDescription", "説明"), text: descriptionField($template),
                                  prompt: Text(model.display.webCopyFormat("pngYAxisDescription", "PNG / Y軸 %@px", template.pixelHeight)))
                            .onSubmit { submitTemplate(template) }
                        numberRow(model.display.webCopy("settingsExportTemplateHeight", "Y軸の高さ"), value: $template.pixelHeight, range: 64...12000)
                        HStack {
                            if templateIsDirty(template) {
                                Button { saveTemplate(template) } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("保存")) }.disabled(templateValidation(template) != nil)
                                Button(model.display.webCopy("settingsExportTemplateReset", "変更を戻す")) { resetTemplate(template.id) }
                            } else {
                                Button(model.display.localized("削除"), role: .destructive) { removeTemplate(template.id) }
                            }
                        }
                        if templateIsDirty(template) {
                            Text(templateValidation(template) ?? model.display.webCopy("settingsExportTemplateUnsaved", "未保存の変更"))
                                .inkuFont(12).foregroundStyle(templateValidation(template) == nil ? Color.secondary : Color.red)
                        }
                    }
                }
                Button(model.display.localized("テンプレートを追加")) { addTemplate() }.disabled(templates.count >= 20)
            }
            Section(model.display.webCopy("settingsExportLabel", "書き出し")) {
                Text(model.display.label("この端末で次に書き出す作品の既定値です。", "Defaults for works exported next on this device."))
                    .inkuFont(13).foregroundStyle(.secondary)
                Toggle(model.display.webCopy("settingsPngAlpha", "白背景時アルファチャンネルを有効にする"),
                       isOn: $display.preferences.singleWorkPNGTransparent).inkuCheckboxStyle()
            }
            Section {
                DisclosureGroup(additionalSettingsTitle) {
                    Picker(model.display.localized("形式"), selection: $configuration.options.format) {
                        ForEach(SavedExportFormat.allCases, id: \.self) { Text(model.display.localized($0.title)).tag($0) }
                    }
                    Picker(model.display.localized("SVGプロファイル"), selection: $configuration.options.svgProfile) {
                        Text(model.display.localized("表示用")).tag("display"); Text(model.display.localized("編集用")).tag("editable"); Text(model.display.localized("互換用")).tag("compat"); Text(model.display.localized("ライブ用")).tag("live")
                    }
                    resolutionFields($configuration)
                    Toggle(model.display.label("複数作品PNGの透明部分を白にする", "Paint transparent areas white in multiple-work PNGs"), isOn: $configuration.options.pngAlphaWhite).inkuCheckboxStyle()
                }
            }
            }
            if shows("animation") {
            Section(model.display.webCopy("settingsAnimationExportTitle", "アニメーションの書き出し")) {
                Text(model.display.webCopy("settingsAnimationExportDescription", "1作品はレイヤーの進行として、複数作品は作品間の切り替えとして書き出します。"))
                    .inkuFont(13).foregroundStyle(.secondary)
                InkuSegmentedButtons(options: [("layer", model.display.webCopy("settingsExportAnimationLayer", "1作品（レイヤー）")),
                                               ("transition", model.display.webCopy("settingsExportAnimationTransition", "複数作品（切り替え）"))], selection: $animationMode)
                Picker(model.display.webCopy("settingsAnimationFormat", "フォーマット"), selection: $animationConfiguration.options.format) {
                    Text(model.display.webCopy("animationFormatApng", "PNGアニメーション（APNG・可逆圧縮）")).tag(SavedExportFormat.apng)
                    Text(model.display.webCopy("animationFormatGif", "GIFアニメーション（256色）")).tag(SavedExportFormat.gif)
                }.inkuChoicePickerStyle()
                if animationMode == "transition" {
                Picker(model.display.webCopy("settingsAnimationPattern", "切り替えパターン"), selection: $animationConfiguration.options.transition) {
                    Text(model.display.webCopy("animationPatternCut", "カット")).tag("cut")
                    Text(model.display.webCopy("animationPatternCrossfade", "クロスフェード")).tag("crossfade")
                    Text(model.display.webCopy("animationPatternFadeWhite", "白を介したフェード")).tag("fade_white")
                    Text(model.display.webCopy("animationPatternSlide", "横スライド")).tag("slide")
                }
                secondsRow(model.display.webCopy("settingsAnimationHold", "表示ウェイト"), value: $animationConfiguration.options.holdSeconds)
                Text(model.display.webCopy("settingsAnimationHoldHint", "各作品を表示する秒数")).inkuFont(12).foregroundStyle(.secondary)
                } else {
                Toggle(model.display.webCopy("settingsAnimationShowDdl", "DDL を並べる"), isOn: $animationConfiguration.options.showDDL).inkuCheckboxStyle()
                secondsRow(model.display.webCopy("settingsAnimationLayerInterval", "レイヤーの間隔"), value: $animationConfiguration.options.layerIntervalSeconds)
                Text(model.display.webCopy("settingsAnimationLayerIntervalHint", "各フレームを表示する秒数")).inkuFont(12).foregroundStyle(.secondary)
                Picker(model.display.webCopy("settingsAnimationLayerReplay", "繰り返し方"), selection: $animationConfiguration.options.layerReplay) {
                    Text(model.display.webCopy("animationLayerReplayRestart", "最初に戻る")).tag("restart")
                    Text(model.display.webCopy("animationLayerReplayReverse", "逆に再生する")).tag("reverse")
                    Text(model.display.webCopy("animationLayerReplayOnce", "最初だけ再生する")).tag("once")
                }.inkuChoicePickerStyle()
                }
                resolutionFields($animationConfiguration, animation: true)
            }
            }
            if shows("card") {
            Section(model.display.webCopy("settingsCardExportTitle", "カード書き出し")) {
                Toggle(model.display.webCopy("settingsCardSeal", "「inku」の刻印を入れる"), isOn: $configuration.options.cardSeal).inkuCheckboxStyle()
                Toggle(model.display.webCopy("settingsCardIncludeTitle", "題を入れる"), isOn: $configuration.options.cardIncludeTitle).inkuCheckboxStyle()
                Toggle(model.display.webCopy("settingsCardIncludeDate", "日付を入れる"), isOn: $configuration.options.cardIncludeDate).inkuCheckboxStyle()
                Toggle(model.display.webCopy("settingsCardIncludeModel", "モデルを入れる"), isOn: $configuration.options.cardIncludeModel).inkuCheckboxStyle()
            }
            }
            if shows("watermark") {
            Section(model.display.webCopy("settingsWatermarkTitle", "電子透かし")) {
                Text(model.display.label(
                    "書き出す SVG・PNG に共通 core で見えない来歴メタデータを埋め込みます。インスタンスやホストを特定し得る項目は既定でオフです。",
                    "Embeds invisible provenance metadata into exported SVG and PNG files via the shared core. Instance-identifying fields are off by default."
                )).inkuFont(12).foregroundStyle(.secondary)
                Toggle(model.display.webCopy("settingsWatermarkEnabled", "電子透かしを付ける"), isOn: $configuration.options.watermark.enabled).inkuCheckboxStyle()
                if configuration.options.watermark.enabled {
                    Toggle(model.display.label("描画ハッシュ（render_hash）を含める", "Include work digest hash"), isOn: $configuration.options.watermark.includeRenderHash).inkuCheckboxStyle()
                    Toggle(model.display.label("作品 ID（インスタンス UUID）を含める", "Include work ID (instance UUID)"), isOn: $configuration.options.watermark.includeWorkId).inkuCheckboxStyle()
                    Toggle(model.display.label("制作日時（UTC）を含める", "Include saved date and time (UTC)"), isOn: $configuration.options.watermark.includeCreatedAt).inkuCheckboxStyle()
                    Toggle(model.display.label("書き出し種別（svg / png / card）を含める", "Include export kind (svg / png / card)"), isOn: $configuration.options.watermark.includeExportKind).inkuCheckboxStyle()
                    Toggle(model.display.label("書き出し画像の右下に控えめな署名を表示する", "Show subtle corner signature on exported pictures"), isOn: $configuration.options.watermark.visible).inkuCheckboxStyle()
                    let author = model.display.label("作者名（任意）", "Author name (optional)")
                    if phone {
                        TextField(author, text: $configuration.options.watermark.author)
                    } else {
                        HStack {
                            TextField(author, text: $authorDraft).onSubmit { saveAuthor() }
                            Button { saveAuthor() } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("保存")) }
                                .disabled(authorDraft == configuration.options.watermark.author)
                        }
                    }
                }
            }
            }
            if shows("clipboard") { clipboard }
            if let templateError { Text(model.display.message(templateError)).foregroundStyle(.red).textSelection(.enabled) }
            if let error = model.display.saveError {
                Text(model.display.message(error)).foregroundStyle(.red).textSelection(.enabled)
                Button(model.display.localized("もう一度保存")) {
                    model.display.retrySave()
                    if model.display.saveError == nil { synchronizeTemplates() }
                }
            }
        }
        .onChange(of: configuration) { _, _ in
            let defaults = configuration.normalized()
            var preferences = model.display.preferences
            preferences.exportConfiguration = defaults
            preferences.exportHeight = defaults.options.pixelHeight
            preferences.exportProfile = defaults.options.svgProfile
            model.display.preferences = preferences
        }
        .onChange(of: animationConfiguration) { _, _ in
            model.display.preferences.animationExportConfiguration = animationConfiguration.normalized()
        }
        // A save that failed put the preferences back (SettingsView): the page follows them, and typed words stay.
        .onChange(of: model.display.preferences.exportConfiguration) { _, _ in
            let saved = model.display.preferences.exportDefaults
            if !phone, configuration.normalized() != saved { configuration = saved }
        }
        .onChange(of: model.display.preferences.animationExportConfiguration) { _, _ in
            let saved = model.display.preferences.animationDefaults
            if !phone, animationConfiguration.normalized() != saved { animationConfiguration = saved }
        }
        .onChange(of: model.display.preferences.exportTemplates) { _, _ in
            let saved = ExportTemplate.normalized(model.display.preferences.exportTemplates)
            guard saved != savedTemplates else { return }
            savedTemplates = saved
            templates = saved.map { template in templates.first { $0.id == template.id } ?? template }
        }
    }

    private func saveAuthor() {
        guard authorDraft != configuration.options.watermark.author else { return }
        configuration.options.watermark.author = authorDraft
        configuration = configuration.normalized()
        authorDraft = configuration.options.watermark.author
    }

    private func submitTemplate(_ template: ExportTemplate) {
        guard templateIsDirty(template), templateValidation(template) == nil else { return }
        saveTemplate(template)
    }

    private func numberRow(_ label: String, value: Binding<Int>, range: ClosedRange<Int>) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(label)
            Spacer()
            InkuNumberField(display: model.display, label: label, value: value.wrappedValue, rule: InkuNumberRule(range: range)) {
                if let number = $0 { value.wrappedValue = number }
            }
        }
    }

    private func secondsRow(_ label: String, value: Binding<Double>) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(label)
            Spacer()
            SecondsField(display: model.display, label: label, value: value)
        }
    }

    @ViewBuilder private var clipboard: some View {
        let display = model.display
        Section(display.webCopy("settingsTabClipboard", "クリップボード")) {
            Text(display.webCopy("settingsClipboardHint", "")).inkuFont(13).foregroundStyle(.secondary)
        }
        Section(display.webCopy("clipboardFormatLabel", "形式")) {
            Picker(display.webCopy("clipboardFormatLabel", "形式"), selection: Binding(
                get: { display.preferences.clipboardFormat ?? "image" }, set: { display.preferences.clipboardFormat = $0 })) {
                Text(display.webCopy("clipboardFormatImage", "画像だけ")).tag("image")
                Text(display.webCopy("clipboardFormatCard", "カード形式")).tag("card")
            }.labelsHidden()
            .inkuChoicePickerStyle()
            if display.preferences.clipboardFormat == "card" {
                Text(display.webCopy("clipboardFormatCardNote", "カードの印は、「共有カード」の設定を使います。カード形式は保存した作品だけコピーできます。"))
                    .inkuFont(13).foregroundStyle(.secondary)
            }
        }
        Section(display.webCopy("clipboardHeightLabel", "画像の高さ（px）")) {
            Text(display.webCopy("clipboardHeightDescription", "256〜4096。幅は作品やカードの形に合わせて決まります。"))
                .inkuFont(13).foregroundStyle(.secondary)
            HStack {
                InkuNumberField(display: display, label: display.webCopy("clipboardHeightLabel", "画像の高さ（px）"), value: display.preferences.clipboardHeight,
                                rule: InkuNumberRule(range: 256...4096, step: 64)) {
                    if let height = $0 { display.preferences.clipboardHeight = height }
                }
                Spacer()
            }
        }
    }

    private func resolutionFields(_ configuration: Binding<ExportConfiguration>, animation: Bool = false) -> some View {
        Group {
            Picker(animation ? model.display.webCopy("settingsAnimationResolution", "解像度（Y軸）") : model.display.localized("Y軸"), selection: configuration.resolution) {
                ForEach([150, 300, 500, 1080, 2160, 4320], id: \.self) { height in
                    Text(animation ? model.display.webCopy("animationResolution" + ([1080: "1k", 2160: "4k", 4320: "8k"][height] ?? String(height)), "\(height) px") : "\(height)px").tag(height)
                }
                if configuration.wrappedValue.resolution != 0, ![150, 300, 500, 1080, 2160, 4320].contains(configuration.wrappedValue.resolution) {
                    Text("\(configuration.wrappedValue.resolution)px").tag(configuration.wrappedValue.resolution)
                }
                Text(animation ? model.display.webCopy("animationResolutionCustom", "任意指定") : model.display.localized("カスタム")).tag(0)
            }
            if configuration.wrappedValue.resolution == 0 {
                numberRow(animation ? model.display.webCopy("animationCustomHeight", "Y軸ピクセル数") : model.display.localized("カスタムY軸（64〜12000px）"),
                          value: configuration.customHeight, range: 64...12000)
            }
        }
    }

    /// Web `descriptionField`: an automatic description is not words to edit, so the field stays empty and its
    /// placeholder shows it in the display language for the height being typed.
    private func descriptionField(_ template: Binding<ExportTemplate>) -> Binding<String> {
        Binding(get: {
            let value = template.wrappedValue
            let saved = savedTemplates.first(where: { $0.id == value.id && $0.description == value.description }) ?? value
            return ExportTemplate.isAutoPNGDescription(saved.description, pixelHeight: saved.pixelHeight) ? "" : value.description
        }, set: { template.wrappedValue.description = $0 })
    }
    private func templateIsDirty(_ template: ExportTemplate) -> Bool {
        savedTemplates.first(where: { $0.id == template.id }) != template
    }
    private func templateValidation(_ template: ExportTemplate) -> String? {
        if template.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return model.display.webCopy("settingsExportTemplateNameRequired", "テンプレート名を入力してください。") }
        return (64...12000).contains(template.pixelHeight) ? nil : model.display.webCopy("settingsExportTemplateHeightRange", "高さは64〜12000pxで指定してください。")
    }
    private func saveTemplate(_ template: ExportTemplate) {
        if let validation = templateValidation(template) { templateError = validation; return }
        var next = ExportTemplate.normalized(model.display.preferences.exportTemplates)
        guard let index = next.firstIndex(where: { $0.id == template.id }) else { return }
        next[index] = next[index].edited(to: template)
        writeTemplates(next, savedID: template.id)
    }
    private func resetTemplate(_ id: String) {
        guard let saved = savedTemplates.first(where: { $0.id == id }), let index = templates.firstIndex(where: { $0.id == id }) else { return }
        templates[index] = saved
        templateError = nil
    }
    private func addTemplate() {
        var next = ExportTemplate.normalized(model.display.preferences.exportTemplates)
        guard next.count < 20 else { return }
        next.append(.init())
        writeTemplates(next)
    }
    private func removeTemplate(_ id: String) {
        writeTemplates(ExportTemplate.normalized(model.display.preferences.exportTemplates).filter { $0.id != id })
    }
    private func writeTemplates(_ next: [ExportTemplate], savedID: String? = nil) {
        pendingSavedTemplateID = savedID
        model.display.preferences.exportTemplates = ExportTemplate.normalized(next)
        guard model.display.saveError == nil else { templateError = model.display.saveError; return }
        synchronizeTemplates()
        templateError = nil
    }
    private func synchronizeTemplates() {
        let next = ExportTemplate.normalized(model.display.preferences.exportTemplates)
        let dirty = templates.filter { $0.id != pendingSavedTemplateID && templateIsDirty($0) }
        savedTemplates = next
        templates = next.map { saved in dirty.first(where: { $0.id == saved.id }) ?? saved }
        pendingSavedTemplateID = nil
        templateError = nil
    }

    private func chooseDestination() {
        Task {
            guard let url = await fileDialogs?.choose(.folder(message: model.display.localized("書き出し先フォルダーを選択"))) else { return }
            do {
                configuration.destinationBookmark = try InkuFolderBookmark.make(url)
                configuration.destinationName = url.lastPathComponent
                templateError = nil
            } catch { templateError = "保存先を記録できませんでした: \(error.localizedDescription)" }
        }
    }
}

/// Seconds in tenths, from 0.1 to 30.
enum ExportSeconds {
    static let range = 0.1...30.0

    static func parse(_ text: String) -> Double? {
        guard let typed = Double(text.trimmingCharacters(in: .whitespacesAndNewlines)), range.contains(typed) else { return nil }
        return (typed * 10).rounded() / 10
    }
    static func stepped(_ value: Double, by direction: Double) -> Double {
        min(range.upperBound, max(range.lowerBound, ((value * 10).rounded() + direction) / 10))
    }
    static func text(_ value: Double) -> String {
        value.formatted(.number.locale(Locale(identifier: "en_US")).precision(.fractionLength(0...2)))
    }
}

/// `InkuNumberField` for seconds: − and + move by 0.1, and a typed text is taken on Return or on leaving the field.
@MainActor private struct SecondsField: View {
    let display: DisplaySettings
    let label: String
    @Binding var value: Double
    @State private var text: String
    @State private var refused = false
    @FocusState private var focused: Bool

    init(display: DisplaySettings, label: String, value: Binding<Double>) {
        self.display = display
        self.label = label
        _value = value
        _text = State(initialValue: ExportSeconds.text(value.wrappedValue))
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 4) {
                stepButton("−", direction: -1)
                TextField(label, text: $text)
                    .labelsHidden().focused($focused)
                    .textFieldStyle(.roundedBorder).multilineTextAlignment(.center)
                    .inkuFont(12).monospacedDigit().inkuFixedWidth(72)
                    .accessibilityLabel(label)
                    .accessibilityHint(refused ? reason : "")
                    .onSubmit { take() }
                    .onKeyPress(.upArrow) { step(1); return .handled }
                    .onKeyPress(.downArrow) { step(-1); return .handled }
                stepButton("+", direction: 1)
            }
            .inkuEndsEditingOnOutsidePress(isActive: focused) { focused = false }
            if refused { Text(reason).inkuFont(12).foregroundStyle(.red).fixedSize(horizontal: false, vertical: true) }
        }
        .onChange(of: focused) { _, focused in if !focused { take() } }
        .onChange(of: text) { _, _ in refused = false }
        .onChange(of: value) { old, new in if text == ExportSeconds.text(old) { text = ExportSeconds.text(new) } }
    }

    private var reason: String { display.label("0.1〜30 の数を入れてください。", "Enter a number from 0.1 to 30.") }

    private func take() {
        guard text != ExportSeconds.text(value) else { return }
        guard let number = ExportSeconds.parse(text) else { refused = true; return }
        value = number
        text = ExportSeconds.text(number)
    }

    private func step(_ direction: Double) {
        let next = ExportSeconds.stepped(ExportSeconds.parse(text) ?? value, by: direction)
        value = next
        text = ExportSeconds.text(next)
    }

    private func stepButton(_ sign: String, direction: Int) -> some View {
        Button(sign) { step(Double(direction)) }
            .buttonStyle(InkuGhostButtonStyle())
            .accessibilityLabel(InkuNumberField.stepName(label, direction: direction, display: display))
            .disabled(direction < 0 ? value <= ExportSeconds.range.lowerBound : value >= ExportSeconds.range.upperBound)
    }
}
