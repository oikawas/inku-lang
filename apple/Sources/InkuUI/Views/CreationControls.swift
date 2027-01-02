import InkuCore
import InkuHost
import InkuPersistence
import SwiftUI

/// Web's caption button uses the same next action in the canvas and presentation controls.
@MainActor struct CanvasCaptionButton: View {
    @Bindable var display: DisplaySettings
    let caption: String
    var disabled = false

    private var supportsVertical: Bool { CanvasInteraction.supportsVerticalCaption(caption) }
    private var captionVertical: Bool { display.preferences.captionVertical && supportsVertical }
    var actionKey: String {
        CanvasInteraction.captionActionKey(visible: display.preferences.captionVisible,
            vertical: captionVertical, supportsVertical: supportsVertical)
    }
    var nextCaption: (visible: Bool, vertical: Bool) {
        CanvasInteraction.nextCaption(visible: display.preferences.captionVisible,
            vertical: captionVertical, supportsVertical: supportsVertical)
    }
    var icon: InkuIconName {
        display.preferences.captionVisible && captionVertical ? .btnCaptionVertical : .btnCaptionHorizontal
    }
    private var fallback: String {
        switch actionKey {
        case "canvasCaptionShowHorizontal": "詞書を横書きで表示"
        case "canvasCaptionSwitchVertical": "詞書を縦書きに切り替え"
        default: "詞書を隠す"
        }
    }
    var body: some View {
        Button {
            let next = nextCaption
            display.preferences.captionVertical = next.vertical
            display.preferences.captionVisible = next.visible
        } label: {
            InkuIcon(name: icon)
        }
        .buttonStyle(InkuFloatingCircleButtonStyle(active: display.preferences.captionVisible))
        .disabled(disabled)
        .accessibilityLabel(display.webCopy(actionKey, fallback))
        .accessibilityValue(display.localized(display.preferences.captionVisible ? "オン" : "オフ"))
        .inkuTooltip(display.tooltip(fallback, serverKey: actionKey))
    }
}

/// Every action receives the same work that supplies the canvas image and caption.
/// Web CanvasArtworkWorkspace.svelte:186-395: the marks sit at the work's lower left, the actions at its lower right,
/// as 34pt floating circles 14pt above the bottom and 18pt in from the side.
@MainActor
struct CreationCanvasControls: View {
    enum Corner { case left, right }

    @Bindable var model: AppModel
    let ui: WorkspaceUIState
    var corner = Corner.right
    let work: SavedWork?
    let saved: Bool
    let disabled: Bool
    var compactCanvas = false
    var browsingDisabled = false
    var canInsertSaijikiWord = false
    var generationInfoOpen = false
    /// Opens the exhibition; present only where the Web offers it (CanvasPanel: a saved work that can be heard, with
    /// a bundled viewer).
    var onExhibit: (() -> Void)? = nil
    var placement: PlacementDraft? = nil
    /// Why the picture's things cannot be moved.
    var grabBlocked: String? = nil
    var onGrab: () -> Void = {}
    let onReplayWork: (SavedWork) -> Void
    let onWorkAction: (SavedWork, String) -> Void
    let onShowSaijiki: () -> Void
    @State private var starTargetID: String?
    @State private var starredOverride: Bool?
    @State private var notice = LibraryChangeNotice()

    private var caption: String { work?.effectiveSourceText.trimmingCharacters(in: DescriptionLabels.descriptionWhitespace) ?? "" }
    private var starred: Bool {
        guard let work else { return false }
        return model.library.works.first(where: { $0.id == work.id })?.starred ?? starredOverride ?? work.starred
    }

    var body: some View {
        Group {
            switch corner {
            case .left: captionAndMarks
            case .right: outputControls
            }
        }
        .buttonStyle(InkuFloatingCircleButtonStyle())
        .onChange(of: work?.id, initial: true) { _, id in
            starTargetID = id; starredOverride = nil
        }
        .libraryChangeNotice(notice, display: model.display)
    }

    /// Things are moved: what cannot be used meanwhile is out of the picture's way, and comes back after.
    private var moving: Bool { model.grab.isOpen }

    private var captionAndMarks: some View {
        HStack(spacing: 6) {
            if !moving { marks }
            Button(action: onGrab) { InkuIcon(name: .btnGrab) }
                .buttonStyle(InkuFloatingCircleButtonStyle(active: moving))
                .disabled(!moving && grabBlocked != nil)
                .accessibilityLabel(model.display.webCopy("grabMoveThing", ""))
                .accessibilityAddTraits(moving ? .isSelected : [])
                .inkuTooltip(model.display.tooltipValue(moving ? model.display.webCopy("grabMoveThing", "") : grabBlocked ?? model.display.webCopy("grabMoveThing", "")))
        }.fixedSize()
    }

