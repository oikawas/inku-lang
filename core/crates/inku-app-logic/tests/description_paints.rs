//! A description can fix a paint for the work within a catalog hue band.
use std::collections::{BTreeMap, BTreeSet};

use inku_app_logic::shipping_defaults;
use inku_pipeline::core_boundary::{
    BoundaryError, CompilerOptions, RenderIdentityField, compile_committed, render_delivery,
};
use inku_pipeline::machine::{PipelineRenderOptions, VisibleDocument};
use inku_pipeline::saved_variants::saved_variants_json;
use serde_json::{Map, Value, json};

fn request(description: Option<&str>, catalog: &str, mode: &str, seed: u64) -> Map<String, Value> {
    let mut request = json!({
        "action": "pipeline_manifest", "kind": "description", "language": "ja",
        "catalog": {"id": catalog, "mode": mode}, "render_seed": seed.to_string(),
        "composition_read": true, "route": "read_and_draw", "reads_images": false,
    });
    if let Some(description) = description {
        request["description"] = json!(description);
    }
    request.as_object().unwrap().clone()
}

fn manifest(request: &Map<String, Value>) -> Value {
    shipping_defaults::answer("pipeline_manifest", request)
        .unwrap()
        .unwrap_or_else(|e| panic!("{}: {}", e.code, e.reason))
}

/// The nine colors of a resolved host, by name.
fn paints(host: &Value) -> BTreeMap<String, String> {
    host["palette"]["observations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|color| {
            let hex = color["concrete_rgb"]
                .as_array()
                .unwrap()
                .iter()
                .map(|part| format!("{:02x}", part.as_u64().unwrap()))
                .collect::<String>();
            let name = color["abstract_color"].as_str().unwrap().to_owned();
            (name, format!("#{hex}"))
        })
        .collect()
}

/// Every catalog's paints under automatic choice, by catalog.
fn auto_paints(description: &str, seed: u64) -> BTreeMap<String, BTreeMap<String, String>> {
    manifest(&request(Some(description), "default", "auto", seed))["config"]["catalogs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let id = entry["prompt"]["catalog_id"].as_str().unwrap().to_owned();
            (id, paints(&entry["resolved"]))
        })
        .collect()
}

#[test]
fn outright_words_fix_their_own_paint_and_no_other_color_moves() {
    const WORDS: [(&str, &str); 5] = [
        ("red", "真っ赤な丸"),
        ("blue", "真っ青な丸"),
        ("yellow", "真っ黄色な丸"),
        ("green", "真緑の丸"),
        ("purple", "真っ紫の丸"),
    ];
    let mut by_seed = BTreeMap::<(String, String), BTreeSet<String>>::new();
    let mut by_word = by_seed.clone();
    for seed in 0..40 {
        let plain = auto_paints("丸", seed);
        assert_eq!(plain.len(), 13);
        for (catalog, colors) in &plain {
            for (color, paint) in colors {
                let key = (catalog.clone(), color.clone());
                by_seed.entry(key).or_default().insert(paint.clone());
            }
        }
        for (named, description) in WORDS.into_iter().chain([("red", "朱の丸")]) {
            for (catalog, after) in auto_paints(description, seed) {
                for (color, paint) in &after {
                    if color == named {
                        if description != "朱の丸" {
                            let key = (catalog.clone(), color.clone());
                            by_word.entry(key).or_default().insert(paint.clone());
                        }
                    } else {
                        assert_eq!(
                            *paint, plain[&catalog][color],
                            "{description} moved {color} in {catalog} at {seed}"
                        );
                    }
                }
            }
        }
    }
    let varied: Vec<_> = by_seed.iter().filter(|(_, p)| p.len() > 1).collect();
    assert_eq!(
        varied.len(),
        13,
        "a new band of several paints needs its choice"
    );
    for (key, paints) in varied {
        let fixed = &by_word[key];
        assert!(
            fixed.is_subset(paints),
            "{key:?}: {fixed:?} not in {paints:?}"
        );
        // The purple of sea_stone is its night sea, so that blue stays.
        let left = if key.0 == "sea_stone" { 2 } else { 1 };
        assert_eq!(fixed.len(), left, "{key:?}: {fixed:?}");
    }
    assert!(!by_word[&("sea_stone".to_owned(), "blue".to_owned())].contains("#89cff0"));
}

