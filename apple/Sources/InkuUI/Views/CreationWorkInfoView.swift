import InkuHost
import InkuPersistence
import SwiftUI

@MainActor
struct CreationWorkInfoView: View {
    @Bindable var model: AppModel
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.inkuPhoneLayout) private var phoneLayout
    /// iPad (ios-app 7c fixes): a panel too narrow for the 190-point label column stacks labels as on an iPhone.
    @State private var narrowPanel = false
    private var phone: Bool { phoneLayout || narrowPanel }
    private let work: SavedWork?
    @State private var information: SavedGenerationInformation?
    @State private var compositionSnapshot: CompositionRecordSnapshot?
    @State private var loading = true
    @State private var loadError: String?
    @State private var localTab = "details"
    /// The drawer over the canvas keeps its tab when the work changes (Web CanvasGenerationInfo lives in CanvasPanel).
    private let keptTab: Binding<String>?
    private var tab: String {
        get { keptTab?.wrappedValue ?? localTab }
        nonmutating set { if let keptTab { keptTab.wrappedValue = newValue } else { localTab = newValue } }
    }
    @State private var expandedPrompts: Set<String> = []
    @State private var copied: String?
    @State private var copyToken = UUID()
    @State private var loadToken = UUID()
    @State private var note = LibraryNoteEditorModel()
    @State private var svgWeight: SavedSVGWeight?
    @State private var scoreText = ""
    /// The score highlighted for one colour scheme at a time (the other is made when the scheme changes).
    @State private var scoreDisplay = ScoreDisplay(text: "")
    /// iOS: the score's horizontal scroll, which keeps its line numbers at the left edge.
    @State private var scoreScrollX: CGFloat = 0
    /// Parsed once when the work's information arrives, not on each keystroke in the comment box.
    @State private var descriptionRecord: ExactJSON?
    @State private var catalogReadingRecord: ExactJSON?
    /// Web `catalogFallbackNote`: set when the automatic catalog choice fell back to the default (I-730).
    @State private var catalogFallbackNote: String?
    @State private var colorMapParsed: ColorMapParse?
    @State private var pluginOffersJA: [String] = []
    @State private var pluginOffersEN: [String] = []

    /// Set when the view is the drawer over the canvas rather than a sheet.
    private let onClose: (() -> Void)?

    init(model: AppModel, work: SavedWork? = nil, tab: Binding<String>? = nil, onClose: (() -> Void)? = nil) {
        self.model = model
        self.work = work ?? model.displayedWork
        self.keptTab = tab
        self.onClose = onClose
    }

    private func close() {
        if let onClose { onClose() } else { dismiss() }
    }

    var body: some View {
        VStack(spacing: 14) {
            HStack {
                Text(model.display.localized("生成情報")).inkuFont(13, weight: .semibold)
                Spacer()
                if loading { ProgressView().controlSize(.small) }
                // Web CanvasGenerationInfo.svelte:348: the icon alone; the word moves to the VoiceOver name (the bubble
                // already says it).
                Button(action: close) { InkuIcon(name: .btnClose).inkuPhoneTarget() }
                    .keyboardShortcut(.cancelAction)
                    .buttonStyle(InkuGhostButtonStyle())
                    .accessibilityLabel(model.display.localized("閉じる"))
                    .inkuTooltip(model.display.tooltip("閉じる"))
            }
            if let work {
                Text(information?.context?.imageDDL != nil
                     ? model.display.label("画像", "Image") + ((information?.context?.imageProvenance ?? "").isEmpty ? "" : " · " + (information?.context?.imageProvenance ?? ""))
                     : model.workPresentationTitle(work))
                    .inkuFont(13).lineLimit(2).frame(maxWidth: .infinity, alignment: .leading).textSelection(.enabled)
                // CanvasGenerationInfo `.generation-info-tabs`: underline text tabs over the page.
                VStack(spacing: 0) {
                    HStack(spacing: 0) {
                        InkuTextTab(title: model.display.localized("詳細"), selected: tab == "details", compact: true) { tab = "details" }
                        InkuTextTab(title: copy("tabPrompts", "プロンプト"), selected: tab == "prompts", compact: true) { tab = "prompts" }
                        InkuTextTab(title: copy("tabScore", "Score (JSON)"), selected: tab == "score", compact: true) { tab = "score" }
                        Spacer(minLength: 0)
                    }
                    .overlay(alignment: .bottom) { Rectangle().fill(InkuColor.border).frame(height: 1) }
                    Group {
                        switch tab {
                        case "prompts": prompts(work)
                        case "score": score(work)
                        default: details(work)
                        }
                    }
                    .padding(.top, 10)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            } else {
                ContentUnavailableView(model.display.localized("作品がありません"), systemImage: "doc")
            }
            if let loadError {
                HStack(alignment: .top) {
                    Text(loadError).foregroundStyle(.red).textSelection(.enabled)
                    Spacer()
                    Button(model.display.localized("再読込")) { Task { await load() } }.disabled(loading)
                        .inkuTooltip(model.display.tooltip("作品の保存記録を再読み込みします。"))
                }.inkuFont(13)
            }
        }
        .padding(onClose == nil ? 20 : 16)
        .inkuWideFrame(minWidth: onClose == nil ? 660 : nil, idealWidth: onClose == nil ? 760 : nil,
                       minHeight: onClose == nil ? 520 : nil, idealHeight: onClose == nil ? 740 : nil)
        .inkuStacksLabelsWhenNarrow(below: 560, narrow: $narrowPanel)
        .onChange(of: colorScheme) { _, _ in ensureScoreHighlight() }
        .task(id: work?.id) {
            copied = nil; copyToken = UUID()
            svgWeight = work.map { SavedSVGWeight($0.svg) }
            showScore(information: nil)
            colorMapParsed = nil
            pluginOffersJA = []; pluginOffersEN = []
            await load()
            // The wrapper's ui_lang, tokens and derivation come with the saved information.
            if !Task.isCancelled { showScore(information: information) }
            compositionSnapshot = nil
            if let work { compositionSnapshot = try? await model.compositionRecord(work: work) }
        }
    }

    /// Web `scoreJsonPayload`: the work's facts, then the score (2026-12-07).
    private func showScore(information: SavedGenerationInformation?) {
        scoreText = work.map { ScoreJSONPayload.text($0, facts: ScoreJSONPayload.facts(information)) } ?? ""
        scoreDisplay = ScoreDisplay(text: scoreText)
        ensureScoreHighlight()
    }

    private func ensureScoreHighlight() {
        #if os(iOS)
        scoreDisplay.prepare(dark: colorScheme == .dark, byBlock: true)
        #else
        scoreDisplay.prepare(dark: colorScheme == .dark)
        #endif
    }

    private var absent: String { copy("historyVersionNotRecorded", "記録なし") }
    private var provenance: GenerationProvenance? { information?.presentation?.provenance }

    private func details(_ work: SavedWork) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                group(copy("historyPreviewCommentLabel", "作品へのコメント")) {
                    if model.isPreview {
                        Text(copy("provenanceWorkNotSaved", "未保存"))
                    } else if note.state.annotation == nil && !loading {
                        Text(note.text.isEmpty ? "-" : note.text)
                    } else {
                    TextEditor(text: Binding(get: { note.text }, set: { note.text = LibraryNoteEditorModel.limited($0) }))
                        .inkuPhoneMinimumHeight(64).border(InkuColor.border)
                        .disabled(note.state.annotation == nil || note.saving || model.isBusy || work.trashed)
                    HStack {
                        Spacer()
                        if note.errorText != nil { Text(copy("historyPreviewCommentSaveFailed", "保存できませんでした。")) .foregroundStyle(.red).inkuFont(12) }
                        Button(copy(note.saving ? "historyPreviewCommentSaving" : "historyPreviewCommentSave", note.saving ? "保存中…" : "保存")) {
                            Task {
                                _ = await note.save { id, text in
                                    await model.library.saveNote(id: id, note: text.trimmingCharacters(in: .whitespacesAndNewlines))
                                    if let error = model.library.errorText { throw HostError(error) }
                                    return try await model.auxiliaryDatabase().libraryAnnotation(id: id)
                                }
                            }
                        }.buttonStyle(LibraryGhostButtonStyle()).disabled(!note.canSave || model.isBusy || work.trashed)
                    }
                    }
                }
                if let record = descriptionRecord {
                    ReadDrawInfoView(record: effectiveReading(record), display: model.display, pluginOffers: pluginOffers,
                                     compositionSnapshot: compositionSnapshot)
                } else if compositionSnapshot?.inherited != nil {
                    ReadDrawInfoView(record: effectiveReading(.object([:])), display: model.display,
                                     compositionSnapshot: compositionSnapshot, showsReading: false)
                }
                if information?.context?.descriptionDDL == nil && (work.sketchGrain != nil || work.sketchState != nil) {
                    group(information?.context?.descriptionDDL != nil ? model.display.label("写生（読み）", "Sketch from life (reading)") : copy("sketchLabel", "写生")) {
                        let japanese = model.display.preferences.language != "en"
                        if let grain = DrawPresentation.sketchGrain(work.sketchState, japanese: japanese)
                            ?? DrawPresentation.sketchGrain(work.sketchGrain, japanese: japanese) {
                            row(copy("sketchGrainLabel", "区切り"), grain, hint: "provenanceHintSketchGrain")
                        }
                        let note = DrawPresentation.sketchNote(work.sketchState, japanese: japanese)
                        if !note.isEmpty {
                            row(copy("provenanceLabelSketchRecord", "写生の記録"), note, hint: "provenanceHintSketchRecord")
                        }
                    }
                }
                group(copy("provenanceSectionInterpretation", "解釈")) {
                    row(copy("historyModelInterpretation", "指示書のモデル"), work.stage1Model.map { model.modelDisplayName($0) }, hint: "provenanceHintStage1Model")
                    row(model.display.label("指示書の言語", "Instructions language"), languageName(work.instructionLangResolved), hint: "provenanceHintStage1Lang")
                    row(copy("provenanceLabelLangRequested", "要求した言語"), languageName(work.instructionLangRequested), hint: "provenanceHintLangRequested")
                    if let reason = work.interpretFallback, !reason.isEmpty {
                        row(copy("provenanceLabelInterpretFallback", "解釈フォールバック"), reason, hint: "provenanceHintInterpretFallback")
                    }
                    row(copy("provenanceLabelComposeFallback", "作曲フォールバック"), composeFallback(work), hint: "provenanceHintComposeFallback")
                    // Web CanvasGenerationInfo (P9, 2026-12-06): the process words are set only in Settings, so the
                    // work's record is the one place they are seen. A picture has none.
                    if information?.context?.imageDDL == nil {
                        if let notation = model.display.positionNotationLabel(work.positionNotation) {
                            row(copy("drawDefaultsPlacement", "位置の書き方"), notation, hint: "provenanceHintPlacement")
                        }
                        row(copy("drawDefaultsKotei", "工程の語"), kotei(work), hint: "provenanceHintKotei")
                    }
                }
                group(copy("provenanceSectionPerformance", "演奏")) {
                    row(copy("historyModelCompletion", "補完のモデル"), work.stage2Model.map { model.modelDisplayName($0) }, hint: "provenanceHintStage2Model")
                    row(model.display.label("補完の言語", "Completion language"), languageName(work.instructionLangResolved), hint: "provenanceHintStage2Lang")
                    if let amplitude = work.variationAmplitude { row(copy("provenanceLabelVariation", "変奏"), amplitude, hint: "provenanceHintVariation") }
                    if let seed = work.variationSeed { row(copy("provenanceLabelVariationSeed", "変奏 seed"), seed, hint: "provenanceHintVariationSeed") }
                    row(model.display.localized("配置 seed"), work.compositionSeed, hint: "provenanceHintCompositionSeed")
                    row("render seed", work.renderSeed, hint: "provenanceHintRenderSeed")
                    row(copy("provenanceLabelSeedText", "種テキスト"), work.seedText, hint: "provenanceHintSeedText")
                    row(copy("provenanceLabelWild", "筆致制限を外す"), work.renderWild.map { copy($0 ? "provenanceWildOn" : "provenanceWildOff", $0 ? "外した" : "外さない") }, hint: "provenanceHintWild")
                    row(model.display.localized("色カタログ"), catalogText(work), hint: "provenanceHintCatalog")
                    if let record = catalogReadingRecord {
                        let detail = CatalogReadingDetails(record, japanese: model.display.preferences.language != "en")
                        (inkuLabelValueLayout(phone: phone)) {
                            Text(model.display.label("選び方", "Selection")).foregroundStyle(.secondary).inkuFixedWidth(190, alignment: .leading)
                            Text(detail.method).frame(maxWidth: .infinity, alignment: .leading)
                        }.inkuFont(13)
                        if !detail.text.isEmpty {
                            (inkuLabelValueLayout(phone: phone, alignment: .top)) {
                                Text(model.display.label("色の読み", "Color reading")).foregroundStyle(.secondary).inkuFixedWidth(190, alignment: .leading)
                                Text(detail.text).inkuFont(12, design: .monospaced).fixedSize(horizontal: false, vertical: true)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                            }
                        }
                        if let dropped = detail.dropped { Text(dropped).inkuFont(12).foregroundStyle(.secondary) }
                    }
                    colorMap(work)
                    row(model.display.localized("キャンバス"),
                        DrawPresentation.canvasRecord(work.renderCanvasAspectID ?? work.renderCanvasAspect,
                                                      canvases: model.canvases),
                        hint: "provenanceHintCanvas")
                    row(copy("provenanceLabelCanvasRatio", "キャンバスの比率"), work.renderCanvasAspectRatio.map { String(format: "%.3f", $0) }, hint: "provenanceHintCanvasRatio")
                    if let weight = svgWeight {
                    row(model.display.localized("SVG サイズ"), ByteCountFormatter.string(fromByteCount: Int64(weight.bytes), countStyle: .file), hint: "provenanceHintSvgSize")
                    row(model.display.localized("SVG オブジェクト数"), weight.objects.formatted(), hint: "provenanceHintSvgObjects")
                    row(model.display.localized("SVG 点数"), weight.points.formatted(), hint: "provenanceHintSvgPoints")
                    }
                }
                group(copy("provenanceSectionIdentity", "同一性")) {
                    HStack(alignment: .firstTextBaseline) {
                        Text(copy("provenanceLabelWorkId", "作品UUID")).foregroundStyle(.secondary)
                        Text(work.id).textSelection(.enabled)
                        Spacer(minLength: 0)
                        copyButton(work.id, id: "work-uuid:" + work.id)
                    }.inkuFont(12)
                    hashRow("rh", work.renderHash, hint: "provenanceHintRenderHash", copyable: true)
                    hashRow("dh", work.descriptionHash, hint: "provenanceHintDescriptionHash", copyable: false)
                    // CanvasGenerationInfo.svelte:587-592: DDL Spec, DDL engine, Score, Render engine, Build.
                    row(copy("provenanceLabelDdlSpec", "DDL version"), provenance?.ddlVersion, hint: "provenanceHintDdlSpec")
                    row(copy("provenanceLabelTransformLayer", "DDL engine version"), provenance?.ddlEngineVersion, hint: "provenanceHintTransformLayer")
                    row("Score version", ScoreVersionDisplay.text(scoreJSON: work.score,
                        notRecorded: copy("historyVersionNotRecorded", "記録なし")), hint: "provenanceHintScoreVersion")
                    row("Render engine version", work.renderEngineVersion, hint: "provenanceHintRenderEngine")
                    // The work's own device and build (2026-12-07), not the saved provenance: a replay child's
                    // provenance is its parent's.
                    row("Build", RenderBuild.text(platform: work.renderPlatform, build: work.renderBuildNumber), hint: "provenanceHintBuild")
                }
                group(copy("provenanceSectionOrigin", "由来")) {
                    row(copy("provenanceLabelGeneration", "世代"), information?.generation.map(String.init), hint: "provenanceHintGeneration")
                    row(copy("provenanceLabelDerivation", "派生"), information.map { derivation($0.edge?.derivationKind) }, hint: "provenanceHintDerivation")
                    if let detail = compositionDerivationDetail(information?.edge, display: model.display) {
                        row(model.display.label("変更", "Change"), detail, hint: "provenanceHintDerivation")
                    }
                    if let run = provenance?.batchRunID { row(copy("provenanceLabelBatchRun", "バッチ実行 ID"), run, hint: "provenanceHintBatchRun") }
                    if let line = provenance?.batchLineNumber { row(copy("provenanceLabelBatchLine", "バッチ行番号"), String(line), hint: "provenanceHintBatchLine") }
                }
                group(copy("provenanceSectionRun", "実行")) {
                    let offers = pluginOffers
                    if !offers.isEmpty { row(model.display.localized("提示したプラグイン"), offers.joined(separator: "\n"), hint: "provenanceHintPluginOffers") }
                    row(model.display.localized("作成日"), Date(timeIntervalSince1970: Double(work.at) / 1000).formatted(date: .numeric, time: .standard), hint: "provenanceHintCreated")
                    row(model.display.localized("処理時間"), work.elapsedMS.map { $0 > 0 ? String(format: "%.1fs", Double($0) / 1000) : copy("provenanceElapsedNotRecorded", "記録なし") }, hint: "provenanceHintElapsed")
                    row("tokens in / out", (information?.tokenTotal(input: true) ?? absent) + " / " + (information?.tokenTotal(input: false) ?? absent), hint: "provenanceHintTokens")
                    // CanvasGenerationInfo.svelte: the stages' rows follow the total only when the detail is chosen.
                    if model.display.preferences.generationInfoTokenDetail {
                        ForEach(SavedGenerationInformation.tokenStageRows(information?.providerUsage), id: \.stage) { stage in
                            tokenStageRow(stage)
                        }
                    }
                    // Answers cut at the output limit (Web's row, 2026-11-27).
                    if let limits = information?.outputLimitText(japanese: model.display.preferences.language != "en") {
                        row(copy("provenanceLabelOutputLimit", "出力の上限"), limits, hint: "provenanceHintOutputLimit")
                    }
                    row(copy("provenanceLabelUiLang", "UI 言語"), languageName(provenance?.uiLanguage), hint: "provenanceHintUiLang")
                    if let information { ProviderObservationView(model: model, metrics: information.metrics, workID: work.id) }
                }
            }.padding(14).textSelection(.enabled)
        }
    }

    private func effectiveReading(_ record: ExactJSON) -> ExactJSON {
        var result = record
        if let snapshot = compositionSnapshot {
            result["composition"] = snapshot.own ?? snapshot.inherited ?? .null
        } else { result["composition"] = .null }
        return result
    }

    private func prompts(_ work: SavedWork) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if information?.context?.imageDDL == nil,
                   information?.prompt(stage: "catalog_reading") != nil || information?.presentation?.promptStages.contains("catalog_reading") == true {
                    sentStage("select_description_catalog", stage: "catalog_reading", input: copy("promptCatalogReadingInput", "色の読み 送った入力"), system: copy("promptCatalogReadingSystem", "色の読み システムプロンプト"))
                }
                if information?.context?.imageDDL == nil,
                   information?.prompt("select_description_catalog") != nil || catalogWasAutomatic {
                    sentStage("select_description_catalog", stage: "catalog", input: copy("promptCatalogInput", "色カタログの選択 送った入力"), system: copy("promptCatalogSystem", "色カタログの選択 システムプロンプト"))
                }
                if information?.prompt("place_words") != nil || information?.presentation?.promptStages.contains("placement") == true {
                    sentStage("place_words", stage: "placement", input: model.display.label("置き手 送った入力", "Placement input"),
                              system: model.display.label("置き手 システムプロンプト", "Placement system prompt"))
                }
                // OutputTabsContent.svelte: the stages in the order a work calls them.
                if information?.context?.imageDDL != nil {
                sentStage("select_image_catalog", stage: "image_catalog", input: copy("promptImageCatalogInput", "画像の色カタログ選択 送った入力"),
                          system: copy("promptImageCatalogSystem", "画像の色カタログ選択 システムプロンプト"))
                sentStage("write_image_ddl", stage: "image_ddl", input: copy("promptImageDdlInput", "画像から指示書を書く 送った入力"),
                          system: copy("promptImageDdlSystem", "画像から指示書を書く システムプロンプト"))
                sentStage("review_image_ddl", stage: "image_review", input: copy("promptImageReviewInput", "画像の見比べ 送った入力"),
                          system: copy("promptImageReviewSystem", "画像の見比べ システムプロンプト"))
                } else if information?.context?.descriptionDDL != nil {
                sentStage("read_description", stage: "reading", input: model.display.label("読み 送った入力", "Reading input"), system: model.display.label("読み システムプロンプト", "Reading system prompt"))
                sentStage("compose_description", stage: "description_composition", input: model.display.label("構図と法則 送った入力", "Composition input"), system: model.display.label("構図と法則 システムプロンプト", "Composition system prompt"))
                systemPrompt("write_description_ddl", stage: "description_ddl", title: model.display.label("指示書を書く システムプロンプト", "Writing system prompt"))
                systemPrompt("review_description_ddl", stage: "description_review", title: model.display.label("見比べ システムプロンプト", "Review system prompt"))
                } else {
                sentStage("generate_sketch", stage: "sketch", input: copy("promptSketchInput", "写生 送った入力"),
                          system: copy("promptSketchSystem", "写生 システムプロンプト"))
                promptText(copy("promptStage1Input", "型を埋める 送った入力"), work.effectiveSourceText, id: "stage1-input")
                systemPrompt("generate_normalized_ddl", stage: "stage1", title: copy("promptStage1System", "型を埋める システムプロンプト"))
                sentStage("read_composition", stage: "composition", input: copy("promptCompositionInput", "構図の読み 送った入力"),
                          system: copy("promptCompositionSystem", "構図の読み システムプロンプト"))
                sentStage("choose_laws", stage: "laws", input: copy("promptLawsInput", "法則の段 送った入力"),
                          system: copy("promptLawsSystem", "法則の段 システムプロンプト"))
                sentStage("choose_colors", stage: "colors", input: copy("promptColorsInput", "配色の段 送った入力"),
                          system: copy("promptColorsSystem", "配色の段 システムプロンプト"))
                if let ddl = work.ddl, !ddl.isEmpty { promptText(copy("promptStage2Input", "補完 送った入力（正規化DDL）"), ddl, id: "stage2-input") }
                systemPrompt("complete_visible_ddl_holes", stage: "stage2", title: copy("promptStage2System", "補完 システムプロンプト"))
                }
            }.padding(14)
        }
    }

    private var catalogWasAutomatic: Bool {
        work?.catalogMode == "auto"
    }

    /// OutputTabsContent.svelte `.score-*`: a toolbar on bg2, a line-number gutter on bg2, and Web JSON colors.
    private func score(_ work: SavedWork) -> some View {
        let text = scoreText
        return VStack(spacing: 0) {
            HStack { Spacer(); copyButton(text, id: "score") }.padding(.vertical, 6).padding(.horizontal, 8).background(InkuColor.bg2)
            Rectangle().fill(InkuColor.border).frame(height: 1)
            ScrollView([.horizontal, .vertical]) {
                #if os(iOS)
                ScoreLinesView(display: scoreDisplay, dark: colorScheme == .dark, pinnedX: scoreScrollX)
                    .inkuFont(12, design: .monospaced)
                    .frame(maxWidth: .infinity, alignment: .leading)
                #else
                HStack(alignment: .top, spacing: 0) {
                    Text((1...max(1, scoreDisplay.lineCount)).map(String.init).joined(separator: "\n"))
                        .monospacedDigit().multilineTextAlignment(.trailing).foregroundStyle(.tertiary)
                        .padding(.vertical, 12).padding(.horizontal, 8).frame(minWidth: 42, alignment: .trailing)
                        .background(InkuColor.bg2)
                        .overlay(alignment: .trailing) { Rectangle().fill(InkuColor.border).frame(width: 1) }
                    Text(scoreDisplay.highlighted(dark: colorScheme == .dark)).textSelection(.enabled)
                        .fixedSize().padding(12)
                }
                .inkuFont(12, design: .monospaced).lineSpacing(4)
                .frame(maxWidth: .infinity, alignment: .leading)
                #endif
            }
            #if os(iOS)
            .onScrollGeometryChange(for: CGFloat.self) { max(0, $0.contentOffset.x + $0.contentInsets.leading) } action: { _, x in
                scoreScrollX = x
            }
            #endif
        }
        .background(InkuColor.panel)
        .overlay(RoundedRectangle(cornerRadius: 4).stroke(InkuColor.border))
    }

    private func group<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 10, content: content).frame(maxWidth: .infinity, alignment: .leading).padding(6)
        } label: { Text(title).inkuFont(12, weight: .semibold).foregroundStyle(.secondary) }
    }

    /// Web `optionText('kotei')`: the recorded on or off, else N/A for a work saved before the record.
    private func kotei(_ work: SavedWork) -> String {
        switch work.koteiRequested {
        case "1": copy("drawDefaultsOn", "オン")
        case "0": copy("drawDefaultsOff", "オフ")
        default: copy("drawOptionsUnavailable", "N/A")
        }
    }

    private func row(_ label: String, _ value: String?, hint: String) -> some View {
        (inkuLabelValueLayout(phone: phone)) {
            Text(label).foregroundStyle(.secondary).inkuFixedWidth(190, alignment: .leading)
                .inkuTooltip(model.display.tooltip(label, serverKey: hint))
            Text(value.flatMap { $0.isEmpty ? nil : $0 } ?? absent).frame(maxWidth: .infinity, alignment: .leading)
        }.inkuFont(13)
    }

    /// CanvasGenerationInfo.svelte `dt.token-stage` (indented 1em, no hint) and its counts, sends and thinking level.
    private func tokenStageRow(_ stage: SavedGenerationInformation.TokenStageRow) -> some View {
        let count = SavedGenerationInformation.tokenCount
        let label = SavedGenerationInformation.tokenStageLabels[stage.stage].map { copy($0.key, $0.fallback) } ?? stage.stage
        var value = Text(count(stage.inputTokens) + " / " + count(stage.outputTokens))
            + Text("（" + tokenSends(stage.sends, unreported: stage.unreportedSends) + "）").foregroundStyle(.secondary)
        if let thinking = stage.thinkingSent, !thinking.isEmpty {
            value = value + Text(" · " + copy("provenanceThinkingSent", "思考レベル") + ": ").foregroundStyle(.secondary)
                + Text(thinking.joined(separator: ", "))
        }
        return (inkuLabelValueLayout(phone: phone)) {
            Text(label).foregroundStyle(.secondary).padding(.leading, 13).inkuFixedWidth(190, alignment: .leading)
            value.frame(maxWidth: .infinity, alignment: .leading)
        }.inkuFont(13)
    }

    private func tokenSends(_ sends: Int, unreported: Int) -> String {
        SavedGenerationInformation.tokenSends(sends, unreported: unreported, english: model.display.preferences.language == "en",
            template: ServerTips.template("provenanceTokenSends", language: model.display.preferences.language, argumentCount: 1))
    }

    private func colorMapFields(_ work: SavedWork) -> [String: ExactJSON]? {
        guard let raw = work.renderColorMap else { return nil }
        if let kept = colorMapParsed, kept.workID == work.id, kept.raw == raw { return kept.fields }
        // Cached by the body's caller on the next task run; a stale work id parses here once.
        return try? ExactJSON(data: Data(raw.utf8)).object
    }

    private func hashRow(_ label: String, _ hash: String?, hint: String, copyable: Bool) -> some View {
        HStack(alignment: .top) {
            row(SavedWorkFacts.hashLabel(label, value: hash), hash.map(SavedWorkFacts.hashDigest), hint: hint)
            if copyable, let hash { copyButton(SavedWorkFacts.hashDigest(hash), id: "hash") }
        }
    }

    @ViewBuilder private func colorMap(_ work: SavedWork) -> some View {
        if let fields = colorMapFields(work), !fields.isEmpty {
            (inkuLabelValueLayout(phone: phone, alignment: .top)) {
                Text(copy("provenanceLabelColorMap", "色の対応")).foregroundStyle(.secondary).inkuFixedWidth(190, alignment: .leading)
                    .inkuTooltip(model.display.tooltip("色の対応", serverKey: "provenanceHintColorMap"))
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 110), alignment: .leading)], alignment: .leading, spacing: 6) {
                    ForEach(fields.keys.sorted(), id: \.self) { key in
                        let code = fields[key]?.string ?? ""
                        HStack(spacing: 5) {
                            RoundedRectangle(cornerRadius: 2).fill(swatch(code)).frame(width: 12, height: 12)
                            Text(key).inkuFont(12)
                        }.inkuTooltip(model.display.tooltipValue(code))
                    }
                }
            }
        }
    }

    private func promptText(_ title: String, _ text: String, id: String, collapsible: Bool = false) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(title).inkuFont(12, weight: .semibold).foregroundStyle(.secondary)
                Spacer()
                if collapsible {
                    Button(copy(expandedPrompts.contains(id) ? "promptCollapse" : "promptExpand", expandedPrompts.contains(id) ? "折りたたむ" : "展開")) {
                        if !expandedPrompts.insert(id).inserted { expandedPrompts.remove(id) }
                    }.buttonStyle(.borderless).inkuTooltip(model.display.tooltip("プロンプトの表示を切り替えます。"))
                }
                copyButton(text, id: id)
            }
            ScrollView {
                Text(text).inkuFont(12, design: .monospaced).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading).padding(10)
            }.frame(height: collapsible && !expandedPrompts.contains(id) ? 70 : 180)
                .background(.quaternary.opacity(0.4), in: RoundedRectangle(cornerRadius: 6))
        }
    }

    /// The sketch and the composition reading: what each was given, then its system prompt.
    @ViewBuilder private func sentStage(_ action: String, stage: String, input: String, system: String) -> some View {
        if let message = information?.prompt(stage: stage)?["message"].string, !message.isEmpty {
            promptText(input, message, id: stage + "-input")
        }
        systemPrompt(action, stage: stage, title: system)
    }

    @ViewBuilder private func systemPrompt(_ action: String, stage: String, title: String) -> some View {
        if let system = information?.prompt(stage: stage)?["system"].string {
            promptText(title, system, id: stage, collapsible: true)
            if let digest = information?.prompt(stage: stage)?["prompt_digest"].string, !digest.isEmpty {
                (Text(copy("promptDigestLabel", "プロンプト digest") + ": ") + Text(digest).fontDesign(.monospaced))
                    .inkuFont(11).foregroundStyle(.tertiary).textSelection(.enabled)
                    .inkuTooltip(model.display.tooltip("", serverKey: "promptDigestHint"))
            }
        } else {
            VStack(alignment: .leading, spacing: 6) {
                Text(title).inkuFont(12, weight: .semibold).foregroundStyle(.secondary)
                Text(loading ? copy("promptLoading", "読み込み中…") : loadError != nil ? copy("promptSystemUnavailable", "読み込めませんでした。")
                    // A stage the work kept called no model; one it did not keep was drawn before its record began.
                    : information?.prompts == nil || information?.presentation?.promptStages.contains(stage) != true
                        ? copy("promptSystemNotRecorded", "この作品は、送った内容を記録する前に描かれたため、記録がありません。")
                    : copy("promptSystemNotSent", "この作品では、この工程はモデルを呼んでいません。"))
                    .inkuFont(13).foregroundStyle(.secondary)
            }
        }
    }

    private func copyButton(_ text: String, id: String) -> some View {
        Button {
            guard InkuPasteboard.copy(text: text) else { return }
            let token = UUID()
            copyToken = token
            copied = id
            // OutputTabsContent.svelte:62,94,130 with `+page.svelte` copyPrompt: "copied" for 1.2 s.
            Task { @MainActor in
                try? await Task.sleep(for: .milliseconds(1200))
                if copyToken == token, copied == id { copied = nil }
            }
        } label: { InkuCopyLabel(title: copy(copied == id ? "promptCopied" : "promptCopy", copied == id ? "コピーしました" : "コピー"), copied: copied == id) }
            .buttonStyle(.borderless).inkuFont(12)
            .inkuTooltip(copied == id ? model.display.tooltip("コピーしました", serverKey: "promptCopied")
                         : model.display.tooltip("内容をコピーします。", serverKey: "promptCopy"))
    }

    /// The catalog's name; when the automatic choice fell back, the author's sample form "name — why"
    /// (Web `catalogFallbackRecord`). "(auto failed, default)" is the strip's alone.
    private func catalogText(_ work: SavedWork) -> String? {
        let name = ColorCatalogDisplay.name(id: work.renderColorCatalogID ?? work.catalogID, recorded: work.renderColorCatalogName)
        guard let note = catalogFallbackNote else { return name }
        return Self.catalogFallbackRecord(name: name ?? copy("drawOptionsUnavailable", "N/A"), note: note)
    }
    static func catalogFallbackRecord(name: String, note: String) -> String { name + " — " + note }
    private func copy(_ key: String, _ fallback: String) -> String {
        model.productReference?.localized(language: model.display.preferences.language)?.texts[key] ?? model.display.localized(fallback)
    }
    private func languageName(_ value: String?) -> String? {
        switch value { case "ja": model.display.localized("日本語"); case "en": model.display.localized("英語"); case "auto": model.display.localized("自動"); default: value }
    }
    private func composeFallback(_ work: SavedWork) -> String {
        guard let raw = work.composeFallback?.trimmingCharacters(in: .whitespacesAndNewlines), !raw.isEmpty else { return absent }
        return raw == "none" ? model.display.localized("なし") : raw
    }
    private func derivation(_ kind: String?) -> String {
        if kind == "placement_change" { return model.display.label("置き直し", "Reposition") }
        if kind == "composition_form_change" { return model.display.label("構図と法則", "Composition and laws") }
        if kind == "laws_change" { return model.display.preferences.language == "en" ? "Laws" : "法則" }
        if kind == "chunk_move" { return model.display.webCopy("aiRefineKindChunks", "まとまりの手") }
        // The child that moved one thing to another place (Web 3a90dea84, the author's choice 2026-11-13). The key
        // 配置 reads "Composition" in English elsewhere, so both words are given here.
        if kind == "layout_change" { return model.display.label("配置", "Layout") }
        let titles = ["tool_change": "てざわり", "touch_change": "タッチ", "catalog_change": "色", "reinterpretation": "解釈",
            "model_comparison": "モデル", "language_comparison": "言語", "ddl_edit": "DDL編集", "description_edit": "記述編集",
            "replay": "再描画", "canvas_aspect_change": "キャンバス変更", "canvas_fit": "はめ込み", "variation": "変奏（旧）", "sketch_grain_change": "写生の有無",
            "composition_form_change": "構図の形"]
        guard let kind, kind != "new" else { return model.display.localized("起点") }
        return model.display.localized(titles[kind] ?? kind)
    }
    private func swatch(_ code: String) -> Color {
        let hex = code.hasPrefix("#") ? String(code.dropFirst()) : code
        guard hex.count == 6, let value = UInt32(hex, radix: 16) else { return .clear }
        return Color(red: Double((value >> 16) & 255) / 255, green: Double((value >> 8) & 255) / 255, blue: Double(value & 255) / 255)
    }
    private func load() async {
        guard let work else { loading = false; return }
        let token = UUID(); loadToken = token
        loading = true; loadError = nil; information = nil
        descriptionRecord = nil; catalogReadingRecord = nil; catalogFallbackNote = nil
        pluginOffersJA = []; pluginOffersEN = []
        defer { if loadToken == token { loading = false } }
        do {
            let result = try await model.savedGenerationInformation(work: work)
            guard loadToken == token, !Task.isCancelled else { return }
            information = result
            descriptionRecord = result.context?.descriptionDDL.flatMap { try? ExactJSON(data: $0) }
            catalogReadingRecord = result.context?.catalogReading.flatMap { try? ExactJSON(data: $0) }.flatMap { $0.object != nil ? $0 : nil }
            if let context = result.context, work.catalogMode == "auto" {
                let image = context.imageDDL != nil
                let options = try? DrawOptionsCore.recorded(work, isImage: image,
                                                            resolvedCatalogMode: DrawOptionsCore.resolvedCatalogMode(configuration: context.configuration))
                if DrawOptionsCore.catalogFellBack(options) {
                    catalogFallbackNote = image
                        ? copy("colorCatalogAutoFailedImage", "画像からの自動選択に失敗し、既定にした")
                        : copy("colorCatalogAutoFailedDescription", "記述からの自動選択に失敗し、既定にした")
                }
            }
            if let raw = work.renderColorMap {
                colorMapParsed = ColorMapParse(workID: work.id, raw: raw, fields: try? ExactJSON(data: Data(raw.utf8)).object)
            }
            pluginOffersJA = result.pluginOffers(japanese: true)
            pluginOffersEN = result.pluginOffers(japanese: false)
            note.receive(workID: work.id, state: .available(result.annotation))
        }
        catch is CancellationError { }
        catch { if loadToken == token, !Task.isCancelled { loadError = error.localizedDescription; note.receive(workID: work.id, state: .unavailable) } }
    }
    private var pluginOffers: [String] { model.display.preferences.language == "en" ? pluginOffersEN : pluginOffersJA }
}

