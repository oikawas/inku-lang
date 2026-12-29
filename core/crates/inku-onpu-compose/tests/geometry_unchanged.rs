//! T-MAT-3: `export_geometry` (with appearance) writes the same bytes as before
//! `export_geometry_marks` was added, and the marks-only entry gives the same
//! marks without their appearance.
//!
//! The digests were taken at `9e549b9bc` (before inku-render changed) from the
//! 3D experiment's fixture `experiments/ddl-3d/fixtures/solids.json` and the
//! twelve works of `tests/fixtures/works/`.
//!
//! `w08` was taken again when an isolated mark's document gained the band tile
//! its brush fill points at (the gouache circle).
//!
//! `w02` was taken again at render engine 115: the watercolor circle's
//! appearance centres its edge noise (`k4="0.25"`), and nothing else differs.

use inku_render::geometry_export::{GeometryScene, export_geometry, export_geometry_marks};
use inku_render::types::{CanvasSize, RenderOptions, RenderRequest, SvgProfile};
use inku_score::{
    HardResourcePolicy, OperationalResourceBudget, ResourceBudget, ResourceDemand, ScoreErrorPolicy,
};
use serde_json::Value;
use sha2::{Digest, Sha256};

const SOLIDS: &str = include_str!("../../../../experiments/ddl-3d/fixtures/solids.json");

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digest(scene: &Result<GeometryScene, String>) -> String {
    let bytes = match scene {
        Ok(scene) => serde_json::to_vec(scene).unwrap(),
        Err(error) => format!("error:{error}").into_bytes(),
    };
    hex(&Sha256::digest(bytes))
}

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

const BEFORE: [(&str, &str); 13] = [
    (
        "solids",
        "91b25939588fff238aaa437079167743d9d54413680a2c4bea0abdd6583230b8",
    ),
    (
        "w01",
        "58cf58e098b62b58272a9a52f9705447acef076d172d15310f932671033fb492",
    ),
    (
        "w02",
        "0e147e0f6ccdb63343d4ad1e6f5a3dc5d5d1ee10349b508b3bea11e2c9b7f0d8",
    ),
    (
        "w03",
        "b479a9f24cc31654de17989a3bcf73f7c1185430dc4b94b528991348105ec971",
    ),
    (
        "w04",
        "2929072e14ff6243b6a96e788985d21ddce26d92157ceb1a88b42ac0d9fc0748",
    ),
    (
        "w05",
        "12b20dc4d7142f811c633eace4894a60ddf59b234c91ce6486ef092d04856a8b",
    ),
    (
        "w06",
        "4df93f1e713a3239d4f2f45149bba86f0ce0b36879dfab35f3a8e59af12c0ff7",
    ),
    (
        "w07",
        "9867382309ab3cfbaad24cf25931bf765c0259468b1b560fdae05fe6d1a52b58",
    ),
    (
        "w08",
        "834238084b51bdf13e4abf49001b20c86a387f392470bcd39b709ebc1cd77fef",
    ),
    (
        "w09",
        "e7e9b8ad46be49ab90e87d1ed87a5670361d2345373e3aec8ac7eb99c3e0b087",
    ),
    (
        "w10",
        "4cef5698fc2d783f34fefd956da6e5f9301ed1a56033adac464fe3edde8349b9",
    ),
    (
        "w11",
        "1c8ca70ad91cab736e534c4090576ff34400f8e34b8aeebd6f5247dcb0c247c9",
    ),
    (
        "w12",
        "6a0f7d06148a239e5721decdc5873a829ba89c05b6410f6303fb9e9f30a0392a",
    ),
];

fn requests() -> Vec<(
    &'static str,
    (RenderRequest, HardResourcePolicy, OperationalResourceBudget),
)> {
    let mut all = vec![("solids", solids_request())];
    all.extend(WORKS.iter().map(|(key, text)| (*key, work_request(text))));
    all
}

#[test]
fn t_mat_3_export_geometry_writes_the_same_bytes_as_before() {
    let mut actual = Vec::new();
    for (key, (request, hard, budget)) in requests() {
        actual.push((key, digest(&export_geometry(&request, &hard, budget, 4096))));
    }
    let expected: Vec<(&str, String)> = BEFORE
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect();
    assert_eq!(actual, expected);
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
