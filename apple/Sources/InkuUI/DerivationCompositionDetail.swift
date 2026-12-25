import Foundation
import InkuHost
import InkuPersistence

/// Web `derivationKindLabel` (web/src/lib/derivation.ts): the one name of the operation that made a work from its
/// parent, wherever it is shown. No kind is the origin; a kind this table does not have reads as its key.
@MainActor
func derivationKindLabel(_ kind: String?, display: DisplaySettings) -> String {
    guard let kind, !kind.isEmpty, kind != "new" else { return display.label("起点", "Origin") }
    guard let name = derivationKindNames[kind] else { return kind }
    return display.label(name.ja, name.en)
}

private let derivationKindNames: [String: (ja: String, en: String)] = [
    "touch_change": ("タッチ", "Touch"),
    // The child that moved one thing to another place (Web 3a90dea84, author 2026-11-13).
    "layout_change": ("配置", "Placement"),
    "catalog_change": ("色", "Color catalog"),
    "color_arrangement_change": ("配色", "Color arrangement"),
    "ground_change": ("支持体", "Ground"),
    "tool_change": ("てざわり", "Touches"),
    "reinterpretation": ("解釈", "Reading"),
    "model_comparison": ("モデル", "Model"),
    "language_comparison": ("言語", "Language"),
    "ddl_edit": ("DDL編集", "DDL edit"),
    "placement_change": ("置き直し", "Reposition"),
    "description_edit": ("記述編集", "Description edit"),
    "replay": ("再描画", "Replay"),
    "canvas_aspect_change": ("キャンバス変更", "Canvas change"),
    "composition_form_change": ("構図と法則", "Composition and laws"),
    "canvas_fit": ("はめ込み", "Fit"),
    "variation": ("変奏（旧）", "Variation (retired)"),
    "sketch_grain_change": ("写生の有無", "Sketch from life"),
    "laws_change": ("法則", "Laws"),
    "chunk_move": ("まとまりの手", "Chunk move"),
    // Kinds the Web has no name for.
    "render_engine_change": ("描画エンジン", "Render engine"),
    "external_seed_change": ("シード", "Seed"),
    "renga_reply": ("連歌", "Renga"),
]

@MainActor
func compositionDerivationDetail(_ edge: LineageEdge?, display: DisplaySettings) -> String? {
    guard let edge, let metadata = try? ExactJSON(data: Data(edge.metadataJSON.utf8)) else { return nil }
    let language = display.preferences.language
    if edge.derivationKind == "layout_change" {
        let place = metadata["place"]
        guard let title = place["title"].string, !title.isEmpty, let to = place["at"].string, !to.isEmpty else { return nil }
        let from = place["at_from"].string.flatMap { $0.isEmpty ? nil : CompositionNames.placeName($0, language: language) }
            ?? display.label("置き場の外", "off the places")
        return "\(title): \(from) → \(CompositionNames.placeName(to, language: language))"
    }
    guard edge.derivationKind == "composition_form_change" else { return nil }
    if let to = metadata["thesis_to"].string, !to.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
        func head(_ s: String) -> String { let t = s.trimmingCharacters(in: .whitespacesAndNewlines); return t.unicodeScalars.count > 14 ? String(String.UnicodeScalarView(t.unicodeScalars.prefix(14))) + "…" : t }
        let from = metadata["thesis_from"].string.flatMap { $0.isEmpty ? nil : head($0) } ?? "—"
        return "\(display.webCopy("compositionThesisLabel", "命題")): \(from) → \(head(to))"
    }
    if let from = metadata["main_law_from"].string, !from.isEmpty, let to = metadata["main_law_to"].string, !to.isEmpty {
        return "\(display.webCopy("compositionMainLawTerm", "主の法則")): \(CompositionNames.lawName(from, language: language)) → \(CompositionNames.lawName(to, language: language))"
    }
    if let from = metadata["form_from"].string, !from.isEmpty, let to = metadata["form_to"].string, !to.isEmpty {
        return "\(display.webCopy("compositionFormTerm", "画の型")): \(CompositionNames.formName(from, language: language)) → \(CompositionNames.formName(to, language: language))"
    }
    return nil
}
