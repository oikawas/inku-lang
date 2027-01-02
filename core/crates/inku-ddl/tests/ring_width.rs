//! A width written for a circle, an ellipse or an arc is the width of its ring
//! (I-875). An ellipse's width paired with its height stays its size.

use inku_ddl::{
    MacroExpansionLimits, NormalizedDdlDocument, ResolvedInstructionLanguage, ScoreErrorPolicy,
    ScoreLoweringContext, compile_ddl_to_score_with_resources,
};
use inku_score::{
    Color, HardResourcePolicy, Instruction, OperationalResourceBudget, ResourceBudget,
    ResourceDemand,
};

fn compile(source: &str) -> Instruction {
    compile_all(source).remove(0)
}

fn compile_all(source: &str) -> Vec<Instruction> {
    let hard = HardResourcePolicy {
        identity: "ring-width-test.v1".into(),
        budget: ResourceBudget {
            maximum: ResourceDemand {
                logical_objects: 400,
                primitive_marks: 400,
                object_templates: 64,
                maximum_per_template_primitive_marks: 240,
                maximum_resolved_count: 2000,
                template_nodes: 512,
                anchor_instances: 400,
                transform_instances: 400,
                placement_instances: 400,
                fill_instances: 400,
            },
        },
    };
    let language = if source.is_ascii() {
        ResolvedInstructionLanguage::En
    } else {
        ResolvedInstructionLanguage::Ja
    };
    let result = compile_ddl_to_score_with_resources(
        NormalizedDdlDocument::new(source, language, Vec::new()).unwrap(),
        &[],
        Some(19),
        MacroExpansionLimits {
            max_invocations: 8,
            max_depth: 8,
            max_evaluation_steps: 128,
            max_nodes_per_invocation: 32,
            max_total_nodes: 64,
        },
        ScoreLoweringContext::resolve("square", Color::White).unwrap(),
        ScoreErrorPolicy::OmitAndContinue,
        hard.clone(),
        OperationalResourceBudget(hard.budget),
    );
    result.score().expect(source).instructions.clone()
}

#[test]
fn a_width_is_the_width_of_a_ring_only_where_the_shape_is_a_stroke() {
    // (sentence, ring width)
    for (source, width) in [
        ("直径0.4の赤の油彩の、幅0.05の空の円を1個置く。", Some(0.05)),
        ("幅0.05の、直径0.4の赤の空の円を置く。", Some(0.05)),
        ("幅0.05の赤の空の円を置く。", Some(0.05)),
        ("幅0.3、高さ0.2の、幅0.05の赤の空の楕円を置く。", Some(0.05)),
        ("幅0.05の、幅0.3、高さ0.2の赤の空の楕円を置く。", Some(0.05)),
        ("弦長0.5、矢高0.1の、幅0.05の赤の弧を引く。", Some(0.05)),
        ("幅0.05の赤の弧を引く。", Some(0.05)),
        ("直径0.4の幅0.05の赤の空の円を6個並べる。", Some(0.05)),
        (
            "place one empty red circle diameter 0.4, width 0.05.",
            Some(0.05),
        ),
        (
            "place one empty red ellipse width 0.3, height 0.2, width 0.05.",
            Some(0.05),
        ),
        (
            "draw one red arc chord 0.5, sagitta 0.1, width 0.05.",
            Some(0.05),
        ),
        // Kept as they were read before.
        ("直径0.4の、幅0.05の赤の円を置く。", None),
        ("直径0.4の幅0.05の赤の塗りの円を置く。", None),
        ("直径0.4の幅0.05の赤の点描の円を置く。", None),
        ("直径0.4の幅0.05から0.1の赤の空の円を置く。", None),
        ("幅0.3の赤の空の楕円を置く。", None),
        ("幅0.3、高さ0.2の赤の空の楕円を置く。", None),
        ("幅0.05の赤の三日月の弧を置く。", None),
        ("一辺0.3の幅0.05の赤の空の四角を置く。", None),
        ("place one red circle diameter 0.4, width 0.05.", None),
    ] {
        let mark = compile(source);
        assert_eq!(mark.outline_width, width, "{source}");
        assert_eq!(mark.stroke_width, None, "{source}");
    }
    // The width beside the height stays the ellipse's size.
    let ellipse = compile("幅0.3、高さ0.2の、幅0.05の赤の空の楕円を置く。");
    assert_eq!(ellipse.size.map(|size| (size.x, size.y)), Some((0.3, 0.2)));
}

