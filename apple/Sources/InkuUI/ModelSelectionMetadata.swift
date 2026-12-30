import InkuHost
import SwiftUI

/// Saved catalog metadata stays consistent across selection and comparison.
@MainActor
struct RegisteredModelMetadataView: View {
    let entry: ProviderModelSettings
    let provider: ProviderSettings
    @Bindable var display: DisplaySettings
    var purpose = "llm"

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ModelLabelsView(labels: entry.resolvedLabels, display: display, endOfLifeDate: entry.eolDate)
            if entry.recommendationStage1 != nil || entry.recommendationStage2 != nil {
                row(display.label("指示書を書く工程の速くて安い度", "Fast & cheap for writing the instructions"), ModelGuidance.recommendationForTier(entry.catalogTier(stage: "stage1")))
                row(display.label("補完の速くて安い度", "Fast & cheap for completion"), ModelGuidance.recommendationForTier(entry.catalogTier(stage: "stage2")))
            } else {
                row("速くて安い度", ModelGuidance.recommendationForTier(entry.catalogTier()))
            }
            if purpose != "vision" {
                row(display.label("描画力", "Drawing quality"), ModelGuidance.recommendationForTier(entry.catalogDrawingTier()))
            }
            let guidance = ModelGuidanceCatalog.bundled?.guidance(for: provider.id + ":" + entry.id, providers: [provider])
            row(display.preferences.language == "en" ? "Est. cost" : "概算コスト",
                ModelMetadataPresentation.cost(entry, language: display.preferences.language))
            row("速度", ModelMetadataPresentation.speed(entry, hidden: guidance?.speedHidden == true, language: display.preferences.language))
            let comments = display.preferences.language == "en" ? [entry.commentEN, entry.commentJA] : [entry.commentJA, entry.commentEN]
            row(display.preferences.language == "en" ? "Comment" : "評価", comments.compactMap { $0 }.first { !$0.isEmpty } ?? "—")
        }.font(.caption).padding(.top, 6)
    }

    private func row(_ key: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(display.localized(key)).foregroundStyle(.secondary)
            Text(value).textSelection(.enabled)
        }
    }
}

public enum ModelMetadataPresentation {
    public static func speed(_ entry: ProviderModelSettings, hidden: Bool = false, language: String) -> String {
        guard !hidden else { return "—" }
        if let value = entry.speedLLMSeconds, value.isFinite, value >= 0 {
            let seconds = value < 100 ? String(format: "%.1f", value) : String(format: "%.0f", value)
            return language == "en" ? "mean \(seconds) s (reference)" : "平均 \(seconds)秒（参考値）"
        }
        return entry.speedLabel.flatMap { $0.isEmpty ? nil : $0 } ?? "—"
    }

    public static func cost(_ entry: ProviderModelSettings, language: String) -> String {
        guard let value = entry.costUSDLLM, value.isFinite, value >= 0 else { return "N/A" }
        if entry.costFree == true && value == 0 { return language == "en" ? "Free" : "無償" }
        return cents(value) + (language == "en" ? " per drawing" : "（描画1回）")
    }

    /// "." whatever the user's locale; half-up from the shortest decimal form, as Java's BigDecimal.valueOf.
    static func cents(_ value: Double) -> String {
        var exact = Decimal(string: "\(value)", locale: Locale(identifier: "en_US_POSIX")) ?? Decimal(value)
        var rounded = Decimal()
        NSDecimalRound(&rounded, &exact, 2, .plain)
        return "$" + String(format: "%.2f", locale: Locale(identifier: "en_US_POSIX"), NSDecimalNumber(decimal: rounded).doubleValue)
    }
}
