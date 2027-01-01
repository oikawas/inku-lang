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
//!
//! The works with a large noise seed (w01, w03 to w06, w09, w10) were taken again at
//! render engine 116, which writes those seeds below 2^24.
//!
//! At engine 121 only w02's watercolor filter region and displacement scale
//! changed. The circle and its exported geometry are unchanged.
//!
//! Engine 122 curves circle outlines in w01, w03, w05, w06 and w09,
//! and caps the bow of the long lines in w04 and w07. Only the SVGs
//! of those marks change.
//!
//! Engine 124 changes only the appearance SVG for the watercolor in w02
//! and four oil marks in w11 when mixing paint.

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
        "5b730895d2aa1c095171a5a6aa24ac0c5d1dc054ec5b45353c4bff04129d9340",
    ),
    (
        "w02",
        "fa20fbefcbc3050153fe834f5fdc9f9c0d4c130559b658cf31aa7711f91148f2",
    ),
    (
        "w03",
        "b1da5d9d5ff060e93083d6906235c04314869ddbc9417c29f20f9cac48d68e6a",
    ),
    (
        "w04",
        "474729843ebf833a069b0e6ae09c146b16b792497250ba1c60bb54f956dda155",
    ),
    (
        "w05",
        "6c87134bb11f3160bb614afb9b76d46dca936317d49c476807dc64b48815bf10",
    ),
    (
        "w06",
        "8712683d7491b3f97a7791ed2076266f669d8ffbb0662bf4cd7469df403f7df1",
    ),
    (
        "w07",
        "38879cc5e73d4ad9e285bd8243eadac88b21d051f7a141b1145d5cf354cff732",
    ),
    (
        "w08",
        "834238084b51bdf13e4abf49001b20c86a387f392470bcd39b709ebc1cd77fef",
    ),
    (
        "w09",
        "d884760273f0133bdf5ac379950fa679c616646b8c5521c58ae3e1d1d5b49376",
    ),
    (
        "w10",
        "608cf6114c26175c902eeece5505a4472e66c905508a73ce4e25ebdd313e7721",
    ),
    (
        "w11",
        "16b3c931d7047330fdae089c83c2011963ccbb0bf719ffb37829167d389ff096",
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