private struct ColorMapParse {
    let workID: String
    let raw: String
    let fields: [String: ExactJSON]?
}

/// The score text, its line count and its JSON colouring for the scheme in use, all made when the text is set.
/// iOS colours it in blocks of lines (`ScoreLinesView`); the Mac keeps the whole text in one `Text`.
struct ScoreDisplay: Equatable {
    /// Lines per block on iOS, and a block's text stays far below the size iOS leaves blank. The short block, when
    /// the count is not a multiple, comes first (`blockRanges`) and stands outside the lazy stack (`ScoreLinesView`),
    /// so every block in the stack is as tall as the others and its guess of the whole height is exact. A short last
    /// block in the stack was guessed 40 lines tall until reached, which left about a screen of blank under the last
    /// line (5,531 lines, 12-09 recheck); a short first block in it made the guess too short instead.
    static let blockLines = 40

    /// The blocks' line ranges: the remainder first, then blocks of `blockLines`.
    static func blockRanges(count: Int) -> [Range<Int>] {
        guard count > 0 else { return [] }
        let first = count % blockLines == 0 ? blockLines : count % blockLines
        return [0..<first] + stride(from: first, to: count, by: blockLines).map { $0..<min(count, $0 + blockLines) }
    }
    let text: String
    let lines: [String]
    var lineCount: Int { lines.count }
    /// The line that sets the width of the iOS rows: the most columns, a CJK or other wide character counting two.
    let widestLine: String
    /// Each block's line numbers, one per line (iOS).
    let blockNumbers: [String]
    private var highlights: [Bool: AttributedString] = [:]
    private var blockHighlights: [Bool: [AttributedString]] = [:]

