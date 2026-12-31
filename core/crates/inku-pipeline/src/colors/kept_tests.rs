//! Which colors the tool keeps when it applies an answer.
use super::*;
use inku_ddl::ResolvedInstructionLanguage::Ja;

// The answer fades this row so that it changes the picture even if both
// circles keep their original colors.
const ROW: &str = "画面の横0.1、縦0.9から横0.8、縦0.9まで、直径0.02の黒の塗りの円を4個並べる。";
fn scene(ground: &str, base: &str, ink: &str, x: &str, description: &str) -> ColorsContext {
    let source = format!(
        "画面比1:1。\n背景を{ground}で埋める。\n画面の横0.4、縦0.5の位置に、直径0.6の{base}の塗りの円を1個置く。\n画面の横{x}、縦0.5の位置に、直径0.1の{ink}の塗りの円を1個置く。\n{ROW}"
    );
    law_tests::described_context(
        &source,
        Ja,
        &crate::laws::board_test_palette(false),
        description,
    )
    .0
}

fn fade() -> Value {
    json!({"main_law":"B14","laws":{"B14":{"layers":[2]}},"reason":""})
}

#[test]
fn only_a_shadow_supported_by_earlier_marks_keeps_its_color() {
    for (x, resting) in [("0.4", true), ("0.73", false), ("0.88", false)] {
        let ctx = scene("赤", "白", "紫", x, "");
        assert!(ctx.seen(1, Color::Purple) < VISIBLE);
        assert_eq!(ctx.now.resting.contains_key(&1), resting);
        if x == "0.73" {
            assert!(ctx.now.neighbors[&1].contains(&0));
        }
        let (s, notes) = paint_colors(&fade(), &ctx).unwrap();
        assert_eq!(s.instructions[1].color == Color::Purple, resting);
        assert_eq!(
            notes
                .iter()
                .any(|n| n.code == "seen_recolored" && n.layer == Some(1)),
            !resting
        );
    }
}

#[test]
fn a_thin_wash_across_the_paper_is_also_support() {
    let src = format!(
        "画面比1:1。\n背景を赤で埋める。\n画面の横0.5、縦0.5の位置に、幅1.0、高さ1.0の赤の薄い塗りの四角を1個置く。\n画面の横0.85、縦0.4の位置に、直径0.1の紫の塗りの円を1個置く。\n{ROW}"
    );
    let (ctx, _) =
        law_tests::described_context(&src, Ja, &crate::laws::board_test_palette(false), "");
    assert_eq!(ctx.now.resting, BTreeMap::from([(1, 0), (2, 0)]));
    assert!(!unseen(&ctx, 1, "purple"));
    visibility(&ctx, &named_layers(json!([{"layer":1,"color":"purple"}]))).unwrap();
    assert_eq!(
        paint_colors(&fade(), &ctx).unwrap().0.instructions[1].color,
        Color::Purple
    );
}

#[test]
fn whole_picture_laws_still_recolor_a_supported_layer() {
    let ctx = scene("赤", "白", "紫", "0.4", "");
    let mut accent = fade();
    accent["laws"]["B17"] = json!({"accent":"black"});
    let contrast = json!({"main_law":"B19","laws":{"B19":{"layers":[0]}},"reason":""});
    let other = scene("白", "黄", "白", "0.4", "");
    let chord = json!({"main_law":"C8","laws":{"C8":{"assignments":[{"layer":2,"color":"purple"}],"chord":"complement"}},"reason":""});
    for (context, answer) in [(&ctx, accent), (&ctx, contrast), (&other, chord)] {
        assert!(context.now.resting.contains_key(&1));
        let (score, notes) = paint_colors(&answer, context).unwrap();
        assert_ne!(
            score.instructions[1].color,
            context.score.instructions[1].color
        );
        assert!(
            notes
                .iter()
                .any(|n| n.code == "seen_recolored" && n.layer == Some(1))
        );
    }
}

#[test]
fn c9_respects_the_choice_to_keep_or_neutralize() {
    let ctx = scene("赤", "白", "紫", "0.4", "");
    for (others, expected) in [("keep", Color::Purple), ("neutral", Color::White)] {
        let answer = json!({"main_law":"C9","laws":{"C9":{"color":"yellow","area":"15-30","layer":0,"others":others}},"reason":""});
        let (score, _) = paint_colors(&answer, &ctx).unwrap();
        assert_eq!(score.instructions[1].color, expected);
    }
}

