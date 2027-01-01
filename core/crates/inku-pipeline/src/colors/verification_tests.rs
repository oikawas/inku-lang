//! Verify the colors against a fresh compile of the actual printed sentences.
use super::{
    ColorsChosen, ColorsContext, ColorsInput, LawsHandoff, apply_colors, laws, layer_colors,
    layer_fade,
};
use crate::description_colors::{
    apply_colors_with_definitions, drawn_layers, plan_of_with_definitions, with_ground,
};
use inku_ddl::{
    MacroDefinition, NormalizedDdlDocument,
    ResolvedInstructionLanguage::{self, En, Ja},
};
use inku_score::{Color, Fade, Score};
use serde_json::{Value, json};

const HEAD: &str = "画面比1:1。\n背景を白で埋める。\n";
const CIRCLE: &str = "画面の横0.3、縦0.3の位置に、直径0.3の青の塗りの円を1個置く。\n";
const REEDS: &str = "画面の横0.7、縦0.6の位置に、幅0.14、高さ0.7の｛葦｝を1本置く。";
const ROW: &str = "画面の横0.1、縦0.8から横0.9、縦0.8まで、左から右へ薄れさせて、直径0.05の青の塗りの円を8個並べる。";

pub(crate) fn public_words() -> Vec<MacroDefinition> {
    let mut defs = Vec::new();
    for package in [
        include_str!("../../../inku-ddl/assets/nature-leaves-v2/package.json"),
        include_str!("../../../../../docs/plugins/water-nihonga/package.json"),
        include_str!("../../../../../docs/plugins/sky-nihonga/package.json"),
        include_str!("../../../../../docs/plugins/akikusa-nihonga/package.json"),
    ] {
        let package: Value = serde_json::from_str(package).unwrap();
        for word in package["words"].as_array().unwrap() {
            defs.push(MacroDefinition::from_json(&word["definition"].to_string()).unwrap());
        }
    }
    assert_eq!(defs.len(), 19);
    defs
}

pub(crate) fn kasane(layer: usize, middle: Option<&str>) -> Value {
    json!({"main_law":"C7","laws":{"C7":{"targets":[layer],"omote":"black","ura":"red","naka":middle,"kasane_name":"test","offset":"small"}},"reason":""})
}

fn verify(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    answer: Value,
) -> (ColorsChosen, Score) {
    let mut config = crate::focused_flow::config();
    let palette = crate::image_ddl::tests::palette();
    config.compiler.host = crate::core_boundary::ResolvedHostOptions::new(
        "square",
        inku_score::CANVAS_FORMAT_REGISTRY_ID,
        inku_score::canvas_format_registry_digest().unwrap(),
        "default",
        crate::core_boundary::CatalogMode::Default,
        Color::White,
        palette.clone(),
    )
    .unwrap();
    let compile = |text: &str| {
        let locks = crate::description_laws::locks_of(definitions).unwrap();
        let doc = NormalizedDdlDocument::new(text, language, locks).unwrap();
        let score = crate::core_boundary::compile_committed(doc, definitions, &config.compiler)
            .unwrap()
            .score
            .unwrap();
        let (score, drawn) = drawn_layers(&score);
        // Every line after the ratio and ground must actually draw.
        assert_eq!(drawn, (0..text.lines().count() - 2).collect(), "{text}");
        score
    };
    let score = compile(source);
    let plan = plan_of_with_definitions(source, language, definitions).unwrap();
    let context = ColorsContext::build_for_test(ColorsInput {
        score: &score,
        printed: &plan.printed,
        handoff: &LawsHandoff::default(),
        palette: &palette,
        canvas_format_id: config.compiler.host.canvas_format_id(),
        seeds: Default::default(),
        error_policy: config.compiler.error_policy,
        description: "a quiet scene",
        plugins: &crate::prompts::work_plan_plugins(definitions.iter()),
        limits: laws::ScoreLimits::of(&config.compiler),
    })
    .unwrap();
    let chosen = apply_colors(&answer, &context).unwrap();
    let (text, changes) =
        apply_colors_with_definitions(source, &plan, &chosen, language, definitions);
    assert!(!changes.is_empty());
    let after = compile(&text);
    let base = chosen
        .ground
        .map(|g| compile(&with_ground(source, language, g)));
    assert!(
        chosen.compiled_with_retained(&after, None, base.as_ref()),
        "{text}"
    );
    (chosen, after)
}