    init(text: String) {
        self.text = text
        lines = text.components(separatedBy: "\n")
        widestLine = lines.max { Self.columns($0) < Self.columns($1) } ?? ""
        let count = lines.count
        blockNumbers = Self.blockRanges(count: count).map { range in
            range.map { String($0 + 1) }.joined(separator: "\n")
        }
    }

    static func columns(_ line: String) -> Int {
        line.unicodeScalars.reduce(0) { $0 + ($1.value >= 0x1100 ? 2 : 1) }
    }

    mutating func prepare(dark: Bool, byBlock: Bool = false) {
        if byBlock {
            if blockHighlights[dark] == nil { blockHighlights[dark] = blocks { JSONHighlight.attributedLine($0, dark: dark) } }
        } else if highlights[dark] == nil { highlights[dark] = JSONHighlight.attributed(text, dark: dark) }
    }

    /// The colouring for a scheme; plain text only in the instant before `prepare` has run for it.
    func highlighted(dark: Bool) -> AttributedString { highlights[dark] ?? JSONHighlight.attributed(text, dark: dark) }

    /// Each block's colouring, the lines joined as in the whole text; plain blocks only in the instant before
    /// `prepare(byBlock:)` has run for the scheme.
    func highlightedBlocks(dark: Bool) -> [AttributedString] { blockHighlights[dark] ?? blocks { AttributedString($0) } }

