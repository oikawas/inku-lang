import InkuHost
import SwiftUI

private enum DemoModelPicker: String, Identifiable {
    case prompt, stage1, stage2
    var id: String { rawValue }
    @MainActor func title(display: DisplaySettings) -> String {
        switch self {
        case .prompt: return display.localized("記述を作るモデル")
        case .stage1: return display.webCopy("historyModelInterpretation", "指示書のモデル")
        case .stage2: return display.webCopy("historyModelCompletion", "補完のモデル")
        }
    }
}

@MainActor struct AutomationView: View {
    @Bindable var model: AppModel
    @Bindable var automation: AutomationModel
    @State private var modelPicker: DemoModelPicker?
    @State private var showCatalogs = false
    @State private var showPaper = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
                ScrollView { demo }
                if automation.running {
                    // DemoPanel.svelte:196: the running demo shows the drawing indicator.
                    RunStatusView(display: model.display, label: automation.status, stopping: automation.stopping,
                                  onStop: { Task { await automation.stop(app: model) } }, journalModel: model,
                                  journalActive: automation.demoDrawing) {
                        if automation.demoDrawing { ProviderProgressView(model: model, embedded: true) }
                    }
                } else if automation.isOccupied {
                    HStack {
                        ProgressView().controlSize(.small)
                        Text(model.display.message("生成の準備中"))
                        Spacer()
                    }
                } else { Text(model.display.message(automation.status)).inkuFont(13).foregroundStyle(.secondary) }
                if let error = automation.errorText { Text(error).foregroundStyle(.red).textSelection(.enabled) }
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .task(id: model.providerSettingsRevision) { await automation.refreshDemoModels(app: model) }
        .onChange(of: automation.isOccupied) { _, occupied in
            if !occupied { Task { await automation.refreshDemoModels(app: model) } }
        }
        .sheet(item: $modelPicker) { selection in
            BatchModelPickerView(model: model, initialReference: reference(selection), immediateSelection: true, title: selection.title(display: model.display)) { value in
                switch selection {
                case .prompt: automation.demoModel = value
                case .stage1:
                    try await model.selectDemoDrawingModel(stage: 1, reference: value)
                    automation.demoStage1Model = value
                case .stage2:
                    try await model.selectDemoDrawingModel(stage: 2, reference: value)
                    automation.demoStage2Model = value
                }
            }
        }
        .sheet(isPresented: $showCatalogs) { ColorCatalogView(model: model) }
    }
    private var demo: some View {
        VStack(alignment: .leading, spacing: 14) {
            GroupBox(model.display.localized("デモの条件")) {
                VStack(alignment: .leading, spacing: 12) {
                    TextField(model.display.localized("次の記述を作るための種になる文章"), text: $automation.demoSeedPhrase, axis: .vertical).lineLimit(2...4)
                    modelButton(.prompt)
                    GroupBox(model.display.localized("次の生成条件")) {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack { modelButton(.stage1); modelButton(.stage2) }
                            Button { showCatalogs = true } label: {
                                Label(model.catalogMode == "auto" ? model.display.localized("記述から選択") : model.catalogs.first { $0.id == model.catalogID }?.name ?? model.catalogID, systemImage: "paintpalette")
                            }
                            HStack {
                                Text(model.display.localized("写生")).inkuFont(12).foregroundStyle(.secondary)
                                InkuSegmentedButtons(options: [("off", model.display.localized("なし")), ("on", model.display.localized("あり"))],
                                                     selection: $automation.demoSketchMode)
                                    .accessibilityLabel(model.display.localized("写生"))
                                    .inkuTooltip(model.display.preferences.showTooltips ? model.display.localized(automation.demoSketchMode == "on"
                                        ? "記述の横に、場所の広がりや季節・時刻の光を補って描く" : "写生を通さず、記述だけで描く") : "")
                                Button { showPaper = true } label: {
                                    Label(model.canvases.first { $0.id == model.canvasID }?.label ?? model.canvasID, systemImage: "rectangle.portrait")
                                }.popover(isPresented: $showPaper) {
                                    CreationPaperPicker(model: model) { showPaper = false }.inkuPopoverContent()
                                }
                            }
                        }.padding(6)
                    }
                    let interval = model.display.webCopy("demoInterval", "表示間隔（秒）"), duration = model.display.webCopy("demoTimeout", "タイムアウト（分）")
                    HStack(alignment: .firstTextBaseline) {
                        Text(interval)
                        if automation.demoInterval > 999 { Text(model.display.localized("保存済み")).foregroundStyle(.secondary) }
                        Spacer()
                        InkuNumberField(display: model.display, label: interval, value: automation.demoInterval, rule: InkuNumberRule(range: 1...999)) {
                            if let seconds = $0 { _ = automation.setDemoIntervalFromUI(seconds) }
                        }
                    }
                    HStack(alignment: .firstTextBaseline) {
                        Text(duration)
                        Spacer()
                        InkuNumberField(display: model.display, label: duration, value: automation.demoDuration / 60, rule: InkuNumberRule(range: 1...1440)) {
                            if let minutes = $0 { automation.demoDuration = minutes * 60 }
                        }
                    }
                    Toggle(model.display.localized("生成作品をライブラリへ保存"), isOn: $automation.demoSaveWorks).inkuCheckboxStyle()
                    Toggle(model.display.localized("生成作品をファイルへ保存"), isOn: $automation.demoSaveFiles).inkuCheckboxStyle()
                    if let directory = model.localDataDirectory() {
                        Text(directory.appendingPathComponent("demo-output").path).inkuFont(12).textSelection(.enabled)
                    }
                    Text(model.display.localized("保存をオフにした作品はデモ表示用です。生成条件はデモ開始時に固定します。"))
                        .inkuFont(12).foregroundStyle(.secondary)
                }
                .padding(6)
            }.disabled(automation.isOccupied || model.isBusy)
            Button { Task { if await model.mayStart(.demo) { await automation.startDemo(app: model) } } } label: { InkuPaintLabel(title: model.display.localized("デモを開始")) }
                .disabled(!automation.canStartDemo(app: model))
            if automation.demoModel.isEmpty || automation.demoStage1Model.isEmpty || automation.demoStage2Model.isEmpty {
                if let section = SettingsSection.demoGuidance(hasConnection: model.hasDrawingConnection) {
                    Button(model.display.localized("モデル設定で接続先を追加してください。"), systemImage: "gearshape") {
                        NotificationCenter.default.post(name: .inkuOpenSection, object: "settings", userInfo: ["settingsSection": section.rawValue])
                    }.inkuFont(12).disabled(model.isBrowsingLocked)
                } else {
                    Text(model.display.localized("上のボタンでデモのモデルを選んでください。"))
                        .inkuFont(12).foregroundStyle(.secondary)
                }
            }
            demoStatistics
            if let work = automation.demoWork {
                ArtworkCanvas(svg: work.svg, renderer: model.displayRenderer, caption: work.effectiveSourceText)
                    .frame(minHeight: 320)
                HStack {
                    Text(model.display.localized(automation.demoCurrentSaved ? "保存済み" : "未保存")).inkuFont(12).foregroundStyle(.secondary)
                    Spacer()
                    Button(model.display.localized(automation.savingDemo ? "保存中…" : "現在の作品を保存"), systemImage: "square.and.arrow.down") {
                        Task { await automation.saveDemoCurrent(app: model) }
                    }.disabled(!automation.canSaveDemoCurrent || model.isBusy || (automation.isOccupied && automation.mode == "batch"))
                }
                if !automation.demoSaveStatus.isEmpty { Text(model.display.message(automation.demoSaveStatus)).inkuFont(12) }
                GroupBox(model.display.localized("生成した記述")) {
                    Text(automation.demoPrompt).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                }
                GroupBox(model.display.localized("生成した指示書")) {
                    Text(work.ddl ?? model.display.localized("未記録")).inkuFont(12.5, design: .monospaced).textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                ProviderObservationView(model: model, metrics: automation.demoCurrentMetrics,
                    workID: automation.demoCurrentSaved ? work.id : nil)
            } else {
                ContentUnavailableView(model.display.localized("デモの作品"), systemImage: "play.rectangle", description: Text(model.display.localized("種になる文章から記述を作り、共通コアで順に描画します。")))
            }
            if automation.running, !automation.demoGeneratingPrompt.isEmpty, automation.demoGeneratingPrompt != automation.demoPrompt {
                GroupBox(model.display.localized("描画中の記述")) {
                    Text(automation.demoGeneratingPrompt).textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
    }

    private func reference(_ selection: DemoModelPicker) -> String {
        switch selection {
        case .prompt: automation.demoModel
        case .stage1: automation.demoStage1Model
        case .stage2: automation.demoStage2Model
        }
    }

    private func modelButton(_ selection: DemoModelPicker) -> some View {
        Button { modelPicker = selection } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text(selection.title(display: model.display)).inkuFont(12).foregroundStyle(.secondary)
                Text(reference(selection).isEmpty ? model.display.localized("選択してください") : reference(selection))
                    .inkuFont(13).lineLimit(2).truncationMode(.middle)
            }.frame(maxWidth: .infinity, alignment: .leading)
        }.buttonStyle(.bordered)
    }

    /// Only a demo that has started and not ended changes its figures every second. Once it is idle or ended nothing
    /// redraws, so a selection of the statistics text stays.
    nonisolated static func demoStatisticsTick(startedAt: Date?, endedAt: Date?) -> Bool { startedAt != nil && endedAt == nil }

    @ViewBuilder private var demoStatistics: some View {
        if Self.demoStatisticsTick(startedAt: automation.demoStartedAt, endedAt: automation.demoEndedAt) {
            TimelineView(.periodic(from: .now, by: 1)) { context in demoStatisticsText(at: context.date) }
        } else {
            demoStatisticsText(at: automation.demoEndedAt ?? .now)
        }
    }

    private func demoStatisticsText(at date: Date) -> some View {
        let end = automation.demoEndedAt ?? date
        let elapsed = max(0, Int(end.timeIntervalSince(automation.demoStartedAt ?? end)))
        let remaining = max(0, automation.demoDuration - elapsed)
        return VStack(alignment: .leading, spacing: 5) {
            Text(model.display.localizedFormat("作品 %ld · 経過 %ld秒 · 残り %ld秒", automation.demoCount, elapsed, remaining)).monospacedDigit()
            if let wait = automation.demoWaitUntil {
                Text(model.display.localizedFormat("次の生成まで %ld秒", max(0, Int(ceil(wait.timeIntervalSince(date)))))).monospacedDigit()
            }
            Text(model.display.localized("描画トークン（記録分）") + ": " + tokens(automation.demoCurrentMetrics)
                + " · " + model.display.localized("合計") + ": " + tokens(automation.demoTotalMetrics))
            Text(model.display.localized("記述生成のトークン: 記録なし")).foregroundStyle(.secondary)
        }.inkuFont(12).textSelection(.enabled)
    }

    private func tokens(_ metrics: [ProviderAttemptMetric]) -> String {
        let input = metrics.compactMap { $0.usage?.inputTokens }
        let output = metrics.compactMap { $0.usage?.outputTokens }
        func sum(_ values: [UInt64]) -> String {
            guard !values.isEmpty else { return model.display.localized("記録なし") }
            var total: UInt64 = 0
            for value in values {
                let next = total.addingReportingOverflow(value)
                guard !next.overflow else { return model.display.localized("記録なし") }
                total = next.partialValue
            }
            return String(total)
        }
        return sum(input) + " → " + sum(output)
    }
}
