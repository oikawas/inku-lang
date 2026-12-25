import InkuHost
import SwiftUI

@MainActor
struct ModelSettingsView: View {
    @Bindable var model: AppModel
    @Bindable var settings: SettingsModel
    @Bindable var automation: AutomationModel

    @State private var serviceDrafts: [String: ServiceDraft] = [:]
    @State private var drawingDraft: ModelSelection?
    @State private var sheetRoute: SheetRoute?
    @State private var confirmation: Confirmation?
    @State private var saving = false
    @Environment(\.inkuPhoneLayout) private var phone
    /// The active ChatGPT profile's saved publication; nil hides the ChatGPT plan service, as the Web does when
    /// `/api/me/chatgpt/models/settings` fails (no connected, plan-scoped active profile).
    @State private var chatGPT: ChatGPTPlanPublication?

    private var actionsDisabled: Bool { model.isSettingsInteractionLocked || saving }
    private var credentialsLocked: Bool { model.isBusy || automation.isOccupied }
    private var credentialActionsDisabled: Bool { actionsDisabled || credentialsLocked }
    private var drawingModels: ModelSelection { drawingDraft ?? settings.host.models }
    private var chatGPTSelected: Bool { chatGPT != nil && settings.selectedProviderID == ProviderSettings.personalPlan.id }
    /// The reserved provider carries the mirrored publication (`SettingsModel.mirroringPersonalPlan`).
    private var chatGPTProvider: ProviderSettings {
        settings.host.providers.first { $0.kind == .chatGPTPlan } ?? .personalPlan
    }
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text(model.display.webCopy("settingsModelConnectionsTitle", "AIサービス接続")).inkuFont(16, weight: .semibold)
                serviceCards
                if chatGPTSelected, let chatGPT {
                    chatGPTEditor(chatGPT)
                } else if let provider = settings.selectedProvider {
                    serviceEditor(provider)
                } else {
                    Text(model.display.localized("サービスを追加してください。"))
                        .foregroundStyle(.secondary)
                }
                if !settings.status.isEmpty {
                    Text(model.display.message(settings.status)).inkuFont(13).foregroundStyle(.secondary)
                }
                HStack {
                    Spacer()
                    Button(model.display.localized("サービス追加")) { sheetRoute = .service(.add) }
                }
                drawingDefaults
            }
            .padding(20)
            .frame(maxWidth: .infinity, alignment: .leading)
            .disabled(actionsDisabled)
        }
        .sheet(item: $sheetRoute) { route in
            switch route {
            case .service(let mode):
                ProviderServiceEditorSheet(mode: mode, model: model, settings: settings,
                                           automation: automation)
            case .models(let providerID):
                ProviderModelsSheet(providerID: providerID, model: model, settings: settings)
            case .chatGPTModels:
                if let chatGPT {
                    ChatGPTModelsSheet(model: model, publication: chatGPT) { next in await acceptChatGPT(next) }
                }
            }
        }
        .confirmationDialog(confirmationTitle, isPresented: Binding(
            get: { confirmation != nil },
            set: { if !$0 { confirmation = nil } }), titleVisibility: .visible) {
                if let action = confirmation {
                    Button(model.display.localized(action.buttonTitle), role: .destructive) {
                        confirmation = nil
                        confirm(action)
                    }
                    .disabled(confirmationDisabled(action))
                }
                Button(model.display.localized("キャンセル"), role: .cancel) { confirmation = nil }
            } message: {
                if let action = confirmation {
                    Text(confirmationMessage(action))
                }
            }
        .task {
            let persisted = await model.hostSettings()
            for provider in persisted.providers where provider.kind != .chatGPTPlan {
                if serviceDrafts[provider.id] == nil { serviceDrafts[provider.id] = ServiceDraft(provider: provider) }
            }
            if drawingDraft == nil { drawingDraft = persisted.models }
            // Opening model settings reads the saved publication only; it never fetches the catalog.
            let publication = try? await model.personalPlanRuntime().publication()
            await acceptChatGPT(publication)
        }
        .onChange(of: settings.host.providers) { _, providers in
            for provider in providers where provider.kind != .chatGPTPlan {
                if serviceDrafts[provider.id] == nil { serviceDrafts[provider.id] = ServiceDraft(provider: provider) }
            }
        }
        .onDisappear {
            for id in serviceDrafts.keys { serviceDrafts[id]?.credential = "" }
        }
    }

    private var serviceCards: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 10, alignment: .leading)],
                  alignment: .leading, spacing: 10) {
            // ModelAdministrationSettings.svelte: `chatgpt · 接続済み`, listed while the publication can be read,
            // first in the core `provider_groups` order.
            ForEach(settings.serviceCardProviders(signIn: chatGPT == nil ? nil : chatGPTProvider)) { provider in
                serviceCard(provider, status: provider.kind == .chatGPTPlan
                    ? ChatGPTStatusCopy.text("chatgpt_connected", language: model.display.preferences.language)
                    : model.display.localized(credentialStatus(provider.id)))
            }
        }
    }

    private func serviceCard(_ provider: ProviderSettings, status: String) -> some View {
        let selected = settings.selectedProviderID == provider.id
        return Button {
            settings.selectedProviderID = provider.id
        } label: {
            VStack(alignment: .leading, spacing: 5) {
                Text(model.display.providerName(provider)).inkuFont(13, weight: .semibold).lineLimit(2)
                Text(provider.id).inkuFont(12).foregroundStyle(.secondary).lineLimit(1)
                Text(status)
                    .inkuFont(12).foregroundStyle(.secondary)
                Text(model.display.webCopyFormat("settingsModelPublishedCount", "%@ モデルを公開中", settings.publishedModels(for: provider).count))
                    .inkuFont(12).foregroundStyle(.secondary)
            }
            .frame(maxWidth: .infinity, minHeight: 90, alignment: .topLeading)
            .padding(12)
            .background(selected ? Color.accentColor.opacity(0.10) : Color.primary.opacity(0.025),
                        in: RoundedRectangle(cornerRadius: 10))
            .overlay {
                RoundedRectangle(cornerRadius: 10)
                    .stroke(selected ? Color.accentColor : Color.primary.opacity(0.15), lineWidth: selected ? 2 : 1)
            }
            .contentShape(RoundedRectangle(cornerRadius: 10))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? [.isSelected] : [])
    }

    /// ModelAdministrationSettings.svelte for `chatgpt`: the personal-model note and the published models. It has no
    /// name, rate limit, URL or API key.
    private func chatGPTEditor(_ publication: ChatGPTPlanPublication) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 3) {
                Text(model.display.providerName(chatGPTProvider)).inkuFont(14, weight: .semibold)
                Text(model.display.localizedFormat("サービスID: %@", chatGPTProvider.id))
                    .inkuFont(12, design: .monospaced).foregroundStyle(.secondary).textSelection(.enabled)
            }
            Text(model.display.webCopy("chatgptPersonalModels", "この接続の本人用モデルです。「公開モデルを選択」で一覧を取得し、描画に使うモデルを選んで保存してください。他の利用者には公開されません。"))
                .inkuFont(12).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            modelSummary(chatGPTProvider) { sheetRoute = .chatGPTModels }
        }
        .padding(16)
        .background(Color.primary.opacity(0.025), in: RoundedRectangle(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).stroke(Color.primary.opacity(0.15)) }
    }

    private func acceptChatGPT(_ publication: ChatGPTPlanPublication?) async {
        chatGPT = publication
        await model.synchronizePersonalPlanModels(publication)
        settings.host = await model.hostSettings()
        if publication == nil, settings.selectedProviderID == ProviderSettings.personalPlan.id {
            settings.selectedProviderID = settings.orderedProviders.first?.id
        }
    }

    private func serviceEditor(_ provider: ProviderSettings) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .top, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(provider.displayName).inkuFont(14, weight: .semibold)
                    Text(model.display.localizedFormat("サービスID: %@", provider.id))
                        .inkuFont(12, design: .monospaced).foregroundStyle(.secondary).textSelection(.enabled)
                }
                Spacer(minLength: 8)
                Button(model.display.localized("名前変更")) { sheetRoute = .service(.rename(provider.id)) }
            }
            modelSummary(provider) { sheetRoute = .models(provider.id) }
            Divider()
            DisclosureGroup(model.display.localized("レート制限")) {
                rateSettings(provider).padding(.top, 10)
            }
            .id("rate-" + provider.id)
            Divider()
            DisclosureGroup(model.display.localized("接続設定")) {
                connectionSettings(provider).padding(.top, 10)
            }
            .id("connection-" + provider.id)
        }
        .padding(16)
        .background(Color.primary.opacity(0.025), in: RoundedRectangle(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).stroke(Color.primary.opacity(0.15)) }
    }

    private func modelSummary(_ provider: ProviderSettings, select: @escaping () -> Void) -> some View {
        let selectedModels = settings.publishedModels(for: provider)
        return VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .center, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(model.display.webCopy("settingsModelPublishedModels", "ユーザーに公開するモデル")).inkuFont(13).foregroundStyle(.secondary)
                    Text(model.display.webCopyFormat("settingsModelPublishedCount", "%@ モデルを公開中", selectedModels.count))
                        .inkuFont(13, weight: .semibold)
                }
                Spacer(minLength: 8)
                Button(model.display.localized("モデル選択"), action: select)
            }
            if selectedModels.isEmpty {
                Text(model.display.webCopy("settingsModelNoPublishedModels", "公開モデルは未選択です。"))
                    .inkuFont(13).foregroundStyle(.secondary)
            } else {
                ViewThatFits(in: .vertical) {
                    modelGroups(provider)
                    ScrollView { modelGroups(provider) }.frame(height: 220)
                }
                .frame(maxHeight: 220)
            }
        }
        .padding(13)
        .background(Color.primary.opacity(0.03), in: RoundedRectangle(cornerRadius: 10))
    }

    private func modelGroups(_ provider: ProviderSettings) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            ForEach(["llm", "vision"], id: \.self) { purpose in
                let models = settings.publishedModels(for: provider, purpose: purpose)
                if !models.isEmpty {
                    HStack(alignment: .top, spacing: 10) {
                        HStack(spacing: 4) {
                            Text(purpose == "llm" ? "LLM" : "Vision").fontWeight(.semibold)
                            Text("\(models.count)").foregroundStyle(.secondary)
                        }
                        .inkuFont(12).frame(width: 68, alignment: .leading).padding(.top, 5)
                        ModelSettingsChipLayout(spacing: 6) {
                            ForEach(models) { item in
                                Text(item.id).inkuFont(12)
                                    .padding(.horizontal, 9).padding(.vertical, 5)
                                    .background(Color.primary.opacity(0.04), in: Capsule())
                                    .overlay { Capsule().stroke(Color.primary.opacity(0.15)) }
                            }
                        }
                    }
                }
            }
        }
    }

    private func rateSettings(_ provider: ProviderSettings) -> some View {
        let draft = draft(for: provider)
        return VStack(alignment: .leading, spacing: 12) {
            rateField("毎分の要求数（RPM）", help: "このアプリが同じ接続先へ送る要求数です。写生文・解釈・辞書選択・構図・補完・再試行を含みます。0は上限なしです。",
                      provider: provider, key: \.rpm)
            rateField("毎分の入力トークン数（TPM）", help: "指示・記述・応答の型を含む入力の上限です。Geminiは送る前に計測し、ほかの接続先は安全側に見積もります。0は上限なしです。",
                      provider: provider, key: \.tpm)
            rateField("日次の要求数（RPD）", help: "再試行を含む1日当たりの要求数です。Geminiは太平洋時間、ほかの接続先はUTCの0時にリセットします。0は上限なしです。",
                      provider: provider, key: \.rpd)
            Text(model.display.localized("0は上限なし。毎分の枠を待ち、日次上限では生成を開始しません。"))
                .inkuFont(12).foregroundStyle(.secondary)
            Text(model.display.localized("未設定の標準Gemini接続は30／16,000／14,400、ほかの接続先は0が初期値です。契約の利用枠に合わせて設定してください。"))
                .inkuFont(12).foregroundStyle(.secondary)
            if draft.limits == nil {
                Text(model.display.localized("レート制限には0から1,000,000,000までの整数を設定してください。"))
                    .inkuFont(12).foregroundStyle(.red)
            }
            HStack {
                Spacer()
                Button { saveRates(provider) } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("保存")) }
                    .disabled(draft.limits == nil || !draft.ratesChanged(from: provider))
            }
        }
    }

    private func rateField(_ title: String, help: String, provider: ProviderSettings,
                           key: WritableKeyPath<ServiceDraft, String>) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            // No "i" button and no floating explanation (author 2026-11-12, as on the Web); VoiceOver reads the help.
            Text(model.display.localized(title)).inkuFont(13)
            TextField(model.display.localized(title), text: draftBinding(provider, key))
                .onSubmit {
                    let draft = draft(for: provider)
                    if !phone, draft.limits != nil, draft.ratesChanged(from: provider) { saveRates(provider) }
                }
                .textFieldStyle(.roundedBorder).autocorrectionDisabled()
                .accessibilityHint(model.display.localized(help))
        }
    }

    private func connectionSettings(_ provider: ProviderSettings) -> some View {
        let draft = draft(for: provider)
        let configured = settings.credentialStates[provider.id]
        return VStack(alignment: .leading, spacing: 14) {
            VStack(alignment: .leading, spacing: 5) {
                Text(model.display.localized("接続先URL")).inkuFont(13)
                HStack(spacing: 8) {
                    TextField(model.display.localized("接続先URL"), text: draftBinding(provider, \.url))
                        .onSubmit { if !phone, self.draft(for: provider).url != provider.baseURL.absoluteString { saveURL(provider) } }
                        .textFieldStyle(.roundedBorder).autocorrectionDisabled()
                    Button { saveURL(provider) } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("保存")) }
                        .disabled(draft.url == provider.baseURL.absoluteString)
                }
            }
            VStack(alignment: .leading, spacing: 5) {
                Text(model.display.localized("APIキー")).inkuFont(13)
                HStack(spacing: 8) {
                    SecureField(model.display.localized(configured == true ? "設定済みのAPIキーを保持" : "APIキー"),
                                text: configured == true ? .constant("") : draftBinding(provider, \.credential))
                        .textFieldStyle(.roundedBorder).autocorrectionDisabled()
                        .onSubmit {
                            let key = self.draft(for: provider).credential.trimmingCharacters(in: .whitespacesAndNewlines)
                            if !phone, !key.isEmpty { saveCredential(provider) }
                        }
                        .disabled(configured != false || credentialActionsDisabled)
                    if configured == true {
                        Button(model.display.localized("削除…"), role: .destructive) {
                            confirmation = .clearCredential(provider.id)
                        }.disabled(credentialActionsDisabled)
                    } else if configured == false {
                        Button { saveCredential(provider) } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("保存")) }
                            .disabled(credentialActionsDisabled || draft.credential.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    } else {
                        Button(model.display.localized("状態を確認")) {
                            Task { await settings.inspectAllCredentials() }
                        }
                    }
                }
                Text(model.display.localized("APIキーはKeychainに保存します。設定済みのキーは表示しません。変更するには先に削除してください。"))
                    .inkuFont(12).foregroundStyle(.secondary)
            }
            HStack(spacing: 10) {
                Spacer()
                Button(model.display.localized("サービスメモ")) { sheetRoute = .service(.memo(provider.id)) }
                Button(model.display.localized("サービスを削除…"), role: .destructive) {
                    confirmation = .deleteService(provider.id)
                }
            }
        }
    }

    private var drawingDefaults: some View {
        DisclosureGroup(model.display.localized("描画の既定値")) {
            VStack(alignment: .leading, spacing: 12) {
                if phone {
                    Stepper(model.display.localizedFormat("解釈の出力上限: %ld", drawingModels.stage1MaxTokens),
                            value: drawingBinding(\.stage1MaxTokens), in: 256...65536, step: 256)
                    Stepper(model.display.localizedFormat("補完の出力上限: %ld", drawingModels.holeMaxTokens),
                            value: drawingBinding(\.holeMaxTokens), in: 256...65536, step: 256)
                    HStack {
                        Spacer()
                        Button(model.display.localized("取消")) { drawingDraft = settings.host.models }.disabled(!drawingChanged)
                        Button(model.display.localized("既定値を保存")) { saveDrawingDefaults() }
                            .disabled(!drawingChanged)
                    }
                } else {
                    tokenLimit(model.display.label("解釈の出力上限", "Interpretation output limit"), \.stage1MaxTokens)
                    tokenLimit(model.display.label("補完の出力上限", "Completion output limit"), \.holeMaxTokens)
                }
            }
            .padding(.top, 10)
            .disabled(drawingDraft == nil)
        }
        .padding(16)
        .background(Color.primary.opacity(0.025), in: RoundedRectangle(cornerRadius: 12))
        .overlay { RoundedRectangle(cornerRadius: 12).stroke(Color.primary.opacity(0.15)) }
    }

    /// The Mac and the iPad: a number is saved when it is taken, and a refused one says why under its field.
    private func tokenLimit(_ label: String, _ key: WritableKeyPath<ModelSelection, Int>) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(label)
            Spacer()
            InkuNumberField(display: model.display, label: label, value: drawingModels[keyPath: key],
                            rule: InkuNumberRule(range: 256...65536, step: 256), width: 90) { number in
                guard let number else { return }
                guard !actionsDisabled else { throw HostError("settings_busy_or_unavailable") }
                var next = drawingModels
                next[keyPath: key] = number
                try await settings.saveTokenLimits(stage1: next.stage1MaxTokens, hole: next.holeMaxTokens, model: model)
                drawingDraft = settings.host.models
            }
        }
    }

    private var drawingChanged: Bool {
        let saved = settings.host.models
        return drawingDraft != nil && (drawingModels.stage1MaxTokens != saved.stage1MaxTokens || drawingModels.holeMaxTokens != saved.holeMaxTokens)
    }

    private var confirmationTitle: String {
        model.display.localized(confirmation?.title ?? "")
    }

    /// What is lost, and whether it comes back. Unlike the Web, deleting a service leaves its key in the Keychain.
    private func confirmationMessage(_ action: Confirmation) -> String {
        let name = settings.host.providers.first { $0.id == action.providerID }?.displayName ?? action.providerID
        let lost = switch action {
        case .clearCredential:
            model.display.webCopyFormat("settingsModelClearApiKeyConfirm", "%@ の保存済みAPIキーを削除しますか？ 削除したキーは元に戻せません。", name)
        case .deleteService:
            model.display.label("\(name) を接続サービス一覧から削除しますか？ 接続先・モデルの設定・メモも消え、元に戻せません。保存済みのAPIキーは Keychain に残ります。",
                                "Remove \(name) from the connection services? Its address, model settings and memo are deleted too. This cannot be undone. A saved API key stays in the Keychain.")
        }
        return lost + "\n" + model.display.localizedFormat("サービスID: %@", action.providerID)
    }

    private func credentialStatus(_ providerID: String) -> String {
        switch settings.credentialStates[providerID] {
        case true: "APIキー設定済み"
        case false: "APIキー未設定"
        case nil: "APIキー未確認"
        }
    }

    private func draft(for provider: ProviderSettings) -> ServiceDraft {
        serviceDrafts[provider.id] ?? ServiceDraft(provider: provider)
    }

    private func draftBinding(_ provider: ProviderSettings, _ key: WritableKeyPath<ServiceDraft, String>) -> Binding<String> {
        Binding(get: { draft(for: provider)[keyPath: key] }, set: { value in
            var next = draft(for: provider)
            next[keyPath: key] = value
            serviceDrafts[provider.id] = next
        })
    }

    private func drawingBinding<Value>(_ key: WritableKeyPath<ModelSelection, Value>) -> Binding<Value> {
        Binding(get: { drawingModels[keyPath: key] }, set: { value in
            var next = drawingModels
            next[keyPath: key] = value
            drawingDraft = next
        })
    }

    private func saveURL(_ provider: ProviderSettings) {
        let value = draft(for: provider).url
        perform {
            try await settings.saveProviderURL(providerID: provider.id, value: value, model: model)
            if let saved = settings.host.providers.first(where: { $0.id == provider.id }) {
                var next = draft(for: saved)
                next.url = saved.baseURL.absoluteString
                serviceDrafts[provider.id] = next
            }
        }
    }

    private func saveRates(_ provider: ProviderSettings) {
        guard let limits = draft(for: provider).limits else { return }
        perform {
            try await settings.saveProviderRateLimits(providerID: provider.id, limits: limits, model: model)
            if let saved = settings.host.providers.first(where: { $0.id == provider.id }) {
                var next = draft(for: saved)
                let effective = saved.effectiveRateLimits
                next.rpm = String(effective.requestsPerMinute)
                next.tpm = String(effective.tokensPerMinute)
                next.rpd = String(effective.requestsPerDay)
                serviceDrafts[provider.id] = next
            }
        }
    }

    private func saveCredential(_ provider: ProviderSettings) {
        guard !credentialActionsDisabled, settings.credentialStates[provider.id] == false else { return }
        let key = draft(for: provider).credential
        perform {
            guard !credentialsLocked else { throw HostError("settings_busy_or_unavailable") }
            try await settings.saveProviderCredential(providerID: provider.id, key: key, model: model)
            if var next = serviceDrafts[provider.id] {
                next.credential = ""
                serviceDrafts[provider.id] = next
            }
        }
    }

    private func saveDrawingDefaults() {
        let models = drawingModels
        perform {
            try await settings.saveTokenLimits(stage1: models.stage1MaxTokens, hole: models.holeMaxTokens, model: model)
            drawingDraft = settings.host.models
        }
    }

    private func confirm(_ action: Confirmation) {
        guard !confirmationDisabled(action) else { return }
        perform {
            switch action {
            case .clearCredential(let providerID):
                guard !credentialsLocked else { throw HostError("settings_busy_or_unavailable") }
                try await settings.clearProviderCredential(providerID: providerID, model: model)
                if var next = serviceDrafts[providerID] {
                    next.credential = ""
                    serviceDrafts[providerID] = next
                }
            case .deleteService(let providerID):
                try await settings.deleteProvider(providerID: providerID, model: model)
                serviceDrafts[providerID] = nil
                if var next = drawingDraft {
                    if next.stage1Model.hasPrefix(providerID + ":") { next.stage1Model = "" }
                    if next.stage2Model.hasPrefix(providerID + ":") { next.stage2Model = "" }
                    drawingDraft = next
                }
            }
        }
    }

    private func confirmationDisabled(_ action: Confirmation) -> Bool {
        switch action {
        case .clearCredential: credentialActionsDisabled
        case .deleteService: actionsDisabled
        }
    }

    private func perform(_ operation: @escaping @MainActor () async throws -> Void) {
        guard !actionsDisabled else { return }
        saving = true
        Task {
            do { try await operation() }
            catch { settings.error = errorMessage(error) }
            saving = false
        }
    }

    private func errorMessage(_ error: Error) -> String {
        switch (error as? HostError)?.code {
        case "provider_base_url_invalid":
            "接続先URLには認証情報・クエリ・フラグメントを含まないhttpまたはhttpsのURLを指定してください。"
        case "invalid_provider_rate_limits":
            "レート制限には0から1,000,000,000までの整数を設定してください。"
        case "credentials_unavailable":
            "APIキーの状態を確認できません。"
        case "credentials_write_failed":
            "APIキーを保存または削除できませんでした。"
        default:
            error.localizedDescription
        }
    }

    private struct ServiceDraft {
        var url: String
        var rpm: String
        var tpm: String
        var rpd: String
        var credential = ""

        init(provider: ProviderSettings) {
            url = provider.baseURL.absoluteString
            let limits = provider.effectiveRateLimits
            rpm = String(limits.requestsPerMinute)
            tpm = String(limits.tokensPerMinute)
            rpd = String(limits.requestsPerDay)
        }

        var limits: ProviderRateLimits? {
            guard let rpm = Self.integer(rpm), let tpm = Self.integer(tpm), let rpd = Self.integer(rpd) else { return nil }
            return .init(requestsPerMinute: rpm, tokensPerMinute: tpm, requestsPerDay: rpd)
        }

        func ratesChanged(from provider: ProviderSettings) -> Bool {
            guard let limits else { return true }
            let saved = provider.effectiveRateLimits
            return limits.requestsPerMinute != saved.requestsPerMinute || limits.tokensPerMinute != saved.tokensPerMinute
                || limits.requestsPerDay != saved.requestsPerDay
        }

        private static func integer(_ value: String) -> Int? {
            let trimmed = value.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty, trimmed.allSatisfy({ "0123456789".contains($0) }),
                  let parsed = Int(trimmed), (0...1_000_000_000).contains(parsed) else { return nil }
            return parsed
        }
    }

    private enum SheetRoute: Identifiable {
        case service(ProviderServiceEditorMode)
        case models(String)
        case chatGPTModels
        var id: String {
            switch self {
            case .service(let mode): "service-" + mode.id
            case .models(let providerID): "models-" + providerID
            case .chatGPTModels: "chatgpt-models"
            }
        }
    }

    private enum Confirmation {
        case clearCredential(String)
        case deleteService(String)
        var providerID: String {
            switch self { case .clearCredential(let id), .deleteService(let id): id }
        }
        var title: String {
            switch self {
            case .clearCredential: "この接続のAPIキーを削除します"
            case .deleteService: "このサービスを削除します"
            }
        }
        var buttonTitle: String {
            switch self {
            case .clearCredential: "APIキーを削除"
            case .deleteService: "サービスを削除"
            }
        }
    }
}