#[test]
fn every_public_word_survives_recoloring_a_circle() {
    let defs = public_words();
    for words in [
        "｛若葉｝。\n｛青葉｝。\n｛落葉｝。",
        "｛下草｝。\n｛紅葉｝。\n｛枯葉｝。",
        "｛枯草｝。\n｛川｝。\n｛海｝。\n｛水面｝。\n｛水流｝。\n｛波紋｝。",
        &format!("｛雲｝。\n｛霞｝。\n｛大空｝。\n｛雨｝。\n｛雪｝。\n｛すすき｝。\n{REEDS}"),
    ] {
        verify(
            &format!("{HEAD}{CIRCLE}{words}"),
            Ja,
            &defs,
            kasane(0, None),
        );
    }
    verify(
        "Aspect ratio 1:1.\nFill the background with white.\nPlace one blue flat circle diameter 0.3 at horizontal 0.3, vertical 0.3.\n{mist}.\n{sea}.\nPlace one {reeds} width 0.14, height 0.7 at horizontal 0.7, vertical 0.6.",
        En,
        &defs,
        kasane(0, None),
    );
}

#[test]
fn a_new_color_in_an_untouched_word_is_rejected() {
    let (chosen, mut score) = verify(
        &format!("{HEAD}{CIRCLE}｛霞｝。"),
        Ja,
        &public_words(),
        kasane(0, None),
    );
    let word = &laws::layers(&score)[&2];
    assert!(!layer_colors(&score, word).contains("red"));
    score.instructions[word[0]].color = Color::Red;
    assert!(!chosen.compiled_as_chosen(&score));
}

#[test]
fn authored_fades_survive_recoloring_another_layer() {
    let source = format!(
        "{HEAD}{CIRCLE}{ROW}\n画面の横0.45〜0.55、縦0.1〜0.9の範囲に、上から下へ薄れさせて、直径0.05の青の塗りの円を8個並べる。\n画面の横0.1〜0.9、縦0.6〜0.9の範囲に、中心から外へ薄れさせて、直径0.05の青の塗りの円を8個散らす。"
    );
    let (_, score) = verify(&source, Ja, &[], kasane(0, None));
    let layers = laws::layers(&score);
    for (index, fade) in [
        (2, Fade::Directional),
        (3, Fade::Directional),
        (4, Fade::Outward),
    ] {
        assert_eq!(layer_fade(&score, &layers[&index]).row, fade);
    }
}

#[test]
fn a_one_mark_fade_is_part_of_the_layer_identity() {
    let (_, mut score) = verify(&format!("{HEAD}{CIRCLE}{ROW}"), Ja, &[], kasane(1, None));
    let plain = layer_fade(&score, &[0]);
    score.instructions[0].fade_within = Some(inku_score::FadeWithin::Outward);
    assert_ne!(plain, layer_fade(&score, &[0]));
}

#[test]
fn every_lower_copy_keeps_the_rows_fade() {
    for middle in [None, Some("yellow")] {
        let (_, score) = verify(&format!("{HEAD}{CIRCLE}{ROW}"), Ja, &[], kasane(1, middle));
        let layers = laws::layers(&score);
        assert_eq!(layers.len(), 3 + usize::from(middle.is_some()));
        for marks in layers.values().skip(1) {
            assert_eq!(layer_fade(&score, marks).row, Fade::Directional);
        }
    }
}

#[test]
fn unchanged_words_and_implicit_ink_follow_the_new_ground() {
    let source = format!("{HEAD}{CIRCLE}｛青葉｝。\n｛雲｝。\n{REEDS}");
    let mut answer = kasane(0, None);
    answer["ground"] = json!("gray");
    answer["laws"]["C7"]["omote"] = json!("white");
    answer["laws"]["C7"]["ura"] = json!("black");
    let (_, score) = verify(&source, Ja, &public_words(), answer);
    assert_eq!(score.background, Color::Gray);

    let source = format!("{HEAD}{CIRCLE}画面の横0.7、縦0.7の位置に、直径0.2の塗りの円を1個置く。");
    let mut answer = kasane(0, None);
    answer["ground"] = json!("purple");
    answer["laws"]["C7"]["omote"] = json!("white");
    answer["laws"]["C7"]["ura"] = json!("yellow");
    let (_, score) = verify(&source, Ja, &public_words(), answer);
    assert_eq!(score.background, Color::Purple);
    assert_eq!(score.instructions.last().unwrap().color, Color::White);
}

#[test]
fn a_leaf_word_on_a_new_ground_is_checked_by_layer() {
    let source = format!("{HEAD}{CIRCLE}｛青葉｝。");
    let mut answer = kasane(0, None);
    answer["ground"] = json!("black");
    answer["laws"]["C7"]["omote"] = json!("white");
    answer["laws"]["C7"]["ura"] = json!("yellow");
    let (_, score) = verify(&source, Ja, &public_words(), answer);
    assert_eq!(score.background, Color::Black);
}

