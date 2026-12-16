import Foundation

/// What a lineage card on the iPhone says about its work (2026-12-09, iPhone UI step B, author: "第二案をベースに。
/// 記述が全体が変わる可能性は少ないので、起点にのみ表示。各枝には変えた要素をアイコン+簡潔な記載で表示。").
/// The origin shows its description; every other card shows what its edge changed from the parent: an icon, the
/// operation's word (`LineageView.operation`) and, for some kinds, one more line.
enum LineageChange {
    /// The line under the change's word.
    enum Detail: Equatable {
        case none
        /// A description edit changed the description itself: the child's new description, shortened.
        case description
        /// A model comparison: the models, the parent's to the child's.
        case models
        /// A layout or composition change that recorded what moved (`compositionDerivationDetail`).
        case composition
    }

    /// The origin (no parent edge in the lineage) is the only card that shows the description.
    static func showsDescription(parentKind: String?) -> Bool { parentKind == nil }

    /// The glyph of a derivation kind. The kinds a work-edit menu action writes take that action's icon
    /// (Web `WorkActionMenu.svelte` `ACTION_ICON`); the others take the designer's lineage change badges
    /// (`extra-icons-manifest.json` 2026-12-09-extra-v6 `lineage_change_mapping`, the table settled with the author and
    /// Android): Touch is `menu-tool` like Touches (the author: "as in the manifest"), and a kind this build does not
    /// know (`age_change`, `hacho_change` and any newer one) is `change-unknown`. `btn-refine` names no kind.
    static func icon(_ kind: String) -> InkuIconName {
        switch kind {
        case "catalog_change": .colorCatalog
        case "color_arrangement_change": .labelColorScheme
        case "ground_change": .menuGround
        case "tool_change": .menuTool
        case "layout_change", "placement_change": .btnChangeLayout
        case "ddl_edit": .btnDdlEditor
        case "description_edit": .tabDescribe
        case "composition_form_change": .btnChangeComp
        case "sketch_grain_change": .sketch
        case "model_comparison": .drawingModel
        case "replay": .btnReplayDdl
        case "canvas_aspect_change": .canvas
        case "laws_change": .labelLaws
        case "reinterpretation": .changeReinterpretation
        case "touch_change": .menuTool
        case "language_comparison": .changeLanguage
        case "canvas_fit": .changeCanvasFit
        case "chunk_move": .changeChunkMove
        case "render_engine_change": .changeRenderEngine
        case "external_seed_change": .changeSeed
        case "renga_reply": .changeRenga
        case "variation": .changeVariation
        default: .changeUnknown
        }
    }

    /// The origin's glyph, beside its "Origin" word.
    static let originIcon: InkuIconName = .changeOrigin

    static func detail(_ kind: String) -> Detail {
        switch kind {
        case "description_edit": return .description
        case "model_comparison", "placement_change": return .models
        case "layout_change", "composition_form_change": return .composition
        default: return .none
        }
    }

    /// The models line: "親 → 子" when the parent's models are known and differ, otherwise the child's.
    static func modelsLine(parent: String?, child: String) -> String {
        guard let parent, !parent.isEmpty, parent != child else { return child }
        return parent + " → " + child
    }
}