    @ViewBuilder private var marks: some View {
        CanvasCaptionButton(display: model.display, caption: caption, disabled: browsingDisabled || caption.isEmpty)
        // CanvasArtworkWorkspace.svelte:308: btn-star, or btn-star-filled when starred, alone in the circle.
        Button { toggleStar() } label: { InkuIcon(name: starred ? .btnStarFilled : .btnStar) }
            .buttonStyle(InkuFloatingCircleButtonStyle(active: starred, tint: starred ? Color(red: 0.84, green: 0.61, blue: 0.13) : nil))
            .accessibilityLabel(model.display.localized(starred ? "スターを外す" : "スターを付ける"))
            .accessibilityValue(model.display.localized(starred ? "オン" : "オフ"))
            .disabled(!saved || browsingDisabled || model.library.mutating)
            .inkuTooltip(model.display.tooltip(starred ? "スターを外す" : "スターを付ける", serverKey: starred ? "starOn" : "starOff"))
        if let work, saved {
            LibraryAnnotationMarkButton(model: model, work: work, mark: .revision).disabled(disabled)
        } else {
            Button {} label: { InkuIcon(name: .btnFlag) }
                .accessibilityLabel(model.display.localized("推敲の印"))
                .disabled(true)
        }
        if let placement, placement.showsCanvasControl(workID: work?.id) {
            let key = placement.visible ? "placementHide" : "placementShow"
            Button { placement.visible.toggle() } label: { InkuIcon(name: .btnPlacement) }
                .buttonStyle(InkuFloatingCircleButtonStyle(active: placement.visible))
                .disabled(disabled || browsingDisabled)
                .accessibilityLabel(model.display.webCopy(key, placement.visible ? "置きを隠す" : "置きを見せる"))
                .accessibilityValue(model.display.localized(placement.visible ? "オン" : "オフ"))
                .inkuTooltip(model.display.tooltip(placement.visible ? "置きを隠す" : "置きを見せる", serverKey: key))
        }
    }

    private var outputControls: some View {
        HStack(spacing: 6) {
            if showsListen && !compactCanvas {
                OnpuListenButton(model: model, ui: ui, work: work, saved: saved, disabled: disabled || browsingDisabled, inMenu: false)
            }
            if onExhibit != nil && !compactCanvas { exhibitButton(inMenu: false) }
            if compactCanvas {
                // While things are moved a simple UI has nothing left in it.
                if !moving || model.display.visible("detail_status") || showsListen || onExhibit != nil {
                    moreMenu
                        .accessibilityLabel(model.display.label("作品のその他の操作", "More work actions"))
                }
            } else {
                workActions(inMenu: false)
            }
            if model.display.visible("work_tools"), !moving {
                Button { perform("presentation") } label: { InkuIcon(name: .btnPresentation) }
                    .accessibilityLabel(model.display.localized("プレゼンテーションモードを開く"))
                    .disabled(work?.svg.isEmpty != false || browsingDisabled)
                    .inkuTooltip(model.display.tooltip("プレゼンテーションモード (全画面表示)", serverKey: "tooltipCanvasPresentation"))
            }
        }.fixedSize()
    }

    /// iOS opens the menu only from its own label, so the circle belongs to the label there; macOS drops a label's
    /// modifiers, so there it wraps the menu (`LibraryModelFilterMenu`).
    @ViewBuilder private var moreMenu: some View {
        let actions = Group {
            if showsListen {
                OnpuListenButton(model: model, ui: ui, work: work, saved: saved, disabled: disabled || browsingDisabled, inMenu: true)
            }
            if onExhibit != nil { exhibitButton(inMenu: true) }
            workActions(inMenu: true)
        }.buttonStyle(.automatic)
        #if os(macOS)
        Menu { actions } label: { InkuMenuIcon.image(.btnMore) }
            .inkuBorderlessMenu(hideIndicator: true, includingIOS: true)
            .fixedSize()
            .modifier(InkuFloatingCircleSurface(diameter: 34))
        #else
        Menu { actions } label: { InkuMenuIcon.image(.btnMore).modifier(InkuFloatingCircleSurface(diameter: 34)) }
            .inkuBorderlessMenu(hideIndicator: true, includingIOS: true)
            .fixedSize()
        #endif
    }

    private var showsListen: Bool { model.display.visible("work_tools") }

    /// Web Museum.svelte `.museum-launch`: the mark alone, which waits while the sound is on its way in or out. It also
    /// waits while things of the picture are moved: the exhibition would show the picture as saved.
    @ViewBuilder private func exhibitButton(inMenu: Bool) -> some View {
        let words = model.display.webCopy("museumLaunch", "展示を始める・音が鳴ります")
        Button { onExhibit?() } label: {
            if inMenu { Label { Text(words) } icon: { InkuMenuIcon.image(.btnExhibit) } }
            else { InkuIcon(name: .btnExhibit) }
        }
        .accessibilityLabel(words)
        .disabled(moving || ui.onpuPreparing || ui.onpuStopping)
        .inkuTooltip(model.display.tooltipValue(moving ? model.display.webCopy("grabBlocksUse", "") : model.display.webCopy("museumLaunch", "")))
    }