fn boat(parameter: bool, accent: bool) -> MacroDefinition {
    let emit = |b: &str, color: Value, y: &str| {
        json!({"op":"emit","binding":b,"fields":{
        "shape":{"expr":"semantic_ref","category":"shape","id":"arc"},
        "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
        "color":color,
        "position_x":{"expr":"exact_decimal","value":"0.5"},
        "position_y":{"expr":"exact_decimal","value":y},
        "chord":{"expr":"exact_decimal","value":"0.6"},
        "sagitta":{"expr":"exact_decimal","value":"0.2"}}})
    };
    let color = if parameter {
        json!({"expr":"parameter","name":"hue"})
    } else {
        json!({"expr":"semantic_ref","category":"color","id":"green"})
    };
    let mut body = vec![emit("hull", color, "0.5")];
    if accent {
        body.push(emit(
            "sail",
            json!({"expr":"semantic_ref","category":"color","id":"gray"}),
            "0.3",
        ));
    }
    let parameters = if parameter {
        json!({"hue":{"type":"semantic_ref","category":"color"}})
    } else {
        json!({})
    };
    MacroDefinition::from_json(&json!({
        "schema":"inku.macro-definition.v2", "namespace":"TestObject", "id":"Boat",
        "names":{"ja":["舟"],"en":["boat"]}, "kind":"object", "aspect":"2:1",
        "counter":"general", "version":"1.0.0", "parameters":parameters, "components":{}, "body":body
    }).to_string()).unwrap()
}

fn boat_scene(parameter: bool) -> String {
    let prefix = if parameter { "赤い" } else { "" };
    format!("{HEAD}{CIRCLE}画面の横0.7、縦0.6の位置に、幅0.4、高さ0.2の{prefix}｛舟｝を置く。")
}

#[test]
fn every_kasane_copy_of_an_object_keeps_its_accent() {
    for parameter in [false, true] {
        let source = boat_scene(parameter);
        let definitions = [boat(parameter, true)];
        for middle in [None, Some("yellow")] {
            let (_, score) = verify(&source, Ja, &definitions, kasane(1, middle));
            let expected: &[Color] = if middle.is_some() {
                &[Color::Red, Color::Yellow, Color::Black]
            } else {
                &[Color::Red, Color::Black]
            };
            assert_eq!(score.object_templates.len(), expected.len());
            for (template, &primary) in score.object_templates.iter().zip(expected) {
                let marks = &template.body.instructions;
                assert_eq!(marks[0].color, primary);
                assert_eq!(marks[1].color, Color::Gray);
            }
        }
    }
}

#[test]
fn recoloring_an_object_changes_only_its_primary_ink() {
    for (parameter, accent) in [(false, false), (false, true), (true, true)] {
        let source = boat_scene(parameter);
        let answer = json!({"main_law":"B20","laws":{"B20":{"accent_layer":0,"layer":1}},"colors":{"layers":[{"layer":0,"color":"red"},{"layer":1,"color":"blue"}]},"reason":""});
        let (chosen, mut score) = verify(&source, Ja, &[boat(parameter, accent)], answer);
        let marks = &mut score.object_templates[0].body.instructions;
        assert_eq!(marks[0].color, Color::Blue);
        if accent {
            assert_eq!(marks[1].color, Color::Gray);
        }
        marks[0].color = Color::Red;
        assert!(!chosen.compiled_as_chosen(&score));
    }
}
#[test]
fn object_argument_on_a_shared_line() {
    let defs = [boat(true, true)];
    let source = "一辺0.1の赤い｛舟｝と直径0.1の円の組を置く。\n黒い円を置く。";
    let plan = plan_of_with_definitions(source, Ja, &defs).unwrap();
    assert_eq!(plan.lines, [0, 0, 1]);
    let mut printed = plan.printed.clone();
    printed.plan.layers[0]
        .attributes
        .insert(inku_ddl::work_plan::WorkPlanSlot::Color, "blue".into());
    let chosen = ColorsChosen::for_print_test(super::ColorsPrint {
        printed,
        from: vec![0, 1, 2],
        under: Default::default(),
        changed: [0].into(),
    });
    let (after, _) = apply_colors_with_definitions(source, &plan, &chosen, Ja, &defs);
    assert_eq!(after, source.replace("赤い", "青の"));
    let doc = NormalizedDdlDocument::new(
        format!("{HEAD}{after}"),
        Ja,
        crate::description_laws::locks_of(&defs).unwrap(),
    )
    .unwrap();
    let score = crate::core_boundary::compile_committed(
        doc,
        &defs,
        &crate::focused_flow::config().compiler,
    )
    .unwrap()
    .score
    .unwrap();
    assert_eq!(score.placement_groups.len(), 1);
    assert_eq!(
        score.object_templates[0].body.instructions[0].color,
        Color::Blue
    );
}
