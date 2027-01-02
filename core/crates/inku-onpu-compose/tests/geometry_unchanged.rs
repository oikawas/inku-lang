use inku_render::geometry_export::{export_geometry, export_geometry_marks};
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use inku_score::{
    HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand, ScoreErrorPolicy,
};
use serde_json::Value;

const SOLIDS: &str = include_str!("../../../../experiments/ddl-3d/fixtures/solids.json");

/// The 3D adapter's request for its own fixture (`score-adapter/src/lib.rs`).
fn solids_request() -> (RenderRequest, HardResourcePolicy, OperationalResourceBudget) {
    let value: Value = serde_json::from_str(SOLIDS).unwrap();
    let score =
        inku_score::read_saved_score_json(&serde_json::to_vec(&value["score"]).unwrap()).unwrap();
    let ratio = value["render_canvas_aspect_ratio"].as_f64().unwrap();
    let seed = |key: &str| value[key].as_str().map(|text| text.parse().unwrap());
    let request = RenderRequest {
        score,
        options: RenderOptions {
            resolved_color_map: serde_json::from_value(value["render_color_map"].clone()).unwrap(),
            catalog_id: None,
            canvas: CanvasSize::new(1000.0 * ratio.max(1.0), 1000.0 / ratio.min(1.0)),
            canvas_aspect_id: "experiment".into(),
            svg_profile: SvgProfile::Editable,
            render_seed: seed("render_seed"),
            composition_seed: seed("composition_seed"),
            wild: false,
            error_policy: ScoreErrorPolicy::Stop,
        },
    };
    let maximum = ResourceDemand {
        logical_objects: 4096,
        primitive_marks: 4096,
        object_templates: 4096,
        maximum_per_template_primitive_marks: 4096,
        maximum_resolved_count: 4096,
        template_nodes: 8192,
        anchor_instances: 4096,
        transform_instances: 4096,
        placement_instances: 4096,
        fill_instances: 4096,
    };
    let budget = ResourceBudget { maximum };
    let hard = HardResourcePolicy {
        identity: "inku.ddl3d.v1".into(),
        budget,
    };
    (request, hard, OperationalResourceBudget(budget))
}

fn work_request(text: &str) -> (RenderRequest, HardResourcePolicy, OperationalResourceBudget) {
    let value: Value = serde_json::from_str(text).unwrap();
    (
        serde_json::from_value(value["request"].clone()).unwrap(),
        serde_json::from_value(value["hard_policy"].clone()).unwrap(),
        serde_json::from_value(value["operational_budget"].clone()).unwrap(),
    )
}

const WORKS: [(&str, &str); 12] = [
    (
        "w01",
        include_str!("fixtures/works/w01_black_pen_circles.json"),
    ),
    (
        "w02",
        include_str!("fixtures/works/w02_one_red_circle.json"),
    ),
    ("w03", include_str!("fixtures/works/w03_many_marks.json")),
    (
        "w04",
        include_str!("fixtures/works/w04_background_draw.json"),
    ),
    (
        "w05",
        include_str!("fixtures/works/w05_composition_plan.json"),
    ),
    (
        "w06",
        include_str!("fixtures/works/w06_color_sequence.json"),
    ),
    (
        "w07",
        include_str!("fixtures/works/w07_old_brush_thick.json"),
    ),
    ("w08", include_str!("fixtures/works/w08_reserved.json")),
    ("w09", include_str!("fixtures/works/w09_washi_pencil.json")),
    ("w10", include_str!("fixtures/works/w10_grid_computer.json")),
    (
        "w11",
        include_str!("fixtures/works/w11_canvas_yellow_triangles.json"),
    ),
    ("w12", include_str!("fixtures/works/w12_english_arcs.json")),
];

fn requests() -> Vec<(
    &'static str,
    (RenderRequest, HardResourcePolicy, OperationalResourceBudget),
)> {
    let mut all = vec![("solids", solids_request())];
    all.extend(WORKS.iter().map(|(key, text)| (*key, work_request(text))));
    all
}

/// The marks-only entry gives every mark of `export_geometry`, with no
/// appearance (and no pair-fill appearance), and the same diagnostics.
#[test]
fn t_mat_3_marks_only_entry_is_the_scene_without_appearance() {
    for (key, (request, hard, budget)) in requests() {
        let full = export_geometry(&request, &hard, budget, 4096);
        let marks = export_geometry_marks(&request, &hard, budget, 4096);
        match (full, marks) {
            (Ok(full), Ok(marks)) => {
                let mut full = serde_json::to_value(&full).unwrap();
                for mark in full["marks"].as_array_mut().unwrap() {
                    mark.as_object_mut().unwrap().remove("appearance");
                    if let Some(pair) = mark["pairFill"].as_object_mut() {
                        pair.insert("appearance".into(), Value::Null);
                    }
                }
                assert_eq!(serde_json::to_value(&marks).unwrap(), full, "{key}");
            }
            (Err(full), Err(marks)) => assert_eq!(full, marks, "{key}"),
            (full, marks) => panic!("{key}: {:?} / {:?}", full.is_ok(), marks.is_ok()),
        }
    }
}
