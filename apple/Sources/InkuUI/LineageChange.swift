import Foundation

/// What a lineage card on the iPhone says about its work (2026-12-09, iPhone UI step B, author: "第二案をベースに。
/// 記述が全体が変わる可能性は少ないので、起点にのみ表示。各枝には変えた要素をアイコン+簡潔な記載で表示。").
/// The origin shows its description; every other card shows what its edge changed from the parent: an icon, the
/// operation's word (`LineageView.operation`) and, for some kinds, one more line.
enum LineageChange {
    enum Icon: Equatable {
        /// An Inku glyph shared with the Web (the work-edit menu's `ACTION_ICON` and the canvas buttons).
        case inku(InkuIconName)
        /// No Inku glyph names this change: an SF Symbol stands in.
        case symbol(String)
    }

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
    /// (Web `WorkActionMenu.svelte` `ACTION_ICON`); the others take the nearest Inku glyph or an SF Symbol.
    static func icon(_ kind: String) -> Icon {
        switch kind {
        case "catalog_change": return .inku(.colorCatalog)
        case "color_arrangement_change": return .inku(.labelColorScheme)
        case "ground_change": return .inku(.menuGround)
        case "tool_change": return .inku(.menuTool)
        case "layout_change": return .inku(.btnChangeLayout)
        case "ddl_edit": return .inku(.btnDdlEditor)
        case "description_edit": return .inku(.tabDescribe)
        case "composition_form_change": return .inku(.btnChangeComp)
        case "sketch_grain_change": return .inku(.sketch)
        case "model_comparison": return .inku(.drawingModel)
        case "replay": return .inku(.btnReplayDdl)
        case "canvas_aspect_change": return .inku(.canvas)
        case "laws_change": return .inku(.labelLaws)
        case "reinterpretation": return .symbol("text.magnifyingglass")
        case "touch_change": return .symbol("hand.draw")
        case "language_comparison": return .symbol("character.bubble")
        case "canvas_fit": return .symbol("arrow.down.right.and.arrow.up.left")
        case "chunk_move": return .symbol("square.on.square.dashed")
        case "render_engine_change": return .symbol("paintbrush.pointed")
        case "external_seed_change": return .symbol("dice")
        case "renga_reply": return .symbol("text.bubble")
        case "variation": return .symbol("wand.and.stars")
        default: return .symbol("circle.dashed")
        }
    }

    static func detail(_ kind: String) -> Detail {
        switch kind {
        case "description_edit": return .description
        case "model_comparison": return .models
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
