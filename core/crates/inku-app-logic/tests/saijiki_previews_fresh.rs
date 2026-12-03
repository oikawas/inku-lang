#[allow(dead_code)]
#[path = "../examples/gen_saijiki_previews.rs"]
mod generator;

#[test]
fn previews_match_current_core_and_all_examples_compile() {
    let expected = include_str!("../data/saijiki-previews.generated.json");
    assert_eq!(
        generator::generate(),
        expected,
        "Preview assets are stale; run: cargo run --release -p inku-app-logic --example gen_saijiki_previews"
    );
}

#[test]
fn cropped_preview_hides_ink_outside_the_paper() {
    let generated: serde_json::Value =
        serde_json::from_str(include_str!("../data/saijiki-previews.generated.json")).unwrap();
    let svg = generated["間に"]["svg"].as_str().unwrap();
    let image = inku_svg_raster::rasterize(
        svg,
        inku_svg_raster::RasterOptions {
            target_width: Some(1000),
            target_height: None,
        },
    )
    .unwrap();
    // The viewBox starts at x=-36.6; this strip lies strictly outside x=0.
    for row in image.pixels.chunks_exact(image.width as usize * 4) {
        assert!(row[..25 * 4].chunks_exact(4).all(|pixel| pixel[3] == 0));
    }
    assert!(image.pixels.chunks_exact(4).any(|pixel| pixel[3] != 0));
}