    private func blocks(_ line: (String) -> AttributedString) -> [AttributedString] {
        Self.blockRanges(count: lines.count).map { range in
            var block = AttributedString()
            for index in range {
                if index > range.lowerBound { block.append(AttributedString("\n")) }
                block.append(line(lines[index]))
            }
            return block
        }
    }
}

/// iOS's score (2026-12-09 A3): blocks of `ScoreDisplay.blockLines` lines in a lazy stack. One `Text` of a whole
/// long score was laid out as a single image, which iOS left blank at the production's largest score (a body about
/// 577 × 118,000 points, three times as many pixels); the line numbers beside it, a narrow column, were still drawn.
/// Blocks of equal height (the short one first, outside the stack) let the lazy stack size the whole score from the first blocks it lays out (the scroll bar's
/// thumb stands where the shown line stands, and dragging it reaches the last line), with 40 times fewer views than
/// one row per line. The width is set by the widest line,
/// drawn hidden once. The line numbers stay at the left edge while the text scrolls sideways (`pinnedX`, the scroll
/// view's horizontal offset). A long press selects a block; the bar's copy takes the whole text.
struct ScoreLinesView: View {
    let display: ScoreDisplay
    let dark: Bool
    var pinnedX: CGFloat = 0

    var body: some View {
        let blocks = display.highlightedBlocks(dark: dark)
        let digits = String(repeating: "0", count: String(max(1, display.lineCount)).count)
        return ZStack(alignment: .topLeading) {
            row(numbers: digits, digits: digits, text: AttributedString(display.widestLine), top: 12, bottom: 12, pinned: false).hidden()
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 0) {
                // The first block (the short one) stands outside the lazy stack, so every row the stack holds is a
                // full block as tall as the others and its guess of the whole height is exact; a short row inside it
                // made the guess too long (blank under the last line) or, first, too short (the last lines out of
                // reach). `Text.lineSpacing(4)` inside a block, 4 under each block, 12 at the ends (the Mac's padding).
                if !blocks.isEmpty {
                    row(numbers: display.blockNumbers[0], digits: digits, text: blocks[0], top: 12, bottom: blocks.count == 1 ? 12 : 4, pinned: true)
                }
                if blocks.count > 1 {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        ForEach(1..<blocks.count, id: \.self) { index in
                            row(numbers: display.blockNumbers[index], digits: digits, text: blocks[index], top: 0, bottom: 4, pinned: true)
                        }
                    }
                    // The rest of the 12 under the last line, outside the lazy stack, with the gutter's ground.
                    gutter(numbers: digits, digits: digits, top: 0, bottom: 0).hidden()
                        .frame(height: 8, alignment: .top).clipped()
                        .background(InkuColor.bg2).background(InkuColor.panel)
                        .overlay(alignment: .trailing) { Rectangle().fill(InkuColor.border).frame(width: 1) }
                        .offset(x: pinnedX)
                        .accessibilityHidden(true)
                }
            }
        }
        .lineSpacing(4)
    }

    private func row(numbers: String, digits: String, text: AttributedString, top: CGFloat, bottom: CGFloat, pinned: Bool) -> some View {
        // The text with a hidden gutter of the same width before it, and the gutter itself above both, moved by the
        // horizontal scroll so that it stays at the left edge over the text that passes under it.
        ZStack(alignment: .topLeading) {
            HStack(alignment: .top, spacing: 0) {
                gutter(numbers: numbers, digits: digits, top: top, bottom: bottom).hidden()
                Text(text).textSelection(.enabled).fixedSize()
                    .padding(.horizontal, 12).padding(.top, top).padding(.bottom, bottom)
            }
            gutter(numbers: numbers, digits: digits, top: top, bottom: bottom)
                // `bg2` is a tint; the panel under it hides the text that scrolls beneath the numbers.
                .background(InkuColor.bg2).background(InkuColor.panel)
                .overlay(alignment: .trailing) { Rectangle().fill(InkuColor.border).frame(width: 1) }
                .offset(x: pinned ? pinnedX : 0)
                .accessibilityHidden(true)
        }
    }

    private func gutter(numbers: String, digits: String, top: CGFloat, bottom: CGFloat) -> some View {
        ZStack(alignment: .topTrailing) { Text(digits).hidden(); Text(numbers).multilineTextAlignment(.trailing) }
            .monospacedDigit().foregroundStyle(.tertiary)
            .padding(.horizontal, 8).frame(minWidth: 42, alignment: .trailing)
            .padding(.top, top).padding(.bottom, bottom)
    }
}

/// Web `.prompt-copy-btn.copied` (OutputTabsContent.svelte): after a copy the button's ink and a faint fill turn
/// green (#2f6f45 on 8 % in light, #86d8a4 on 28 % in dark) and its name says "Copied", for 1.2 s.
struct InkuCopyLabel: View {
    let title: String
    let copied: Bool
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        let dark = colorScheme == .dark
        Label(title, systemImage: "doc.on.doc")
            .foregroundStyle(copied ? AnyShapeStyle(dark ? Color(red: 0x86 / 255, green: 0xd8 / 255, blue: 0xa4 / 255)
                                                         : Color(red: 0x2f / 255, green: 0x6f / 255, blue: 0x45 / 255))
                                    : AnyShapeStyle(.tint))
            .padding(.horizontal, 6).padding(.vertical, 3)
            .background(copied ? Color(red: 47 / 255, green: 111 / 255, blue: 69 / 255).opacity(dark ? 0.28 : 0.08) : .clear,
                        in: RoundedRectangle(cornerRadius: 4))
    }
}
