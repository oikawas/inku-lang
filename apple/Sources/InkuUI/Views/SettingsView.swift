import InkuHost
import SwiftUI
import UniformTypeIdentifiers

enum SettingsSection: String, CaseIterable, Identifiable {
    case display, drawDefaults, examples, demo, models, personalPlan, database, export, plugins, unread, limits, other
    #if !os(macOS)
    case about
    #endif
    /// Names of pages that are now a part of another page (settings-pages.ts `MOVED`): a device that remembers one
    /// opens the page that took it in.
    private static let moved: [String: SettingsSection] = [
        "making": .drawDefaults, "image": .drawDefaults, clipboardName: .export, "native": .display]
    /// The remembered name that also opens the Export page's Clipboard tab.
    static let clipboardName = "clipboard"
    init?(rawValue: String) {
        guard let page = Self.moved[rawValue] ?? Self.allCases.first(where: { $0.rawValue == rawValue }) else { return nil }
        self = page
    }
    /// The iPhone's settings, in the order of its list. A page left out keeps its saved values.
    static let phone: [SettingsSection] = {
        var pages: [SettingsSection] = [.display, .drawDefaults, .examples, .models, .personalPlan, .export, .database]
        #if !os(macOS)
        pages.append(.about)
        #endif
        return pages
    }()
    static func drawingGuidance(hasConnection: Bool) -> SettingsSection {
        hasConnection ? .drawDefaults : .models
    }
    static func demoGuidance(hasConnection: Bool) -> SettingsSection? {
        hasConnection ? nil : .models
    }
    var id: String { rawValue }
    var title: String {
        switch self {
        case .display: "表示と操作"; case .drawDefaults: "描画デフォルト"; case .models: "モデル設定"
        case .examples: "例文"
        case .demo: "デモ"
        case .personalPlan: "ChatGPT でサインイン"
        case .database: "DB設定"; case .plugins: "プラグイン"
        case .export: "書き出し"
        case .unread: "未読語台帳"
        case .limits: "制限値"
        case .other: "その他"
        #if !os(macOS)
        case .about: "inkuについて"
        #endif
        }
    }

    /// SettingsModal.svelte:302-353, the 16 shape before the tab's word. The sections the Web has no tab for
    /// (other, About inku) have none and keep the icon's width blank, so every word starts in line.
    var navIcon: InkuIconName? {
        switch self {
        case .display: .setDisplay; case .drawDefaults: .btnChange; case .examples: .btnExamples; case .demo: .setDemo
        case .personalPlan: .setChatgpt; case .export: .setFileSave
        case .models: .drawingModel; case .database: .setDb; case .limits: .setLimits; case .plugins: .setPlugins
        case .unread: .setUnread
        default: nil
        }
    }

    /// SettingsModal.svelte:183-203 `settingsPage.icon`: the same name's 22 × 22 heading shape before the page title.
    var headingIcon: InkuHeadingIconName? { navIcon.flatMap { InkuHeadingIconName(rawValue: $0.rawValue) } }
}

/// The Mac's and the iPad's pages in their groups (settings-pages.ts `SETTINGS_GROUPS`), without the Web's exhibit,
/// users and log retention, which these apps do not have. "Other" stands where the Web has "Other (server)".
enum SettingsGroup: CaseIterable {
    case display, making, administration, extensions
    #if !os(macOS)
    /// The Mac opens About inku from its menu.
    case about
    #endif

    func pages(detailed: Bool) -> [SettingsSection] {
        switch self {
        case .display: [.display]
        case .making: [.drawDefaults, .examples, .demo, .export]
        case .administration: [.personalPlan, .models, .database, .other] + (detailed ? [.limits] : [])
        case .extensions: detailed ? [.plugins, .unread] : []
        #if !os(macOS)
        case .about: [.about]
        #endif
        }
    }

    /// The heading over the pages; none over a page that stands alone.
    @MainActor func label(_ display: DisplaySettings) -> String? {
        switch self {
        case .display: display.webCopy("settingsCategoryDisplay", "表示")
        case .making: display.webCopy("settingsCategoryMaking", "制作")
        case .administration: display.webCopy("settingsCategoryAdministration", "接続と管理")
        case .extensions: display.webCopy("settingsCategoryExtensions", "拡張と詳細")
        #if !os(macOS)
        case .about: nil
        #endif
        }
    }

    static func shown(detailed: Bool) -> [SettingsGroup] { allCases.filter { !$0.pages(detailed: detailed).isEmpty } }
}

extension DisplayPreferences {
    /// One field of the automatic backup's schedule, as the author set it. It ends the older hourly cycle.
    mutating func editBackupSchedule(_ edit: (inout BackupSchedule) -> Void) throws {
        var schedule = backupSchedule
        edit(&schedule)
        try applyBackupSchedule(schedule)
    }
}

@MainActor struct SettingsView: View {
    @Bindable var model: AppModel
    @Bindable var automation: AutomationModel
    @Bindable var maintenance: LocalMaintenance
    @State private var settings = SettingsModel()
    @Binding var section: SettingsSection
    @FocusState private var closeFocused: Bool
    @State private var confirmRestore = false
    /// The confirmation chose "select a backup": the file dialog opens once the confirmation has closed.
    @State private var restoreRequested = false
    @Environment(InkuFileDialogs.self) private var fileDialogs: InkuFileDialogs?
    @Environment(\.inkuTextScale) private var textScale
    @State private var backupDeleteName: String?
    @State private var backupRestoreName: String?
    @State private var backupRestoreFinal = false
    @State private var backupDraft = BackupSchedule()
    @State private var backupConfigurationError: String?
    /// Why the last change was not saved, while the window that says so is open.
    @State private var unsavedReason: String?
    @State private var trashDeletion: LibraryDeletion?
    @State private var developerTaps = 0
    @State private var developerRevealed = false
    @State private var developerNotice: String?
    private var detailed: Bool { model.display.preferences.settingsDetail == "detailed" }
    var onClose: () -> Void = {}
    /// The iPhone's settings: `SettingsSection.phone` as a list, each pushing its page.
    var phoneLayout = false
    /// The page pushed over the list (`WorkspaceUIState.settingsPhonePage`).
    var phonePage: Binding<SettingsSection?> = .constant(nil)
    /// The iPhone's data page: the rail's drawing log, and the work packs.
    var onOpenDrawingLogs: () -> Void = {}
    var onImportWorkPack: () -> Void = {}
    var onExportAllWorks: () -> Void = {}