#[test]
fn named_colors_replace_only_the_five_specified_paints() {
    let changes = [
        ("fresco_study", "red", "#a0522d", "#c7432f"),
        ("open_air_light", "yellow", "#a3bd5b", "#ffce00"),
        ("dye_earth", "yellow", "#6b7d3a", "#d6b72a"),
        ("neon_plate", "blue", "#00b7eb", "#2f52d9"),
        ("sea_stone", "blue", "#89cff0", "#005bae"),
    ];
    let mut exercised = BTreeSet::new();
    for seed in 0..40 {
        let mut expected = auto_paints("", seed);
        for (catalog, color, from, to) in changes {
            let paint = expected.get_mut(catalog).unwrap().get_mut(color).unwrap();
            // Night Sea in sea_stone also serves as purple and must stay.
            if paint == from {
                exercised.insert(catalog);
                *paint = to.to_owned();
            }
        }
        for text in [
            "赤い丸、黄色の線、深い青の空",
            "bright red, yellow and deeper-blue",
        ] {
            assert_eq!(auto_paints(text, seed), expected, "{text} seed {seed}");
        }
    }
    assert_eq!(exercised.len(), changes.len());
}

#[test]
fn red_and_vermilion_take_their_own_paint_in_the_porcelain_catalog() {
    for seed in 0..10 {
        for (description, red) in [
            ("真っ赤な紙の上に折り鶴", "#c91f24"),
            ("a pure red sheet", "#c91f24"),
            ("朱の鳥居", "#ff4d00"),
            ("a vermilion gate", "#ff4d00"),
            // One map for one work: the outright red is drawn for both.
            ("真っ赤な丸と朱の線と赤い点", "#c91f24"),
        ] {
            let answer = manifest(&request(Some(description), "ink_porcelain", "fixed", seed));
            let colors = paints(&answer["config"]["compiler"]["host"]);
            assert_eq!(colors["red"], red, "{description} {seed}");
        }
    }
}

#[test]
fn a_description_without_such_a_word_answers_as_one_not_sent() {
    for mode in ["fixed", "auto"] {
        let without = manifest(&request(None, "ink_porcelain", mode, 7));
        for description in [
            "",
            "赤紫の丸を置く",
            "a brick red circle",
            "赤ではなく黄緑",
            "not yellow",
            "桃と赤い丸",
            "pink and red",
            "深い青と水色",
            "deep blue and sky blue",
        ] {
            let with = manifest(&request(Some(description), "ink_porcelain", mode, 7));
            assert_eq!(with, without, "{mode} {description}");
        }
    }
    // An image's text is a note on where it came from.
    let mut image = request(None, "ink_porcelain", "fixed", 7);
    image.insert("kind".into(), json!("image"));
    image.insert("route".into(), json!("stages"));
    let without = manifest(&image);
    image.insert("description".into(), json!("真っ赤な絵の写し"));
    assert_eq!(manifest(&image), without);
}

