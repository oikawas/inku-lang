//! The P4b measure (相の筆): renders Compat requests twice, with the scraping
//! passed through and with the product's cut, and prints what the cut cost.
//!
//! `cargo run -p inku-render --release --features compat-probe --example
//! p4b_measure -- <out-dir> <request.json>...` where each file holds
//! `{"request": <RenderRequest>, "resources": {hard_policy, operational_budget,
//! clip}}` as JSON.

use std::fmt::Write as _;

use inku_render::compat_clip::ClipLimits;
use inku_render::probe;
use inku_render::render::{CompatFillClipPolicy, render_with_resources};
use inku_render::types::RenderRequest;
use sha2::{Digest, Sha256};

fn sha(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out_dir = args.next().expect("an output directory");
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut report = Vec::new();
    for path in args {
        let file: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let request: RenderRequest = serde_json::from_value(file["request"].clone()).unwrap();
        let resources = &file["resources"];
        let hard: inku_score::HardResourcePolicy =
            serde_json::from_value(resources["hard_policy"].clone()).unwrap();
        let budget: inku_score::OperationalResourceBudget =
            serde_json::from_value(resources["operational_budget"].clone()).unwrap();
        let clip = &resources["clip"];
        let limit = |name: &str| clip[name].as_u64().unwrap() as usize;
        let policy = CompatFillClipPolicy {
            tolerance_pixels: clip["tolerance_pixels"].as_f64().unwrap(),
            limits: ClipLimits {
                max_nodes: limit("max_nodes"),
                max_path_elements: limit("max_path_elements"),
                max_flattened_points: limit("max_flattened_points"),
                max_work: limit("max_work"),
                max_output_vertices: limit("max_output_vertices"),
            },
        };
        let render =
            |request: RenderRequest| render_with_resources(request, &hard, budget, policy).unwrap();
        let name = std::path::Path::new(&path)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let _ = probe::take();
        probe::set_passthrough(true);
        let baseline = render(request.clone());
        let _ = probe::take();
        probe::set_passthrough(false);
        let started = std::time::Instant::now();
        let product = render(request.clone());
        let elapsed = started.elapsed().as_micros();
        let marks = probe::take();
        let again = render(request);
        let _ = probe::take();
        std::fs::write(format!("{out_dir}/{name}-b0.svg"), &baseline.svg).unwrap();
        std::fs::write(format!("{out_dir}/{name}-compat.svg"), &product.svg).unwrap();
        let marks: Vec<_> = marks
            .iter()
            .map(|m| {
                serde_json::json!({
                    "cut": m.cut, "instruction": m.instruction, "mark": m.mark, "tier": m.tier,
                    "bands_met": m.bands_met, "bands_allowed": m.bands_allowed,
                    "work_used": m.work_used, "vertices_used": m.vertices_used,
                    "bytes_before": m.bytes_before, "bytes_after": m.bytes_after,
                })
            })
            .collect();
        report.push(serde_json::json!({
            "name": name,
            "b0_bytes": baseline.svg.len(), "b0_sha256": sha(&baseline.svg),
            "bytes": product.svg.len(), "sha256": sha(&product.svg),
            "second_sha256": sha(&again.svg),
            "second_warnings_equal": again.metadata.render_warnings == product.metadata.render_warnings,
            "texture_degraded": product.metadata.texture_degraded,
            "diagnostics": product.metadata.execution.as_ref().map(|e| serde_json::to_value(&e.diagnostics).unwrap()),
            "warnings": product.metadata.render_warnings,
            "render_us": elapsed,
            "marks": marks,
        }));
    }
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}