    var body: some View {
        Group {
            if phoneLayout { phoneBody } else { wideBody }
        }
        .task(id: section == .models ? model.providerSettingsRevision : nil) {
            guard section == .models else { settings.markCredentialsStale(); return }
            await settings.load(model: model)
        }
        .task(id: developerNotice) {
            guard developerNotice != nil else { return }
            do {
                try await Task.sleep(for: .seconds(3))
                developerNotice = nil
            } catch { }
        }
        .onAppear {
            if [.plugins, .unread, .limits].contains(section) { model.display.preferences.settingsDetail = "detailed" }
            closeFocused = true
        }
        .onChange(of: section) { _, value in
            if [.plugins, .unread, .limits].contains(value) { model.display.preferences.settingsDetail = "detailed" }
        }
        .onDisappear { settings.cancelDiscovery() }
        // SPEC "操作の失敗": the setting goes back, and a window says why. The iPhone keeps its line on the page.
        .onChange(of: model.display.saveFailures) { _, _ in
            guard !phoneLayout else { return }
            let reason = model.display.saveError
            if model.display.returnToSavedPreferences() { unsavedReason = reason }
        }
        .alert(model.display.webCopy("settingSaveFailed", "設定を保存できませんでした"),
               isPresented: Binding(get: { unsavedReason != nil }, set: { if !$0 { unsavedReason = nil } }), presenting: unsavedReason) { _ in
            Button(model.display.localized("閉じる"), role: .cancel) { unsavedReason = nil }
        } message: { reason in
            Text(model.display.label("変える前の設定に戻しました。", "The setting is back to what it was.") + "\n" + model.display.message(reason))
        }
        .alert(model.display.localized("設定を変更できませんでした"), isPresented: Binding(get: { settings.error != nil }, set: { if !$0 { settings.error = nil } })) {
            Button(model.display.localized("閉じる"), role: .cancel) { settings.error = nil }
        } message: {
            Text(model.display.localized(settings.error ?? ""))
        }
        .inkuAsk(model.display.localized("現在の保存データを置き換えます"), isPresented: $confirmRestore) {
            Button(model.display.localized("復元するバックアップを選択…"), role: .destructive) {
                guard !model.isBusy, !automation.isOccupied else { return }
                restoreRequested = true
            }.disabled(model.isBusy || automation.isOccupied)
            Button(model.display.localized("キャンセル"), role: .cancel) {}
        } message: {
            Text(([model.display.localized("現在のデータを残す場合は、先にバックアップを保存してください。")]
                  + model.display.lossByGoingOn(model.lostByRestoring)).joined(separator: "\n"))
        }
        .onChange(of: confirmRestore) { _, shown in
            guard !shown, restoreRequested else { return }
            restoreRequested = false
            Task {
                let request = InkuFileRequest(types: [UTType(filenameExtension: "sqlite") ?? .data],
                                              message: model.display.localized("復元するバックアップを選択"))
                guard let url = await fileDialogs?.choose(request), !model.isBusy, !automation.isOccupied else { return }
                // An iCloud backup may still be in the cloud; bring it onto the device first (nothing on macOS).
                do { try await Task.detached { try InkuSecurityScope.download(url) }.value }
                catch { model.errorText = error.localizedDescription; return }
                await model.restore(from: url)
            }
        }
        .alert(model.display.webCopyFormat("settingsDbBackupDeleteConfirm", "%@ のバックアップを削除します。", backupLabel(backupDeleteName)), isPresented: Binding(get: { backupDeleteName != nil }, set: { if !$0 { backupDeleteName = nil } })) {
            Button(model.display.webCopy("settingsDbBackupDelete", "削除"), role: .destructive) {
                if let name = backupDeleteName { Task { await maintenance.deleteRetainedBackup(name: name, display: model.display) } }
                backupDeleteName = nil
            }
            Button(model.display.localized("キャンセル"), role: .cancel) { backupDeleteName = nil }
        }
        .alert(restoreQuestion, isPresented: Binding(get: { backupRestoreName != nil && !backupRestoreFinal }, set: { if !$0 && !backupRestoreFinal { backupRestoreName = nil } })) {
            Button(model.display.webCopy("settingsDbBackupRestoreNext", "次へ")) { backupRestoreFinal = true }
            Button(model.display.localized("キャンセル"), role: .cancel) { backupRestoreName = nil }
        }
        .alert(model.display.label("本当に \(backupLabel(backupRestoreName)) のバックアップからリカバリしますか？",
                                    "Restore the backup from \(backupLabel(backupRestoreName)) now?"), isPresented: $backupRestoreFinal) {
            Button(model.display.webCopy("settingsDbBackupRestore", "復元"), role: .destructive) {
                if let name = backupRestoreName { Task { await maintenance.restoreRetainedBackup(name: name, app: model) } }
                backupRestoreName = nil
            }
            Button(model.display.localized("キャンセル"), role: .cancel) { backupRestoreName = nil }
        }
    }