#[test]
fn changing_ground_checks_exposed_layers_and_the_stated_ground() {
    let mut answer = fade();
    answer["ground"] = json!("red");
    let ctx = |x, d| scene("白", "黒", "紫", x, d);
    let (score, _) = paint_colors(&answer, &ctx("0.4", "lavender")).unwrap();
    assert_eq!(score.background, Color::Red);
    assert_eq!(score.instructions[1].color, Color::Purple);
    assert_eq!(
        paint_colors(&answer, &ctx("0.88", "lavender"))
            .unwrap_err()
            .code,
        "ground_hides"
    );
    assert_eq!(
        paint_colors(&answer, &ctx("0.4", "ivory"))
            .unwrap_err()
            .code,
        "ground_stated"
    );
}

#[test]
fn color_words_protect_their_layers_and_ground() {
    let mut score = scene("赤", "白", "紫", "0.4", "").score;
    for (words, names) in [
        ("山吹色", &[Color::Yellow, Color::Orange][..]),
        ("レモン色 檸檬色", &[Color::Yellow][..]),
        (
            "クリーム色 生成り 象牙色 アイボリー",
            &[Color::White, Color::Yellow][..],
        ),
        (
            "飴色 琥珀色 蜂蜜色 真鍮",
            &[Color::Orange, Color::Yellow][..],
        ),
        (
            "葡萄色 ぶどう色 小豆色 薔薇色 バラ色 ピンク",
            &[Color::Red, Color::Purple][..],
        ),
        ("藤色 菫色 すみれ色 ラベンダー色", &[Color::Purple][..]),
        ("臙脂", &[Color::Red][..]),
        ("若草色 萌黄", &[Color::Green, Color::Yellow][..]),
        ("エメラルド", &[Color::Green][..]),
        ("ターコイズ", &[Color::Blue, Color::Green][..]),
        ("水色 空色 瑠璃", &[Color::Blue][..]),
        ("墨色", &[Color::Black, Color::Gray][..]),
        ("オレンジ 栗色", &[Color::Orange][..]),
        (
            "赤銅 柿色 煉瓦色 錆色 珊瑚色",
            &[Color::Red, Color::Orange][..],
        ),
        (
            "ベージュ",
            &[Color::White, Color::Yellow, Color::Orange][..],
        ),
        ("turquoise teal", &[Color::Blue, Color::Green][..]),
        ("ivory cream", &[Color::White, Color::Yellow][..]),
        ("lemon", &[Color::Yellow][..]),
        (
            "amber honey brass bronze ochre",
            &[Color::Orange, Color::Yellow][..],
        ),
        (
            "copper rust rusty terracotta coral vermilion",
            &[Color::Red, Color::Orange][..],
        ),
        ("apricot", &[Color::Orange][..]),
        ("plum lavender lilac mauve", &[Color::Purple][..]),
        ("magenta", &[Color::Red, Color::Purple][..]),
        ("indigo", &[Color::Blue, Color::Purple][..]),
        ("cobalt ultramarine", &[Color::Blue][..]),
        ("emerald jade", &[Color::Green][..]),
        ("olive", &[Color::Green, Color::Yellow][..]),
        ("maroon burgundy", &[Color::Red][..]),
        ("charcoal", &[Color::Black, Color::Gray][..]),
        ("beige", &[Color::White, Color::Yellow, Color::Orange][..]),
    ] {
        for word in words.split_whitespace() {
            assert!(
                color_terms(word).contains(&(word.to_owned(), names)),
                "{word}"
            );
            for &color in Color::ALL {
                score.instructions[0].color = color;
                score.background = color;
                let (layers, ground) = stated(word, &score);
                assert_eq!(
                    layers.contains_key(&0),
                    names.contains(&color),
                    "{word} {color:?}"
                );
                assert_eq!(ground.is_some(), names.contains(&color), "{word} {color:?}");
            }
        }
    }
    assert!(color_terms("山吹の花 creamy crusty rustic snow sand rose ink jet steel").is_empty());
    assert_eq!(color_terms("山吹色の花").len(), 1);
    let terms = color_terms("Rust and RUSTY");
    assert_eq!(
        terms.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(),
        ["Rust", "RUSTY"]
    );
    score.instructions[0].color = Color::Blue;
    score.instructions[1].color = Color::Green;
    let (layers, _) = stated("turquoise", &score);
    assert!(layers.contains_key(&0) && layers.contains_key(&1));
}