    @ViewBuilder private func workActions(inMenu: Bool) -> some View {
        if saved, model.display.visible("detail_status"), let id = work?.id, !id.isEmpty {
            // CanvasArtworkWorkspace.svelte:278: the bubble says the copy happened, for 1.2 s.
            Button { perform("copy-hash") } label: {
                if inMenu { Label(model.display.label("作品のUUIDをコピー", "Copy work UUID"), systemImage: "number") }
                else { Text("#").fontWeight(.semibold) }
            }
                .modifier(CanvasActionStyle(inMenu: inMenu, active: model.library.copiedHash == id))
                .accessibilityLabel(model.display.webCopy("historyIdCopyTitle", "クリックで作品のUUIDをコピーします"))
                .disabled(browsingDisabled)
                .inkuTooltip(model.display.tooltip("", serverKey: model.library.copiedHash == id ? "promptCopied" : "historyIdCopyTitle"))
        }
        if model.display.visible("work_tools"), !moving {
            Button { if let work { onReplayWork(work) } } label: { actionLabel("再現を比較", icon: "arrow.clockwise", inMenu: inMenu) }
                .accessibilityLabel(model.display.localized("再現を比較"))
                .disabled(!saved || disabled)
                .inkuTooltip(model.display.tooltip("保存時のSVGと、同じ保存条件を現行エンジンで描いた結果を比較します。作品・履歴・系譜は変わりません。",
                                                   serverKey: "historyReplayTitle"))
        }
        if model.display.visible("detail_status") {
            Button { perform("info") } label: { actionLabel("生成情報", icon: "info.circle", inMenu: inMenu) }
                .modifier(CanvasActionStyle(inMenu: inMenu, active: generationInfoOpen))
                .accessibilityLabel(model.display.localized("生成情報"))
                .disabled(work == nil || browsingDisabled)
                .inkuTooltip(model.display.tooltip("選択中作品の生成情報を表示"))
        }
        if model.display.visible("work_tools") {
            Button(action: onShowSaijiki) { actionLabel("歳時記を開く", icon: "book", inMenu: inMenu) }
                .disabled(browsingDisabled)
                .accessibilityLabel(model.display.localized("歳時記を開く"))
                .inkuTooltip(canInsertSaijikiWord
                    ? model.display.tooltip("歳時記で語の作例と説明を確認します。語をクリックすると、編集中の指示書に挿入します。")
                    : model.display.tooltip("歳時記の語と説明を参照します。", serverKey: "tooltipSaijikiToggle"))
        }
        if !moving { leavingActions(inMenu: inMenu) }
    }

    /// The ways the saved picture leaves.
    @ViewBuilder private func leavingActions(inMenu: Bool) -> some View {
        if model.display.visible("work_tools") {
            SavedWorkExportMenu(model: model, count: saved ? 1 : 0, symbolOnly: !inMenu, onAction: perform)
                .disabled(exportDisabled)
                .inkuTooltip(exportTooltip)
        } else {
            Button { perform("export-card") } label: { actionLabel("共有カード", icon: "square.and.arrow.down", inMenu: inMenu) }
                .accessibilityLabel(model.display.localized("共有カード"))
                .disabled(exportDisabled)
        // CanvasArtworkWorkspace.svelte:340,359 and SavedWorkExportMenu.svelte:173: the share card in a simple UI,
        // the export menu for a saved work, and why an unsaved one cannot leave yet.
        .inkuTooltip(exportTooltip)
        }
        Button {
            guard let work, !disabled else { return }
            Task { await model.copyImage(work: work) }
        } label: { actionLabel("クリップボードにコピー", icon: "doc.on.clipboard", inMenu: inMenu) }
        .accessibilityLabel(model.display.localized("クリップボードにコピー"))
        // CanvasArtworkWorkspace.svelte:368: after a copy the bubble names the result.
        .disabled(work?.svg.isEmpty != false || disabled)
        .inkuTooltip(model.clipboardMessageKey.map { model.display.tooltip($0 == "canvasCopiedToClipboard" ? "クリップボードにコピーしました" : "クリップボードにコピーできませんでした", serverKey: $0) }
                     ?? model.display.tooltip("クリップボードにコピー", serverKey: "canvasCopyToClipboard"),
                     wide: model.clipboardMessageKey != nil)
    }

    @ViewBuilder private func actionLabel(_ title: String, icon: String, inMenu: Bool) -> some View {
        if inMenu { Label(model.display.localized(title), systemImage: icon) }
        else { Image(systemName: icon) }
    }