    /// The Mac's and the iPad's settings: the section list beside the chosen page.
    private var wideBody: some View {
        VStack(spacing: 0) {
            header
            HStack(spacing: 0) {
                navigation
                Rectangle().fill(InkuColor.border).frame(width: 1)
                VStack(spacing: 0) {
                    pageHeading
                    pageBody.frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                .inkuFont(14)
            }
        }
    }

    private var buildLabel: some View {
        Button {
            developerTaps += 1
            if developerTaps >= 7 {
                developerTaps = 0
                developerRevealed = true
                developerNotice = "開発者モードの設定を表示しました。"
            }
        } label: {
            Text(model.display.webCopy("appInfoBuildLabel", "ビルド") + " " + (Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "—"))
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("developer-build")
    }

    @ViewBuilder private var developerToggle: some View {
        if developerRevealed || model.developerModeEnabled {
            Toggle(model.display.localized("開発者モード"), isOn: Binding(
                get: { model.developerModeEnabled },
                set: { enabled in
                    developerRevealed = true
                    model.developerModeSetting = enabled
                    developerNotice = enabled ? "開発者モードをオンにしました。" : "開発者モードをオフにしました。"
                }))
                .inkuCheckboxStyle()
                .disabled(ProviderObservationPolicy.environmentEnabled)
                .accessibilityIdentifier("developer-mode-toggle")
            if ProviderObservationPolicy.environmentEnabled {
                Text(model.display.localized("環境変数で開発者モードが有効です。")).font(.caption)
            }
        }
        if let developerNotice {
            Text(model.display.localized(developerNotice)).font(.caption).foregroundStyle(.secondary)
        }
    }

    // MARK: - iPhone

    /// The iPhone: the theme and the language, the pages, and the build number. Nothing here asks the UI mode
    /// (`display.visible`), which the iPhone does not offer.
    private var phoneBody: some View {
        let display = model.display
        return NavigationStack(path: Binding(get: { phonePage.wrappedValue.map { [$0] } ?? [] },
                                             set: { phonePage.wrappedValue = $0.last })) {
            List {
                Section {
                    Picker(display.localized("テーマ"), selection: Bindable(display).preferences.theme) {
                        Text(display.localized("システム")).tag("system")
                        Text(display.webCopy("themeLight", "ライトモード")).tag("light")
                        Text(display.webCopy("themeDark", "ダークモード")).tag("dark")
                    }
                    Picker(display.localized("言語"), selection: Bindable(display).preferences.language) {
                        Text("日本語").tag("ja")
                        Text("English").tag("en")
                    }
                }
                .inkuFont(14)
                Section {
                    ForEach(SettingsSection.phone) { item in phoneRow(item) }
                }
                Section {
                    developerToggle
                } footer: {
                    buildLabel
                }
            }
            .navigationTitle(display.webCopy("settingsTitle", "設定"))
            .toolbar { ToolbarItem(placement: .navigation) {
                if phonePage.wrappedValue == nil {
                    Button(action: onClose) { Image(systemName: "chevron.left") }
                        .accessibilityLabel(display.webCopy("historyLibraryTitle", "ライブラリ"))
                }
            } }
            .inkuPhoneTabBarHidden()
            .navigationDestination(for: SettingsSection.self) { _ in
                VStack(spacing: 0) {
                    pageHeading
                    pageBody.frame(maxWidth: .infinity, maxHeight: .infinity)
                }
                .inkuFont(14)
                .background(InkuColor.bg)
                .inkuInlineNavigationTitle()
                .inkuPhoneTabBarHidden()
                .environment(\.inkuTextScale, textScale * InkuTypography.phoneTextScale)
            }
        }
        .overlay(alignment: .leading) { if phonePage.wrappedValue == nil { PhoneBackEdge(action: onClose) } }
        .inkuPhoneTabBarHidden()
        .environment(\.inkuTextScale, textScale * InkuTypography.phoneTextScale)
        // The system's own controls (menu pickers' values, segmented controls, section titles) do not take inkuFont;
        // at least one Dynamic Type step up brings them to the scaled text around them (screen check of Build 138).
        .dynamicTypeSize(.xLarge ... .accessibility5)
    }

    private func phoneRow(_ item: SettingsSection) -> some View {
        Button {
            section = item
            phonePage.wrappedValue = item
        } label: {
            HStack {
                Text(title(item)).foregroundStyle(Color.primary).inkuFont(14)
                Spacer()
                Image(systemName: "chevron.right").inkuFont(12).foregroundStyle(.tertiary)
            }
            .contentShape(Rectangle())
        }
    }

    /// The Web's sentence without what only the Web has: a page that reloads, sign-ins and settings kept in the database.
    private var restoreQuestion: String {
        let name = backupLabel(backupRestoreName)
        return ([model.display.label(
            "DB 全体を \(name) のバックアップの中身に置き換えます。その後に保存した作品と記録は、すべてこのバックアップの時点に戻ります。置き換える前に、今の DB を手動のバックアップとして保存します。",
            "This replaces the whole database with the backup from \(name). Works and records saved since then all go back to that point. Before replacing it, the current database is saved as a manual backup.")]
            + model.display.lossByGoingOn(model.lostByRestoring)).joined(separator: "\n")
    }

    private func backupLabel(_ name: String?) -> String {
        guard let generation = maintenance.backupGenerations.first(where: { $0.name == name }) else { return name ?? "" }
        let kind = model.display.webCopy(generation.isManual ? "settingsDbBackupKindManual" : "settingsDbBackupKindAuto", generation.isManual ? "手動" : "自動")
        return (generation.modifiedAt?.formatted(date: .numeric, time: .standard) ?? generation.name) + " (" + kind + ")"
    }

    /// settings-modal.css `.modal-head`: 16px title, the detail switch and the close button, padding 14×22.
    private var header: some View {
        HStack(spacing: 12) {
            Text(model.display.webCopy("settingsTitle", "設定")).inkuFont(16, weight: .semibold)
            Spacer()
            Toggle(isOn: Binding(get: { detailed }, set: { enabled in
                model.display.preferences.settingsDetail = enabled ? "detailed" : "standard"
                if !enabled && [.plugins, .unread, .limits].contains(section) { section = .display }
            })) {
                Text(model.display.webCopy(detailed ? "settingsDetailDetailed" : "settingsDetailStandard", detailed ? "詳細" : "標準"))
                    .inkuFont(12).foregroundStyle(detailed ? Color.accentColor : Color.secondary)
            }
            .toggleStyle(.switch).controlSize(.mini)
            .accessibilityLabel(model.display.webCopy("settingsDetailLabel", "表示モード"))
            InkuCloseButton(label: model.display.localized("閉じる"), action: onClose)
                .focusable().focused($closeFocused)
                .keyboardShortcut(.cancelAction)
        }
        .padding(.horizontal, 22).padding(.vertical, 10)
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    /// SettingsModal.svelte:270-318: categories with a 12px label and 14px items, 208pt wide.
    private var navigation: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 20) {
                ForEach(SettingsGroup.shown(detailed: detailed), id: \.self) { group in
                    VStack(alignment: .leading, spacing: 3) {
                        if group.label(model.display) == nil {
                            Rectangle().fill(InkuColor.border).frame(height: 1).padding(.horizontal, 10).padding(.bottom, 3)
                        } else {
                            HStack(spacing: 8) {
                                Text(group.label(model.display) ?? "").inkuFont(11, weight: .semibold).tracking(0.88).foregroundStyle(.secondary)
                                    .fixedSize(horizontal: false, vertical: true).layoutPriority(1)
                                Rectangle().fill(InkuColor.border).frame(height: 1)
                            }.padding(.horizontal, 10).padding(.bottom, 3)
                        }
                        ForEach(group.pages(detailed: detailed)) { item in navigationItem(item).padding(.leading, 10) }
                    }
                }
                VStack(alignment: .leading, spacing: 8) {
                    developerToggle
                    buildLabel
                }
                .padding(.horizontal, 10)
            }
            .padding(.vertical, 18).padding(.horizontal, 12)
        }
        .frame(width: 208)
        .background(InkuColor.bg)
    }