fn named_layers(layers: Value) -> Value {
    json!({"main_law":"B14","laws":{"B14":{"layers":[2]},"B17":{"accent":"black"}},"colors":{"layers":layers},"reason":""})
}

// Stop before checking the number of colors or the chord: these depend on
// the rest of the picture, not on whether the named mark can be seen.
fn visibility(ctx: &ColorsContext, value: &Value) -> Result<(), Refusal> {
    let (answer, _) = check(value, ctx, ctx)?;
    let mut painting = Painting::new(ctx, &answer, false);
    painting.color()?;
    painting.visible_fix()
}

fn unseen(ctx: &ColorsContext, layer: usize, color: &str) -> bool {
    let rows = ctx.layer_lines(Ja);
    let row = rows
        .iter()
        .find(|row| row.starts_with(&format!("{layer} | ")))
        .unwrap();
    let column = rows[0]
        .split(" | ")
        .position(|name| name == "unseen")
        .unwrap();
    row.split(" | ")
        .nth(column)
        .unwrap()
        .split(',')
        .any(|c| c == color)
}

#[test]
fn a_named_color_can_stand_out_from_its_support_alone() {
    let a = json!({"main_law":"B18","laws":{"B18":{"use":true}},"colors":{"layers":[{"layer":1,"color":"blue"},{"layer":2,"color":"yellow"}]},"reason":""});
    let ctx = scene("赤", "白", "紫", "0.4", "");
    assert!(ctx.seen(1, Color::Blue) < VISIBLE);
    assert_eq!(
        paint_colors(&a, &ctx).unwrap().0.instructions[1].color,
        Color::Blue
    );
    for (ground, base) in [("赤", "青"), ("黒", "灰")] {
        let ctx = scene(ground, base, "黄", "0.4", "");
        assert!(unseen(&ctx, 1, "blue"));
        let a = named_layers(
            json!([{"layer":0,"color":ctx.first_color(0).unwrap().as_str()},{"layer":1,"color":"blue"}]),
        );
        assert_eq!(visibility(&ctx, &a).unwrap_err().code, "invisible_color");
    }
}

#[test]
fn the_new_support_color_decides_even_when_the_ground_changes() {
    for ground in ["黒", "白"] {
        for (base, new, visible) in [("灰", "white", true), ("白", "gray", false)] {
            let ctx = scene(ground, base, "黒", "0.4", "");
            let mut a = named_layers(
                json!([{"layer":1,"color":"blue"},{"layer":0,"color":new},{"layer":2,"color":"white"}]),
            );
            a["laws"]["B17"]["accent"] = json!("blue");
            if ground == "白" {
                a["ground"] = json!("black");
            }
            if ground == "黒" {
                let chord = json!({"main_law":"C8","laws":{"C8":{"assignments":a["colors"]["layers"],"chord":"complement"}},"reason":""});
                assert_eq!(
                    visibility(&ctx, &chord).err().map(|err| err.code),
                    (!visible).then_some("invisible_color")
                );
            }
            let result = paint_colors(&a, &ctx);
            if visible {
                assert_eq!(result.unwrap().0.instructions[1].color, Color::Blue);
            } else {
                let err = result.unwrap_err();
                assert_eq!(err.code, "invisible_color");
                assert!(
                    err.ja.contains("地 black からも、下の layer 0（gray）"),
                    "{err:?}"
                );
                assert!(err.en.contains("layer 0 below it (gray)"));
            }
        }
    }
}

#[test]
fn a_supported_color_can_be_kept_in_a_chord_or_accent_but_not_under_b19() {
    let ctx = scene("白", "黄", "白", "0.4", "");
    let chord = json!({"main_law":"C8","laws":{"C8":{"assignments":[{"layer":1,"color":"white"},{"layer":2,"color":"purple"}],"chord":"complement"}},"reason":""});
    assert_eq!(
        paint_colors(&chord, &ctx).unwrap().0.instructions[1].color,
        Color::White
    );
    let ctx = scene("赤", "白", "赤", "0.4", "");
    let mut a = named_layers(json!([{"layer":1,"color":"red"}]));
    a["laws"]["B17"]["accent"] = json!("red");
    assert_eq!(
        paint_colors(&a, &ctx).unwrap().0.instructions[1].color,
        Color::Red
    );
    let lines = ctx.choice_lines(1);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("- B19:") && l.contains("only on layer N"))
    );
    assert!(lines.iter().any(|l| {
        l.split_once("only on layer 0:")
            .is_some_and(|(_, colors)| colors.split(')').next().unwrap().contains("red"))
    }));
    a["main_law"] = json!("B19");
    a["laws"] = json!({"B19":{"layers":[0]}});
    assert_eq!(paint_colors(&a, &ctx).unwrap_err().code, "invisible_color");
}

