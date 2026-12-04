//! Rebuild: cargo run --release -p inku-app-logic --example gen_saijiki_previews
use inku_score::math::DetFloat;
use serde_json::{Value, json};
use std::{fs, path::Path};

const BOX: &str = "x=\"50\" y=\"20\" width=\"80\" height=\"52\" rx=\"2\"";
const DIVIDER: &str = "<path d=\"M90 20 V72\" stroke=\"#d7d1c4\" stroke-width=\"1.5\"/>";

fn shape_svg(shape: &str) -> String {
    format!(
        "<svg viewBox=\"0 0 180 92\" aria-hidden=\"true\"><rect width=\"180\" height=\"92\" rx=\"6\" fill=\"#fffdf8\"/>{shape}</svg>"
    )
}
fn touch_svg(fragment: &str) -> String {
    shape_svg(fragment)
}
fn line_svg(attrs: &str, width: f64, cap: &str, stroke: &str) -> String {
    format!(
        "<svg viewBox=\"0 0 180 92\" aria-hidden=\"true\"><rect width=\"180\" height=\"92\" rx=\"6\" fill=\"#fffdf8\"/><path d=\"M22 56 C56 26 95 76 158 38\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{width}\" stroke-linecap=\"{cap}\" {attrs}/></svg>"
    )
}
fn angle_svg(rotation: i64, line: bool) -> String {
    let mark = if line {
        "<path d=\"M42 46 H138\" fill=\"none\" stroke=\"#2b2b2b\" stroke-width=\"6\" stroke-linecap=\"round\"/>"
    } else {
        "<rect x=\"58\" y=\"29\" width=\"64\" height=\"34\" fill=\"none\" stroke=\"#2b2b2b\" stroke-width=\"5\" rx=\"2\"/>"
    };
    shape_svg(&format!(
        "<g transform=\"rotate({rotation} 90 46)\">{mark}</g><circle cx=\"90\" cy=\"46\" r=\"2.5\" fill=\"#c9c2b5\"/>"
    ))
}
fn scatter_svg(color: &str) -> String {
    shape_svg(&format!(
        "<circle cx=\"42\" cy=\"35\" r=\"5\" fill=\"{color}\"/><circle cx=\"84\" cy=\"58\" r=\"4\" fill=\"{color}\"/><circle cx=\"122\" cy=\"30\" r=\"5\" fill=\"{color}\"/><circle cx=\"146\" cy=\"65\" r=\"3.5\" fill=\"{color}\"/><circle cx=\"62\" cy=\"72\" r=\"3.5\" fill=\"{color}\"/>"
    ))
}
fn surface_dabs(
    count: u64,
    radius: f64,
    opacity: f64,
    salt: f64,
    x0: f64,
    x1: f64,
    fill: &str,
) -> String {
    let mut marks = String::new();
    for i in 0..count {
        let h = |n: f64| ((((i + 1) as f64 * n + salt).dsin() * 43758.5453) % 1.0 + 1.0) % 1.0;
        let cx = x0 + h(12.9898) * (x1 - x0);
        let cy = 21.0 + h(78.233) * 50.0;
        let r = radius * (0.6 + h(37.719) * 0.8);
        let o = opacity * (0.5 + h(19.31) * 0.5);
        marks.push_str(&format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.2}\" fill=\"{fill}\" opacity=\"{o:.2}\"/>"));
    }
    marks
}
fn surface_hatch(angles: &[Value], spacing: i64, width: f64, opacity: f64) -> String {
    let mut result = String::new();
    for angle in angles {
        let mut lines = String::new();
        let mut offset = -70;
        while offset <= 70 {
            lines.push_str(&format!("<path d=\"M-12 {} H192\"/>", 46 + offset));
            offset += spacing;
        }
        result.push_str(&format!("<g transform=\"rotate({} 90 46)\" fill=\"none\" stroke=\"#2b2b2b\" stroke-width=\"{width}\" opacity=\"{opacity}\">{lines}</g>", angle.as_i64().unwrap()));
    }
    result
}
fn surface_svg(parts: &[Value]) -> String {
    let mut interior = String::new();
    for part in parts {
        match part["kind"].as_str().unwrap() {
            "literal" => interior.push_str(part["value"].as_str().unwrap()),
            "divider" => interior.push_str(DIVIDER),
            "dabs" => interior.push_str(&surface_dabs(
                part["count"].as_u64().unwrap(),
                part["radius"].as_f64().unwrap(),
                part["opacity"].as_f64().unwrap(),
                part["salt"].as_f64().unwrap(),
                part["x0"].as_f64().unwrap(),
                part["x1"].as_f64().unwrap(),
                part["fill"].as_str().unwrap(),
            )),
            "hatch" => interior.push_str(&surface_hatch(
                part["angles"].as_array().unwrap(),
                part["spacing"].as_i64().unwrap(),
                part["width"].as_f64().unwrap(),
                part["opacity"].as_f64().unwrap(),
            )),
            kind => panic!("unknown surface part {kind}"),
        }
    }
    shape_svg(&format!(
        "<defs><clipPath id=\"surface-clip\"><rect {BOX}/></clipPath></defs><g clip-path=\"url(#surface-clip)\">{interior}</g><rect {BOX} fill=\"none\" stroke=\"#2b2b2b\" stroke-width=\"4\"/>"
    ))
}
fn drawing(spec: &Value) -> String {
    match spec["kind"].as_str().unwrap() {
        "shape" => shape_svg(spec["fragment"].as_str().unwrap()),
        "touch" => touch_svg(spec["fragment"].as_str().unwrap()),
        "line" => line_svg(
            spec["attrs"].as_str().unwrap(),
            spec["width"].as_f64().unwrap(),
            spec["cap"].as_str().unwrap(),
            spec["stroke"].as_str().unwrap(),
        ),
        "angle" => angle_svg(
            spec["rotation"].as_i64().unwrap(),
            spec["line"].as_bool().unwrap(),
        ),
        "scatter" => scatter_svg(spec["color"].as_str().unwrap()),
        "size" => shape_svg(&format!(
            "<circle cx=\"90\" cy=\"46\" r=\"{}\" fill=\"#2b2b2b\"/>",
            spec["radius"].as_u64().unwrap()
        )),
        "surface" => surface_svg(spec["parts"].as_array().unwrap()),
        kind => panic!("unknown drawing component {kind}"),
    }
}
pub fn generate() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source: Value =
        serde_json::from_slice(&fs::read(root.join("data/saijiki-previews.json")).unwrap())
            .unwrap();
    let mut out = serde_json::Map::new();
    for (word, entry) in source["entries"].as_object().unwrap() {
        out.insert(word.clone(), json!({"example_ja":entry["example_ja"],"example_en":entry["example_en"],"svg":drawing(&entry["drawing"])}));
    }
    serde_json::to_string(&Value::Object(out)).unwrap() + "\n"
}
fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = generate();
    let path = root.join("data/saijiki-previews.generated.json");
    if std::env::args().any(|a| a == "--check") {
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            output,
            "Preview assets are stale; run: cargo run --release -p inku-app-logic --example gen_saijiki_previews"
        );
    } else {
        fs::write(path, output).unwrap();
    }
}
