//! Which colors the tool keeps when it applies an answer.
use super::*;
use inku_ddl::ResolvedInstructionLanguage::Ja;

// The answer fades this row so that it changes the picture even if both
// circles keep their original colors.
const ROW: &str = "画面の横0.1、縦0.9から横0.8、縦0.9まで、直径0.02の黒の塗りの円を5個並べる。";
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
        ("山吹", &[Color::Yellow, Color::Orange][..]),
        ("レモン色 檸檬", &[Color::Yellow][..]),
        (
            "クリーム色 生成り 象牙色 アイボリー",
            &[Color::White, Color::Yellow][..],
        ),
        ("飴色 琥珀 蜂蜜色 真鍮", &[Color::Orange, Color::Yellow][..]),
        (
            "葡萄色 ぶどう色 小豆色 薔薇色 バラ色 ピンク",
            &[Color::Red, Color::Purple][..],
        ),
        ("藤色 菫 すみれ色 ラベンダー色", &[Color::Purple][..]),
        ("臙脂", &[Color::Red][..]),
        ("若草 萌黄", &[Color::Green, Color::Yellow][..]),
        ("エメラルド", &[Color::Green][..]),
        ("ターコイズ", &[Color::Blue, Color::Green][..]),
        ("水色 空色 瑠璃", &[Color::Blue][..]),
        ("墨色", &[Color::Black, Color::Gray][..]),
        (
            "オレンジ 栗色 杏色 蜜柑色 狐色 apricots",
            &[Color::Orange][..],
        ),
        ("朽葉色 枯れ色 枯葉色", &[Color::Orange, Color::Yellow][..]),
        ("芥子色 mustard", &[Color::Yellow, Color::Orange][..]),
        ("卵色", &[Color::Yellow, Color::White][..]),
        ("若葉色 mint", &[Color::Green][..]),
        ("浅葱", &[Color::Blue, Color::Green][..]),
        ("鮭色 salmon", &[Color::Red, Color::Orange][..]),
        ("peach", &[Color::Orange, Color::Red][..]),
        (
            "赤銅 柿色 煉瓦色 錆 珊瑚色",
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
        (
            "鬱金色 うこん色 きなこ色 きな粉色",
            &[Color::Yellow, Color::Orange][..],
        ),
        ("菖蒲色", &[Color::Purple][..]),
        ("小麦色 蜜色", &[Color::Orange, Color::Yellow][..]),
        ("鶯色 うぐいす色", &[Color::Green, Color::Yellow][..]),
        ("刈安色", &[Color::Yellow][..]),
        ("弁柄 代赭 岱赭", &[Color::Red, Color::Orange][..]),
        ("葡萄鼠", &[Color::Purple, Color::Gray][..]),
        ("胡粉", &[Color::White][..]),
        ("縹 瓶覗 納戸色", &[Color::Blue][..]),
        (
            "砂色 亜麻色 肌色",
            &[Color::White, Color::Yellow, Color::Orange][..],
        ),
        ("骨色", &[Color::White, Color::Yellow][..]),
        (
            "薄荷色 松葉色 若竹色 常磐色 常盤色 ひすい色",
            &[Color::Green][..],
        ),
        (
            "桜色 鴇色 朱鷺色 撫子色 牡丹色 蘇芳",
            &[Color::Red, Color::Purple][..],
        ),
        ("褐色 きつね色 土色 鳶色", &[Color::Orange][..]),
        ("煤色", &[Color::Black, Color::Gray][..]),
        ("桔梗色", &[Color::Purple, Color::Blue][..]),
        ("鉛色", &[Color::Gray][..]),
        ("ブルー ネイビー コバルト", &[Color::Blue][..]),
        ("グリーン", &[Color::Green][..]),
        ("レッド", &[Color::Red][..]),
        ("イエロー", &[Color::Yellow][..]),
        ("グレー グレイ", &[Color::Gray][..]),
        ("ブラウン", &[Color::Orange][..]),
        ("ブラック", &[Color::Black][..]),
        ("ホワイト", &[Color::White][..]),
        ("パープル", &[Color::Purple][..]),
        ("セピア", &[Color::Orange, Color::Gray][..]),
        ("カーキ", &[Color::Yellow, Color::Green, Color::Orange][..]),
        ("マゼンタ", &[Color::Red, Color::Purple][..]),
        ("シアン", &[Color::Blue, Color::Green][..]),
        ("インディゴ", &[Color::Blue, Color::Purple][..]),
        ("rose fuchsia pinks", &[Color::Red, Color::Purple][..]),
        ("slate", &[Color::Gray, Color::Blue][..]),
        ("moss sage celadon greens", &[Color::Green][..]),
        ("pearl", &[Color::White, Color::Gray][..]),
        ("umber browns", &[Color::Orange][..]),
        ("saffron", &[Color::Yellow, Color::Orange][..]),
        ("ruby carmine reds", &[Color::Red][..]),
        ("sapphire azure cerulean blues", &[Color::Blue][..]),
        ("sepia", &[Color::Orange, Color::Gray][..]),
        ("khaki", &[Color::Yellow, Color::Green, Color::Orange][..]),
        ("cyan aquamarine", &[Color::Blue, Color::Green][..]),
        ("sienna", &[Color::Orange, Color::Red][..]),
        ("chartreuse", &[Color::Yellow, Color::Green][..]),
        ("russet", &[Color::Red, Color::Orange][..]),
        ("tawny", &[Color::Orange, Color::Yellow][..]),
        ("taupe", &[Color::Gray, Color::Orange][..]),
        ("ecru", &[Color::White, Color::Yellow][..]),
        ("periwinkle", &[Color::Blue, Color::Purple][..]),
        ("verdigris", &[Color::Green, Color::Blue][..]),
        ("yellows", &[Color::Yellow][..]),
        ("purples", &[Color::Purple][..]),
        ("grays greys", &[Color::Gray][..]),
        ("whites", &[Color::White][..]),
        ("blacks", &[Color::Black][..]),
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
    // The forms with 色, a prefix and の花 after 山吹色 are still read.
    for text in "水浅葱 浅葱色 山吹色 山吹色の花 菫色 琥珀色 若草色 檸檬色 錆色 スカイブルー"
        .split_whitespace()
    {
        assert_eq!(color_terms(text).len(), 1, "{text}");
    }
    assert!(
        color_terms("山吹の花 菫の花 ブルーベリー グリーンピース グレープ ホワイトハウス")
            .is_empty()
    );
    assert!(color_terms("creamy crusty rustic snow sand ink jet steel").is_empty());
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

#[test]
fn held_boundaries_and_part_note() {
    let rect = |width: &str, height: &str, ink: &str| {
        format!("画面の横0.5、縦0.5の位置に、幅{width}、高さ{height}の{ink}の四角を1個置く。")
    };
    let base = rect("0.5", "0.5", "青の塗り");
    let faded = |height: &str| {
        format!(
            "画面の横0.5、縦0.5の位置に、右から左へ薄れさせて、幅1、高さ{height}の赤の塗りの四角を1個置く。"
        )
    };
    let short_white = "画面の横0.49、縦0.5から横0.51、縦0.5まで、白の線を1本引く。";
    for (prefix, mark, expected) in [
        ("", rect("0.2", "0.5", "白の塗り"), Some(Held::Ground)),
        ("", rect("0.199", "0.5", "白の塗り"), None),
        ("", rect("0.21", "0.5", "白の刷き"), Some(Held::Ground)),
        ("", rect("1", "0.5", "黒の薄い塗り"), Some(Held::Veil)),
        ("", rect("1", "0.499", "黒の薄い塗り"), None),
        // In the ground's color, a sheer face too small for a veil is ground.
        (
            base.as_str(),
            rect("0.4", "0.5", "白の薄い塗り"),
            Some(Held::Veil),
        ),
        (
            &base,
            rect("0.399", "0.5", "白の薄い塗り"),
            Some(Held::Ground),
        ),
        (&base, rect("0.045", "0.04", "黒の塗り"), Some(Held::Point)),
        (&base, rect("0.046", "0.04", "黒の塗り"), None),
        (&base, rect("0.04", "0.04", "赤の塗り"), None),
        (&base, rect("0.04", "0.04", "黒の空の"), None),
        (
            &base,
            "画面の横0.49、縦0.5から横0.51、縦0.5まで、黒の線を1本引く。".into(),
            None,
        ),
        // A veil of any color: faint, watercolor or textured.
        (&base, rect("0.4", "0.5", "赤の薄い塗り"), Some(Held::Veil)),
        (&base, rect("0.399", "0.5", "赤の薄い塗り"), None),
        (&base, rect("0.4", "0.5", "赤の薄い刷き"), Some(Held::Veil)),
        ("", rect("1", "0.5", "赤の水彩の塗り"), Some(Held::Veil)),
        ("", rect("1", "0.499", "赤の水彩の塗り"), None),
        ("", rect("1", "0.5", "赤のガッシュの塗り"), None),
        // A fade within a face needs half the canvas, whatever lies under.
        ("", faded("0.5"), Some(Held::Veil)),
        (&base, faded("0.499"), None),
        // A line in the ground's color, of any size, on anything.
        ("", short_white.into(), Some(Held::Ground)),
        (&base, short_white.into(), Some(Held::Ground)),
    ] {
        let source = format!("画面比1:1。\n背景を白で埋める。\n{prefix}\n{mark}\n{ROW}");
        let ctx = written(&source);
        let layer = usize::from(!prefix.is_empty());
        assert_eq!(ctx.score.instructions.len(), layer + 2, "{mark}");
        assert_eq!(ctx.held.get(&layer).copied(), expected, "{mark}");
        for (at, lang) in [Ja, inku_ddl::ResolvedInstructionLanguage::En]
            .into_iter()
            .enumerate()
        {
            let message = ctx.message("", lang);
            assert_eq!(
                message.matches(PART_NOTE[at]).count(),
                usize::from(expected.is_some()),
                "{mark}"
            );
            assert_eq!(
                message.lines().any(|line| line.ends_with("| part")),
                expected.is_some(),
                "{mark}"
            );
        }
    }
}

#[test]
fn ground_colored_strokes_edges_and_sheer_or_narrow_faces_are_held() {
    let base = "画面の横0.5、縦0.5の位置に、幅0.6、高さ0.6の青の塗りの四角を1個置く。";
    let at = |x: &str, width: &str, height: &str, ink: &str| {
        format!("画面の横{x}、縦0.5の位置に、幅{width}、高さ{height}の{ink}の四角を1個置く。")
    };
    for (prefix, mark, held) in [
        (
            base,
            "画面の横0.3、縦0.5から横0.7、縦0.5まで、白の線を1本引く。".to_owned(),
            true,
        ),
        (base, at("0.5", "0.2", "0.2", "白の空の"), true),
        // On bare ground, a face of any size that reaches the edge.
        ("", at("0.96", "0.1", "0.1", "白の塗り"), true),
        ("", at("0.7", "0.1", "0.1", "白の塗り"), false),
        // On another color, sheer or no wider than 0.03 of the canvas.
        (base, at("0.5", "0.1", "0.1", "白の薄い塗り"), true),
        (base, at("0.5", "0.1", "0.1", "白の水彩の塗り"), true),
        (base, at("0.5", "0.4", "0.03", "白の塗り"), true),
        (base, at("0.5", "0.4", "0.031", "白の塗り"), false),
        // A square of a grid or the heart of a flower may still change.
        (base, at("0.5", "0.1", "0.1", "白の塗り"), false),
        (base, at("0.5", "0.2", "0.2", "白の塗り"), false),
        // Neither bare ground away from the edge nor another color.
        ("", at("0.5", "0.1", "0.1", "白の薄い塗り"), false),
        (base, at("0.5", "0.4", "0.03", "黒の塗り"), false),
    ] {
        let ctx = written(&format!(
            "画面比1:1。\n背景を白で埋める。\n{prefix}\n{mark}\n{ROW}"
        ));
        let layer = usize::from(!prefix.is_empty());
        assert_eq!(ctx.score.instructions.len(), layer + 2, "{mark}");
        assert_eq!(
            ctx.held.get(&layer).copied(),
            held.then_some(Held::Ground),
            "{mark}"
        );
    }
}

#[test]
fn held_points_stop_at_four_and_exclude_fixed_and_object_colors() {
    for count in [4, 5] {
        let ctx = written(&format!(
            "画面比1:1。\n背景を白で埋める。\n画面の横0.5、縦0.5の位置に、直径0.6の青の塗りの円を1個置く。\n画面の横0.4、縦0.5から横0.6、縦0.5まで、直径0.03の黒の塗りの円を{count}個並べる。"
        ));
        assert_eq!(
            ctx.held.get(&1).copied(),
            (count == 4).then_some(Held::Point)
        );
        if count == 4 {
            for (objects, fixed) in [
                (BTreeSet::from([1]), BTreeMap::new()),
                (BTreeSet::new(), BTreeMap::from([(1, "C2".into())])),
                (BTreeSet::new(), BTreeMap::from([(1, "B15".into())])),
            ] {
                assert!(
                    held_layers(&ctx.score, &[1], &objects, &fixed, &ctx.now, ctx.units).is_empty()
                );
            }
        }
    }
}

#[test]
fn the_lower_of_two_lines_of_two_colors_on_one_path_is_held() {
    let line = |y: &str, ink: &str| {
        format!("画面の横0.2、縦{y}から横0.8、縦{y}まで、{ink}の線を1本引く。")
    };
    // From 0.2 to 0.8 in thirty steps, up and down across the path.
    let zigzag = |sway: f64| {
        let points = (0..=30)
            .map(|k| {
                let x = 0.2 + 0.02 * f64::from(k);
                let y = 0.5 + if k % 2 == 0 { -sway } else { sway };
                format!("横{x:.3}、縦{y:.3}")
            })
            .collect::<Vec<_>>()
            .join("から");
        format!("{points}まで、赤の線を1本引く。")
    };
    let row = |y: &str, count: u32, ink: &str| {
        format!("画面の横0.2、縦{y}から横0.8、縦{y}まで、長さ0.1の{ink}の線を{count}本並べる。")
    };
    let black = line("0.5", "黒");
    for (lower, upper, held) in [
        (black.clone(), line("0.509", "赤"), true),
        (black.clone(), line("0.511", "赤"), false),
        (black.clone(), line("0.5", "黒"), false),
        (
            black.clone(),
            "画面の横0.8、縦0.5から横0.2、縦0.5まで、赤の線を1本引く。".into(),
            true,
        ),
        // The length ratio: 0.86 and 0.78.
        (black.clone(), zigzag(0.006), true),
        (black.clone(), zigzag(0.008), false),
        // Rows are compared where they are laid, with as many marks.
        (row("0.5", 5, "黒"), row("0.509", 5, "赤"), true),
        (row("0.5", 5, "黒"), row("0.8", 5, "赤"), false),
        (row("0.5", 5, "黒"), row("0.5", 6, "赤"), false),
    ] {
        let ctx = written(&format!(
            "画面比1:1。\n背景を白で埋める。\n{lower}\n{upper}\n{ROW}"
        ));
        assert_eq!(
            ctx.held.get(&0).copied(),
            held.then_some(Held::Beneath),
            "{lower} / {upper}"
        );
        assert!(!ctx.held.contains_key(&1), "{lower} / {upper}");
    }
}

#[test]
fn held_parts_survive_laws_that_change_the_rest() {
    let support = "画面の横0.4、縦0.5の位置に、直径0.6の青の塗りの円を1個置く。";
    for (role, mark) in [
        (
            Held::Ground,
            "画面の横0.875、縦0.5の位置に、幅0.25、高さ0.5の白の塗りの四角を1個置く。",
        ),
        (
            Held::Veil,
            "画面の横0.4、縦0.5の位置に、直径0.56の黒の薄い塗りの円を1個置く。",
        ),
        (
            Held::Point,
            "画面の横0.4、縦0.5の位置に、直径0.03の白の塗りの円を1個置く。",
        ),
        (
            Held::Veil,
            "画面の横0.4、縦0.5の位置に、直径0.56の赤の水彩の塗りの円を1個置く。",
        ),
        (
            Held::Beneath,
            "画面の横0.1、縦0.2から横0.7、縦0.2まで、黒の線を1本引く。\n画面の横0.1、縦0.2から横0.7、縦0.2まで、緑の線を1本引く。",
        ),
    ] {
        let row = if role == Held::Beneath { 3 } else { 2 };
        let source = format!("画面比1:1。\n背景を白で埋める。\n{support}\n{mark}\n{ROW}");
        let ctx = written(&source);
        assert_eq!(ctx.held.get(&1), Some(&role));
        assert!(!ctx.colorable.contains(&1));
        assert_eq!(ctx.regrounded(Color::Red).unwrap().held, ctx.held);
        for answer in [
            json!({"main_law":"B14","laws":{"B14":{"layers":[row]},"D2":{"vivid":"yellow","layer":0}},"reason":""}),
            json!({"main_law":"C9","laws":{"C9":{"color":"yellow","area":"15-30","layer":0,"others":"neutral"}},"reason":""}),
            json!({"main_law":"B18","laws":{"B18":{"use":true}},"colors":{"layers":[{"layer":0,"color":"blue"},{"layer":row,"color":"yellow"}]},"reason":""}),
            super::verification_tests::kasane(0, None),
            json!({"main_law":"D5","laws":{"D5":{"hue":"red","layer":0}},"reason":""}),
        ] {
            let (score, _) =
                paint_colors(&answer, &ctx).unwrap_or_else(|e| panic!("{role:?} {answer}: {e:?}"));
            let marks = laws::layers(&score);
            assert_eq!(marks[&1].len(), 1);
            assert_eq!(
                score.instructions[marks[&1][0]], ctx.score.instructions[1],
                "{role:?} {answer}"
            );
        }
        let stated = law_tests::described_context(
            &source,
            Ja,
            &crate::laws::board_test_palette(false),
            "白と黒と赤",
        )
        .0;
        assert!(stated.stated.contains_key(&1));
        assert!(!stated.held.contains_key(&1));
    }
}

#[test]
fn supported_white_is_free_only_when_needed_for_the_second_hue() {
    let base = "画面比1:1。\n背景を白で埋める。\n画面の横0.4、縦0.5の位置に、直径0.6の青の塗りの円を1個置く。\n画面の横0.4、縦0.5の位置に、直径0.1の白の塗りの円を1個置く。";
    let answer = json!({"main_law":"D5","laws":{"D5":{"hue":"blue","layer":0}},"reason":""});
    for spare in [true, false] {
        let ctx = written(&if spare {
            format!("{base}\n{ROW}")
        } else {
            base.to_owned()
        });
        assert!(ctx.colorable.contains(&1));
        let (score, _) = paint_colors(&answer, &ctx).unwrap();
        assert_eq!(score.instructions[1].color == Color::White, spare);
    }
}

#[test]
fn tool_search_rejects_a_color_that_merges_with_the_support() {
    let ctx = scene("白", "青", "白", "0.4", "");
    let (answer, _) = check(&fade(), &ctx, &ctx).unwrap();
    let painting = Painting::new(&ctx, &answer, false);
    let fixed = BTreeMap::from([(0, vec![Color::Blue]), (2, vec![Color::Black])]);
    assert!(painting.seen(1, Color::Blue) >= VISIBLE);
    assert!(
        painting
            .search(&[1], &fixed, Some(&[Color::Blue]))
            .is_none()
    );
    assert!(
        painting
            .search(&[1], &fixed, Some(&[Color::White]))
            .is_some()
    );
}

#[test]
fn unnamed_rows_keep_one_distinct_ink_except_under_b19() {
    let source = format!(
        "画面比1:1。\n背景を橙で埋める。\n画面の横0.1、縦0.3から横0.9、縦0.3まで、赤と黄を交互にして、直径0.06の塗りの円を8個並べる。\n{ROW}"
    );
    for (similar, strict) in [(false, false), (true, false), (false, true)] {
        let mut palette = crate::laws::board_test_palette(false);
        for paint in palette.observations.as_mut().unwrap() {
            paint.concrete_rgb = match paint.abstract_color {
                Color::Orange => [240, 120, 30],
                Color::Red if !similar => [255, 35, 35],
                Color::Red => [239, 120, 31],
                Color::Yellow => [242, 121, 32],
                _ => continue,
            };
        }
        let ctx = law_tests::described_context(&source, Ja, &palette, "").0;
        let value = if strict {
            json!({"main_law":"B19","laws":{"B19":{"layers":[1]}},"reason":""})
        } else {
            json!({"main_law":"B14","laws":{"B14":{"layers":[1]}},"reason":""})
        };
        let (answer, _) = check(&value, &ctx, &ctx).unwrap();
        let mut painting = Painting::new(&ctx, &answer, false);
        let before = painting.colors_of(0);
        assert_eq!(before.len(), 2);
        painting.visible_fix().unwrap();
        assert_eq!(painting.colors_of(0) == before, !similar && !strict);
    }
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
        for (base, new, visible) in [("灰", "white", true), ("黄", "gray", false)] {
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
    // Keep even the lighter rim below the ink threshold on this dark ground.
    let mut palette = crate::laws::board_test_palette(false);
    let green = palette
        .observations
        .as_mut()
        .unwrap()
        .iter_mut()
        .find(|paint| paint.abstract_color == Color::Green)
        .unwrap();
    green.concrete_rgb = [26, 36, 30];
    // B14 needs a row it can fade. Black dots on this black ground are protected.
    let row = ROW.replace('黒', "青");
    let ctx=law_tests::described_context(&format!("画面比1:1。\n背景を黒で埋める。\n画面の横0.5、縦0.5の位置に、幅1.0、高さ1.0の緑の水彩の薄い塗りの四角を1個置く。\n画面の横0.5、縦0.5の位置に、直径0.1の黄の塗りの円を1個置く。\n{row}"),Ja,&palette,"緑").0;
    let wash = ctx.look(0, Color::Green).unwrap();
    assert!(wash.read && wash.lab.is_none(), "{wash:?}");
    assert!(unseen(&ctx, 1, "black"));
    let a = named_layers(json!([{"layer":1,"color":"black"}]));
    let refusal = visibility(&ctx, &a).unwrap_err();
    assert_eq!(refusal.code, "invisible_color", "{refusal:?}");
}

#[test]
fn handling_changes_recheck_even_the_present_color() {
    for ink in ["黒", "黄"] {
        let ctx = written(&format!(
            "画面比1:1。\n背景を青で埋める。\n画面の横0.5、縦0.5の位置に、直径0.8の橙の塗りの円を1個置く。\n画面の横0.4、縦0.5の位置に、直径0.1の{ink}の水彩の塗りの円を1個置く。\n画面の横0.6、縦0.5の位置に、直径0.1の黄の塗りの円を1個置く。\n{ROW}"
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