#[test]
fn fixed_colors_and_marks_on_object_boxes_only_use_the_ground() {
    for kind in ["B15", "C2", "object"] {
        let mut ctx = scene("赤", "白", "紫", "0.4", "");
        assert!(!unseen(&ctx, 1, "blue"));
        if kind == "object" {
            ctx.object_labels.insert(0, ("舟".into(), "boat".into()));
        } else {
            ctx.fixed.insert(1, kind.into());
        }
        assert!(unseen(&ctx, 1, "blue"));
        assert_eq!(
            visibility(&ctx, &named_layers(json!([{"layer":1,"color":"blue"}])))
                .unwrap_err()
                .code,
            "invisible_color"
        );
    }
}

#[test]
fn each_color_offered_in_the_table_passes_both_assignment_paths() {
    for ctx in [
        scene("黒", "灰", "青", "0.4", ""),
        scene("赤", "白", "紫", "0.4", ""),
        scene("白", "黄", "白", "0.88", ""),
    ] {
        for &layer in &ctx.colorable {
            for color in COLORS.map(|c| c.as_str()) {
                if unseen(&ctx, layer, color) {
                    continue;
                }
                let layers = json!([{"layer":layer,"color":color}]);
                let c8 = json!({"main_law":"C8","laws":{"C8":{"assignments":layers,"chord":"complement"}},"reason":""});
                for a in [named_layers(layers), c8] {
                    visibility(&ctx, &a).unwrap_or_else(|err| panic!("{a} {err:?}"));
                }
            }
        }
    }
}

#[test]
fn d2_can_neutralize_a_supported_color() {
    let ctx = scene("白", "赤", "橙", "0.4", "");
    let a = json!({"main_law":"B14","laws":{"B14":{"layers":[2]},"D2":{"vivid":"yellow","layer":0}},"reason":""});
    assert!(NEUTRAL.contains(&paint_colors(&a, &ctx).unwrap().0.instructions[1].color));
}

fn written(source: &str) -> ColorsContext {
    law_tests::described_context(source, Ja, &crate::laws::board_test_palette(false), "").0
}

#[test]
fn a_supported_color_can_stay_in_a_pair() {
    let row = "画面の横0.3、縦0.5から横0.7、縦0.5まで、直径0.05の黒の塗りの円を8個並べる。";
    let scatter = "画面の横0.3〜0.7、縦0.4〜0.6の範囲に、直径0.05の黒の塗りの円を8個散らす。";
    for law in ["B11", "B16", "D6", "C7"] {
        let marks = if law == "D6" { scatter } else { row };
        let ctx = written(&format!(
            "画面比1:1。\n背景を黒で埋める。\n画面の横0.5、縦0.5の位置に、直径0.8の黒の塗りの円を1個置く。\n{marks}"
        ));
        assert_eq!(ctx.seen_against(1), Some(0));
        let target = if law == "C7" {
            json!({"targets":[1],"omote":"black","ura":"yellow","naka":"none","kasane_name":"pair","offset":"small"})
        } else {
            json!({"targets":[{"layer":1,"colors":["black","yellow"]}]})
        };
        let a = json!({"main_law":law,"laws":{(law):target},"reason":""});
        paint_colors(&a, &ctx).unwrap_or_else(|err| panic!("{law} {err:?}"));
    }
}