#[test]
fn in_a_set_the_width_stays_with_its_own_ring() {
    for source in [
        "直径0.4の、幅0.05の赤の空の円と直径0.1の青の塗りの円の組を3個並べる。",
        "直径0.4の、幅0.05の赤の空の円と直径0.1の青の塗りの円を交互に6個並べる。",
    ] {
        let widths: Vec<_> = compile_all(source)
            .iter()
            .map(|mark| mark.outline_width)
            .collect();
        assert_eq!(widths, [Some(0.05), None], "{source}");
    }
}

#[test]
fn a_line_and_a_ring_keep_their_widths_in_a_set_and_in_a_sequence() {
    // (sentence, (line width, ring width) for each mark)
    type Widths = (Option<[f64; 2]>, Option<f64>);
    const LINE: Widths = (Some([0.03, 0.03]), None);
    const RING: Widths = (None, Some(0.04));
    const DISC: Widths = (None, None);
    let cases: [(&str, &[Widths]); 7] = [
        (
            "幅0.03の赤の線と直径0.1の青の円の組を3個並べる。",
            &[LINE, DISC],
        ),
        (
            "直径0.1の青の円と幅0.03の赤の線の組を8個散らす。",
            &[DISC, LINE],
        ),
        (
            "幅0.03の赤の線と直径0.1の青の円を交互に6個並べる。",
            &[LINE, DISC],
        ),
        (
            "長さ0.2の、幅0.03の黒の線と直径0.2の、幅0.04の赤の空の円の順に繰り返して、8個並べる。",
            &[LINE, RING],
        ),
        (
            "直径0.2の幅0.04の赤の空の円、直径0.1の青の塗りの円、長さ0.2の幅0.03の黒の線の順に繰り返して、9個並べる。",
            &[RING, DISC, LINE],
        ),
        (
            "幅0.03の赤の線・直径0.2の幅0.04の青の空の円・直径0.1の黒の円の順に繰り返して、9個並べる。",
            &[LINE, RING, DISC],
        ),
        (
            "幅0.02から0.05の赤の線と直径0.1の青の円の組を3個並べる。",
            &[(Some([0.02, 0.05]), None), DISC],
        ),
    ];
    for (source, expected) in cases {
        let widths: Vec<Widths> = compile_all(source)
            .iter()
            .map(|mark| (mark.stroke_width, mark.outline_width))
            .collect();
        assert_eq!(widths, expected, "{source}");
    }
}

#[test]
fn english_sizes_before_their_heads_keep_the_widths_in_a_set() {
    // The order the requests teach: the dimensions, then the head.
    for (source, expected) in [
        (
            "In the range horizontal 0.1 to 0.9, vertical 0.1 to 0.9, place a diameter 0.02 black point and a diameter 0.1, width 0.04 empty white circle.",
            [(None, None), (None, Some(0.04))],
        ),
        (
            "In the range horizontal 0.1 to 0.9, vertical 0.1 to 0.9, place a diameter 0.02 black point and a length 0.2, width 0.03 black line.",
            [(None, None), (Some([0.03, 0.03]), None)],
        ),
        (
            "scatter 8 groups of a length 0.2, width 0.03 red line and a diameter 0.2, width 0.04 empty blue circle.",
            [(Some([0.03, 0.03]), None), (None, Some(0.04))],
        ),
    ] {
        let widths: Vec<_> = compile_all(source)
            .iter()
            .map(|mark| (mark.stroke_width, mark.outline_width))
            .collect();
        assert_eq!(widths, expected, "{source}");
    }
}
