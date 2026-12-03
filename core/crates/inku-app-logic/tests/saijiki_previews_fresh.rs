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