    /// The work on the canvas can be written out also while another is drawn.
    private var exportDisabled: Bool { !saved || browsingDisabled || !model.canReadSavedWorks }

    private var exportTooltip: String {
        if !saved {
            return work == nil ? model.display.tooltip("書き出す", serverKey: "exportLabel")
                : model.display.tooltip("書き出すには、先に作品を保存してください。", serverKey: "exportSaveFirst")
        }
        return model.display.visible("work_tools") ? model.display.tooltip("書き出す", serverKey: "exportLabel")
            : model.display.tooltip("共有カード", serverKey: "historyCardExport")
    }

    private func perform(_ action: String) {
        guard let work else { return }
        let allowed = SavedWorkActionState.isBrowsingAction(action) ? !browsingDisabled
            : action.hasPrefix("export-") ? !exportDisabled : !disabled
        guard allowed else { return }
        onWorkAction(work, action)
    }

    private func toggleStar() {
        guard var target = work, saved, !browsingDisabled, !model.library.mutating else { return }
        target.starred = starred
        let pinnedTarget = target
        Task {
            await notice.change(model.library) { await $0.toggleStar(pinnedTarget) }
            do {
                let value = try await model.auxiliaryDatabase().work(id: pinnedTarget.id)
                guard starTargetID == pinnedTarget.id, !Task.isCancelled else { return }
                starredOverride = value?.starred
            } catch {
                guard starTargetID == pinnedTarget.id, !Task.isCancelled else { return }
                model.errorText = error.localizedDescription
            }
        }
    }
}

private struct CanvasActionStyle: ViewModifier {
    let inMenu: Bool
    let active: Bool

    func body(content: Content) -> some View {
        if inMenu { content } else { content.buttonStyle(InkuFloatingCircleButtonStyle(active: active)) }
    }
}

/// CanvasPanel.svelte:998-1008: the work tab's round "generation info" button, repeated on the lineage tab (where the work
/// tab's controls are hidden). It runs the same action, so the one drawer opens and closes from either tab.
@MainActor
struct LineageGenerationInfoButton: View {
    let display: DisplaySettings
    let work: SavedWork?
    let browsingDisabled: Bool
    let generationInfoOpen: Bool
    let onWorkAction: (SavedWork, String) -> Void

    var body: some View {
        Button { if let work { onWorkAction(work, "info") } } label: { Image(systemName: "info.circle") }
            .buttonStyle(InkuFloatingCircleButtonStyle(active: generationInfoOpen))
            .accessibilityLabel(display.localized("生成情報"))
            .disabled(work == nil || browsingDisabled)
            .inkuTooltip(display.tooltip("選択中作品の生成情報を表示"))
    }
}

/// CanvasArtworkWorkspace.svelte:168-182: one badge per layer that fell back, top right, each naming why.
@MainActor
struct CanvasFallbackBadges: View {
    let display: DisplaySettings
    let work: SavedWork?
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let interpret = work?.interpretFallback.flatMap { $0.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : $0 }
        let compose = FallbackCopy.composeReason(work?.composeFallback)
        VStack(alignment: .trailing, spacing: 6) {
            if let interpret {
                badge(display.webCopy("interpretFallbackBadge", "解釈フォールバック"))
                    .inkuTooltip(display.tooltipValue(FallbackCopy.interpretHint(interpret, language: display.preferences.language)),
                                 placement: .bottom, wide: true)
            }
            if let compose {
                badge(display.webCopy("composeFallbackBadge", "作曲フォールバック"))
                    .inkuTooltip(display.tooltipValue(FallbackCopy.composeHint(compose, language: display.preferences.language)),
                                 placement: .bottom, wide: true)
            }
        }
    }

    private func badge(_ title: String) -> some View {
        let dark = colorScheme == .dark
        return Text(title).inkuFont(11).lineLimit(1).fixedSize()
            .foregroundStyle(dark ? Color(red: 0.957, green: 0.863, blue: 0.69) : Color(red: 0.42, green: 0.267, blue: 0.063))
            .padding(.vertical, 5).padding(.horizontal, 9)
            .background(Capsule().fill((dark ? Color(red: 0.353, green: 0.263, blue: 0.094) : Color(red: 0.965, green: 0.886, blue: 0.741)).opacity(0.88)))
            .overlay(Capsule().stroke(dark ? Color(red: 0.847, green: 0.655, blue: 0.361) : Color(red: 0.753, green: 0.541, blue: 0.243)))
            .shadow(color: .black.opacity(0.13), radius: 5, y: 2)
    }
}

