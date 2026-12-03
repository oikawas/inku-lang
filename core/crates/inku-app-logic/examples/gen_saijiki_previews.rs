//! Rebuild: cargo run --release -p inku-app-logic --example gen_saijiki_previews
use regex::Regex;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn render(
    base: &Value,
    source: &str,
    language: &str,
    seed: &Value,
    paper: bool,
) -> (String, Value) {
    let mut compiler = base["snapshot"]["config"]["compiler"].clone();
    compiler["host"]["canvas_format_id"] = json!("hd_monitor");
    let mut options = base["input"]["payload"]["options"].clone();
    options["canvas"] = json!({"width":1000,"height":562});
    options["canvas_aspect_id"] = json!("hd_monitor");
    options["render_seed"] = json!(seed.as_u64().expect("seed").to_string());
    if paper {
        options["resolved_color_map"]["white"] = json!("#fffdf8");
        let palette = &mut compiler["host"]["palette"];
        for key in ["white", "background"] {
            palette[key]["concrete_rgb"] = json!([255, 253, 248]);
        }
        for observation in palette["observations"].as_array_mut().unwrap() {
            if observation["abstract_color"] == "white" {
                observation["concrete_rgb"] = json!([255, 253, 248]);
            }
        }
    }
    let request = json!({"document":{"language":language,"macro_locks":[],"saijiki":"inku.saijiki.v4","source":source},"definitions":[],"compiler":compiler,"options":options,"clip":base["input"]["payload"]["clip"]});
    let result = inku_app_logic::compile_and_render_svg_limited(
        serde_json::to_vec(&request).unwrap(),
        32 << 20,
    );
    let answer: Value = serde_json::from_slice(&result.json_bytes).unwrap();
    let delivery = &answer["delivery"];
    assert_eq!(
        delivery["outcome"], "complete",
        "{language}: {source}: {delivery}"
    );
    for key in [
        "upstream_diagnostics",
        "downstream_diagnostics",
        "resource_omissions",
        "relation_omissions",
    ] {
        assert!(
            delivery[key].as_array().is_none_or(Vec::is_empty),
            "{language}: {source}: {key}: {}",
            delivery[key]
        );
    }
    (
        result.svg.expect("completed preview must have SVG"),
        delivery["score"].clone(),
    )
}

fn bounds(svg: &str) -> Option<[u32; 4]> {
    let image = inku_svg_raster::rasterize(
        svg,
        inku_svg_raster::RasterOptions {
            target_width: Some(1000),
            target_height: None,
        },
    )
    .ok()?;
    let (w, h) = (image.width as usize, image.height as usize);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            let p = &image.pixels[(y * w + x) * 4..][..4];
            if p[0] < 253 || p[1] < 253 || p[2] < 253 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some([x0 as u32, y0 as u32, x1 as u32, y1 as u32])
}

pub fn generate() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source: Value =
        serde_json::from_slice(&fs::read(root.join("data/saijiki-previews.json")).unwrap())
            .unwrap();
    let cases: Value = serde_json::from_str(include_str!(
        "../../inku-pipeline/tests/fixtures/svg-refusal-cases.json"
    ))
    .unwrap();
    let base = &cases["cases"][0]["request"];
    let viewbox = Regex::new(r#"viewBox="[^"]*""#).unwrap();
    let size = Regex::new(r#" width="\d+" height="\d+""#).unwrap();
    let mut out = serde_json::Map::new();
    for (word, entry) in source.as_object().unwrap() {
        let ja = entry["example_ja"].as_str().unwrap();
        let en = entry["example_en"].as_str().unwrap();
        let (white, ja_score) = render(base, ja, "ja", &entry["seed"], false);
        let (_, en_score) = render(base, en, "en", &entry["seed"], false);
        assert_eq!(
            ja_score, en_score,
            "{word}: Japanese and English scores differ"
        );
        let (mut svg, _) = render(base, ja, "ja", &entry["seed"], true);
        if entry["view"] == "crop" {
            let [x0, y0, x1, y1] =
                bounds(&white).unwrap_or_else(|| panic!("{word}: no visible ink"));
            let (fw, fh, margin) = (216.0_f64, 92.0_f64, 0.08_f64 * 92.0);
            let scale = ((fw - 2.0 * margin) / (x1 - x0) as f64)
                .min((fh - 2.0 * margin) / (y1 - y0) as f64);
            let (vw, vh) = (fw / scale, fh / scale);
            let (vx, vy) = (
                (x0 + x1) as f64 / 2.0 - vw / 2.0,
                (y0 + y1) as f64 / 2.0 - vh / 2.0,
            );
            svg = viewbox
                .replacen(
                    &svg,
                    1,
                    format!("viewBox=\"{vx:.1} {vy:.1} {vw:.1} {vh:.1}\""),
                )
                .into_owned();
        } else {
            assert_eq!(entry["view"], "page", "{word}: invalid view");
        }
        svg = size.replacen(&svg, 1, "").into_owned();
        out.insert(
            word.clone(),
            json!({"example_ja":ja,"example_en":en,"svg":svg}),
        );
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