private struct ModelSettingsChipLayout: Layout {
    let spacing: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(subviews, width: proposal.width ?? .infinity).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let placement = arrange(subviews, width: bounds.width)
        for (index, point) in placement.points.enumerated() {
            subviews[index].place(at: CGPoint(x: bounds.minX + point.x, y: bounds.minY + point.y),
                                 anchor: .topLeading, proposal: ProposedViewSize(placement.sizes[index]))
        }
    }

    private func arrange(_ subviews: Subviews, width: CGFloat) -> (size: CGSize, points: [CGPoint], sizes: [CGSize]) {
        var points: [CGPoint] = []
        var sizes: [CGSize] = []
        var x: CGFloat = 0
        var y: CGFloat = 0
        var rowHeight: CGFloat = 0
        var measuredWidth: CGFloat = 0
        let available = max(0, width)
        for subview in subviews {
            let size = subview.sizeThatFits(ProposedViewSize(width: available.isFinite ? available : nil, height: nil))
            if x > 0, x + size.width > available {
                x = 0
                y += rowHeight + spacing
                rowHeight = 0
            }
            points.append(CGPoint(x: x, y: y))
            sizes.append(size)
            measuredWidth = max(measuredWidth, x + size.width)
            rowHeight = max(rowHeight, size.height)
            x += size.width + spacing
        }
        return (CGSize(width: available.isFinite ? available : measuredWidth, height: y + rowHeight), points, sizes)
    }
}