    private func navigationItem(_ item: SettingsSection) -> some View {
        let active = section == item
        return Button {
            section = item
            // Save the author's last choice without invalidating the canvas and history.
            model.display.rememberSettingsTab(item.rawValue)
        } label: {
            SettingsNavigationLabel(icon: item.navIcon, title: navigationTitle(item))
                .inkuFont(14, weight: active ? .semibold : .regular)
                .foregroundStyle(active ? Color.primary : Color.secondary)
                .lineLimit(2)
                .frame(maxWidth: .infinity, minHeight: 38, alignment: .leading)
                .padding(.horizontal, 10)
                .background(RoundedRectangle(cornerRadius: 4).fill(active ? InkuColor.panel : Color.clear))
                .overlay(RoundedRectangle(cornerRadius: 4).stroke(active ? InkuColor.border2 : Color.clear))
                .overlay(alignment: .leading) {
                    if active { Rectangle().fill(Color.accentColor).frame(width: 3).padding(.vertical, 1) }
                }
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(active ? .isSelected : [])
    }

    private func title(_ item: SettingsSection) -> String {
        switch item {
        case .display where phoneLayout: model.display.label("文字の大きさと描画の動き", "Text size and drawing motion")
        case .export where phoneLayout: model.display.label("共有カードと電子透かし", "Share cards and watermark")
        case .database where phoneLayout: model.display.label("データ", "Data")
        case .display: model.display.webCopy("settingsNavDisplayOperation", item.title)
        case .drawDefaults: model.display.webCopy("drawDefaultsTitle", item.title)
        case .examples: model.display.webCopy("examplesTitle", item.title)
        case .personalPlan: model.display.signInLabel()
        case .export: model.display.webCopy("settingsTabExport", item.title)
        case .unread: model.display.webCopy("settingsNavUnreadWords", item.title)
        case .plugins: model.display.webCopy("settingsTabPlugins", item.title)
        case .other: model.display.label("その他", "Other")
        default: model.display.localized(item.title)
        }
    }

    /// The name in the list is the page's title. ChatGPT alone has a title of its own, its official name.
    private func navigationTitle(_ item: SettingsSection) -> String {
        item == .personalPlan ? model.display.webCopy("settingsNavChatgpt", title(item)) : title(item)
    }

    private var pageHint: String {
        switch section {
        // The iPhone's pages hold less than these describe.
        case .display where phoneLayout, .drawDefaults where phoneLayout, .database where phoneLayout, .export where phoneLayout: ""
        case .display: model.display.webCopy("settingsDisplayHint", "")
        case .drawDefaults: model.display.webCopy("drawDefaultsHint", "")
        case .examples where phoneLayout: model.display.label("「作る」の「例文」に並ぶ文です。", "The texts listed under Examples in Create.")
        case .examples: model.display.webCopy("examplesSettingsHint", "")
        case .demo: model.display.webCopy("tooltipInputTabDemo", "")
        case .models: model.display.webCopy("settingsModelsHint", "")
        case .personalPlan: model.display.webCopy("chatgptPlanNotice", "")
        case .database: model.display.webCopy("settingsDatabaseHint", "")
        case .export: model.display.webCopy("settingsExportHint", "")
        case .plugins: model.display.webCopy("settingsPluginsHint", "")
        case .unread: model.display.webCopy("settingsUnreadHint", "")
        case .limits: model.display.webCopy("settingsLimitsHint", "")
        case .other: model.display.label("この端末で行う判定と推敲候補の同時処理数を設定します。", "Set local text analysis and the number of refinement candidates processed at once.")
        #if !os(macOS)
        case .about: ""
        #endif
        }
    }

    /// settings-modal.css `.settings-page-heading`: 20px title over a 13px hint, padding 22/24/18. The title carries
    /// its tab's 22 × 22 heading shape 8pt before the word (`h2`'s `gap: 8px`).
    private var pageHeading: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                if let icon = section.headingIcon { InkuIcon(heading: icon) }
                Text(title(section))
            }
            .inkuFont(20, weight: .semibold)
            .accessibilityElement(children: .combine).accessibilityAddTraits(.isHeader)
            if !pageHint.isEmpty {
                Text(pageHint).inkuFont(13).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 620, alignment: .leading)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, 22).padding(.horizontal, 24).padding(.bottom, 18)
        .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
    }

    @ViewBuilder private var pageBody: some View {
        if section == .models {
            ModelSettingsView(model: model, settings: settings, automation: automation)
        } else if section == .demo {
            AutomationView(model: model, automation: automation)
        } else if section == .examples {
            ExampleTextsSettingsView(display: model.display, examples: model.examples)
        } else {
            Form {
                switch section {
                case .display:
                    if phoneLayout { textSizeSettings; drawingMotionSettings; preferenceSaveError } else { appearance }
                case .drawDefaults: DrawDefaultsSettingsView(model: model)
                case .other: localOther
                case .examples, .demo, .models: EmptyView()
                case .personalPlan:
                    ChatGPTPlanSettingsView(model: model) { section = .models }.disabled(model.isBusy || automation.isOccupied)
                case .database:
                    if phoneLayout { phoneData }
                    database
                    if !phoneLayout { runRecords }
                case .export:
                    ExportSettingsView(model: model, openingClipboard: model.display.settingsTab == SettingsSection.clipboardName)
                case .plugins:
                    PluginSettingsView(model: model).inkuCheckboxStyle().disabled(model.isBusy || automation.isOccupied)
                    Section(model.display.localized("歳時記")) { SaijikiView(model: model).frame(minHeight: 480) }
                case .unread: Section { UnreadWordsView(model: model) }
                case .limits: OperationalLimitsView(model: model)
                #if !os(macOS)
                case .about: AboutInkuView(model: model)
                #endif
                }
            }.formStyle(.grouped)
        }
    }

    private var appearance: some View {
        return Group {
            textSizeSettings
            captionPositionSettings
            uiModeSettings
            historySettings
            generationInfoSettings
            generationInfoTokenSettings
            mascotSettings
            drawingMotionSettings
            deviceAppearance
            preferenceSaveError
        }
    }

    private var textSizeSettings: some View {
        Section(model.display.webCopy("settingsTextSizeLabel", "文字サイズ")) {
            Text(model.display.label("この端末に保存し、すぐに反映します。", "Saved on this device and applied immediately."))
                .inkuFont(13).foregroundStyle(.secondary)
            HStack {
                Text(model.display.webCopy("settingsTextSizeSmallEnd", "小"))
                Slider(value: Binding(get: { Double(model.display.preferences.textSizeStep) }, set: { model.display.previewTextSize(Int($0)) }),
                       in: 0...4, step: 1, onEditingChanged: { editing in if !editing { model.display.saveTextSize() } })
                    .accessibilityLabel(model.display.webCopy("settingsTextSizeLabel", "文字サイズ"))
                Text(model.display.webCopy("settingsTextSizeLargeEnd", "大"))
            }
            Text(textSizeValue).monospacedDigit()
            Button(model.display.webCopy("settingsTextSizeReset", "標準に戻す")) { model.display.resetTextSize() }
        }
    }

    private var textSizeValue: String {
        let labels = [("settingsTextSizeVerySmall", "かなり小さい"), ("settingsTextSizeStandard", "標準"),
                      ("settingsTextSizeLarge", "大きい"), ("settingsTextSizeVeryLarge", "かなり大きい"), ("settingsTextSizeLargest", "最大")]
        let level = labels[min(4, max(0, model.display.preferences.textSizeStep))]
        let name = model.display.webCopy(level.0, level.1)
        let percent = Int(model.display.preferences.textScale * 100)
        return model.display.label("\(percent)%（\(name)）", "\(percent)% (\(name))")
    }

    private var captionPositionSettings: some View {
        @Bindable var display = model.display
        return Section(model.display.webCopy("settingsCaptionPosition", "詞書きの表示位置")) {
            // 2026-12-09 A2: the caption's display and writing direction join its position here (they were on the
            // native page, and in the iPhone viewer's menu). The Mac's and the iPad's canvas buttons stay.
            Toggle(model.display.localized("作品に詞書きを表示"), isOn: $display.preferences.captionVisible).inkuCheckboxStyle()
            Toggle(model.display.localized("縦書き"), isOn: $display.preferences.captionVertical).inkuCheckboxStyle()
            Text(display.label("通常表示と全画面表示で、縦書きの詞書を置く側を選びます。横書きは中央に表示します。",
                               "Choose the side for vertical headnotes in the canvas and fullscreen views. Horizontal headnotes are centered."))
                .inkuFont(13).foregroundStyle(.secondary)
            Picker(model.display.webCopy("settingsCaptionPosition", "詞書きの表示位置"), selection: $display.preferences.captionPosition) {
                Text(model.display.webCopy("settingsCaptionPositionLeft", "左（既定）")).tag("left")
                Text(model.display.webCopy("settingsCaptionPositionRight", "右")).tag("right")
            }.labelsHidden()
            .inkuChoicePickerStyle()
        }
    }

    private var uiModeSettings: some View {
        @Bindable var display = model.display
        return Section(model.display.webCopy("uiModeLabel", "UIモード")) {
            Text(model.display.webCopy("uiModeDescription", "シンプルUIは主要な作業に不可欠な項目だけを表示します。"))
                .inkuFont(13).foregroundStyle(.secondary)
            Picker(model.display.webCopy("uiModeLabel", "UIモード"), selection: $display.preferences.uiMode) {
                ForEach([("simple", "Simple", "シンプルUI"), ("custom", "Custom", "カスタムUI"), ("full", "Full", "フルUI")], id: \.0) { mode in
                    VStack(alignment: .leading, spacing: 3) {
                        Text(model.display.webCopy("uiMode" + mode.1, mode.2)).fontWeight(.medium)
                        Text(model.display.webCopy("uiMode" + mode.1 + "Description", ""))
                            .inkuFont(12).foregroundStyle(.secondary)
                    }.tag(mode.0)
                }
            }.labelsHidden()
            .inkuChoicePickerStyle()
            if model.display.preferences.uiMode == "custom" {
                customVisibilitySettings
                Button(model.display.webCopy("uiModeResetSimple", "シンプルに戻す")) { model.display.preferences.uiMode = "simple" }
            }
            Text(model.display.label("設定、単発の記述と描画、キャンバスは常に表示されます。", "Settings, a single description and Paint action, and the canvas are always shown."))
                .inkuFont(13).foregroundStyle(.secondary)
        }
    }

    private var customVisibilitySettings: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(model.display.webCopy("uiModeCustomItems", "追加で表示する項目")).inkuFont(13, weight: .medium)
            ForEach([("input_modes", "uiModeInputModes", "まとめ描き・デモ"), ("drawing_settings", "uiModeDrawingSettings", "モデル・色・写生・キャンバス設定"),
                     ("ddl_tools", "uiModeDdlTools", "指示書の表示・編集"), ("detail_status", "uiModeDetailStatus", "処理時間・トークン・生成情報"),
                     ("work_tools", "uiModeWorkTools", "推敲・比較・書き出し・作品操作"), ("history", "uiModeHistory", "履歴と作品の移動"),
                     ("auxiliary", "uiModeAuxiliary", "テーマ・言語・作品情報")], id: \.0) { feature in
                Toggle(model.display.webCopy(feature.1, feature.2), isOn: Binding(get: { model.display.visible(feature.0) }, set: { enabled in
                    var next = model.display.preferences.customFeatures
                    let legacy = ["detail_status": "diagnostics", "input_modes": "automation", "auxiliary": "saijiki"]
                    if let alias = legacy[feature.0] { next.remove(alias) }
                    if enabled { next.insert(feature.0) } else { next.remove(feature.0) }
                    model.display.preferences.customFeatures = next
                }))
                .inkuCheckboxStyle()
            }
        }
    }

    private var historySettings: some View {
        @Bindable var display = model.display
        return Section(model.display.webCopy("historyStripFieldsLabel", "履歴帯に添える情報")) {
            Text(model.display.webCopy("historyStripFieldsDescription", "履歴帯のサムネイルの下に出す情報です。最大3つまで選べます。選ばなければ絵だけが並びます。"))
                .inkuFont(13).foregroundStyle(.secondary)
            ForEach([("generation", "historyStripFieldGeneration", "世代"), ("model", "historyStripFieldModel", "モデル"),
                     ("engine", "historyStripFieldEngineVersion", "engineバージョン"), ("size", "historyStripFieldBytes", "ファイル容量")], id: \.0) { field in
                Toggle(model.display.webCopy(field.1, field.2), isOn: membership(field.0, in: $display.preferences.historyFields, maximum: 3))
                    .disabled(!model.display.preferences.historyFields.contains(field.0) && model.display.preferences.historyFields.count >= 3)
                    .inkuCheckboxStyle()
            }
        }
    }

    private var generationInfoSettings: some View {
        @Bindable var display = model.display
        return Section(model.display.webCopy("generationInfoFollowLabel", "生成情報")) {
            Text(model.display.webCopy("generationInfoFollowDescription", "生成情報を開いたまま履歴帯で別の作品を選ぶと、その作品の生成情報に切り替わります。オフにすると、これまでどおり閉じます。"))
                .inkuFont(13).foregroundStyle(.secondary)
            Toggle(model.display.webCopy("generationInfoFollowToggle", "履歴帯で作品を選んでも生成情報を開いたままにする"), isOn: $display.preferences.keepGenerationInfo)
                .inkuCheckboxStyle()
        }
    }

    /// AppearanceSettings.svelte "generation-info-tokens": the total only, or a row for each stage too.
    private var generationInfoTokenSettings: some View {
        @Bindable var display = model.display
        return Section(model.display.webCopy("generationInfoTokensLabel", "生成情報のトークン数")) {
            Text(model.display.webCopy("generationInfoTokensDescription", "生成情報の「tokens in / out」に、作品を描いた送信の合計だけを出すか、型を埋める・法則・配色などの行も出すかを選びます。"))
                .inkuFont(13).foregroundStyle(.secondary)
            Picker(model.display.webCopy("generationInfoTokensLabel", "生成情報のトークン数"), selection: $display.preferences.generationInfoTokenDetail) {
                Text(model.display.webCopy("generationInfoTokensTotal", "合計だけ")).tag(false)
                Text(model.display.webCopy("generationInfoTokensDetail", "詳細（工程ごとの行も出す）")).tag(true)
            }.labelsHidden()
            .inkuChoicePickerStyle()
        }
    }

    private var mascotSettings: some View {
        @Bindable var display = model.display
        return Section(model.display.webCopy("settingsMascotLabel", "描画中のマスコット")) {
            Picker(model.display.webCopy("settingsMascotLabel", "描画中のマスコット"), selection: $display.preferences.mascot) {
                Text(model.display.webCopy("settingsMascotIncu", "Incu（立方体）")).tag("incu")
                Text(model.display.webCopy("settingsMascotYuragi", "Yuragi（蟹）")).tag("yuragi")
            }.labelsHidden()
            .inkuChoicePickerStyle()
        }
    }

    private var drawingMotionSettings: some View {
        @Bindable var display = model.display
        return Section {
            Toggle(isOn: $display.preferences.showDrawingMotion) {
                VStack(alignment: .leading) {
                    Text(display.localized("描画の動きを見せる"))
                    Text(display.localized("描いている間のマスコット、過程の行の現れ方、描き上がりの組み上がり"))
                        .inkuFont(13).foregroundStyle(.secondary)
                }
            }.inkuCheckboxStyle()
        }
    }

    @ViewBuilder private var preferenceSaveError: some View {
        if let error = model.display.saveError {
            Text(model.display.message(error)).foregroundStyle(.red).textSelection(.enabled)
            Button(model.display.localized("もう一度保存")) { model.display.retrySave() }
        }
    }

    private var localOther: some View {
        Group {
            Section(model.display.label("詩型・形式の判定", "Verse and form analysis")) {
                DescriptionMeterSettingsView(meter: model.descriptionMeter).inkuCheckboxStyle()
            }
            Section(model.display.label("推敲候補の同時処理数", "Refinement candidates processed at once")) {
                Text(model.display.label("この端末で同時に処理する候補数です。1〜16の整数。既定は4です。開始済みの処理には適用しません。",
                                         "The number of candidates processed at once on this device. Enter an integer from 1 to 16; the default is 4. Runs already started keep their captured value."))
                    .inkuFont(13).foregroundStyle(.secondary)
                numberRow(model.display.label("同時処理数", "Parallel candidates"), value: model.display.preferences.refinementFanoutLimit, range: 1...16) {
                    model.display.preferences.refinementFanoutLimit = try RefinementFanout.validatedLimit($0)
                }
                preferenceSaveError
            }
        }
    }

    /// A name and its number, saved when the number is taken. The Mac and the iPad only.
    private func numberRow(_ label: String, value: Int, range: ClosedRange<Int>, save: @escaping @MainActor (Int) throws -> Void) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(label)
            Spacer()
            InkuNumberField(display: model.display, label: label, value: value, rule: InkuNumberRule(range: range)) { number in
                if let number { try save(number) }
            }
        }
    }

    /// The Mac and the iPad only; the iPhone has the theme and the language on its list.
    private var deviceAppearance: some View {
        @Bindable var display = model.display
        return Section(model.display.label("表示の補助設定", "Additional appearance settings")) {
            Picker(model.display.localized("テーマ"), selection: $display.preferences.theme) {
                Text(model.display.localized("システム")).tag("system"); Text(model.display.localized("ライト")).tag("light"); Text(model.display.localized("ダーク")).tag("dark")
            }.inkuChoicePickerStyle()
            Picker(model.display.localized("表示言語"), selection: $display.preferences.language) { Text(model.display.localized("日本語")).tag("ja"); Text("English").tag("en") }
                .inkuChoicePickerStyle()
            Toggle(model.display.localized("ツールチップ"), isOn: $display.preferences.showTooltips).inkuCheckboxStyle()
        }
    }

    /// The Mac and the iPad only.
    private var runRecords: some View {
        @Bindable var display = model.display
        return Group {
            Section(model.display.localized("結果ログ")) {
                Toggle(model.display.localized("生成結果のログを保存"), isOn: $display.preferences.saveResultLog)
                    .inkuCheckboxStyle()
                    .disabled(model.isBusy || automation.isOccupied)
                Text(model.display.localized("成功・失敗・停止の経過を描画ログへ保存します。ファイル保存を切っても端末の実行記録は確認できます。"))
                    .inkuFont(12).foregroundStyle(.secondary)
                Text(model.display.localized("DB バックアップ後の片付けが有効な場合、猶予より古いログファイルも削除します。"))
                    .inkuFont(12).foregroundStyle(.secondary)
                Text(model.display.localized("指示書・Score・生成情報を端末内へ記録します。APIキーは記録しません。"))
                    .inkuFont(13).foregroundStyle(.secondary)
            }
            if model.developerModeEnabled {
                Section(model.display.localized("開発用の応答記録")) {
                    Toggle(model.display.localized("生成時の送受信を記録"), isOn: Binding(
                        get: { display.preferences.captureProviderIO == true },
                        set: { display.preferences.captureProviderIO = $0 }))
                        .inkuCheckboxStyle()
                        .disabled(model.isSettingsInteractionLocked)
                    Text(model.display.localized("モデルへ送った本文と受け取った応答を端末内に保存します。接続先・ヘッダー・認証情報は記録しません。"))
                        .inkuFont(13).foregroundStyle(.secondary)
                }
            }
        }
    }
    /// The iPhone's trash has no list: it comes back whole or is emptied. The log is where a failed drawing says why.
    private var phoneData: some View {
        let display = model.display, library = model.library
        let busy = model.isBusy || automation.isOccupied || library.mutating
        return Group {
            Section(display.localized("ごみ箱")) {
                Text(display.label("\(library.trashTotal) 枚", library.trashTotal == 1 ? "1 work" : "\(library.trashTotal) works"))
                Button(display.label("全部戻す", "Put all back")) { Task { await library.restoreAllTrashed() } }
                    .disabled(busy || library.trashTotal == 0)
                Button(display.label("空にする…", "Empty…"), role: .destructive) { trashDeletion = LibraryDeletion(ids: [], empty: true) }
                    .disabled(busy || library.trashTotal == 0)
                    .libraryDeletionAlert($trashDeletion, model: model, writingDisabled: busy)
                if let error = library.errorText { Text(error).foregroundStyle(.red) }
            }
            Section(display.label("作品パック", "Work packs")) {
                Button(display.label("取り込む…", "Import…"), action: onImportWorkPack)
                Button(display.label("全部の作品を書き出す…", "Export all works…"), action: onExportAllWorks).disabled(busy)
                Text(display.label("ごみ箱の作品は書き出しません。", "Works in the trash are not exported."))
                    .inkuFont(13).foregroundStyle(.secondary)
            }
            Section { Button(display.localized("描画ログ"), action: onOpenDrawingLogs) }
        }
    }

    private var database: some View {
        @Bindable var display = model.display
        return Group {
            Section(model.display.localized("保存データ")) {
                if !phoneLayout, let directory = model.localDataDirectory() { Text(directory.path).inkuFont(12).textSelection(.enabled) }
                Button(model.display.localized("バックアップを保存…")) {
                    guard let url = NativeFilePanels.backup(language: model.display.preferences.language) else { return }
                    Task {
                        let backupTime = Date()
                        let written = await model.backup(to: url, cleanup: false)
                        // iOS wrote it to a temporary folder; the author moves it out (or the folder is removed).
                        let placed = await NativeFilePanels.handOff([url], dialogs: fileDialogs)
                        if written, placed == nil { model.reportExportStatus("保存を取り消しました。") }
                        if written, let destination = placed?.first { await model.cleanupAfterBackup(url: destination, backupTime: backupTime) }
                    }
                }
                Button(model.display.localized("バックアップから復元…")) { confirmRestore = true }
                Text(model.display.localized("作品・系譜・作業状態をSQLiteへ保存します。接続設定とKeychainのAPIキーは別です。"))
                    .inkuFont(13).foregroundStyle(.secondary)
                Toggle(display.label("バックアップの後に、作品にしなかった実行の記録を片付ける", "Clean up unsaved executions after a backup"), isOn: $display.preferences.cleanupAfterBackup)
                    .inkuCheckboxStyle()
                if phoneLayout {
                    Stepper(display.label("猶予: \(display.preferences.cleanupGraceDays)日", "Grace period: \(display.preferences.cleanupGraceDays) days"), value: $display.preferences.cleanupGraceDays, in: 1...365)
                } else {
                    numberRow(display.label("猶予（日）", "Grace period (days)"), value: display.preferences.cleanupGraceDays, range: 1...365) {
                        display.preferences.cleanupGraceDays = $0
                    }
                }
                if let date = display.preferences.cleanupLastAt {
                    Text(display.label("最終片付け", "Last cleanup") + ": " + date.formatted(date: .numeric, time: .shortened))
                    Text(display.label("バックアップ", "Backup") + ": " + (display.preferences.cleanupLastBackup ?? ""))
                    Text(display.label("削除: \(display.preferences.cleanupLastDeleted ?? 0)、保持: \(display.preferences.cleanupLastKept ?? 0)", "Deleted: \(display.preferences.cleanupLastDeleted ?? 0), kept: \(display.preferences.cleanupLastKept ?? 0)"))
                    Text(display.label("ログ削除: \(display.preferences.cleanupLastLogsDeleted ?? 0)", "Logs deleted: \(display.preferences.cleanupLastLogsDeleted ?? 0)"))
                    if display.preferences.cleanupLastSkipped == true { Text(display.label("処理中のため一部を飛ばしました。", "Cleanup was skipped while the app was busy.")) }
                    if let error = display.preferences.cleanupLastError { Text(error).foregroundStyle(.red) }
                }
            }.disabled(model.isBusy || automation.isOccupied)
            Section(model.display.localized("自動バックアップ")) {
                Toggle(model.display.localized("自動バックアップ"), isOn: $display.preferences.automaticBackup).inkuCheckboxStyle()
                if display.preferences.usesLegacyBackupInterval {
                    Text(display.label("旧設定を保持しています: \(display.preferences.backupIntervalHours)時間ごと・\(display.preferences.backupGenerations)世代。"
                                       + (phoneLayout ? "日数と時刻を保存すると新方式へ切り替わります。" : "数を変えると、新しい予定に替わります。"),
                                       "Keeping the previous schedule: every \(display.preferences.backupIntervalHours) hours, \(display.preferences.backupGenerations) copies. "
                                       + (phoneLayout ? "Save the days and local time to switch schedules." : "Changing a number switches to the new schedule.")))
                        .inkuFont(13).foregroundStyle(.secondary)
                }
                if phoneLayout { phoneBackupSchedule } else { backupScheduleFields }
                Text(display.label("最終自動バックアップのローカル日付に日数を足し、指定時刻に実行します。初回はすぐに対象となり、手動保存では次回予定は変わりません。",
                                   "The next backup uses the last automatic backup's local date plus the interval, at the chosen time. The first backup is due immediately. Manual backups keep that date unchanged."))
                    .inkuFont(13).foregroundStyle(.secondary)
                Text(display.label("アプリの起動中だけ実行します。スリープ復帰・タイムゾーン変更後は現在のローカル時刻で再判定し、生成中・復元中は待ちます。",
                                   "Backups run while the app is open. After waking or a time zone change, the current local time is checked again. Drawing and restore operations postpone the backup."))
                    .inkuFont(13).foregroundStyle(.secondary)
                if let backupConfigurationError { Text(display.message(backupConfigurationError)).foregroundStyle(.red) }
                if let error = display.saveError {
                    Text(display.message(error)).foregroundStyle(.red)
                    Button(display.localized("もう一度保存")) { display.retrySave() }
                }
                backupInformation
            }
        }.onAppear { backupDraft = display.preferences.backupSchedule; backupConfigurationError = nil }
    }

    /// The Mac and the iPad (DatabaseAdministrationSettings.svelte): each number is saved when it changes. Showing the
    /// fields saves nothing, so an older hourly cycle stays until the author changes one.
    @ViewBuilder private var backupScheduleFields: some View {
        let display = model.display, schedule = display.preferences.backupSchedule
        numberRow(display.webCopy("settingsDbBackupInterval", "保存間隔（日）"), value: schedule.intervalDays, range: 1...365) { days in
            try display.preferences.editBackupSchedule { $0.intervalDays = days }
        }
        numberRow(display.webCopy("settingsDbBackupMaxGenerations", "最大保存世代数"), value: schedule.maxGenerations, range: 1...100) { count in
            try display.preferences.editBackupSchedule { $0.maxGenerations = count }
        }
        HStack(alignment: .firstTextBaseline) {
            Text(display.label("実行時刻（ローカル）", "Backup time (local)"))
            Spacer()
            InkuNumberField(display: display, label: display.webCopy("settingsDbBackupTimeHourLabel", "バックアップ時刻の時"), value: schedule.hour,
                            rule: InkuNumberRule(range: 0...23), width: 48) { hour in
                if let hour { try display.preferences.editBackupSchedule { $0.hour = hour } }
            }
            Text(display.webCopy("settingsDbBackupTimeHourUnit", "時"))
            InkuNumberField(display: display, label: display.webCopy("settingsDbBackupTimeMinuteLabel", "バックアップ時刻の分"), value: schedule.minute,
                            rule: InkuNumberRule(range: 0...59), width: 48) { minute in
                if let minute { try display.preferences.editBackupSchedule { $0.minute = minute } }
            }
            Text(display.webCopy("settingsDbBackupTimeMinuteUnit", "分"))
        }
    }

    @ViewBuilder private var phoneBackupSchedule: some View {
        let display = model.display
        Stepper(display.label("間隔: \(backupDraft.intervalDays)日", "Interval: \(backupDraft.intervalDays) days"), value: $backupDraft.intervalDays, in: 1...365)
        Stepper(display.localizedFormat("保持: %ld世代", backupDraft.maxGenerations), value: $backupDraft.maxGenerations, in: 1...100)
        HStack {
            Text(display.label("実行時刻（ローカル）", "Backup time (local)"))
            Picker(display.label("時", "Hour"), selection: $backupDraft.hour) {
                ForEach(0..<24, id: \.self) { Text(String(format: "%02d", $0)).tag($0) }
            }.labelsHidden().accessibilityLabel(display.label("時", "Hour"))
            Text(":")
            Picker(display.label("分", "Minute"), selection: $backupDraft.minute) {
                ForEach(0..<60, id: \.self) { Text(String(format: "%02d", $0)).tag($0) }
            }.labelsHidden().accessibilityLabel(display.label("分", "Minute"))
        }
        Button(display.localized("保存")) {
            do {
                var preferences = display.preferences
                try preferences.applyBackupSchedule(backupDraft)
                display.preferences = preferences
                backupConfigurationError = nil
            } catch { backupConfigurationError = error.localizedDescription }
        }.disabled(!display.preferences.usesLegacyBackupInterval && backupDraft == display.preferences.backupSchedule)
    }
    private var backupInformation: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let directory = maintenance.backupDirectory {
                Text(model.display.localized("保存先") + ": " + directory.path).inkuFont(12).textSelection(.enabled)
            }
            if maintenance.backupInfoLoaded {
                Text(model.display.localized("最新の成功") + ": " + (maintenance.backupLastSuccess?.formatted(date: .numeric, time: .shortened) ?? model.display.localized("未実行")))
                Text(model.display.localized("次回予定") + ": " + (maintenance.nextBackupDate(preferences: model.display.preferences)?.formatted(date: .numeric, time: .shortened)
                    ?? model.display.localized(model.display.preferences.automaticBackup ? "状態の読込待ち" : "無効")))
                if let bytes = maintenance.databaseBytes {
                    // DatabaseAdministrationSettings.svelte:146: the estimate names what it counts on hover.
                    Text(model.display.webCopy("settingsDbBackupEstimatedDisk", "必要な空き容量（概算）") + ": "
                         + ByteCountFormatter.string(fromByteCount: bytes * Int64(max(1, model.display.preferences.automaticBackupRetention)), countStyle: .file))
                        .inkuTooltip(model.display.tooltip("いまの DB ファイルの大きさ × 最大保存世代数。手動バックアップは間引かれないので、この見積もりには入りません。",
                                                           serverKey: "settingsDbBackupEstimatedDiskHint"))
                }
                Text(model.display.localizedFormat("保持済み: %ld世代", maintenance.backupGenerations.count)
                     + " · " + ByteCountFormatter.string(fromByteCount: maintenance.backupTotalBytes, countStyle: .file))
                if !maintenance.backupGenerations.isEmpty {
                    DisclosureGroup(model.display.localized("保持中の世代")) {
                        ForEach(maintenance.backupGenerations) { generation in
                            VStack(alignment: .leading, spacing: 3) {
                                Text(backupLabel(generation.name)).inkuFont(12).textSelection(.enabled)
                                Text(ByteCountFormatter.string(fromByteCount: generation.byteCount, countStyle: .file)
                                     + (generation.modifiedAt.map { " · " + $0.formatted(date: .numeric, time: .shortened) } ?? ""))
                                    .inkuFont(12).foregroundStyle(.secondary)
                                HStack {
                                    Text(model.display.webCopy("settingsDbBackupListActions", "操作")).foregroundStyle(.secondary)
                                    Button(model.display.webCopy("settingsDbBackupRestore", "復元")) { backupRestoreName = generation.name }
                                    Button(model.display.webCopy("settingsDbBackupDelete", "削除")) { backupDeleteName = generation.name }
                                        .buttonStyle(InkuGhostButtonStyle()).foregroundStyle(.red)
                                }.disabled(model.isBusy || automation.isOccupied)
                            }.padding(.vertical, 3)
                        }
                    }
                }
            } else { Text(model.display.localized("状態の読込待ち")).inkuFont(12).foregroundStyle(.secondary) }
            if !maintenance.backupStatus.isEmpty { Text(model.display.message(maintenance.backupStatus)).inkuFont(12).textSelection(.enabled) }
            if let error = maintenance.backupInfoError { Text(model.display.message(error)).foregroundStyle(.red).textSelection(.enabled) }
            if let error = maintenance.backupError { Text(model.display.message(error)).foregroundStyle(.red).textSelection(.enabled) }
            Button { Task { await maintenance.refreshBackupInfo(app: model) } } label: {
                InkuIconLabel(icon: .btnRefresh, title: model.display.localized("状態を再読込"))
            }
                .inkuTooltip(model.display.tooltip("自動バックアップの状態と保存済みファイルの情報を読み直します。バックアップは作成しません。"))
        }.inkuFont(13).task { await maintenance.refreshBackupInfo(app: model) }
    }
    private func membership(_ item: String, in selection: Binding<Set<String>>, maximum: Int = .max) -> Binding<Bool> {
        Binding(get: { selection.wrappedValue.contains(item) }, set: { enabled in
            var next = selection.wrappedValue
            if enabled && next.count < maximum { next.insert(item) } else if !enabled { next.remove(item) }
            selection.wrappedValue = next
        })
    }
}

/// settings-modal.css `button.has-icon`: the tab's 16 shape 5pt before its word, in the word's colour. A section
/// with no Web shape keeps the same blank width, so its word starts where the others do.
private struct SettingsNavigationLabel: View {
    let icon: InkuIconName?
    let title: String
    @Environment(\.inkuTextScale) private var scale

    var body: some View {
        HStack(spacing: 5) {
            if let icon { InkuIcon(name: icon) } else { Color.clear.frame(width: 16 * scale, height: 1) }
            Text(title)
        }
    }
}