#[test]
fn either_order_of_a_two_color_board_requires_contrast_with_both_colors() {
    use inku_ddl::ResolvedInstructionLanguage::En;
    for split in [false, true] {
        for (first, second) in [("white", "black"), ("black", "white")] {
            let mut src = format!(
                "Aspect ratio 1:1.\nFill the background with black.\nTile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical 0 to 0.125, alternating {first} and {second}.\n"
            );
            if split {
                src.push_str(&format!("Tile 8 flat squares side length 0.125 in the range horizontal 0 to 1, vertical 0.125 to 0.25, alternating {second} and {first}.\n"));
            }
            src.push_str(
                "Place one yellow flat circle diameter 0.06 at horizontal 0.4, vertical 0.06.",
            );
            let ctx =
                law_tests::described_context(&src, En, &crate::laws::board_test_palette(false), "")
                    .0;
            let layer = if split { 2 } else { 1 };
            assert_eq!(ctx.boards.contains(&0), split);
            assert_eq!(ctx.seen_against(layer), Some(0));
            for (color, hidden) in [("black", true), ("yellow", false)] {
                assert_eq!(unseen(&ctx, layer, color), hidden);
                let a = json!({"main_law":"C8","laws":{"C8":{"assignments":[{"layer":layer,"color":color}],"chord":"complement"}},"reason":""});
                assert_eq!(
                    visibility(&ctx, &a).err().map(|e| e.code),
                    hidden.then_some("invisible_color")
                );
            }
        }
    }
}

#[test]
fn an_inkless_wash_counts_as_ground() {
    let ctx=law_tests::described_context(&format!("画面比1:1。\n背景を黒で埋める。\n画面の横0.5、縦0.5の位置に、幅1.0、高さ1.0の緑の水彩の薄い塗りの四角を1個置く。\n画面の横0.5、縦0.5の位置に、直径0.1の黄の塗りの円を1個置く。\n{ROW}"),Ja,&crate::laws::board_test_palette(false),"緑").0;
    let wash = ctx.look(0, Color::Green).unwrap();
    assert!(wash.read && wash.lab.is_none(), "{wash:?}");
    assert!(unseen(&ctx, 1, "black"));
    let a = named_layers(json!([{"layer":1,"color":"black"}]));
    assert_eq!(visibility(&ctx, &a).unwrap_err().code, "invisible_color");
}

#[test]
fn handling_changes_recheck_even_the_present_color() {
    for ink in ["黒", "黄"] {
        let ctx = written(&format!(
            "画面比1:1。\n背景を黒で埋める。\n画面の横0.5、縦0.5の位置に、直径0.8の橙の塗りの円を1個置く。\n画面の横0.4、縦0.5の位置に、直径0.1の{ink}の水彩の塗りの円を1個置く。\n画面の横0.6、縦0.5の位置に、直径0.1の黄の塗りの円を1個置く。\n{ROW}"
        ));
        for handling in ["dense", "faint"] {
            let a = json!({"main_law":"B14","laws":{"B14":{"layers":[3]},"D4":{"color":"black","layers":[{"layer":1,"handling":handling},{"layer":2,"handling":"temperate"}]}},"reason":""});
            let result = paint_colors(&a, &ctx);
            if handling == "dense" {
                result.unwrap();
            } else {
                assert_eq!(result.unwrap_err().code, "invisible_color");
            }
        }
    }
}

#[test]
fn neutral_does_not_hide_a_supported_hairline() {
    let ctx = written(
        "画面比1:1。\n背景を白で埋める。\n画面の横0.5、縦0.5の位置に、直径0.7の灰の塗りの円を1個置く。\n画面の横0.4、縦0.5から横0.6、縦0.5まで、薄い青の銀筆の細い線を1本引く。",
    );
    let a = json!({"main_law":"C9","laws":{"C9":{"color":"yellow","area":"15-30","layer":0,"others":"neutral"}},"reason":""});
    assert_eq!(ctx.seen_against(1), Some(0));
    assert!(ctx.seen_colors(1).is_empty());
    assert_eq!(
        paint_colors(&a, &ctx).unwrap().0.instructions[1].color,
        Color::Blue
    );
}

#[test]
fn neutral_keeps_a_wash_that_would_blend_into_the_colored_layer() {
    let ctx = written(&format!(
        "画面比1:1。\n背景を赤で埋める。\n画面の横0.5、縦0.5の位置に、直径0.6の白の塗りの円を1個置く。\n画面の横0.5、縦0.5の位置に、直径0.1の紫の水彩の薄い塗りの円を1個置く。\n{ROW}"
    ));
    let a = json!({"main_law":"C9","laws":{"C9":{"color":"yellow","area":"15-30","layer":0,"others":"neutral"}},"reason":""});
    assert!(
        ctx.seen(1, Color::White) < VISIBLE,
        "{:?}",
        ctx.look(1, Color::White)
    );
    assert!(!ctx.seen_on(1, Color::White, &[Color::Yellow]));
    assert!(!ctx.seen_colors(1).is_empty());
    assert_eq!(
        paint_colors(&a, &ctx).unwrap().0.instructions[1].color,
        Color::Purple
    );
}
