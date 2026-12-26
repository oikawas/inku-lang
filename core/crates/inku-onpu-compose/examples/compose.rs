//! A saved work (the `onpu_from_work` input JSON) on stdin → its Onpu JSON on
//! stdout, or `{"error": …}`. With `--material`, the material instead; with
//! `--from-material`, stdin is a material and the output its Onpu; with
//! `--performance`, the layered performance a work without a song falls back
//! to, in place of its song.
//!
//! ```text
//! cargo run -p inku-onpu-compose --example compose < tests/fixtures/works/w01_black_pen_circles.json
//! ```

use std::io::{Read, Write};

fn main() {
    let mut input = Vec::new();
    std::io::stdin()
        .read_to_end(&mut input)
        .expect("read stdin");
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(position) = arguments.iter().position(|argument| argument == "--time") {
        // `--time N`: run onpu_from_work_bytes N times and print the median ms.
        let runs: usize = arguments
            .get(position + 1)
            .and_then(|count| count.parse().ok())
            .unwrap_or(21);
        let mut times = Vec::with_capacity(runs);
        for _ in 0..runs {
            let start = std::time::Instant::now();
            let output = inku_onpu_compose::onpu_from_work_bytes(input.clone());
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            assert!(!output.starts_with(b"{\"error\""));
        }
        times.sort_by(f64::total_cmp);
        println!(
            "runs {runs} median {:.2} ms min {:.2} ms max {:.2} ms",
            times[runs / 2],
            times[0],
            times[runs - 1]
        );
        return;
    }
    let output = if arguments
        .iter()
        .any(|argument| argument == "--from-material")
    {
        let material: inku_onpu_compose::OnpuMaterial =
            serde_json::from_slice(&input).expect("a material JSON");
        let onpu = inku_onpu_compose::onpu_from_material(&material).expect("an Onpu");
        serde_json::to_vec_pretty(&onpu).expect("Onpu JSON")
    } else if arguments.iter().any(|argument| argument == "--material") {
        match inku_onpu_compose::read_input(&input)
            .and_then(|input| inku_onpu_compose::onpu_material_from_work(&input))
        {
            Ok(material) => serde_json::to_vec_pretty(&material).expect("material JSON"),
            Err(error) => format!("{{\"error\":\"{}\"}}", error.code).into_bytes(),
        }
    } else if arguments.iter().any(|argument| argument == "--performance") {
        let input = inku_onpu_compose::read_input(&input).expect("a work JSON");
        let material = inku_onpu_compose::onpu_material_from_work(&input).expect("a material");
        let onpu = inku_onpu_compose::onpu_from_material(&material).expect("an Onpu");
        serde_json::to_vec(&onpu).expect("Onpu JSON")
    } else {
        inku_onpu_compose::onpu_from_work_bytes(input)
    };
    std::io::stdout().write_all(&output).expect("write stdout");
    println!();
}