/// `+page.svelte:2856-2905` `.stats-section`: elapsed time and tokens of the displayed work by stage, behind a toggle
/// that remembers whether it was open. The Server times provider calls the way `provider_stage_record` sorts them:
/// hole completion is Stage 2, the composition reading counts only in the total, the rest is Stage 1.
@MainActor
struct CreationResultLog: View {
    @Bindable var model: AppModel
    let work: SavedWork

    private struct StageFigures { var elapsedMS: UInt64 = 0; var input: UInt64?; var output: UInt64? }

    private var figures: (stage1: StageFigures, stage2: StageFigures, total: StageFigures) {
        var stage1 = StageFigures(), stage2 = StageFigures(), total = StageFigures()
        for metric in model.providerMetrics {
            let elapsed = metric.elapsedMS ?? 0
            func add(_ figures: inout StageFigures) {
                figures.elapsedMS += elapsed
                if let value = metric.usage?.inputTokens { figures.input = (figures.input ?? 0) + value }
                if let value = metric.usage?.outputTokens { figures.output = (figures.output ?? 0) + value }
            }
            switch metric.action {
            case "complete_visible_ddl_holes": add(&stage2)
            case "read_composition", "choose_laws", "choose_colors": break
            default: add(&stage1)
            }
            add(&total)
        }
        return (stage1, stage2, total)
    }

    var body: some View {
        let display = model.display
        let open = display.preferences.resultLogOpen ?? false
        let values = figures
        if values.total.elapsedMS > 0 {
            VStack(alignment: .leading, spacing: 0) {
                Button {
                    display.preferences.resultLogOpen = !open
                } label: {
                    HStack(spacing: 5) {
                        Text("▶").font(.system(size: 9 * display.preferences.textScale)).rotationEffect(.degrees(open ? 90 : 0))
                        Text(display.webCopy("resultLogLabel", "結果ログ")).inkuFont(12)
                        Spacer(minLength: 0)
                    }
                    .foregroundStyle(.secondary).padding(.vertical, 6).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityValue(display.localized(open ? "展開中" : "折りたたみ中"))
                .inkuTooltip(display.tooltip("解釈・描画それぞれの所要時間とトークン数を表示します", serverKey: "tooltipStatsToggle"),
                             placement: .right)
                if open {
                    VStack(alignment: .leading, spacing: 5) {
                        if values.stage1.elapsedMS > 0 { row(display.webCopy("statsInterp", "DDL生成"), values.stage1) }
                        if let reason = work.interpretFallback, !reason.isEmpty {
                            textRow(display.webCopy("interpretFallbackBadge", "解釈フォールバック"),
                                    FallbackCopy.interpretHint(reason, language: display.preferences.language))
                        }
                        textRow(display.webCopy("composeFallbackBadge", "作曲フォールバック"), composeRecord)
                        row(display.webCopy("statsStruct", "JSON生成・SVGレンダリング"), values.stage2)
                        row(display.webCopy("statsTotal", "合計"), values.total)
                    }
                    .inkuFont(12).foregroundStyle(.secondary)
                    .padding(.vertical, 8).padding(.horizontal, 10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(InkuColor.bg2, in: RoundedRectangle(cornerRadius: 4))
                    .overlay(alignment: .leading) { Rectangle().fill(InkuColor.border2).frame(width: 2) }
                }
            }
        }
    }

    /// Web `composeFallbackRecord(state)` with the hint in brackets when a fallback was drawn.
    private var composeRecord: String {
        let english = model.display.preferences.language == "en"
        let raw = work.composeFallback?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if raw.isEmpty { return english ? "Not recorded" : "記録なし" }
        if raw == "none" { return english ? "No" : "なし" }
        return (english ? "Yes" : "あり") + " (" + FallbackCopy.composeHint(raw, language: model.display.preferences.language) + ")"
    }

    private func row(_ key: String, _ value: StageFigures) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(key).foregroundStyle(.tertiary).frame(minWidth: 108, alignment: .leading)
            HStack(spacing: 10) {
                (Text(model.display.webCopy("statsElapsed", "経過時間") + " ").foregroundStyle(.tertiary)
                    + Text(String(format: "%.1fs", Double(value.elapsedMS) / 1000)))
                (Text(model.display.webCopy("statsTokens", "Token") + " ").foregroundStyle(.tertiary)
                    + Text("\(value.input.map(String.init) ?? "-")→\(value.output.map(String.init) ?? "-")tok"))
            }.monospacedDigit().lineLimit(1)
        }
    }

    private func textRow(_ key: String, _ value: String) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(key).foregroundStyle(.tertiary).frame(minWidth: 108, alignment: .leading)
            Text(value).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// Web `interpretFallbackHint` / `composeFallbackHint` (i18n ja.ts/en.ts:645-657) and `composeFallbackReason`.
/// The exported reference keeps only the last branch of each, so the three readings are written here.
enum FallbackCopy {
    static func composeReason(_ value: String?) -> String? {
        guard let trimmed = value?.trimmingCharacters(in: .whitespacesAndNewlines), !trimmed.isEmpty, trimmed != "none" else { return nil }
        return trimmed
    }

