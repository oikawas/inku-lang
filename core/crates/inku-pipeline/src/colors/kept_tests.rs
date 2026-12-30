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
        assert_eq!(ctx.now.resting.contains(&1), resting);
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
    assert_eq!(ctx.now.resting, BTreeSet::from([1, 2]));
    assert_eq!(
        paint_colors(&fade(), &ctx).unwrap().0.instructions[1].color,
        Color::Purple
    );
}

#[test]
fn a_named_unseen_color_is_refused_even_on_another_layer() {
    let ctx = scene("赤", "白", "紫", "0.4", "");
    let a = json!({"main_law":"B18","laws":{"B18":{"use":true}},"colors":{"layers":[{"layer":1,"color":"blue"},{"layer":2,"color":"yellow"}]},"reason":""});
    assert_eq!(paint_colors(&a, &ctx).unwrap_err().code, "invisible_color");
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
        assert!(context.now.resting.contains(&1));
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
