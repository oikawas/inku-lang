import SwiftUI
import InkuHost

@MainActor struct OperationalLimitsView: View {
    @Bindable var model: AppModel
    @State private var draft: [String: String] = [:]
    @State private var saved: [String: UInt32] = [:]
    @State private var svgDraft = "12"
    @State private var savedSVG = 12
    @State private var saving = false
    @State private var message = ""
    @State private var helpGroup: String?

    private var changed: Bool { draft != saved.mapValues(String.init) || svgDraft != String(savedSVG) }
    private var savable: Bool { changed && validSVG && !saving && !model.isSettingsInteractionLocked }
    private var validSVG: Bool { (try? SVGGenerationLimit.parse(svgDraft)) != nil }

    var body: some View {
        Group {
            if let definition = model.drawingLimitDefinition,
               let copy = model.productReference?.localized(language: model.display.preferences.language) {
                Section(copy.text("settingsRenderLimitsTitle")) {
                    Text(copy.text("settingsRenderLimitsIntro")).inkuFont(13).foregroundStyle(.secondary)
                }
                ForEach(definition.groups, id: \.id) { group in
                    Section {
                        if let summary = copy.limitGroupSummaries[group.id], !summary.isEmpty {
                            Text(summary).inkuFont(13).foregroundStyle(.secondary)
                        }
                        ForEach(group.fields, id: \.self) { key in
                            limitRow(key, definition: definition, copy: copy)
                        }
                    } header: {
                        HStack(spacing: 6) {
                            Text(copy.limitGroups[group.id] ?? group.id)
                            if let tip = copy.limitGroupTooltips[group.id], !tip.isEmpty {
                                Button { helpGroup = group.id } label: { Image(systemName: "info.circle") }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel(model.display.localizedFormat("%@の説明", copy.limitGroups[group.id] ?? group.id))
                                    .inkuTooltip(model.display.preferences.showTooltips ? tip : "")
                                    .popover(isPresented: Binding(get: { helpGroup == group.id }, set: { if !$0 { helpGroup = nil } })) {
                                        Text(tip).inkuFont(13).textSelection(.enabled).padding(16).inkuFixedWidth(380).inkuPopoverContent()
                                    }
                            }
                        }
                    }
                }
                Section(model.display.localized("生成SVGの上限")) {
                    Text(model.display.localized("生成したSVG本文のUTF-8バイト数を確認します。超過時は生成を失敗として記録し、作品を保存しません。処理量の上限や保存作品の表示・書き出しとは別の設定です。"))
                        .inkuFont(13).foregroundStyle(.secondary)
                    HStack {
                        Text(model.display.localized("上限（MiB）"))
                        Spacer()
                        HStack(spacing: 5) {
                            Button { stepSVG(by: -1) } label: { Image(systemName: "minus") }
                                .accessibilityLabel(InkuNumberField.stepName(model.display.localized("上限（MiB）"), direction: -1, display: model.display))
                            TextField(model.display.localized("上限（MiB）"), text: $svgDraft)
                                .labelsHidden()
                                .textFieldStyle(.roundedBorder).multilineTextAlignment(.trailing).frame(width: 100)
                                .onChange(of: svgDraft) { _, _ in message = "" }
                                .onSubmit { submit(definition: definition) }
                            Button { stepSVG(by: 1) } label: { Image(systemName: "plus") }
                                .accessibilityLabel(InkuNumberField.stepName(model.display.localized("上限（MiB）"), direction: 1, display: model.display))
                        }.buttonStyle(.borderless)
                    }.disabled(saving || model.isSettingsInteractionLocked)
                    Text(model.display.localized("1〜32 MiBの整数。既定・推奨値は12 MiBです。実際に生成するときの保存設定を使います。"))
                        .inkuFont(12).foregroundStyle(.secondary)
                }
                Section {
                    Text(copy.text("settingsRenderLimitsRounding")).inkuFont(13).foregroundStyle(.secondary)
                    HStack {
                        Button { load() } label: { InkuIconLabel(icon: .btnRefresh, title: model.display.localized("再読込")) }.disabled(changed)
                        Button { draft = definition.defaults.mapValues(String.init); svgDraft = String(SVGGenerationLimit.recommendedMiB); message = "" } label: {
                            InkuIconLabel(icon: .btnDiscard, title: copy.text("settingsRenderLimitsReset"))
                        }
                            .inkuTooltip(model.display.preferences.showTooltips ? model.display.localized("既定値を入力欄に戻します。変更を保存するまで適用しません。") : "")
                        Spacer()
                        if changed {
                            Button(model.display.localized("取消")) { draft = saved.mapValues(String.init); svgDraft = String(savedSVG); message = "" }
                            Button { Task { await save(definition: definition) } } label: { InkuIconLabel(icon: .btnSave, title: model.display.localized("変更を保存")) }
                                .buttonStyle(.borderedProminent)
                                .disabled((try? definition.parsedDraft(draft)) == nil || !validSVG)
                        }
                    }.disabled(saving || model.isSettingsInteractionLocked)
                    if changed, (try? definition.parsedDraft(draft)) == nil {
                        Text(model.display.localized("制限値には整数を入力してください。"))
                            .inkuFont(12).foregroundStyle(.red)
                    }
                    if changed && !validSVG {
                        Text(model.display.localized("SVGの上限には1〜32 MiBの整数を入力してください。"))
                            .inkuFont(12).foregroundStyle(.red)
                    }
                    if !message.isEmpty { Text(model.display.message(message)).inkuFont(12).textSelection(.enabled) }
                }
            } else {
                Section { ProgressView(model.display.localized("準備中")) }
            }
        }.task { load() }
    }