    static func interpretHint(_ reason: String, language: String) -> String {
        let english = language == "en"
        switch reason {
        case "stage1_hard_timeout":
            return english ? "Writing the instructions timed out, so a stock set of instructions was performed."
                : "指示書を書く工程が時間内に応答しなかったため、定型の代替DDLで描画しました。"
        case "stage1_empty_output":
            return english ? "Writing the instructions returned nothing, so a stock set of instructions was performed."
                : "指示書を書く工程が空の応答を返したため、定型の代替DDLで描画しました。"
        default:
            return english ? "Writing the instructions failed, so a stock set of instructions was performed."
                : "指示書を書く工程が失敗したため、定型の代替DDLで描画しました。"
        }
    }

    static func composeHint(_ reason: String, language: String) -> String {
        let english = language == "en"
        switch reason {
        case "stage2_hard_timeout":
            return english ? "In an old work, the score-writing step timed out and a stock score was performed."
                : "旧作品では楽譜を組む工程が時間内に応答せず、定型の楽譜で描画しました。"
        case "stage2_empty_output":
            return english ? "In an old work, the score-writing step returned nothing and a stock score was performed."
                : "旧作品では楽譜を組む工程が空の応答を返し、定型の楽譜で描画しました。"
        default:
            return english ? "In an old work, the score-writing step failed and a stock score was performed." : "旧作品では楽譜を組む工程が失敗し、定型の楽譜で描画しました。"
        }
    }
}

/// Web `ddlLabelIn(lang)` for a saved work's instructions: "指示書（日本語DDL）" or "指示書（英語DDL）" (the Japanese
/// text is the localization key). The language is the core's resolution of the text with the work's recorded
/// language, else the display language, as the DDL box of a saved work names it (Web DdlViewer `lang`). The iPhone
/// viewer's menu, the library's long-press menu and the instructions sheet use the same words (2026-12-09).
enum SavedInstructionsHeading {
    static func language(ddl: String, resolved: String?, displayLanguage: String) -> String {
        let requested = InkuCore.normalizeInstructionLanguage(value: resolved, defaultLanguage: "auto") ?? "auto"
        return InkuCore.resolveInstructionLanguage(text: ddl, requested: requested, fallback: displayLanguage) ?? "ja"
    }

    static func key(language: String) -> String { language == "ja" ? "指示書（日本語DDL）" : "指示書（英語DDL）" }

    static func key(ddl: String, resolved: String?, displayLanguage: String) -> String {
        key(language: language(ddl: ddl, resolved: resolved, displayLanguage: displayLanguage))
    }
}

/// Saved process text is independent of the model's current authoring session.
@MainActor
struct CreationDisplayedProcess: View {
    @Bindable var model: AppModel
    let work: SavedWork
    let saved: Bool
    let disabled: Bool
    let onWorkAction: (SavedWork, String) -> Void
    var pinned = false
    var onNewDDL: (() -> Void)? = nil
    var beforeReview: String? = nil

    private var sketch: String? { work.sketchText.flatMap { $0.isEmpty ? nil : $0 } }
    private var ddl: String { work.ddl ?? "" }
    private var hasDDL: Bool { !ddl.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
    /// The box's draft: what "Draw from instructions" draws.
    private var boxText: String { model.ddlBoxText(for: work) }
    private var boxEditable: Bool { saved && !disabled && !work.trashed && !model.isBusy && !model.grab.isOpen }
    @State private var confirmingDiscard = false
    @State private var beforeReviewPending: Int?
    @State private var beforeReviewFailed = false
    @State private var displayedContext: SavedAuthoringContext?
    @State private var composition: CompositionRecordSnapshot?
    @State private var movedThings: Set<Int> = []
    private var readRecord: Data? { displayedContext?.descriptionDDL ?? (model.selectedWorkID == work.id ? model.savedDescriptionDDL : nil) }
    /// The language of the instructions is decided by core; it is asked again only when the text, the recorded
    /// language or the display language changes, not on every redraw of this panel.
    @State private var headingMemo = ValueMemo<[String], String>()
    private var ddlHeading: String {
        let resolved = work.instructionLangResolved ?? "\u{0}", display = model.display.preferences.language
        return headingMemo.value(for: [resolved, ddl, display]) {
            SavedInstructionsHeading.key(ddl: ddl, resolved: work.instructionLangResolved, displayLanguage: display)
        }
    }

    var body: some View {
        Group {
            if pinned {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 12, pinnedViews: [.sectionHeaders]) {
                        processIntro
                        if model.display.visible("ddl_tools") && (work.ddl != nil || onNewDDL != nil) {
                            Section {
                                if work.ddl != nil { DdlBoxEditor(model: model, work: work, editable: boxEditable, growsToFit: true) }
                                beforeReviewContent
                            } header: { ddlHeader.padding(.vertical, 6).background(InkuColor.bg) }
                        }
                        if model.display.visible("detail_status") { CreationResultLog(model: model, work: work) }
                    }.frame(maxWidth: .infinity, alignment: .leading)
                }
                .safeAreaInset(edge: .bottom, spacing: 0) {
                    if model.display.visible("ddl_tools"), work.ddl != nil { ddlActions.padding(.vertical, 6).background(InkuColor.bg) }
                }
            } else {
                VStack(alignment: .leading, spacing: 12) {
                    processIntro
                    if model.display.visible("ddl_tools") && (work.ddl != nil || onNewDDL != nil) {
                        ddlHeader
                        if work.ddl != nil {
                            DdlBoxEditor(model: model, work: work, editable: boxEditable)
                            beforeReviewContent
                            ddlActions
                        }
                    }
                }
            }
        }
        .task(id: work.id) {
            displayedContext = nil
            composition = nil
            movedThings = []
            guard saved else { return }
            let context = try? await model.savedConfiguration(workID: work.id)
            let record = try? await model.compositionRecord(work: work)
            let moved = record?.own == nil ? await model.thingsMovedByHand(in: work, since: record?.inherited?["history_id"].string) : []
            guard !Task.isCancelled else { return }
            displayedContext = context
            composition = record
            movedThings = moved
        }
    }

