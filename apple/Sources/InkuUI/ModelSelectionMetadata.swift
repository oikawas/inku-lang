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
            VStack(alignment: .leading, spacing: 2) {
                Text(display.preferences.language == "en" ? "Use" : "用途").foregroundStyle(.secondary)
                ModelPurposeBadgesView(entry: entry, language: display.preferences.language)
            }
            if purpose == "vision" {
                row("速くて安い度", ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "vision")))
            } else if entry.recommendationStage1 != nil || entry.recommendationStage2 != nil {
                row(display.label("指示書を書く工程の速くて安い度", "Fast & cheap for writing the instructions"), ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "llm", stage: "stage1")))
                row(display.label("補完の速くて安い度", "Fast & cheap for completion"), ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "llm", stage: "stage2")))
            } else {
                row("速くて安い度", ModelGuidance.recommendationForTier(entry.catalogTier(purpose: "llm")))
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

/// The catalog reports availability per purpose; missing measurements remain absent.
public enum ModelMetadataPresentation {
    public static func supports(_ entry: ProviderModelSettings, purpose: String) -> Bool {
        entry.purposes.contains(purpose)
    }

    public static func speed(_ entry: ProviderModelSettings, hidden: Bool = false, language: String) -> String {
        guard !hidden else { return "—" }
        let values = [("LLM", entry.speedLLMSeconds), ("Vision", entry.speedVisionSeconds)].compactMap { purpose, value -> String? in
            guard let value, value.isFinite, value >= 0 else { return nil }
            let seconds = value < 100 ? String(format: "%.1f", value) : String(format: "%.0f", value)
            return language == "en" ? "\(purpose) mean \(seconds) s" : "\(purpose) 平均 \(seconds)秒"
        }
        if !values.isEmpty { return values.joined(separator: " / ") + (language == "en" ? " (reference)" : "（参考値）") }
        return entry.speedLabel.flatMap { $0.isEmpty ? nil : $0 } ?? "—"
    }

    /// The money a person pays per use, to the cent (the author, 2026-12-08), as Android's
    /// `modelCostText`: both purposes always show, one without a cost reads N/A; the 0 the core's
    /// list gave a cost_free row reads Free with no unit; any other cost is "$" with two decimals,
    /// rounded half-up from its decimal form (0.0102 → $0.01, 1.1205 → $1.12, a stored 0 → $0.00).
    public static func cost(_ entry: ProviderModelSettings, language: String) -> String {
        [("LLM", entry.costUSDLLM), ("Vision", entry.costUSDVision)].map { purpose, value -> String in
            guard let value, value.isFinite, value >= 0 else { return purpose + " N/A" }
            if entry.costFree == true && value == 0 { return purpose + " " + (language == "en" ? "Free" : "無償") }
            let unit = language == "en" ? (purpose == "LLM" ? " per drawing" : " per picture") : (purpose == "LLM" ? "（描画1回）" : "（画像1枚）")
            return purpose + " " + cents(value) + unit
        }.joined(separator: " / ")
    }

    /// "." whatever the user's locale; half-up from the shortest decimal form, as Java's BigDecimal.valueOf.
    static func cents(_ value: Double) -> String {
        var exact = Decimal(string: "\(value)", locale: Locale(identifier: "en_US_POSIX")) ?? Decimal(value)
        var rounded = Decimal()
        NSDecimalRound(&rounded, &exact, 2, .plain)
        return "$" + String(format: "%.2f", locale: Locale(identifier: "en_US_POSIX"), NSDecimalNumber(decimal: rounded).doubleValue)
    }
}

struct ModelPurposeBadgesView: View {
    let entry: ProviderModelSettings
    let language: String

    var body: some View {
        HStack(spacing: 4) {
            ForEach(["llm", "vision"], id: \.self) { purpose in
                let supported = ModelMetadataPresentation.supports(entry, purpose: purpose)
                Text(purpose == "llm" ? "LLM" : "Vision")
                    .font(.caption).padding(.horizontal, 7).padding(.vertical, 2)
                    .foregroundStyle(supported ? Color.primary : Color.secondary)
                    .overlay(Capsule().stroke(.secondary.opacity(0.3)))
                    .opacity(supported ? 1 : 0.45)
                    .accessibilityLabel((purpose == "llm" ? "LLM" : "Vision") + (supported ? "" : language == "en" ? " (not selectable)" : "（選べません）"))
            }
        }
    }
}