    private func limitRow(_ key: String, definition: DrawingLimitDefinition, copy: ProductReferenceCopy) -> some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .top, spacing: 16) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(copy.limitLabels[key] ?? key)
                    Text(copy.limitHints[key] ?? "").inkuFont(12).foregroundStyle(.secondary)
                    if ["max_expanded_primitives", "max_expanded_per_instruction"].contains(key),
                       let value = Int(draft[key] ?? ""), let low = definition.bytesPerMark.values.min(),
                       let high = definition.bytesPerMark.values.max() {
                        Text(String(format: copy.text("limitWeightFormat"),
                                    String(format: "%.1f", Double(max(1, value)) * Double(low) / 1_000_000),
                                    String(format: "%.1f", Double(max(1, value)) * Double(high) / 1_000_000)))
                            .inkuFont(12).foregroundStyle(.secondary)
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 5) {
                    Button { step(key, by: -1, definition: definition) } label: { Image(systemName: "minus") }
                        .accessibilityLabel(InkuNumberField.stepName(copy.limitLabels[key] ?? key, direction: -1, display: model.display))
                    TextField(copy.limitLabels[key] ?? key, text: Binding(get: { draft[key] ?? "" }, set: { draft[key] = $0; message = "" }))
                        .labelsHidden()
                        .textFieldStyle(.roundedBorder).multilineTextAlignment(.trailing).frame(width: 100)
                        .accessibilityLabel(copy.limitLabels[key] ?? key)
                        .onSubmit { submit(definition: definition) }
                        .inkuTooltip(model.display.preferences.showTooltips ? copy.limitHints[key] ?? "" : "", focus: .text)
                    Button { step(key, by: 1, definition: definition) } label: { Image(systemName: "plus") }
                        .accessibilityLabel(InkuNumberField.stepName(copy.limitLabels[key] ?? key, direction: 1, display: model.display))
                }.buttonStyle(.borderless).disabled(saving || model.isSettingsInteractionLocked)
            }
            HStack(spacing: 16) {
                Text(model.display.localizedFormat("現在: %ld", Int(saved[key] ?? 0)))
                Text(model.display.localizedFormat("既定: %ld", Int(definition.defaults[key] ?? 0)))
                if let unit = copy.limitUnits[key] { Text(unit) }
            }.inkuFont(12).monospacedDigit().foregroundStyle(.secondary)
        }.padding(.vertical, 4)
    }

    private func load() {
        do { saved = try model.drawingLimits(); draft = saved.mapValues(String.init); savedSVG = model.svgLimitMiB; svgDraft = String(savedSVG); message = "" }
        catch { message = error.localizedDescription }
    }

    private func step(_ key: String, by amount: Int64, definition: DrawingLimitDefinition) {
        let value = Int64((draft[key] ?? "").replacingOccurrences(of: ",", with: "")) ?? Int64(saved[key] ?? 1)
        let bounded = min(Int64(definition.absoluteMaximum), max(1, value))
        draft[key] = String(min(Int64(definition.absoluteMaximum), max(1, bounded + amount)))
        message = ""
    }

    private func stepSVG(by amount: Int) {
        let value = Int(svgDraft.trimmingCharacters(in: .whitespacesAndNewlines)) ?? savedSVG
        svgDraft = String(min(32, max(1, value + amount)))
    }

    /// Return in a field saves as the button does; a refused text stays, with the reason below.
    private func submit(definition: DrawingLimitDefinition) {
        guard savable, (try? definition.parsedDraft(draft)) != nil else { return }
        Task { await save(definition: definition) }
    }

    private func save(definition: DrawingLimitDefinition) async {
        saving = true
        defer { saving = false }
        do {
            try await model.updateDrawingLimits(definition.parsedDraft(draft), svgLimitMiB: SVGGenerationLimit.parse(svgDraft))
            saved = try model.drawingLimits(); draft = saved.mapValues(String.init)
            savedSVG = model.svgLimitMiB; svgDraft = String(savedSVG)
            message = model.productReference?.localized(language: model.display.preferences.language)?.text("settingsRenderLimitsSaved") ?? "制限値を保存しました"
        } catch { message = (try? definition.parsedDraft(draft)) == nil ? "制限値には整数を入力してください。" : error.localizedDescription }
    }
}