    private var processIntro: some View {
        Group {
            if pinned {
                PipelineCompletionView(model: model)
                PipelineDiagnosticsView(raw: model.diagnosticsJSON, display: model.display, pluginWords: model.pluginWords)
            }
            // `+page.svelte` `.displayed-work-heading`: 12px semibold under a rule, 16pt above.
            Text(model.display.webCopy("displayedWorkProcessWithComposition", "表示中作品の写生・構図・指示書")).inkuFont(12, weight: .semibold)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.top, 16)
                .overlay(alignment: .top) { Rectangle().fill(InkuColor.border).frame(height: 1) }
            HStack {
                DisclosureGroup(isExpanded: Binding(
                    get: { model.display.preferences.sketchExpanded ?? true },
                    set: { model.display.preferences.sketchExpanded = $0 })) {
                    VStack(alignment: .leading, spacing: 8) {
                        if !sketchNote.isEmpty {
                            Text(model.display.localized(sketchNote)).inkuFont(12).foregroundStyle(.secondary)
                        }
                        if let shown = sketch {
                            Text(shown).inkuFont(13).lineSpacing(13 * 0.5).textSelection(.enabled)
                        }
                        if let grain = work.sketchGrain {
                            Text(model.display.localizedFormat("旧写生の区切り: %@（保存記録）", grain))
                                .inkuFont(12).foregroundStyle(.secondary)
                        }
                    }.padding(.top, 6)
                } label: { Text(readRecord != nil ? model.display.webCopy("readDrawReadingLabel", "写生（読み）") : model.display.webCopy("sketchLabel", "写生")).inkuFont(12, weight: .semibold) }
                .inkuTooltip(model.display.tooltip("写生層が書いた文章を表示します。", serverKey: "tooltipSketchToggle"))
            }
            CompositionSection(model: model, work: work, snapshot: composition, movedThings: movedThings, saved: saved, disabled: !saved || disabled,
                               onAction: onWorkAction)
        }
    }

    @Environment(\.inkuPhoneLayout) private var phone

    /// One row while everything fits; the English words take a second one.
    @ViewBuilder private var ddlHeader: some View {
        if phone {
            WrappingHStack(spacing: 8) { ddlHeaderTitle; ddlHeaderButtons }
        } else {
            InstructionsHeadingRow { ddlHeaderTitle } buttons: { ddlHeaderButtons }
        }
    }

    private var ddlHeaderTitle: some View {
        InkuIconLabel(icon: .labelDdl, title: work.ddl == nil ? model.display.localized("指示書") : model.display.localized(ddlHeading))
            .inkuFont(12, weight: .semibold)
            .inkuTooltip(model.display.tooltip("指示書はこの言語の文法で読みます。", serverKey: "tooltipDdlLang"))
    }

    @ViewBuilder private var ddlHeaderButtons: some View {
        if let onNewDDL {
            Button(action: onNewDDL) { InkuIconLabel(icon: .btnDdlNew, title: model.display.webCopy("ddlNewButton", "指示書を新規作成")) }
                .buttonStyle(InkuGhostButtonStyle()).disabled(disabled)
                .inkuTooltip(model.display.tooltip("記述を介さず、指示書を直接書いて独立した作品として描画します", serverKey: "tooltipDdlNew"))
        }
        if work.ddl != nil {
            Button { onWorkAction(work, "ddl") } label: { InkuIconLabel(icon: .btnDdlEditor, title: model.display.localized("指示書エディタ")) }
                .buttonStyle(InkuGhostButtonStyle())
                .disabled(!saved || !hasDDL || disabled || model.grab.isOpen)
                .inkuTooltip(model.display.tooltip("表示中の作品の指示書を編集して、その子として描き直します", serverKey: "tooltipDdlEdit"))
        }
    }

    @ViewBuilder private var beforeReviewContent: some View {
        if let beforeReview, !beforeReview.isEmpty {
            DisclosureGroup(model.display.localized("見比べる前の指示書")) {
                Text(beforeReview).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                if beforeReviewFailed {
                    Text(model.display.webCopy("placementFailed", "置きを更新できませんでした。")).foregroundStyle(.red)
                } else if let beforeReviewPending, let notice = model.placementNotice(pending: beforeReviewPending) {
                    Text(notice).foregroundStyle(.orange).fixedSize(horizontal: false, vertical: true)
                }
                Button(model.display.localized("この指示書で子を描く")) {
                    Task { _ = await model.drawEditedDDL(work: work, source: beforeReview, forceEdit: true) }
                }.disabled(disabled || model.grab.isOpen || beforeReviewPending == nil)
            }
            .task(id: [work.id, beforeReview, model.placementRecordKey]) {
                beforeReviewPending = nil
                beforeReviewFailed = false
                do {
                    let count = try await model.beforeReviewPlacementCount(source: beforeReview, workID: work.id)
                    guard !Task.isCancelled else { return }
                    beforeReviewPending = count
                } catch {
                    if !Task.isCancelled { beforeReviewFailed = true }
                }
            }
        }
    }

    private var ddlActions: some View {
                HStack {
                    Spacer(minLength: 0)
                    if saved {
                        // DdlViewer `requestDiscardEdits`: back to the work's saved instructions, as one undoable step.
                        Button { confirmingDiscard = true } label: { InkuIconLabel(icon: .btnDiscard, title: model.display.localized("編集を破棄")) }
                            .buttonStyle(InkuGhostButtonStyle())
                            .disabled(!boxEditable || (boxText == ddl && model.placementBox.record == nil))
                            .confirmationDialog(model.display.localized("この作品を描いたときの指示書に戻します。編集した内容は失われます。"),
                                                isPresented: $confirmingDiscard, titleVisibility: .visible) {
                                Button(model.display.localized("破棄する"), role: .destructive) {
                                    guard boxEditable else { return }
                                    model.placementBox.reset()
                                    model.ddlBoxInsertion = InkuEditorInsertion(text: ddl, replacesAll: true)
                                }
                                Button(model.display.localized("キャンセル"), role: .cancel) {}
                            }
                    }
                    Button { onWorkAction(work, "draw-ddl") } label: { InkuIconLabel(icon: .btnReplayDdl, title: model.display.localized("指示書から描画")) }
                        .buttonStyle(InkuGhostButtonStyle())
                        .disabled(!saved || !DDLSource.hasBody(boxText) || disabled || model.grab.isOpen || model.ddlBoxRangeBlocked)
                        .inkuTooltip(model.display.tooltip(model.display.label("表示中の指示書（正規化DDL）を必要に応じて補完して描き直します。記述から指示書を書き直さないので、読みは変わりません。", "Completes the shown instructions (normalized DDL) if needed and redraws them. It does not rewrite them from the description, so the reading stays unchanged."), serverKey: "tooltipDdlPaint"))
                }
    }

    @State private var sketchNoteMemo = ValueMemo<SketchNoteKey, String>()
    private var sketchNote: String {
        let japanese = model.display.preferences.language != "en"
        return sketchNoteMemo.value(for: SketchNoteKey(record: readRecord, state: work.sketchState, japanese: japanese)) {
            if let data = readRecord, let record = try? ExactJSON(data: data) {
                return DrawPresentation.readingNote(record["reading_state"].string, japanese: japanese)
            }
            return DrawPresentation.sketchNote(work.sketchState, japanese: japanese)
        }
    }
}

struct SketchNoteKey: Equatable {
    let record: Data?
    let state: String?
    let japanese: Bool
}

/// Keeps the last answer for one key, so a body that asks again with the same key does not recompute it.
/// A different key always recomputes: it never serves an answer made for another input.
@MainActor
final class ValueMemo<Key: Equatable, Value> {
    private var key: Key?
    private var kept: Value?
    private(set) var computations = 0

    func value(for next: Key, make: () -> Value) -> Value {
        if let kept, key == next { return kept }
        let made = make()
        key = next
        kept = made
        computations += 1
        return made
    }
}