#[test]
fn the_chosen_paint_is_rendered_and_can_be_rearranged() {
    // A seed whose own choice in this catalog is the bright vermilion.
    let seed = (0..40)
        .find(|seed| {
            let plain = manifest(&request(None, "ink_porcelain", "fixed", *seed));
            paints(&plain["config"]["compiler"]["host"])["red"] == "#ff4d00"
        })
        .unwrap();
    let plain = manifest(&request(None, "ink_porcelain", "fixed", seed));
    let answer = manifest(&request(Some("真っ赤な丸"), "ink_porcelain", "fixed", seed));
    let compiler: CompilerOptions =
        serde_json::from_value(answer["config"]["compiler"].clone()).unwrap();
    let document: VisibleDocument = serde_json::from_value(json!({
        "source": "中心に赤い円を一つ置く。", "language": "ja", "macro_locks": [],
        "saijiki": inku_ddl::SAIJIKI_ASSET_ID,
    }))
    .unwrap();
    let delivery = compile_committed(document.document().unwrap(), &[], &compiler).unwrap();
    let draw = |color_maps: &Value| {
        let render = shipping_defaults::answer(
            "render_options",
            json!({"compiler_options": answer["config"]["compiler"], "color_maps": color_maps})
                .as_object()
                .unwrap(),
        )
        .unwrap()
        .unwrap_or_else(|e| panic!("{}: {}", e.code, e.reason));
        let mut options = render["options"].clone();
        options["render_seed"] = json!(seed.to_string());
        options["wild"] = json!(false);
        let options: PipelineRenderOptions = serde_json::from_value(options).unwrap();
        let clip = serde_json::from_value(render["clip"].clone()).unwrap();
        render_delivery(&delivery, options.into(), &compiler, clip)
    };
    let svg = draw(&answer["color_maps"]).unwrap().svg;
    assert!(svg.contains("#c91f24") && !svg.contains("#ff4d00"));
    // A host that kept the catalog's own map would be refused.
    assert!(matches!(
        draw(&plain["color_maps"]),
        Err(BoundaryError::RenderIdentityMismatch(
            RenderIdentityField::ResolvedPalette
        ))
    ));

    // The color arrangements still offer every paint, the set-aside one too.
    let ask = |request: Value| -> Value {
        serde_json::from_slice(&saved_variants_json(&serde_json::to_vec(&request).unwrap()))
            .unwrap()
    };
    let map = &answer["color_maps"]["ink_porcelain"];
    let plan = |map: &Value| {
        ask(json!({"action": "color_plan", "svg": svg, "color_map": map,
                   "work_id": "work", "cursor": 0}))
    };
    let total = plan(map)["total"].as_u64().unwrap();
    assert_eq!(plan(map), plan(&plain["color_maps"]["ink_porcelain"]));
    let mut reds = BTreeSet::new();
    for index in 0..total.min(200) {
        let arranged = ask(
            json!({"action": "color_render", "svg": svg, "color_map": map,
            "work_id": "work", "index": index, "catalog_id": "ink_porcelain"}),
        );
        let arranged: BTreeMap<String, String> =
            serde_json::from_value(arranged["color_map"].clone()).unwrap();
        let red = |seed: i128| {
            inku_render::palette::work_color_assignment(
                &arranged,
                Some(seed),
                Some("ink_porcelain"),
            )["red"]
                .clone()
        };
        reds.insert(red(i128::from(seed)));
    }
    assert!(reds.contains("#ff4d00"), "{reds:?}");
}

#[test]
fn a_child_that_draws_the_instructions_keeps_its_parents_colors() {
    let words = "真っ赤な丸";
    let first = manifest(&request(Some(words), "ink_porcelain", "fixed", 3));
    let old = manifest(&request(None, "ink_porcelain", "fixed", 3));
    let child = |description: Option<&str>, catalog: &str, parent: Value| {
        let mut request = request(description, catalog, "fixed", 3);
        request.insert("kind".into(), json!("ddl"));
        request.insert("route".into(), json!("stages"));
        request.insert("parent".into(), parent);
        let answer = manifest(&request);
        let red = paints(&answer["config"]["compiler"]["host"])["red"].clone();
        (answer["color_maps"][catalog].clone(), red)
    };
    let saved = |answer: &Value, map: &Value| json!({"config": answer["config"], "catalog_id": "ink_porcelain", "color_map": map});
    let fixed = &first["color_maps"]["ink_porcelain"];
    let plain = &old["color_maps"]["ink_porcelain"];
    assert_ne!(fixed, plain);
    // The parent's map decides, with or without its description.
    for description in [Some(words), None] {
        assert_eq!(
            child(description, "ink_porcelain", saved(&first, fixed)),
            (fixed.clone(), "#c91f24".to_owned())
        );
        // A work drawn before this rule, or before maps were recorded.
        for map in [plain, &Value::Null] {
            assert_eq!(
                child(description, "ink_porcelain", saved(&old, map)).0,
                *plain
            );
        }
        // A changed color arrangement lives in the same entries.
        let mut arranged = plain.clone();
        for paint in ["#c91f24", "#ff4d00"] {
            arranged[format!("recolor:{paint}")] = json!("#0057a8");
        }
        assert_eq!(
            child(description, "ink_porcelain", saved(&old, &arranged)),
            (arranged, "#0057a8".to_owned())
        );
    }
    // Another catalog takes nothing from the map; the words still speak.
    let (moved, red) = child(Some(words), "ink_season", saved(&first, fixed));
    assert_eq!(red, "#d3381c");
    assert!(moved.get("recolor:#ff4d00").is_none());
    let (moved, _) = child(None, "ink_season", saved(&first, fixed));
    assert!(!moved.to_string().contains("recolor:"));
    // A parent not saved yet has no record; its description decides.
    let unsaved = json!({"config": first["config"]});
    assert_eq!(child(Some(words), "ink_porcelain", unsaved).0, *fixed);
    // Instructions written from an image have no words, only a note.
    let mut image = json!({"config": first["config"]});
    image["config"]["image"] = json!({"review": true});
    assert_eq!(child(Some(words), "ink_porcelain", image).0, *plain);
}
