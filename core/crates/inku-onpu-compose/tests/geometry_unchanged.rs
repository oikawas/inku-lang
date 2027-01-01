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
//!
//! Compared with engine 124, engine 127 changes only marks' appearance SVG
//! in w01, w03 through w06, and w08 through w11. Geometry is unchanged.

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
        "c9464096c3c23def1dd10374cfe8caba6f00f6b8c771d24410eba6b235319847",
    ),
    (
        "w02",
        "fa20fbefcbc3050153fe834f5fdc9f9c0d4c130559b658cf31aa7711f91148f2",
    ),
    (
        "w03",
        "3ee02b439c6a508d0147131b2bcb511411c311e76969974e4aded51359cf57d2",
    ),
    (
        "w04",
        "bac5537005423af66fc8bac91cfe8a814e036fd05bc778f3d3fd01db42490645",
    ),
    (
        "w05",
        "12cae748cb718ea3b1c9cc6cc6754fa7f00dc7bad267dfb92a51bed48badefa6",
    ),
    (
        "w06",
        "cc7c68858e85651a5440012700ac19a5e92e91da40b7dd4c9cd2dccea9982254",
    ),
    (
        "w07",
        "38879cc5e73d4ad9e285bd8243eadac88b21d051f7a141b1145d5cf354cff732",
    ),
    (
        "w08",
        "467fb19606a663521c8489aa301dc43714694a67511aa37400582bdd81937b7a",
    ),
    (
        "w09",
        "7018d08aa46ec4be5cab29cf46e6e4ce63de8b80642f719dc9e804de19470c93",
    ),
    (
        "w10",
        "91cb2fd47fafd65d5a85e97d22b87dae0432cdfd3e7bf7270978e62032fc2579",
    ),
    (
        "w11",
        "2dd2a612ec5201d8d09572570f90ffc380b4cfcb2c1c3c0e5351c38a562ba0c0",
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
