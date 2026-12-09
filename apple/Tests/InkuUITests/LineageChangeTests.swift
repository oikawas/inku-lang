import XCTest
@testable import InkuUI

/// 2026-12-09 (the author, iPhone UI step B): the iPhone's lineage shows the description on the origin only, and on
/// every other card what its edge changed, as an icon and a short word.
final class LineageChangeTests: XCTestCase {
    func testOnlyTheOriginShowsTheDescription() {
        XCTAssertTrue(LineageChange.showsDescription(parentKind: nil))
        for kind in ["description_edit", "reinterpretation", "catalog_change", "model_comparison", "replay"] {
            XCTAssertFalse(LineageChange.showsDescription(parentKind: kind), kind)
        }
    }

    /// The kinds a work-edit menu action writes wear that action's icon (Web `WorkActionMenu.svelte` `ACTION_ICON`).
    func testMenuKindsWearTheirActionIcons() {
        let expected: [String: InkuIconName] = [
            "catalog_change": .colorCatalog, "color_arrangement_change": .labelColorScheme, "ground_change": .menuGround,
            "tool_change": .menuTool, "layout_change": .btnChangeLayout, "ddl_edit": .btnDdlEditor,
            "description_edit": .tabDescribe, "composition_form_change": .btnChangeComp, "sketch_grain_change": .sketch,
            "model_comparison": .drawingModel,
        ]
        for (kind, icon) in expected { XCTAssertEqual(LineageChange.icon(kind), icon, kind) }
        XCTAssertEqual(LineageChange.icon("replay"), .btnReplayDdl)
        XCTAssertEqual(LineageChange.icon("canvas_aspect_change"), .canvas)
        XCTAssertEqual(LineageChange.icon("laws_change"), .labelLaws)
    }

    /// 2026-12-09 extra-v6 `lineage_change_mapping`, settled with the author and Android: the other kinds wear the
    /// designer's change badges, Touch shares Touches' brush ("as in the manifest"), and an unknown kind (the retired
    /// age and hacho kinds, or one from a newer core) the circled question mark. No kind wears `btn-refine`.
    func testOtherKindsWearTheChangeBadges() {
        let expected: [String: InkuIconName] = [
            "reinterpretation": .changeReinterpretation, "language_comparison": .changeLanguage,
            "canvas_fit": .changeCanvasFit, "chunk_move": .changeChunkMove, "render_engine_change": .changeRenderEngine,
            "external_seed_change": .changeSeed, "renga_reply": .changeRenga, "variation": .changeVariation,
            "touch_change": .menuTool,
            "age_change": .changeUnknown, "hacho_change": .changeUnknown, "a_kind_from_a_newer_core": .changeUnknown,
        ]
        for (kind, icon) in expected { XCTAssertEqual(LineageChange.icon(kind), icon, kind) }
        XCTAssertEqual(LineageChange.icon("touch_change"), LineageChange.icon("tool_change"))
        XCTAssertEqual(LineageChange.originIcon, .changeOrigin)
    }

    func testTheSecondLineFollowsTheKind() {
        XCTAssertEqual(LineageChange.detail("description_edit"), .description)
        XCTAssertEqual(LineageChange.detail("model_comparison"), .models)
        XCTAssertEqual(LineageChange.detail("layout_change"), .composition)
        XCTAssertEqual(LineageChange.detail("composition_form_change"), .composition)
        for kind in ["reinterpretation", "catalog_change", "touch_change", "replay", "ground_change"] {
            XCTAssertEqual(LineageChange.detail(kind), .none, kind)
        }
    }

    /// The model is named only where it changed, from the parent's to the child's.
    func testModelsLineNamesTheChange() {
        XCTAssertEqual(LineageChange.modelsLine(parent: "Terra 6.1", child: "Sol 6.2"), "Terra 6.1 → Sol 6.2")
        XCTAssertEqual(LineageChange.modelsLine(parent: "Sol 6.2", child: "Sol 6.2"), "Sol 6.2")
        XCTAssertEqual(LineageChange.modelsLine(parent: nil, child: "Sol 6.2"), "Sol 6.2")
    }
}
