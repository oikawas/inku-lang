//! The color stage (`choose_colors`), after the laws stage (2026-10-20).
//!
//! Once the laws have placed a work's layers, a reader chooses laws of color
//! for the work and the values each takes, from eighteen: the eleven color
//! laws the laws stage gave up (B11, B13, B14, B16 to B20, C7 to C9) and seven
//! more (D1 to D7). The core applies them to a copy of the Score and prints the
//! layers they change again: a color word, colors in turn or shifting, a fade,
//! a handling, a numeric size, and the copies a kasane lays under a layer.
//!
//! The computation is the color stage prototype's (color-stage2-20261019) with
//! the author's decisions of 2026-10-19 and 2026-10-20. The tool decides the
//! colors the description states and never changes them (F0). Hue relations
//! go by the places the actual paints take on Itten's wheel (F1). A law that
//! already holds in the picture is not offered as the main law (F2). Where the
//! tool chooses colors, it takes the combination that recolors the main layer
//! first, and among those the one of the highest harmony (F3). The ground
//! stays as it is (V1), so C8 takes no ground and C9 only fills a layer that is
//! large as it is. The lightness laws (B19, D7) and whether a layer is seen are
//! checked with the drawn difference from the ground, which the core estimates from
//! the renderer's SVG ([`crate::appearance`]); the prototype checked B19 and D7
//! with the table's lightness. A plugin sentence prints no color, so its layer
//! keeps its own.

use std::collections::{BTreeMap, BTreeSet};

use inku_ddl::work_plan::{
    ComposedRange, NumericPlace, NumericWriting, WorkPlan, WorkPlanPlugin, WorkPlanSlot,
    print_work_plan_with_numbers,
};
use inku_ddl::{FadeDirection, ResolvedInstructionLanguage};
use inku_score::math::DetFloat;
use inku_score::{Color, Fade, Instruction, Primitive, Score, SurfaceIntensity, Weight};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::appearance::{self, Drawing, Look, Painter, Seeds, Shares, lab_of};
use crate::core_boundary::ResolvedPaletteDto;
use crate::laws::{
    self, COLORS, Chosen, ComposedPlan, LawsPrint, Refusal, ScoreLimits, Units, VISIBLE, conform,
    count_of, layer_number, refusal,
};
use crate::prompts::{LlmPrompt, LlmStage, PromptError, PromptLimits};

/// The color request edition: v3 also checks visibility on the layer below.
pub const COLORS_PROMPT_ID: &str = "inku.colors-prompt.v3";

/// The editions before it, which a run saved while it asked the colors may
/// still hold and asks again with (`with_colors_feedback`).
pub const PREVIOUS_COLORS_PROMPT_IDS: [&str; 2] =
    ["inku.colors-prompt.v2", "inku.colors-prompt.v1"];

/// The color laws, in the order the request lists them.
pub const COLOR_LAWS: [&str; 18] = [
    "B11", "B13", "B14", "B16", "B17", "B18", "B19", "B20", "C7", "C8", "C9", "D1", "D2", "D3",
    "D4", "D5", "D6", "D7",
];

/// The laws whose layer colors the answer's `colors` gives.
const SOURCE_LAWS: [&str; 4] = ["B17", "B18", "B19", "B20"];
/// The laws whose layer colors the tool decides.
const TOOL_LAWS: [&str; 3] = ["D1", "D5", "D7"];

/// B19: the main layer's drawn difference from the ground at least this.
const B19_MAIN: f64 = 0.35;
/// A drawn color of at least this chroma reads as chromatic.
const CHROMATIC: f64 = 15.0;
/// D1, D2: a vivid color's table chroma at least this.
const VIVID_CHROMA: f64 = 25.0;
/// D2: another colored layer's chroma at most this share of the vivid one.
const MUTED_SHARE: f64 = 0.5;
/// B15: a distant layer the colors change stands at least this far from the
/// ground in drawn lightness (and less far than the main layer).
const AERIAL_FAR: f64 = 0.2;
/// B13, B14: a gradation runs through at least this many marks.
const GRADED_MARKS: u64 = 3;
/// D6: a scattered layer of at least this many marks, each at most this wide.
const MIX_COUNT: u64 = 6;
const MIX_SIZE: f64 = 0.08;
/// D7: neighbouring levels at least this apart, one level within this.
const LEVEL_GAP: f64 = 0.25;
const LEVEL_SPREAD: f64 = 0.10;
/// D3: a partner drawn under this chroma is gray.
const GRAY_PARTNER: f64 = 10.0;
/// B17: a color covering at least this share of the picture counts.
const SHARE_COUNTED: f64 = 0.01;
/// F3: a layer with less ink than this share of the canvas is left out.
const MIN_INK: f64 = 0.0005;
/// The hue relations on the wheel (degrees).
const APART_FAR: f64 = 90.0;
const ANALOGOUS_ARC: f64 = 120.0;
const COMPLEMENT: f64 = 150.0;
const CHORD_TOLERANCE: f64 = 30.0;
const WARM_FROM: f64 = 345.0;
const WARM_TO: f64 = 165.0;
const SAME_PLACE: f64 = 0.5;
/// A paint of OKLCH chroma under this has no place on the wheel.
const ACHROMATIC: f64 = 0.035;
/// C7: the offsets of a kasane's lower colors, in canvas fractions.
const KASANE_SMALL: f64 = 0.008;
const KASANE_MEDIUM: f64 = 0.016;
/// When half the lower color shows, it reads as a second mark.
const KASANE_LIMIT: f64 = 0.5;
const KASANE_LIGHTNESS_GAP: f64 = 0.09;
const KASANE_SMALL_AREA: f64 = 0.03;
const KASANE_MIN_OUTLINE: f64 = 0.005;
/// C9: the ranges of the canvas its layer may take, with the least of each. A
/// layer is offered the ranges its area reaches as it is.
const C9_AREAS: [(&str, f64); 2] = [("15-30", 0.15), ("30-50", 0.30)];
/// C9: the other layers' lightness from the ground under which they turn
/// neutral.
const C9_NEUTRAL: f64 = 0.25;
/// The tool tries every combination of the colors of the layers it decides up
/// to this many, and decides them one by one past it.
const SEARCH_LIMIT: usize = 20_000;

/// Itten's wheel in the catalog's six chromatic names.
const WHEEL: [Color; 6] = [
    Color::Yellow,
    Color::Orange,
    Color::Red,
    Color::Purple,
    Color::Blue,
    Color::Green,
];
const NEUTRAL: [Color; 3] = [Color::White, Color::Gray, Color::Black];
/// The layers kept for what they do (`held_layers`): the share of the canvas
/// an area in the ground's color goes on with the ground from, the share a
/// veil over the whole page covers, how much of the layer under it a veil
/// covers, and the size and number of the small points.
const HELD_GROUND: f64 = 0.10;
const HELD_PAGE: f64 = 0.50;
const HELD_COVER: f64 = 0.80;
const HELD_POINT: f64 = 0.045;
const HELD_POINTS: u32 = 4;
/// The short side, as a share of the canvas, up to which a face in the
/// ground's color on another color is a narrow one.
const HELD_NARROW: f64 = 0.03;
/// The share of the canvas from which a layer and its neighbor are broad
/// enough that C7's outer color must not make them one color.
const KASANE_BROAD: f64 = 0.10;
/// Two lines run the same path when, taken at this many points, they are
/// nowhere farther apart than this share of the short side, and their lengths
/// are within this ratio of each other.
const PATH_SAMPLES: usize = 17;
const PATH_APART: f64 = 0.01;
const PATH_LENGTHS: (f64, f64) = (0.8, 1.25);
/// B18: the light values of Goethe, by name.
const LIGHT_VALUE: [(Color, f64); 6] = [
    (Color::Yellow, 9.0),
    (Color::Orange, 8.0),
    (Color::Red, 6.0),
    (Color::Green, 6.0),
    (Color::Blue, 4.0),
    (Color::Purple, 3.0),
];
/// The area of a closed shape over its width times its height.
const AREA: [(Primitive, f64); 6] = [
    (Primitive::Circle, std::f64::consts::FRAC_PI_4),
    (Primitive::Ellipse, std::f64::consts::FRAC_PI_4),
    (Primitive::Square, 1.0),
    (Primitive::Triangle, 0.5),
    (Primitive::Polygon, 0.65),
    (Primitive::Cloudform, 0.6),
];

fn index_of(color: Color) -> usize {
    COLORS
        .iter()
        .position(|found| *found == color)
        .expect("one of the nine colors")
}

fn color_named(name: &str) -> Option<Color> {
    COLORS.iter().copied().find(|color| color.as_str() == name)
}

fn light_value(color: Color) -> Option<f64> {
    LIGHT_VALUE
        .iter()
        .find(|(found, _)| *found == color)
        .map(|(_, value)| *value)
}

fn area_factor(primitive: Primitive) -> Option<f64> {
    AREA.iter()
        .find(|(found, _)| *found == primitive)
        .map(|(_, factor)| *factor)
}

/// Python's `round(value, 1)`.
fn round1(value: f64) -> f64 {
    format!("{value:.1}").parse().unwrap_or(value)
}

/// Python's `round(value, 9)`.
fn round9(value: f64) -> f64 {
    format!("{value:.9}").parse().unwrap_or(value)
}

// --- what the laws stage hands on --------------------------------------------------------------

/// A plan as printed before the color stage: the laws' print, or the composed
/// plan as the composition printed it. One entry in each list per printed
/// layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintedPlan {
    pub plan: WorkPlan,
    pub ranges: Vec<Option<ComposedRange>>,
    pub joints: Vec<Option<String>>,
    pub numeric: Vec<Option<NumericWriting>>,
}

impl PrintedPlan {
    /// The composed plan, which prints the composed document.
    #[must_use]
    pub fn composed(composed: &ComposedPlan) -> Self {
        Self {
            plan: composed.plan.clone(),
            ranges: composed.ranges.clone(),
            joints: composed.joints.clone(),
            numeric: vec![None; composed.plan.layers.len()],
        }
    }

    /// The laws' print, which prints the laws document.
    #[must_use]
    pub fn laws(print: &LawsPrint) -> Self {
        Self {
            plan: print.plan.clone(),
            ranges: print.ranges.clone(),
            joints: print.joints.clone(),
            numeric: print.numeric.clone(),
        }
    }

    /// The document's source.
    #[must_use]
    pub fn source(
        &self,
        language: ResolvedInstructionLanguage,
        plugins: &[WorkPlanPlugin],
    ) -> String {
        let joints: Vec<Option<&str>> = self.joints.iter().map(Option::as_deref).collect();
        print_work_plan_with_numbers(
            &self.plan,
            language,
            plugins,
            &self.ranges,
            &joints,
            &self.numeric,
        )
    }

    fn first_plan_layer(&self) -> usize {
        self.plan.plugins.len()
    }
}

/// What the laws stage hands the color stage, numbered as the Score of the
/// document it printed numbers its layers: the layers whose color it decided
/// (aerial perspective `B15`, a pattern `C2`). The laws stage no longer chooses
/// a main layer (2026-10-21); `main_layer` stays so that a run kept before
/// reads, and the color stage does not read it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LawsHandoff {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_layer: Option<usize>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fixed: BTreeMap<usize, String>,
}

impl LawsHandoff {
    /// What the chosen laws hand on: each composed layer stands for every
    /// printed layer the laws printed of it (a layer opened into marks is one
    /// sentence a mark).
    #[must_use]
    pub fn of(chosen: &Chosen, first_plan_layer: usize) -> Self {
        let printed = |composed: usize| {
            chosen
                .print
                .composed
                .iter()
                .enumerate()
                .filter(move |(_, k)| first_plan_layer + **k == composed)
                .map(move |(p, _)| first_plan_layer + p)
        };
        let mut fixed = BTreeMap::new();
        for (layer, laws) in &chosen.named {
            for law in laws {
                if matches!(*law, "B15" | "C2") {
                    for p in printed(*layer) {
                        fixed.insert(p, (*law).to_owned());
                    }
                }
            }
        }
        Self {
            main_layer: None,
            fixed,
        }
    }
}

// --- the paints (F1) ---------------------------------------------------------------------------

/// The centers of the core's hue bands (OKLCH hue) and the place each takes on
/// Itten's wheel.
const BAND_CENTERS: [(f64, f64); 6] = [
    (27.5, 120.0),  // red
    (65.0, 60.0),   // orange
    (108.5, 0.0),   // yellow
    (168.5, 300.0), // green
    (240.0, 240.0), // blue
    (312.5, 180.0), // purple
];

/// The place of each chromatic name on the wheel.
fn own_place(color: Color) -> Option<f64> {
    Some(match color {
        Color::Yellow => 0.0,
        Color::Orange => 60.0,
        Color::Red => 120.0,
        Color::Purple => 180.0,
        Color::Blue => 240.0,
        Color::Green => 300.0,
        _ => return None,
    })
}

/// The twelve hues of the wheel at 30 degrees, from yellow.
const TWELVE: [[&str; 2]; 12] = [
    ["黄", "yellow"],
    ["黄橙", "yellow-orange"],
    ["橙", "orange"],
    ["赤橙", "red-orange"],
    ["赤", "red"],
    ["赤紫", "red-purple"],
    ["紫", "purple"],
    ["青紫", "blue-purple"],
    ["青", "blue"],
    ["青緑", "blue-green"],
    ["緑", "green"],
    ["黄緑", "yellow-green"],
];

/// OKLCH (L from 0 to 1, C, h in degrees) of an sRGB color.
fn oklch(rgb: [u8; 3]) -> (f64, f64, f64) {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).dpowf(2.4)
        }
    };
    let lin = rgb.map(linear);
    let l = 0.412_221_470_8 * lin[0] + 0.536_332_536_3 * lin[1] + 0.051_445_992_9 * lin[2];
    let m = 0.211_903_498_2 * lin[0] + 0.680_699_545_1 * lin[1] + 0.107_396_956_6 * lin[2];
    let s = 0.088_302_461_9 * lin[0] + 0.281_718_837_6 * lin[1] + 0.629_978_700_5 * lin[2];
    let cube = |v: f64| v.abs().dpowf(1.0 / 3.0).copysign(v);
    let (l, m, s) = (cube(l), cube(m), cube(s));
    let big_l = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    (
        big_l,
        crate::composition::hypot(a, b),
        b.datan2(a).to_degrees().rem_euclid(360.0),
    )
}

/// The place on Itten's wheel of an OKLCH hue: a hue between two band centers
/// lies between their places.
fn place_of_hue(hue: f64) -> f64 {
    let first = BAND_CENTERS[0].0;
    let h = if hue >= first { hue } else { hue + 360.0 };
    for k in 0..BAND_CENTERS.len() {
        let (start, place) = BAND_CENTERS[k];
        let end = if k + 1 < BAND_CENTERS.len() {
            BAND_CENTERS[k + 1].0
        } else {
            first + 360.0
        };
        if start <= h && h < end {
            return (place - 60.0 * (h - start) / (end - start)).rem_euclid(360.0);
        }
    }
    0.0
}

/// A paint's place on the wheel, or `None` for an achromatic paint.
fn place_of(rgb: [u8; 3]) -> Option<f64> {
    let (_, chroma, hue) = oklch(rgb);
    (chroma >= ACHROMATIC).then(|| round1(place_of_hue(hue)))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn twelve(degrees: f64) -> usize {
    ((degrees / 30.0).round_ties_even() as i64).rem_euclid(12) as usize
}

/// The angle between two places (0 to 180).
fn apart(a: f64, b: f64) -> f64 {
    ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
}

/// One of the nine colors as the run's palette draws it.
#[derive(Clone, Debug, PartialEq)]
struct Paint {
    color: Color,
    rgb: [u8; 3],
    lab: [f64; 3],
    /// CIELAB lightness, from 0 to 1.
    lightness: f64,
    chroma: f64,
    place: Option<f64>,
    /// The catalog's name of the paint, when the host sent it.
    name: Option<String>,
}

impl Paint {
    fn new(color: Color, rgb: [u8; 3], name: Option<String>) -> Self {
        let lab = lab_of(rgb);
        Self {
            color,
            rgb,
            lab,
            lightness: lab[0] / 100.0,
            chroma: crate::composition::hypot(lab[1], lab[2]),
            place: place_of(rgb),
            name,
        }
    }

    /// The color a paint is seen as when that is not its name (the prototype's
    /// `paints.seen_as`), in both languages.
    fn seen_as(&self) -> Option<[String; 2]> {
        let (light, chroma, _) = oklch(self.rgb);
        let Some(place) = self.place else {
            return (!NEUTRAL.contains(&self.color)).then(|| ["灰".to_owned(), "gray".to_owned()]);
        };
        let family = twelve(place);
        let named = |words: [&str; 2]| Some(words.map(str::to_owned));
        if NEUTRAL.contains(&self.color) {
            return named(TWELVE[family]);
        }
        let is = |names: &[usize]| names.contains(&family);
        // 0 yellow, 1 yellow-orange, 2 orange, 3 red-orange, 4 red, 5 red-purple,
        // 6 purple, 7 blue-purple, 8 blue, 11 yellow-green.
        if is(&[0, 11, 1]) && light < 0.62 && chroma < 0.135 {
            return named(["オリーブ", "olive"]);
        }
        if is(&[2, 3, 1]) && ((light < 0.62 && chroma < 0.14) || (light < 0.75 && chroma < 0.07)) {
            return named(["茶", "brown"]);
        }
        if is(&[4, 5, 6])
            && ((light >= 0.72 && self.color != Color::Purple)
                || (family == 5 && chroma >= 0.18 && light >= 0.6))
        {
            return named(["桃色", "pink"]);
        }
        if is(&[8, 7]) && light < 0.33 {
            return named(["紺", "navy"]);
        }
        let own = own_place(self.color)?;
        #[allow(clippy::cast_precision_loss)]
        let slot = family as f64 * 30.0;
        let near = [-30.0, 0.0, 30.0]
            .iter()
            .any(|d: &f64| apart((own + d).rem_euclid(360.0), slot) < 1e-9);
        if near { None } else { named(TWELVE[family]) }
    }

    /// The words for how a paint looks (the prototype's `paints.looks`).
    fn looks(&self, at: usize) -> String {
        let (light, chroma, _) = oklch(self.rgb);
        let Some(place) = self.place else {
            let words = [
                (0.93, ["白に近い", "near white"]),
                (0.75, ["明るい灰", "light gray"]),
                (0.50, ["灰", "gray"]),
                (0.30, ["暗い灰", "dark gray"]),
                (0.0, ["黒に近い", "near black"]),
            ];
            return words
                .iter()
                .find(|(bound, _)| light >= *bound)
                .map_or(String::new(), |(_, word)| word[at].to_owned());
        };
        let light_words = [
            (0.80, ["明るい", "light"]),
            (0.55, ["中ほどの明るさの", "medium-light"]),
            (0.0, ["暗い", "dark"]),
        ];
        let vivid_words = [
            (0.13, ["鮮やかな", "vivid"]),
            (0.07, ["中ほどの鮮やかさの", "moderately vivid"]),
            (0.0, ["くすんだ", "dull"]),
        ];
        let lw = light_words
            .iter()
            .find(|(bound, _)| light >= *bound)
            .map_or("", |(_, word)| word[at]);
        let vw = vivid_words
            .iter()
            .find(|(bound, _)| chroma >= *bound)
            .map_or("", |(_, word)| word[at]);
        let hue = TWELVE[twelve(place)][at];
        let words = if at == 0 {
            format!("{lw}{vw}{hue}")
        } else {
            format!("{lw} {vw} {hue}")
        };
        match self.seen_as() {
            Some(other) if at == 0 => format!("{words}（{}に見える）", other[0]),
            Some(other) => format!("{words} (seen as {})", other[1]),
            None => words,
        }
    }
}

// --- hue relations on the wheel ----------------------------------------------------------------

/// The places counted once: two paints within half a degree are one color.
fn distinct_places(places: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    for place in places {
        if out.iter().all(|found| apart(*place, *found) > SAME_PLACE) {
            out.push(*place);
        }
    }
    out
}

fn hue_contrast(places: &[f64]) -> bool {
    let found = distinct_places(places);
    found.len() >= 3
        && found
            .iter()
            .enumerate()
            .all(|(k, a)| found[k + 1..].iter().all(|b| apart(*a, *b) >= APART_FAR))
}

fn analogous(places: &[f64]) -> bool {
    let mut found: Vec<f64> = distinct_places(places)
        .into_iter()
        .map(|place| place.rem_euclid(360.0))
        .collect();
    if found.len() < 2 {
        return false;
    }
    found.sort_by(f64::total_cmp);
    let mut gaps: Vec<f64> = found.windows(2).map(|pair| pair[1] - pair[0]).collect();
    gaps.push(found[0] + 360.0 - found[found.len() - 1]);
    gaps.iter().copied().fold(f64::MIN, f64::max) >= 360.0 - ANALOGOUS_ARC
}

fn complement(a: Option<f64>, b: Option<f64>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if apart(a, b) >= COMPLEMENT)
}

/// The voices of a chord: complement 2, triad 3, tetrad 4.
fn voices(chord: &str) -> Option<usize> {
    Some(match chord {
        "complement" => 2,
        "triad" => 3,
        "tetrad" => 4,
        _ => return None,
    })
}

/// Whether the chromatic places fit a chord: as many distinct paints as its
/// voices, each voice of some rotation of evenly spaced places with a paint
/// near it, and every paint near a voice.
fn chord(kind: &str, places: &[f64]) -> bool {
    let Some(need) = voices(kind) else {
        return false;
    };
    let found = distinct_places(places);
    if found.len() < need {
        return false;
    }
    #[allow(clippy::cast_precision_loss)]
    let step = 360.0 / need as f64;
    found.iter().any(|start| {
        #[allow(clippy::cast_precision_loss)]
        let voiced: Vec<f64> = (0..need)
            .map(|k| (start + k as f64 * step).rem_euclid(360.0))
            .collect();
        voiced
            .iter()
            .all(|v| found.iter().any(|p| apart(*v, *p) <= CHORD_TOLERANCE))
            && found
                .iter()
                .all(|p| voiced.iter().any(|v| apart(*v, *p) <= CHORD_TOLERANCE))
    })
}

/// True for warm, false for cool.
fn warm(place: f64) -> bool {
    !(WARM_TO..WARM_FROM).contains(&place)
}

// --- the colors the description states (F0) -----------------------------------------------------

/// The Japanese color words, found anywhere, and the names each is drawn with.
const JA_WORDS: [(&str, &[Color]); 113] = [
    ("杏色", &[Color::Orange]),
    ("蜜柑色", &[Color::Orange]),
    ("狐色", &[Color::Orange]),
    ("朽葉色", &[Color::Orange, Color::Yellow]),
    ("枯れ色", &[Color::Orange, Color::Yellow]),
    ("枯葉色", &[Color::Orange, Color::Yellow]),
    ("芥子色", &[Color::Yellow, Color::Orange]),
    ("卵色", &[Color::Yellow, Color::White]),
    ("若葉色", &[Color::Green]),
    ("浅葱", &[Color::Blue, Color::Green]),
    ("鮭色", &[Color::Red, Color::Orange]),
    ("白", &[Color::White]),
    ("黒", &[Color::Black]),
    ("灰", &[Color::Gray]),
    ("鼠", &[Color::Gray]),
    ("赤", &[Color::Red]),
    ("紅", &[Color::Red]),
    ("朱", &[Color::Red]),
    ("緋", &[Color::Red]),
    ("茜", &[Color::Red]),
    ("くれな", &[Color::Red]),
    ("橙", &[Color::Orange]),
    ("茶", &[Color::Orange]),
    ("黄", &[Color::Yellow]),
    ("金", &[Color::Yellow, Color::Orange]),
    ("緑", &[Color::Green]),
    ("翠", &[Color::Green]),
    ("青", &[Color::Blue]),
    ("蒼", &[Color::Blue]),
    ("藍", &[Color::Blue]),
    ("紺", &[Color::Blue]),
    ("紫", &[Color::Purple]),
    ("銀", &[Color::White, Color::Gray]),
    ("桃", &[Color::Red, Color::Purple]),
    ("山吹", &[Color::Yellow, Color::Orange]),
    ("レモン色", &[Color::Yellow]),
    ("檸檬", &[Color::Yellow]),
    ("クリーム色", &[Color::White, Color::Yellow]),
    ("生成り", &[Color::White, Color::Yellow]),
    ("象牙色", &[Color::White, Color::Yellow]),
    ("アイボリー", &[Color::White, Color::Yellow]),
    ("飴色", &[Color::Orange, Color::Yellow]),
    ("琥珀", &[Color::Orange, Color::Yellow]),
    ("蜂蜜色", &[Color::Orange, Color::Yellow]),
    ("真鍮", &[Color::Orange, Color::Yellow]),
    ("葡萄色", &[Color::Red, Color::Purple]),
    ("ぶどう色", &[Color::Red, Color::Purple]),
    ("小豆色", &[Color::Red, Color::Purple]),
    ("薔薇色", &[Color::Red, Color::Purple]),
    ("バラ色", &[Color::Red, Color::Purple]),
    ("ピンク", &[Color::Red, Color::Purple]),
    ("藤色", &[Color::Purple]),
    ("菫", &[Color::Purple]),
    ("すみれ色", &[Color::Purple]),
    ("ラベンダー色", &[Color::Purple]),
    ("臙脂", &[Color::Red]),
    ("若草", &[Color::Green, Color::Yellow]),
    ("萌黄", &[Color::Green, Color::Yellow]),
    ("エメラルド", &[Color::Green]),
    ("ターコイズ", &[Color::Blue, Color::Green]),
    ("水色", &[Color::Blue]),
    ("空色", &[Color::Blue]),
    ("瑠璃", &[Color::Blue]),
    ("墨色", &[Color::Black, Color::Gray]),
    ("オレンジ", &[Color::Orange]),
    ("栗色", &[Color::Orange]),
    ("赤銅", &[Color::Red, Color::Orange]),
    ("柿色", &[Color::Red, Color::Orange]),
    ("煉瓦色", &[Color::Red, Color::Orange]),
    ("錆", &[Color::Red, Color::Orange]),
    ("珊瑚色", &[Color::Red, Color::Orange]),
    ("ベージュ", &[Color::White, Color::Yellow, Color::Orange]),
    ("鬱金色", &[Color::Yellow, Color::Orange]),
    ("うこん色", &[Color::Yellow, Color::Orange]),
    ("きなこ色", &[Color::Yellow, Color::Orange]),
    ("きな粉色", &[Color::Yellow, Color::Orange]),
    ("菖蒲色", &[Color::Purple]),
    ("小麦色", &[Color::Orange, Color::Yellow]),
    ("蜜色", &[Color::Orange, Color::Yellow]),
    ("鶯色", &[Color::Green, Color::Yellow]),
    ("うぐいす色", &[Color::Green, Color::Yellow]),
    ("刈安色", &[Color::Yellow]),
    ("弁柄", &[Color::Red, Color::Orange]),
    ("代赭", &[Color::Red, Color::Orange]),
    ("岱赭", &[Color::Red, Color::Orange]),
    ("葡萄鼠", &[Color::Purple, Color::Gray]),
    ("胡粉", &[Color::White]),
    ("縹", &[Color::Blue]),
    ("瓶覗", &[Color::Blue]),
    ("納戸色", &[Color::Blue]),
    ("砂色", &[Color::White, Color::Yellow, Color::Orange]),
    ("亜麻色", &[Color::White, Color::Yellow, Color::Orange]),
    ("肌色", &[Color::White, Color::Yellow, Color::Orange]),
    ("骨色", &[Color::White, Color::Yellow]),
    ("薄荷色", &[Color::Green]),
    ("松葉色", &[Color::Green]),
    ("若竹色", &[Color::Green]),
    ("常磐色", &[Color::Green]),
    ("常盤色", &[Color::Green]),
    ("ひすい色", &[Color::Green]),
    ("桜色", &[Color::Red, Color::Purple]),
    ("鴇色", &[Color::Red, Color::Purple]),
    ("朱鷺色", &[Color::Red, Color::Purple]),
    ("撫子色", &[Color::Red, Color::Purple]),
    ("牡丹色", &[Color::Red, Color::Purple]),
    ("蘇芳", &[Color::Red, Color::Purple]),
    ("褐色", &[Color::Orange]),
    ("きつね色", &[Color::Orange]),
    ("土色", &[Color::Orange]),
    ("鳶色", &[Color::Orange]),
    ("煤色", &[Color::Black, Color::Gray]),
    ("桔梗色", &[Color::Purple, Color::Blue]),
    ("鉛色", &[Color::Gray]),
];

/// The Japanese color words in katakana, read only where no katakana goes on
/// after them (ブルーベリー and グレープ are not colors).
const KATAKANA_WORDS: [(&str, &[Color]); 17] = [
    ("ブルー", &[Color::Blue]),
    ("ネイビー", &[Color::Blue]),
    ("コバルト", &[Color::Blue]),
    ("グリーン", &[Color::Green]),
    ("レッド", &[Color::Red]),
    ("イエロー", &[Color::Yellow]),
    ("グレー", &[Color::Gray]),
    ("グレイ", &[Color::Gray]),
    ("ブラウン", &[Color::Orange]),
    ("ブラック", &[Color::Black]),
    ("ホワイト", &[Color::White]),
    ("パープル", &[Color::Purple]),
    ("セピア", &[Color::Orange, Color::Gray]),
    ("カーキ", &[Color::Yellow, Color::Green, Color::Orange]),
    ("マゼンタ", &[Color::Red, Color::Purple]),
    ("シアン", &[Color::Blue, Color::Green]),
    ("インディゴ", &[Color::Blue, Color::Purple]),
];

/// Names that are also flowers: not a color when の花 follows.
const FLOWER_WORDS: [&str; 2] = ["山吹", "菫"];

/// The English color words, found as whole words in any case.
const EN_WORDS: [(&str, &[Color]); 93] = [
    ("mustard", &[Color::Yellow, Color::Orange]),
    ("mint", &[Color::Green]),
    ("peach", &[Color::Orange, Color::Red]),
    ("salmon", &[Color::Red, Color::Orange]),
    ("apricots", &[Color::Orange]),
    ("white", &[Color::White]),
    ("black", &[Color::Black]),
    ("gray", &[Color::Gray]),
    ("grey", &[Color::Gray]),
    ("red", &[Color::Red]),
    ("crimson", &[Color::Red]),
    ("scarlet", &[Color::Red]),
    ("orange", &[Color::Orange]),
    ("brown", &[Color::Orange]),
    ("yellow", &[Color::Yellow]),
    ("gold", &[Color::Yellow, Color::Orange]),
    ("golden", &[Color::Yellow, Color::Orange]),
    ("green", &[Color::Green]),
    ("blue", &[Color::Blue]),
    ("navy", &[Color::Blue]),
    ("purple", &[Color::Purple]),
    ("violet", &[Color::Purple]),
    ("silver", &[Color::White, Color::Gray]),
    ("pink", &[Color::Red, Color::Purple]),
    ("turquoise", &[Color::Blue, Color::Green]),
    ("teal", &[Color::Blue, Color::Green]),
    ("ivory", &[Color::White, Color::Yellow]),
    ("cream", &[Color::White, Color::Yellow]),
    ("lemon", &[Color::Yellow]),
    ("amber", &[Color::Orange, Color::Yellow]),
    ("honey", &[Color::Orange, Color::Yellow]),
    ("brass", &[Color::Orange, Color::Yellow]),
    ("bronze", &[Color::Orange, Color::Yellow]),
    ("ochre", &[Color::Orange, Color::Yellow]),
    ("copper", &[Color::Red, Color::Orange]),
    ("rust", &[Color::Red, Color::Orange]),
    ("rusty", &[Color::Red, Color::Orange]),
    ("terracotta", &[Color::Red, Color::Orange]),
    ("coral", &[Color::Red, Color::Orange]),
    ("vermilion", &[Color::Red, Color::Orange]),
    ("apricot", &[Color::Orange]),
    ("plum", &[Color::Purple]),
    ("lavender", &[Color::Purple]),
    ("lilac", &[Color::Purple]),
    ("mauve", &[Color::Purple]),
    ("magenta", &[Color::Red, Color::Purple]),
    ("indigo", &[Color::Blue, Color::Purple]),
    ("cobalt", &[Color::Blue]),
    ("ultramarine", &[Color::Blue]),
    ("emerald", &[Color::Green]),
    ("jade", &[Color::Green]),
    ("olive", &[Color::Green, Color::Yellow]),
    ("maroon", &[Color::Red]),
    ("burgundy", &[Color::Red]),
    ("charcoal", &[Color::Black, Color::Gray]),
    ("beige", &[Color::White, Color::Yellow, Color::Orange]),
    ("rose", &[Color::Red, Color::Purple]),
    ("fuchsia", &[Color::Red, Color::Purple]),
    ("pinks", &[Color::Red, Color::Purple]),
    ("slate", &[Color::Gray, Color::Blue]),
    ("moss", &[Color::Green]),
    ("sage", &[Color::Green]),
    ("celadon", &[Color::Green]),
    ("greens", &[Color::Green]),
    ("pearl", &[Color::White, Color::Gray]),
    ("umber", &[Color::Orange]),
    ("browns", &[Color::Orange]),
    ("saffron", &[Color::Yellow, Color::Orange]),
    ("ruby", &[Color::Red]),
    ("carmine", &[Color::Red]),
    ("reds", &[Color::Red]),
    ("sapphire", &[Color::Blue]),
    ("azure", &[Color::Blue]),
    ("cerulean", &[Color::Blue]),
    ("blues", &[Color::Blue]),
    ("sepia", &[Color::Orange, Color::Gray]),
    ("khaki", &[Color::Yellow, Color::Green, Color::Orange]),
    ("cyan", &[Color::Blue, Color::Green]),
    ("aquamarine", &[Color::Blue, Color::Green]),
    ("sienna", &[Color::Orange, Color::Red]),
    ("chartreuse", &[Color::Yellow, Color::Green]),
    ("russet", &[Color::Red, Color::Orange]),
    ("tawny", &[Color::Orange, Color::Yellow]),
    ("taupe", &[Color::Gray, Color::Orange]),
    ("ecru", &[Color::White, Color::Yellow]),
    ("periwinkle", &[Color::Blue, Color::Purple]),
    ("verdigris", &[Color::Green, Color::Blue]),
    ("yellows", &[Color::Yellow]),
    ("purples", &[Color::Purple]),
    ("grays", &[Color::Gray]),
    ("greys", &[Color::Gray]),
    ("whites", &[Color::White]),
    ("blacks", &[Color::Black]),
];

fn word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

/// The color words of a description in its order, each with the names it can
/// be drawn with.
fn color_terms(description: &str) -> Vec<(String, &'static [Color])> {
    let mut found: Vec<(usize, String, &'static [Color])> = Vec::new();
    for (word, names) in JA_WORDS {
        for (at, _) in description.match_indices(word) {
            if !(FLOWER_WORDS.contains(&word) && description[at + word.len()..].starts_with("の花"))
            {
                found.push((at, word.to_owned(), names));
            }
        }
    }
    for (word, names) in KATAKANA_WORDS {
        for (at, _) in description.match_indices(word) {
            let after = description[at + word.len()..].chars().next();
            if !after.is_some_and(|c| matches!(c, '\u{30a1}'..='\u{30fa}' | 'ー')) {
                found.push((at, word.to_owned(), names));
            }
        }
    }
    let lower = description.to_ascii_lowercase();
    for (word, names) in EN_WORDS {
        for (at, _) in lower.match_indices(word) {
            let before = description[..at].chars().next_back();
            let after = description[at + word.len()..].chars().next();
            if before.is_none_or(|c| !word_character(c)) && after.is_none_or(|c| !word_character(c))
            {
                found.push((at, description[at..at + word.len()].to_owned(), names));
            }
        }
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found
        .into_iter()
        .map(|(_, word, names)| (word, names))
        .collect()
}

/// Every color a layer draws: its instructions' colors and colors in turn.
fn layer_colors(score: &Score, positions: &[usize]) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for position in positions {
        let instruction = &score.instructions[*position];
        found.insert(instruction.color.as_str());
        for color in instruction
            .arrangement
            .iter()
            .flat_map(|arrangement| arrangement.color_cycle.iter())
        {
            found.insert(color.as_str());
        }
    }
    found
}

#[derive(Debug, Clone, PartialEq)]
struct LayerFade {
    row: Fade,
    within: Vec<(usize, inku_score::FadeWithin)>,
}
fn layer_fade(score: &Score, positions: &[usize]) -> LayerFade {
    let row = positions
        .iter()
        .find_map(|&i| score.instructions[i].arrangement.as_ref())
        .map_or(Fade::None, |a| a.fade);
    let within = positions
        .iter()
        .enumerate()
        .filter_map(|(k, &i)| score.instructions[i].fade_within.map(|f| (k, f)))
        .collect();
    LayerFade { row, within }
}

// An object instruction places a template. Its own ink is a placeholder.
fn template_colors(score: &Score, positions: &[usize]) -> Option<BTreeSet<&'static str>> {
    let [index] = positions else { return None };
    let template = score
        .object_templates
        .iter()
        .find(|t| t.instruction_index == *index)?;
    Some(
        template
            .body
            .instructions
            .iter()
            .map(|i| i.color.as_str())
            .collect(),
    )
}

fn compiled_colors(score: &Score, positions: &[usize]) -> BTreeSet<&'static str> {
    template_colors(score, positions).unwrap_or_else(|| layer_colors(score, positions))
}

/// The layers and the ground whose color a word of the description states: a
/// layer whose colors are all names of one word, the ground when its color is.
fn stated(description: &str, score: &Score) -> (BTreeMap<usize, String>, Option<String>) {
    let words = color_terms(description);
    let mut layers = BTreeMap::new();
    for (layer, positions) in laws::layers(score) {
        let colors = layer_colors(score, &positions);
        if colors.is_empty() {
            continue;
        }
        if let Some((word, _)) = words.iter().find(|(_, names)| {
            colors
                .iter()
                .all(|color| names.iter().any(|name| name.as_str() == *color))
        }) {
            layers.insert(layer, word.clone());
        }
    }
    let ground = words
        .iter()
        .find(|(_, names)| names.contains(&score.background))
        .map(|(word, _)| word.clone());
    (layers, ground)
}

// --- harmony (F3) ------------------------------------------------------------------------------

/// Lightness, chroma and hue (degrees) of a CIELAB color.
fn lch([l, a, b]: [f64; 3]) -> (f64, f64, f64) {
    (
        l,
        crate::composition::hypot(a, b),
        b.datan2(a).to_degrees().rem_euclid(360.0),
    )
}

fn deltas(one: [f64; 3], two: [f64; 3]) -> (f64, f64, f64, f64, f64, f64, f64, f64) {
    let (l1, c1, h1) = lch(one);
    let (l2, c2, h2) = lch(two);
    let dh = ((h2 - h1 + 180.0).rem_euclid(360.0) - 180.0).to_radians();
    let big_dh = 2.0 * (c1 * c2).sqrt() * (dh / 2.0).dsin();
    (l1, c1, h1, l2, c2, h2, big_dh, c1 - c2)
}

fn h_sy(big_l: f64, chroma: f64, hue: f64) -> f64 {
    let e_c = 0.5 + 0.5 * (-2.0 + 0.5 * chroma).dtanh();
    let h_s = -0.08
        - 0.14 * (hue + 50.0).to_radians().dsin()
        - 0.07 * (2.0 * hue + 90.0).to_radians().dsin();
    let x = (90.0 - hue) / 10.0;
    let e_y = if x < 50.0 {
        ((0.22 * big_l - 12.8) / 10.0) * (x - x.dexp()).dexp()
    } else {
        0.0
    };
    e_c * (h_s + e_y)
}

/// The harmony of two colors that touch (Ou, Chong, Luo and Minchew, US9134179B2 eq. 13-15).
fn touching_harmony(one: [f64; 3], two: [f64; 3]) -> f64 {
    let (l1, c1, h1, l2, c2, h2, big_dh, dc) = deltas(one, two);
    let d = crate::composition::hypot(big_dh, dc / 1.46);
    let h_c = 0.04 + 0.53 * (0.8 - 0.045 * d).dtanh();
    let h_lsum = 0.3 + 0.5 * (-4.0 + 0.029 * (l1 + l2)).dtanh();
    let h_dl = 0.14 + 0.15 * (-2.0 + 0.2 * (l1 - l2).abs()).dtanh();
    h_c + h_lsum + h_dl + h_sy(l1, c1, h1) + h_sy(l2, c2, h2)
}

/// The harmony of two colors apart.
fn apart_harmony(one: [f64; 3], two: [f64; 3]) -> f64 {
    let (.., big_dh, dc) = deltas(one, two);
    0.2 + 0.65 * (1.7 - 0.045 * crate::composition::hypot(big_dh, dc / 1.30)).dtanh()
}

/// A picture's harmony: the mean over the ground with each layer and over
/// each pair of layers, touching or apart.
fn harmony(
    ground: [f64; 3],
    layers: &BTreeMap<usize, [f64; 3]>,
    neighbors: &BTreeMap<usize, BTreeSet<usize>>,
) -> Option<f64> {
    let mut pairs: Vec<f64> = layers
        .values()
        .map(|lab| touching_harmony(ground, *lab))
        .collect();
    let keys: Vec<&usize> = layers.keys().collect();
    for (k, a) in keys.iter().enumerate() {
        for b in &keys[k + 1..] {
            let near = neighbors.get(a).is_some_and(|near| near.contains(b))
                || neighbors.get(b).is_some_and(|near| near.contains(a));
            pairs.push(if near {
                touching_harmony(layers[a], layers[b])
            } else {
                apart_harmony(layers[a], layers[b])
            });
        }
    }
    #[allow(clippy::cast_precision_loss)]
    (!pairs.is_empty()).then(|| pairs.iter().sum::<f64>() / pairs.len() as f64)
}

// --- the levels of D7 --------------------------------------------------------------------------

/// D7's levels of lightness: each value joins the level it is within
/// `LEVEL_SPREAD` of (of its first and its last value).
fn levels_of(values: &BTreeSet<u64>) -> Vec<Vec<f64>> {
    let mut levels: Vec<Vec<f64>> = Vec::new();
    for value in values.iter().map(|bits| f64::from_bits(*bits)) {
        match levels.last_mut() {
            Some(level)
                if value - level[level.len() - 1] <= LEVEL_SPREAD
                    && value - level[0] <= LEVEL_SPREAD =>
            {
                level.push(value);
            }
            _ => levels.push(vec![value]),
        }
    }
    levels
}

/// Lightness values, rounded to three decimals, in order (a set of their bits:
/// a non-negative float orders as its bits).
fn level_values(values: impl IntoIterator<Item = f64>) -> BTreeSet<u64> {
    values
        .into_iter()
        .map(|value| laws::round3(value).max(0.0).to_bits())
        .collect()
}

/// The rank (0 dark, 1 middle, 2 light) of the level a value lies in, when
/// the values form exactly three levels at least `LEVEL_GAP` apart.
fn three_levels(values: &BTreeSet<u64>, of: f64) -> Option<usize> {
    let levels = levels_of(values);
    if levels.len() != 3 {
        return None;
    }
    let gaps_hold = levels
        .windows(2)
        .all(|pair| pair[1][0] - pair[0][pair[0].len() - 1] >= LEVEL_GAP);
    if !gaps_hold {
        return None;
    }
    let of = laws::round3(of);
    #[allow(clippy::float_cmp)]
    levels.iter().position(|level| level.contains(&of))
}

const LEVELS: [&str; 3] = ["dark", "middle", "light"];

// --- the context -------------------------------------------------------------------------------

/// One layer as the request shows it: the laws stage's summary and how it is
/// drawn now.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct ColorLayer {
    #[serde(flatten)]
    summary: laws::LayerSummary,
    handling: &'static str,
    area: f64,
    contrast: f64,
    chroma: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unseen: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fixed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stated: Option<String>,
}

/// One of the nine colors as the request's table shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
struct ColorRow {
    name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    paint: Option<String>,
    looks: String,
    wheel: &'static str,
    place: Option<f64>,
    lightness: f64,
    chroma: i64,
    ground_diff: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    same_paint_as: Vec<&'static str>,
}

/// What a work's layers allow the color laws, read from the Score of the
/// document the laws stage printed and from how it is drawn.
#[derive(Clone, Debug)]
pub struct ColorsContext {
    score: Score,
    printed: PrintedPlan,
    units: Units,
    paints: Vec<Paint>,
    /// The layers whose color the laws stage decided, by the law.
    fixed: BTreeMap<usize, String>,
    /// The layers and ground whose color the description states, by the word.
    stated: BTreeMap<usize, String>,
    stated_ground: Option<String>,
    plugins: BTreeSet<usize>,
    /// The layers that are the rows of one board, whose colors alternate
    /// across them.
    boards: BTreeSet<usize>,
    /// The layers kept for what they do in the picture.
    held: BTreeMap<usize, Held>,
    summaries: Vec<laws::LayerSummary>,
    object_labels: BTreeMap<usize, (String, String)>,
    object_sources: BTreeMap<usize, Color>,
    /// How the Score is drawn now, and how each layer is drawn in each of the
    /// nine colors (the layers that may be recolored drawn in it, the others
    /// as they are).
    now: Drawing,
    by_color: Vec<Drawing>,
    /// How far each layer C9 would lay flat stands from the ground, by the
    /// layer and the strong color's index.
    flat: BTreeMap<(usize, usize), f64>,
    painter: Painter,
    colorable: Vec<usize>,
    shared_lines: BTreeSet<usize>,
    multi: Vec<usize>,
    /// The layers of enough marks for a gradation to run through them.
    graded: Vec<usize>,
    deterministic: Vec<usize>,
    /// Small C7 overlays on the original paper, retained across ground changes.
    small_overlays: BTreeSet<usize>,
    scatter_small: Vec<usize>,
    pairs: Vec<(usize, usize)>,
    vivid: Vec<Color>,
    already: BTreeSet<&'static str>,
    feasible: BTreeMap<&'static str, Vec<&'static str>>,
    /// The layers each hue of D1 and D5 can be put on, by the law and the hue.
    hue_layers: BTreeMap<(&'static str, &'static str), Vec<usize>>,
    /// D2's layers and the vivid colors the tool can realize on each with D2
    /// alone, on the work's own ground: what the request offers (2026-10-25:
    /// half the color answers refused in the prototype took D2 where no other
    /// layer could turn neutral and be seen, or keep the aerial order). The
    /// check still takes any of `d2_choices` and refuses with the reason.
    d2_alone: BTreeMap<usize, Vec<&'static str>>,
    /// The ground the work had, when this is the work on the ground an answer
    /// chose (2026-10-21).
    ground_from: Option<Color>,
    /// What the Score the stage leaves may hold (the laws stage's, the host's).
    limits: ScoreLimits,
}

/// How a Score is drawn, and how each layer is drawn in each of the nine
/// colors (the layers that may be recolored drawn in it, the others as they
/// are).
fn drawings(
    painter: &Painter,
    score: &Score,
    colorable: &[usize],
    object_sources: &BTreeMap<usize, Color>,
) -> Option<(Drawing, Vec<Drawing>)> {
    let mut shares = Shares::default();
    let now = painter.drawing(score, &mut shares)?;
    let positions = laws::layers(score);
    let by_color = COLORS
        .iter()
        .map(|color| {
            let mut recolored = score.clone();
            for layer in colorable {
                for position in positions.get(layer).into_iter().flatten() {
                    paint_instruction(&mut recolored.instructions[*position], *color);
                    if let Some(from) = object_sources.get(layer) {
                        paint_object_template(&mut recolored, *position, *from, *color);
                    }
                }
            }
            painter.drawing(&recolored, &mut shares)
        })
        .collect::<Option<Vec<Drawing>>>()?;
    Some((now, by_color))
}

/// Fill a mark as the printed `flat` does: a face that was not filled loses
/// its texture, and an underpainted one keeps the texture over its fill.
fn lay_flat(instruction: &mut Instruction) {
    if instruction.ring_width().is_some()
        || instruction.has_closed_path() && !instruction.is_outline_face()
    {
        return;
    }
    if !instruction.filled {
        instruction.surface = None;
        instruction.filled = true;
    }
}

pub(crate) fn paint_object_template(score: &mut Score, position: usize, from: Color, to: Color) {
    if let Some(template) = score
        .object_templates
        .iter_mut()
        .find(|template| template.instruction_index == position)
    {
        for instruction in &mut template.body.instructions {
            if instruction.color == from {
                paint_instruction(instruction, to);
            }
        }
    }
}

/// D3's pairs as the message shows them (2026-12-08, BII): a group a strong
/// layer, its neighbours after it (`21-20,22,23`), the groups joined by
/// `between`. The pairs are sorted (`touching`), so each strong layer's
/// neighbours are next to each other; the set of pairs is the check's.
fn grouped_pairs(pairs: &[(usize, usize)], between: &str) -> String {
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (strong, near) in pairs {
        match groups.last_mut() {
            Some((last, nears)) if last == strong => nears.push(*near),
            _ => groups.push((*strong, vec![*near])),
        }
    }
    groups
        .iter()
        .map(|(strong, nears)| {
            format!(
                "{strong}-{}",
                nears
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .collect::<Vec<_>>()
        .join(between)
}

/// The pairs of touching layers D3 may take: a layer and a neighbour the
/// stage may recolor.
fn touching(layers: &[usize], colorable: &[usize], now: &Drawing) -> Vec<(usize, usize)> {
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for a in layers {
        for b in colorable {
            if a != b && now.neighbors.get(a).is_some_and(|near| near.contains(b)) {
                pairs.push((*a, *b));
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

/// How many colors contexts a process keeps: one stage at a time per run, and
/// a Server runs a few at once.
const KEPT_COLORS_CONTEXTS: usize = 4;

/// How long a context stays after it was last used. A stage forgets its own
/// context when it ends (the author's decision of 2026-11-28); this drops one
/// left by a run that stopped in the middle, which on a Server holds another
/// person's description.
const KEPT_COLORS_FOR: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// The whole input a colors context was built from, owned.
struct ColorsKey {
    score: Score,
    printed: PrintedPlan,
    handoff: LawsHandoff,
    palette: ResolvedPaletteDto,
    canvas_format_id: String,
    seeds: Seeds,
    error_policy: inku_score::ScoreErrorPolicy,
    description: String,
    plugins: Vec<WorkPlanPlugin>,
    limits: ScoreLimits,
}

impl ColorsKey {
    fn of(input: &ColorsInput<'_>) -> Self {
        Self {
            score: input.score.clone(),
            printed: input.printed.clone(),
            handoff: input.handoff.clone(),
            palette: input.palette.clone(),
            canvas_format_id: input.canvas_format_id.to_owned(),
            seeds: input.seeds,
            error_policy: input.error_policy,
            description: input.description.to_owned(),
            plugins: input.plugins.to_vec(),
            limits: input.limits,
        }
    }

    fn is(&self, input: &ColorsInput<'_>) -> bool {
        self.seeds == input.seeds
            && self.limits == input.limits
            && self.error_policy == input.error_policy
            && self.canvas_format_id == input.canvas_format_id
            && self.description == input.description
            && self.plugins == input.plugins
            && self.palette == *input.palette
            && self.handoff == *input.handoff
            && self.printed == *input.printed
            && self.score == *input.score
    }
}

type KeptColorsContexts =
    std::sync::Mutex<Vec<(ColorsKey, Option<ColorsContext>, std::time::Instant)>>;

fn colors_contexts() -> &'static KeptColorsContexts {
    static KEPT: std::sync::OnceLock<KeptColorsContexts> = std::sync::OnceLock::new();
    KEPT.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// What the color stage reads to build its context.
#[derive(Clone, Copy, Debug)]
pub struct ColorsInput<'a> {
    /// The Score of the document the laws stage left, as the run compiles it.
    pub score: &'a Score,
    pub printed: &'a PrintedPlan,
    pub handoff: &'a LawsHandoff,
    pub palette: &'a ResolvedPaletteDto,
    pub canvas_format_id: &'a str,
    pub seeds: Seeds,
    pub error_policy: inku_score::ScoreErrorPolicy,
    pub description: &'a str,
    pub plugins: &'a [WorkPlanPlugin],
    /// What the Score the stage leaves may hold: the run's, as the laws stage
    /// takes them (`ScoreLimits::of`).
    pub limits: ScoreLimits,
}

impl ColorsContext {
    #[cfg(test)]
    pub(crate) fn object_trial_changes_drawn_color(&self, layer: usize, color: Color) -> bool {
        self.colorable.contains(&layer)
            && self.now.looks.get(&layer).and_then(|look| look.lab)
                != self.by_color[index_of(color)]
                    .looks
                    .get(&layer)
                    .and_then(|look| look.lab)
    }

    /// The context of the document the laws stage left. `None` when its
    /// Score does not have one layer per printed sentence, the palette does
    /// not observe the nine colors, or the renderer does not draw it.
    ///
    /// A context is the same for the same input, and the request, the reply
    /// and each asking again of one colors stage build it from the same
    /// input; the last few are kept in the process so that the ten drawings
    /// are made once a stage (I-732, 2026-11-07).
    #[must_use]
    pub fn new(input: ColorsInput<'_>) -> Option<Self> {
        let cache = colors_contexts();
        {
            let mut kept = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let now = std::time::Instant::now();
            kept.retain(|(_, _, used)| now.duration_since(*used) < KEPT_COLORS_FOR);
            if let Some((_, context, used)) = kept.iter_mut().find(|(key, _, _)| key.is(&input)) {
                *used = now;
                return context.clone();
            }
        }
        let context = Self::build(input);
        let mut kept = cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.len() >= KEPT_COLORS_CONTEXTS {
            kept.remove(0);
        }
        kept.push((
            ColorsKey::of(&input),
            context.clone(),
            std::time::Instant::now(),
        ));
        context
    }

    /// Forget the contexts a colors stage built, when the stage ends: the
    /// kept ones of its printed plan and handoff. Forgetting changes no
    /// answer; a later stage of the same input builds its context again.
    pub(crate) fn forget(printed: &PrintedPlan, handoff: &LawsHandoff) {
        colors_contexts()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|(key, _, _)| !(key.printed == *printed && key.handoff == *handoff));
    }

    #[cfg(test)]
    pub(crate) fn build_for_test(input: ColorsInput<'_>) -> Option<Self> {
        Self::build(input)
    }

    #[cfg(test)]
    pub(crate) fn kept_for_test(input: ColorsInput<'_>) -> bool {
        colors_contexts()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .any(|(key, _, _)| key.is(&input))
    }

    fn build(input: ColorsInput<'_>) -> Option<Self> {
        let units = Units::of(input.canvas_format_id)?;
        let observations = input.palette.observations?;
        let names = input.palette.paints.as_ref();
        let paints = COLORS
            .iter()
            .map(|color| {
                let (k, observed) = observations
                    .iter()
                    .enumerate()
                    .find(|(_, observed)| observed.abstract_color == *color)?;
                let name = names.and_then(|names| names.get(k).cloned().flatten());
                Some(Paint::new(*color, observed.concrete_rgb, name))
            })
            .collect::<Option<Vec<Paint>>>()?;
        let rgb: Vec<(Color, [u8; 3])> = paints
            .iter()
            .map(|paint| (paint.color, paint.rgb))
            .collect();
        let painter = Painter::new(
            &rgb,
            input.canvas_format_id,
            input.seeds,
            input.error_policy,
        )?;
        let score = input.score.clone();
        let summaries = laws::summaries(&score, units);
        let printed = input.printed.clone();
        let first = printed.first_plan_layer();
        let count = printed.plan.layers.len();
        let expected: Vec<usize> = (0..first + count).collect();
        let found: Vec<usize> = summaries.iter().map(|summary| summary.layer).collect();
        if found != expected
            || printed.ranges.len() != count
            || printed.joints.len() != count
            || printed.numeric.len() != count
        {
            return None;
        }
        let plugins: BTreeSet<usize> = summaries
            .iter()
            .filter(|summary| summary.arranged == Some("plugin"))
            .map(|summary| summary.layer)
            .collect();
        let object_colorable: BTreeSet<usize> = score
            .object_templates
            .iter()
            .filter_map(|template| {
                let (layer, _) =
                    laws::layer_of(score.instructions.get(template.instruction_index)?)?;
                let shape = &printed.plan.layers.get(layer.checked_sub(first)?)?.shape;
                let plugin = input.plugins.iter().find(|plugin| plugin.name == *shape)?;
                plugin
                    .appearance_slots
                    .contains(&WorkPlanSlot::Color)
                    .then_some(layer)
            })
            .collect();
        let objects: BTreeSet<usize> = score
            .object_templates
            .iter()
            .filter_map(|template| {
                laws::layer_of(score.instructions.get(template.instruction_index)?)
                    .map(|(layer, _)| layer)
            })
            .collect();
        let object_labels: BTreeMap<usize, (String, String)> = objects
            .iter()
            .filter_map(|layer| {
                let shape = &printed.plan.layers.get(layer.checked_sub(first)?)?.shape;
                let plugin = input.plugins.iter().find(|plugin| plugin.name == *shape)?;
                Some((*layer, (plugin.name_ja.clone(), plugin.name_en.clone())))
            })
            .collect();
        let object_sources: BTreeMap<usize, Color> = object_colorable
            .iter()
            .filter_map(|layer| {
                let plan = printed.plan.layers.get(layer.checked_sub(first)?)?;
                let source = plan.attributes.get(&WorkPlanSlot::Color).or_else(|| {
                    input
                        .plugins
                        .iter()
                        .find(|plugin| plugin.name == plan.shape)?
                        .primary_color
                        .as_ref()
                })?;
                Some((*layer, color_named(source)?))
            })
            .collect();
        let (stated, stated_ground) = stated(input.description, &score);
        let fixed: BTreeMap<usize, String> = input
            .handoff
            .fixed
            .iter()
            .filter(|(layer, _)| found.contains(layer))
            .map(|(layer, law)| (*layer, law.clone()))
            .collect();
        let boards = board_rows(&score);
        // The layers whose color the laws stage decided may be recolored as
        // long as its laws still hold (the author's answer, 2026-10-20).
        let colorable: Vec<usize> = found
            .iter()
            .copied()
            .filter(|layer| {
                !stated.contains_key(layer)
                    && !plugins.contains(layer)
                    && !boards.contains(layer)
                    && (!objects.contains(layer) || object_colorable.contains(layer))
            })
            .collect();
        let (mut now, mut by_color) = drawings(&painter, &score, &colorable, &object_sources)?;
        see_boards(&boards, &score, &paints, &mut now, &mut by_color);
        let held = held_layers(&score, &colorable, &objects, &fixed, &now, units);
        let colorable: Vec<usize> = colorable
            .into_iter()
            .filter(|layer| !held.contains_key(layer))
            .collect();
        let by = |layer: usize| summaries.iter().find(|summary| summary.layer == layer);
        let movable = |layer: &usize| {
            by(*layer).is_some_and(|summary| !matches!(summary.arranged, Some("plugin" | "fill")))
        };
        let multi: Vec<usize> = colorable
            .iter()
            .copied()
            .filter(|layer| movable(layer) && by(*layer).is_some_and(|summary| summary.count >= 2))
            .collect();
        let graded: Vec<usize> = multi
            .iter()
            .copied()
            .filter(|layer| by(*layer).is_some_and(|summary| summary.count >= GRADED_MARKS))
            .collect();
        let deterministic: Vec<usize> = colorable
            .iter()
            .copied()
            .filter(|layer| {
                movable(layer)
                    && by(*layer).is_some_and(|summary| summary.arranged != Some("scatter"))
            })
            .collect();
        let scatter_small: Vec<usize> = colorable
            .iter()
            .copied()
            .filter(|layer| {
                by(*layer).is_some_and(|summary| {
                    summary.arranged == Some("scatter")
                        && summary.count >= MIX_COUNT
                        && laws::py_max(summary.mark_size[0], summary.mark_size[1]) <= MIX_SIZE
                })
            })
            .collect();
        let pairs = touching(&found, &colorable, &now);
        let mut ranked: Vec<&Paint> = paints.iter().collect();
        ranked.sort_by_key(|paint| -laws::round_int(paint.chroma));
        let vivid: Vec<Color> = ranked.iter().take(3).map(|paint| paint.color).collect();
        let mut context = Self {
            score,
            printed,
            units,
            paints,
            fixed,
            stated,
            stated_ground,
            plugins,
            boards,
            held,
            summaries,
            object_labels,
            object_sources,
            now,
            by_color,
            flat: BTreeMap::new(),
            painter,
            colorable,
            shared_lines: BTreeSet::new(),
            multi,
            graded,
            deterministic,
            small_overlays: BTreeSet::new(),
            scatter_small,
            pairs,
            vivid,
            already: BTreeSet::new(),
            feasible: BTreeMap::new(),
            hue_layers: BTreeMap::new(),
            d2_alone: BTreeMap::new(),
            ground_from: None,
            limits: input.limits,
        };
        context.small_overlays = context.find_small_overlays();
        context.flat = context.find_flat();
        context.already = context.find_already();
        (context.feasible, context.hue_layers) = context.find_feasible();
        context.d2_alone = context.find_d2_alone();
        Some(context)
    }

    /// The work on another ground (2026-10-21): the Score drawn again on it,
    /// and the laws that hold and the values the tool can realize read again
    /// there. `None` when the renderer does not draw it.
    fn regrounded(&self, ground: Color) -> Option<Self> {
        // Every field is named so that the ones drawn or found again below are
        // not cloned first only to be replaced.
        let mut score = self.score.clone();
        score.background = ground;
        let (mut now, mut by_color) =
            drawings(&self.painter, &score, &self.colorable, &self.object_sources)?;
        see_boards(&self.boards, &score, &self.paints, &mut now, &mut by_color);
        let mut context = Self {
            score,
            printed: self.printed.clone(),
            units: self.units,
            paints: self.paints.clone(),
            fixed: self.fixed.clone(),
            stated: self.stated.clone(),
            stated_ground: self.stated_ground.clone(),
            plugins: self.plugins.clone(),
            boards: self.boards.clone(),
            held: self.held.clone(),
            summaries: self.summaries.clone(),
            object_labels: self.object_labels.clone(),
            object_sources: self.object_sources.clone(),
            now,
            by_color,
            // The choices are only told on the work's own ground.
            flat: BTreeMap::new(),
            painter: self.painter.clone(),
            colorable: self.colorable.clone(),
            shared_lines: self.shared_lines.clone(),
            multi: self.multi.clone(),
            graded: self.graded.clone(),
            deterministic: self.deterministic.clone(),
            small_overlays: self.small_overlays.clone(),
            scatter_small: self.scatter_small.clone(),
            pairs: Vec::new(),
            vivid: self.vivid.clone(),
            already: BTreeSet::new(),
            feasible: BTreeMap::new(),
            hue_layers: BTreeMap::new(),
            d2_alone: self.d2_alone.clone(),
            ground_from: None,
            limits: self.limits,
        };
        let layers: Vec<usize> = context.layers().collect();
        context.pairs = touching(&layers, &context.colorable, &context.now);
        context.ground_from = Some(self.ground());
        context.already = context.find_already();
        (context.feasible, context.hue_layers) = context.find_feasible();
        Some(context)
    }

    /// Whether an answer may choose the ground: the description does not
    /// state it.
    fn ground_free(&self) -> bool {
        self.stated_ground.is_none()
    }

    fn first_plan_layer(&self) -> usize {
        self.printed.first_plan_layer()
    }

    fn paint(&self, color: Color) -> &Paint {
        &self.paints[index_of(color)]
    }

    fn ground(&self) -> Color {
        self.score.background
    }

    fn summary(&self, layer: usize) -> Option<&laws::LayerSummary> {
        self.summaries.iter().find(|summary| summary.layer == layer)
    }

    fn layers(&self) -> impl Iterator<Item = usize> + '_ {
        self.summaries.iter().map(|summary| summary.layer)
    }

    fn movable(&self, layer: usize) -> bool {
        self.summary(layer)
            .is_some_and(|summary| !matches!(summary.arranged, Some("plugin" | "fill")))
    }

    /// How a layer looks drawn in a color (a layer the stage may not recolor
    /// as it is).
    fn look(&self, layer: usize, color: Color) -> Option<&Look> {
        self.by_color[index_of(color)].looks.get(&layer)
    }

    /// The drawn lightness difference of a layer in a color from the ground.
    /// A layer the estimate cannot read is taken as seen.
    fn seen(&self, layer: usize, color: Color) -> f64 {
        match self.look(layer, color) {
            Some(look) if look.read => look.contrast,
            _ => 1.0,
        }
    }

    /// The table lightness difference of a color from the ground.
    fn table_difference(&self, color: Color) -> f64 {
        (self.paint(color).lightness - self.paint(self.ground()).lightness).abs()
    }

    /// The place a drawn color takes on the wheel: its paint's, when the
    /// drawing reads as chromatic.
    fn drawn_place(&self, look: Option<&Look>, color: Color) -> Option<f64> {
        let look = look?;
        (look.lab.is_some() && look.chroma >= CHROMATIC)
            .then(|| self.paint(color).place)
            .flatten()
    }

    fn ground_place(&self) -> Option<f64> {
        let ground = self.paint(self.ground());
        (ground.chroma >= CHROMATIC)
            .then_some(ground.place)
            .flatten()
    }

    /// The paint nearest a drawn color.
    fn nearest(&self, lab: [f64; 3]) -> Color {
        let distance = |paint: &Paint| (0..3).map(|k| (paint.lab[k] - lab[k]).powi(2)).sum::<f64>();
        let mut best = &self.paints[0];
        for paint in &self.paints[1..] {
            if distance(paint) < distance(best) {
                best = paint;
            }
        }
        best.color
    }

    /// The share of the picture each paint covers now: each layer's ink at the
    /// paint nearest its drawn color, the ground the rest.
    fn picture_shares(&self) -> BTreeMap<&'static str, f64> {
        let mut shares: BTreeMap<&'static str, f64> = BTreeMap::new();
        let mut ink = 0.0;
        for look in self.now.looks.values() {
            if let Some(lab) = look.lab {
                *shares.entry(self.nearest(lab).as_str()).or_insert(0.0) += look.ink;
                ink += look.ink;
            }
        }
        *shares.entry(self.ground().as_str()).or_insert(0.0) += (1.0 - ink).max(0.0);
        shares
    }

    fn first_color(&self, layer: usize) -> Option<Color> {
        let positions = laws::layers(&self.score).remove(&layer)?;
        Some(self.score.instructions[*positions.first()?].color)
    }

    // --- the laws that already hold (F2) --------------------------------------------------------

    /// The laws that already hold in the picture as it is drawn: a law holds
    /// when some value it may take holds, read as the prototype's measure read
    /// the input pictures (here from the estimate). A law that marks each mark
    /// holds only when the Score already carries its mark.
    fn find_already(&self) -> BTreeSet<&'static str> {
        COLOR_LAWS
            .iter()
            .copied()
            .filter(|law| self.holds(law))
            .collect()
    }

    #[allow(clippy::too_many_lines)]
    fn holds(&self, law: &str) -> bool {
        let positions = laws::layers(&self.score);
        let instructions = |layer: &usize| {
            positions
                .get(layer)
                .into_iter()
                .flatten()
                .map(|position| &self.score.instructions[*position])
        };
        // The prototype read these over every layer the laws stage left open,
        // the stated ones included; the layers whose color the laws stage
        // decided are open too, since the colors may change them.
        let open: Vec<usize> = self.layers().collect();
        let marked = |test: &dyn Fn(&Instruction) -> bool| {
            open.iter().any(|layer| instructions(layer).any(test))
        };
        let drawn: BTreeMap<usize, (&Look, [f64; 3])> = self
            .now
            .looks
            .iter()
            .filter_map(|(layer, look)| Some((*layer, (look, look.lab?))))
            .collect();
        let places: BTreeMap<usize, Option<f64>> = drawn
            .iter()
            .map(|(layer, (look, _))| {
                (
                    *layer,
                    self.first_color(*layer)
                        .and_then(|color| self.drawn_place(Some(look), color)),
                )
            })
            .collect();
        let mut chromatic: Vec<f64> = places.values().flatten().copied().collect();
        if let Some(place) = self.ground_place() {
            chromatic.push(place);
        }
        let colorable_drawn: Vec<usize> = open
            .iter()
            .copied()
            .filter(|layer| {
                drawn.contains_key(layer) && (law != "D4" || !self.shared_lines.contains(layer))
            })
            .collect();
        match law {
            "B11" | "B16" | "D6" => marked(&|instruction| {
                instruction.arrangement.as_ref().is_some_and(|arrangement| {
                    arrangement
                        .color_cycle
                        .iter()
                        .map(|color| color.as_str())
                        .collect::<BTreeSet<_>>()
                        .len()
                        >= 2
                })
            }),
            "B13" => marked(&|instruction| {
                instruction
                    .arrangement
                    .as_ref()
                    .is_some_and(|arrangement| arrangement.fade == Fade::Directional)
            }),
            "B14" => marked(&|instruction| {
                instruction
                    .arrangement
                    .as_ref()
                    .is_some_and(|arrangement| arrangement.fade == Fade::Outward)
            }),
            "C7" => false,
            // B19, D2 and B20 hold when some layer can be the one they name
            // (the laws stage no longer chooses a main layer, 2026-10-21).
            "B19" => {
                let looks = &self.now.looks;
                looks.values().any(|look| look.contrast >= B19_MAIN)
                    && looks.iter().all(|(&layer, look)| {
                        look.contrast >= VISIBLE
                            || (self.boards.contains(&layer)
                                && self
                                    .look(layer, self.ground())
                                    .is_some_and(|row| row.contrast >= VISIBLE))
                    })
            }
            "B17" => {
                let counted = self
                    .picture_shares()
                    .into_iter()
                    .filter(|(_, share)| *share >= SHARE_COUNTED)
                    .count();
                counted > 0 && counted <= 3
            }
            "B18" => {
                let chromatic: Vec<(f64, f64)> = drawn
                    .iter()
                    .filter_map(|(_, (look, lab))| {
                        let value = light_value(self.nearest(*lab))?;
                        (look.chroma >= CHROMATIC).then_some((value, look.ink))
                    })
                    .collect();
                // Each pair of a lighter and a darker color: the lighter covers less.
                let mut pairs = 0;
                let mut holds = true;
                for a in &chromatic {
                    for b in chromatic.iter().filter(|b| a.0 > b.0) {
                        pairs += 1;
                        holds &= a.1 < b.1;
                    }
                }
                chromatic.len() >= 2 && pairs > 0 && holds
            }
            "C9" => {
                let shares = self.picture_shares();
                self.vivid.iter().any(|color| {
                    let share = shares.get(color.as_str()).copied().unwrap_or(0.0);
                    (0.15..=0.30).contains(&share) || (0.30..=0.50).contains(&share)
                })
            }
            "D2" => drawn.iter().any(|(main, (look, _))| {
                let mine = look.chroma;
                let others: Vec<f64> = drawn
                    .iter()
                    .filter(|(layer, _)| *layer != main)
                    .map(|(_, (look, _))| look.chroma)
                    .collect();
                !others.is_empty()
                    && others.iter().all(|other| mine >= 2.0 * other)
                    && mine >= CHROMATIC
            }),
            "D4" => colorable_drawn.iter().enumerate().any(|(k, a)| {
                colorable_drawn[k + 1..].iter().any(|b| {
                    let (look_a, lab_a) = drawn[a];
                    let (look_b, lab_b) = drawn[b];
                    let hues: Vec<f64> = [(look_a, lab_a), (look_b, lab_b)]
                        .iter()
                        .filter(|(look, _)| look.chroma >= CHROMATIC)
                        .map(|(_, lab)| lch(*lab).2)
                        .collect();
                    let spread = if hues.len() == 2 {
                        apart(hues[0], hues[1])
                    } else {
                        0.0
                    };
                    spread <= 30.0 && (look_a.contrast - look_b.contrast).abs() >= 0.1
                })
            }),
            "D7" => {
                let mut values: Vec<f64> = vec![self.paint(self.ground()).lightness];
                values.extend(drawn.values().map(|(_, lab)| lab[0] / 100.0));
                values.sort_by(f64::total_cmp);
                let mut levels: Vec<Vec<f64>> = Vec::new();
                for value in values {
                    match levels.last_mut() {
                        Some(level) if value - level[0] <= LEVEL_SPREAD => level.push(value),
                        _ => levels.push(vec![value]),
                    }
                }
                levels.len() == 3
                    && levels
                        .windows(2)
                        .all(|pair| pair[1][0] - pair[0][pair[0].len() - 1] >= LEVEL_GAP)
            }
            "D1" => hue_contrast(&chromatic),
            "D5" => analogous(&chromatic),
            "C8" => ["complement", "triad", "tetrad"]
                .iter()
                .any(|kind| chord(kind, &chromatic)),
            "D3" => colorable_drawn.iter().any(|a| {
                colorable_drawn.iter().any(|b| {
                    a != b
                        && self
                            .now
                            .neighbors
                            .get(a)
                            .is_some_and(|near| near.contains(b))
                        && ((places.get(a).copied().flatten().is_some()
                            && drawn[b].0.chroma < GRAY_PARTNER)
                            || complement(
                                places.get(a).copied().flatten(),
                                places.get(b).copied().flatten(),
                            ))
                })
            }),
            "B20" => {
                // The base is a chromatic ground, else any layer's color.
                let bases: Vec<f64> = match self.ground_place() {
                    Some(place) => vec![place],
                    None => places.values().flatten().copied().collect(),
                };
                colorable_drawn.iter().any(|layer| {
                    places
                        .get(layer)
                        .copied()
                        .flatten()
                        .is_some_and(|accent| bases.iter().any(|base| warm(accent) != warm(*base)))
                })
            }
            _ => false,
        }
    }

    // --- the values the tool can realize ------------------------------------------------------

    /// The hues D1 and D5 can take, on some layer, and the layers each can
    /// take it on, and the levels D7 can, each tried as the only law.
    #[allow(clippy::type_complexity)]
    fn find_feasible(
        &self,
    ) -> (
        BTreeMap<&'static str, Vec<&'static str>>,
        BTreeMap<(&'static str, &'static str), Vec<usize>>,
    ) {
        let mut found = BTreeMap::new();
        let mut on = BTreeMap::new();
        if self.colorable.is_empty() {
            return (found, on);
        }
        let layers = self.nameable();
        let beginning = Beginning::of(self);
        for law in ["D1", "D5"] {
            let mut hues = Vec::new();
            for hue in WHEEL.iter().map(|hue| hue.as_str()) {
                let fit: Vec<usize> = layers
                    .iter()
                    .copied()
                    .filter(|layer| {
                        self.trial(law, json!({"hue": hue, "layer": layer}), &beginning)
                    })
                    .collect();
                if !fit.is_empty() {
                    hues.push(hue);
                    on.insert((law, hue), fit);
                }
            }
            found.insert(law, hues);
        }
        let levels: Vec<&'static str> = ["light", "middle", "dark"]
            .into_iter()
            .filter(|level| self.trial("D7", json!({"level": level}), &beginning))
            .collect();
        found.insert("D7", levels);
        (found, on)
    }

    /// D2's layers and vivid colors the tool realizes with D2 alone.
    fn find_d2_alone(&self) -> BTreeMap<usize, Vec<&'static str>> {
        if self.colorable.is_empty() {
            return BTreeMap::new();
        }
        let beginning = Beginning::of(self);
        self.d2_choices()
            .into_iter()
            .filter_map(|(layer, colors)| {
                let realized: Vec<&'static str> = colors
                    .into_iter()
                    .filter(|vivid| {
                        self.trial("D2", json!({"vivid": vivid, "layer": layer}), &beginning)
                    })
                    .collect();
                (!realized.is_empty()).then_some((layer, realized))
            })
            .collect()
    }

    /// The layers B19, B20, D1, D2 and D5 may name as the layer they work on:
    /// every layer but a plugged-in shape, the stated ones included (they keep
    /// their color).
    fn nameable(&self) -> Vec<usize> {
        self.layers()
            .filter(|layer| !self.plugins.contains(layer))
            .collect()
    }

    fn trial(&self, law: &'static str, value: Value, beginning: &Beginning) -> bool {
        let answer = Answer {
            main_law: law.to_owned(),
            laws: BTreeMap::from([(law, value)]),
            colors: None,
        };
        Painting::new_from(self, &answer, true, beginning)
            .run()
            .is_ok()
    }
}

/// The area of the marks at these positions in short-edge units squared, as
/// the prototype counted it: a closed shape its width by its height by its
/// shape's factor, a line a hundredth of its length, a point a little.
fn marks_area(score: &Score, positions: &[usize], units: laws::Units) -> f64 {
    positions
        .iter()
        .map(|position| {
            let instruction = &score.instructions[*position];
            let (hx, hy) = laws::extent(instruction, units);
            if let Some(stroke) = laws::stroke_metrics(instruction, units) {
                return f64::from(count_of(instruction)) * stroke.area();
            }
            if let Some(ring) = laws::ring_area(instruction) {
                return f64::from(count_of(instruction)) * ring;
            }
            let one = match area_factor(instruction.primitive) {
                Some(factor) => factor * (2.0 * hx) * (2.0 * hy),
                None if laws::is_line(instruction.primitive) => {
                    laws::py_max(2.0 * hx, 2.0 * hy) * 0.01
                }
                None => 0.0001,
            };
            f64::from(count_of(instruction)) * one
        })
        .sum()
}

/// What a layer the stage keeps does in the picture: it goes on with the
/// ground, mixes the color of what it lies over, gives a line of another color
/// its edge from under it, or marks a layer with a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Ground,
    Veil,
    Beneath,
    Point,
}

/// The layers kept for what they do in the picture, whose colors no law
/// changes, all of one color: in the ground's color, a line or an outline, a
/// broad area laid on the ground or one that reaches the edge of the paper
/// there, and a sheer or narrow face on another color; a see-through veil over
/// another color, the lower of two lines of two colors on one path, and a few
/// small neutral points (an eye, a glint) on another layer.
fn held_layers(
    score: &Score,
    colorable: &[usize],
    objects: &BTreeSet<usize>,
    fixed: &BTreeMap<usize, String>,
    now: &Drawing,
    units: laws::Units,
) -> BTreeMap<usize, Held> {
    let layers = laws::layers(score);
    let one_color = |layer: usize| -> Option<Color> {
        let colors = layer_colors(score, layers.get(&layer)?);
        let mut colors = colors.iter();
        let color = color_named(colors.next()?)?;
        colors.next().is_none().then_some(color)
    };
    let lines = |layer: usize| {
        layers.get(&layer).is_some_and(|positions| {
            positions.iter().all(|&p| {
                let mark = &score.instructions[p];
                laws::is_line(mark.primitive) && !mark.is_outline_face()
                    || mark.ring_width().is_some()
            })
        })
    };
    let sheer = |positions: &[usize]| {
        let marks = || positions.iter().map(|&p| &score.instructions[p]);
        marks().all(|mark| mark.surface_intensity == SurfaceIntensity::Faint)
            || marks().all(|mark| mark.weight == Weight::Watercolor)
    };
    let mut held = BTreeMap::new();
    for &layer in colorable {
        if objects.contains(&layer) || fixed.contains_key(&layer) {
            continue;
        }
        let (Some(color), Some(positions)) = (one_color(layer), layers.get(&layer)) else {
            continue;
        };
        let marks = || positions.iter().map(|&p| &score.instructions[p]);
        let under = now.resting.get(&layer).copied();
        if !marks().all(|mark| {
            mark.is_outline_face()
                || (mark.filled || mark.surface.is_some()) && !laws::is_line(mark.primitive)
        }) {
            if lines(layer) && color == score.background && under.is_none() {
                held.insert(layer, Held::Ground);
            }
            continue;
        }
        let area = marks_area(score, positions, units);
        if color == score.background && under.is_none() && area >= HELD_GROUND {
            held.insert(layer, Held::Ground);
            continue;
        }
        let under = under.filter(|under| one_color(*under) != Some(color));
        let page = area >= HELD_PAGE;
        let covers = under
            .and_then(|under| layers.get(&under))
            .is_some_and(|below| area >= HELD_COVER * marks_area(score, below, units));
        // The color under shows through a thin mark and through watercolor;
        // a fade inside one broad face lets it through too.
        let sheer = sheer(positions);
        if sheer && (page || covers) || page && marks().all(|mark| mark.fade_within.is_some()) {
            held.insert(layer, Held::Veil);
            continue;
        }
        if under.is_none() || !NEUTRAL.contains(&color) || !marks().all(|mark| mark.filled) {
            continue;
        }
        let largest = marks()
            .map(|mark| {
                let (x, y) = laws::extent(mark, units);
                laws::py_max(2.0 * x, 2.0 * y)
            })
            .fold(0.0, f64::max);
        let count: u32 = marks().map(count_of).sum();
        if count <= HELD_POINTS && largest <= HELD_POINT {
            held.insert(layer, Held::Point);
        }
    }
    // Whatever else is in the ground's color and goes on with the ground: a
    // line or an outline on anything, a face on bare ground that reaches the
    // edge of the paper, and a sheer or narrow face on another color.
    for &layer in colorable {
        if objects.contains(&layer) || fixed.contains_key(&layer) {
            continue;
        }
        let (Some(color), Some(positions)) = (one_color(layer), layers.get(&layer)) else {
            continue;
        };
        if color != score.background {
            continue;
        }
        let marks = || positions.iter().map(|&p| &score.instructions[p]);
        let stroke = lines(layer) || marks().all(|mark| !mark.filled && mark.surface.is_none());
        let narrow = marks().all(|mark| {
            let (x, y) = laws::extent(mark, units);
            2.0 * laws::py_min(x, y) <= HELD_NARROW
        });
        let face = match now.resting.get(&layer) {
            Some(under) => one_color(*under) != Some(color) && (sheer(positions) || narrow),
            None => now.at_edge.contains(&layer),
        };
        if stroke || face {
            held.entry(layer).or_insert(Held::Ground);
        }
    }
    // Of two lines of two colors on one path, the one drawn first only shows
    // at the edge of the other; the upper one is seen and may change.
    for &layer in colorable {
        if objects.contains(&layer) || fixed.contains_key(&layer) || !lines(layer) {
            continue;
        }
        let Some(color) = one_color(layer) else {
            continue;
        };
        let covered = layers.keys().any(|&upper| {
            upper > layer
                && lines(upper)
                && one_color(upper).is_some_and(|other| other != color)
                && same_path(score, &layers[&layer], &layers[&upper], units)
        });
        if covered {
            held.entry(layer).or_insert(Held::Beneath);
        }
    }
    held
}

/// Whether two layers of lines run the same paths, mark by mark, with as many
/// marks laid out the same way: each mark's stroke, and where its copies are
/// laid, are within `PATH_APART`. Either may be written from the other end.
fn same_path(score: &Score, lower: &[usize], upper: &[usize], units: laws::Units) -> bool {
    let shape = |mark: &Instruction| {
        mark.arrangement
            .clone()
            .filter(|_| count_of(mark) > 1)
            .map(|mut arrangement| {
                arrangement.color_cycle = Vec::new();
                arrangement.resolved = None;
                arrangement
            })
    };
    let near = |p: &[f64; 2], q: &[f64; 2]| (p[0] - q[0]).dhypot(p[1] - q[1]) <= PATH_APART;
    let alike = |a: &[[f64; 2]], b: &[[f64; 2]]| {
        a.iter().zip(b).all(|(p, q)| near(p, q))
            || a.iter().zip(b.iter().rev()).all(|(p, q)| near(p, q))
    };
    lower.len() == upper.len()
        && lower.iter().zip(upper).all(|(&a, &b)| {
            let (a, b) = (&score.instructions[a], &score.instructions[b]);
            if count_of(a) != count_of(b) || shape(a) != shape(b) {
                return false;
            }
            let (Some((a, a_at)), Some((b, b_at))) = (line_path(a, units), line_path(b, units))
            else {
                return false;
            };
            let ratio = (length(&a) + 1e-9) / (length(&b) + 1e-9);
            (PATH_LENGTHS.0..=PATH_LENGTHS.1).contains(&ratio)
                && alike(&resample(&a), &resample(&b))
                && alike(&a_at, &b_at)
        })
}

type Points = Vec<[f64; 2]>;

/// A line mark's stroke as it is turned, and where its copies are laid, in
/// short-side units: a single mark's stroke lies where it is written, and the
/// stroke of several is taken about its middle. A scatter throws each layer's
/// copies its own way, so it has no path to share.
fn line_path(mark: &Instruction, units: laws::Units) -> Option<(Points, Points)> {
    let (from, to) = (mark.from_?, mark.to?);
    if laws::is_scatter(mark) {
        return None;
    }
    let middle = [
        (from.x + to.x) / 2.0 * units.x,
        (from.y + to.y) / 2.0 * units.y,
    ];
    let (origin, places) = if count_of(mark) > 1 {
        let centers = laws::mark_centers(mark, units)?;
        let places = centers
            .into_iter()
            .map(|c| [c[0] * units.x, c[1] * units.y])
            .collect();
        (middle, places)
    } else {
        ([0.0, 0.0], vec![[0.0, 0.0]])
    };
    let (sin, cos) = mark.rotation.unwrap_or(0.0).to_radians().dsin_cos();
    let ends = [from, to];
    let stroke = mark
        .path
        .as_deref()
        .unwrap_or(&ends)
        .iter()
        .map(|p| {
            let (x, y) = (p.x * units.x - middle[0], p.y * units.y - middle[1]);
            [
                middle[0] + x * cos - y * sin - origin[0],
                middle[1] + x * sin + y * cos - origin[1],
            ]
        })
        .collect();
    Some((stroke, places))
}

fn length(path: &[[f64; 2]]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).dhypot(w[1][1] - w[0][1]))
        .sum()
}

/// A path taken again at points evenly spaced along it.
fn resample(path: &[[f64; 2]]) -> Points {
    let total = length(path);
    let (mut segment, mut passed) = (0, 0.0);
    (0..PATH_SAMPLES)
        .map(|k| {
            let target = total * k as f64 / (PATH_SAMPLES - 1) as f64;
            let step = |i: usize| (path[i + 1][0] - path[i][0]).dhypot(path[i + 1][1] - path[i][1]);
            while segment + 2 < path.len() && passed + step(segment) < target {
                passed += step(segment);
                segment += 1;
            }
            let (a, b) = (path[segment], path[(segment + 1).min(path.len() - 1)]);
            let along = if path.len() < 2 || step(segment) == 0.0 {
                0.0
            } else {
                (target - passed) / step(segment)
            };
            [a[0] + (b[0] - a[0]) * along, a[1] + (b[1] - a[1]) * along]
        })
        .collect()
}

/// An instruction drawn in one color: its colors in turn are dropped.
fn paint_instruction(instruction: &mut Instruction, color: Color) {
    instruction.color = color;
    if let Some(arrangement) = instruction.arrangement.as_mut() {
        arrangement.color_cycle = Vec::new();
    }
}

// --- the request -------------------------------------------------------------------------------

/// What the request says of one law, in Japanese and English.
struct LawText {
    name: [&'static str; 2],
    family: [&'static str; 2],
    law: [&'static str; 2],
    choose: [&'static str; 2],
    /// None when the law's values take the shape another law's example shows,
    /// which its `choose` names (2026-12-09 BIII 2-2).
    example: Option<[&'static str; 2]>,
}

const RHYTHM: [&str; 2] = ["律動", "rhythm"];
const GRADATION: [&str; 2] = ["階調", "gradation"];
const SCHEME: [&str; 2] = ["配色", "color scheme"];
const CARD: [&str; 2] = ["カード", "card"];

const fn both(text: &'static str) -> [&'static str; 2] {
    [text, text]
}

/// A color law's name and family (ja, en), which the hosts' names table
/// shows (`composition_names`).
pub(crate) fn color_law_words(law: &str) -> Option<([&'static str; 2], [&'static str; 2])> {
    LAW_TEXTS
        .iter()
        .find(|(name, _)| *name == law)
        .map(|(_, text)| (text.name, text.family))
}

/// The color laws as the request lists them: the laws stage prototype's texts
/// for the eleven moved laws and the color stage prototype's for D1 to D7,
/// with what the ground kept as it is (V1) and the drawn lightness change.
const LAW_TEXTS: [(&str, LawText); 18] = [
    (
        "B11",
        LawText {
            name: ["交替", "Alternation"],
            family: RHYTHM,
            law: [
                "二つの色を ABAB と交互に巡らせる。",
                "Two colors take the marks in turn, ABAB.",
            ],
            choose: [
                "列か格子の層と、違う2色。",
                "A row or grid layer, and two different colors.",
            ],
            example: Some(both(
                r#"{"targets":[{"layer":1,"colors":["white","orange"]}]}"#,
            )),
        },
    ),
    (
        "B13",
        LawText {
            name: ["一方向の推移", "Gradation in one direction"],
            family: GRADATION,
            law: [
                "列の物の濃さを、一方の端から他方へ順に下げる。痕が3つ以上の列に使い、格子・1個の層・一つずつに開いた層には使えない。",
                "The marks of a row lose density in order from one end to the other. A row of three marks or more takes it; a grid, a single mark and a layer opened into marks cannot.",
            ],
            choose: [
                "列の層ごとに、薄れる向き。",
                "For each row layer, the direction it fades.",
            ],
            example: Some(both(
                r#"{"targets":[{"layer":1,"direction":"bottom_to_top"}]}"#,
            )),
        },
    ),
    (
        "B14",
        LawText {
            name: ["中心からの推移", "Gradation from the center"],
            family: GRADATION,
            law: [
                "散らした物か列の物を、中心から外へ薄れさせる。",
                "Scattered marks or the marks of a row fade from the center outward.",
            ],
            choose: [
                "痕が3つ以上の、散らす層か列の層。",
                "A scattered layer or a row layer of three marks or more.",
            ],
            example: Some(both(r#"{"layers":[2]}"#)),
        },
    ),
    (
        "B16",
        LawText {
            name: ["色の推移", "Color shift"],
            family: GRADATION,
            law: [
                "列か格子の物の色を、端から端へ段々に移り変わらせる。",
                "The marks of a row or a grid shift step by step in color from end to end.",
            ],
            choose: [
                "B11 と同じ形で、列か格子の層ごとに 2〜4 色（道具が明るさの順に並べる）。",
                "As for B11, for each row or grid layer, two to four colors (the tool puts them in order of lightness).",
            ],
            example: None,
        },
    ),
    (
        "B17",
        LawText {
            name: ["主調・従調・強調", "Dominant, subordinate and accent"],
            family: SCHEME,
            law: [
                "地を主調、主調でない層を従調、面積のいちばん小さい層を強調の色にし、地を含めて3色までにする。",
                "The ground is the dominant color, the layers not in it the subordinate one, and the layer of the smallest area takes the accent color; three colors at most, the ground included.",
            ],
            choose: [
                "強調の色 accent（層の色は colors に書く。地を選べる時は、主調の色を ground に選べる）。",
                "The accent color (accent; the layers' colors go in colors; when the ground may be chosen, the dominant color may be chosen for it in ground).",
            ],
            example: Some(both(r#"{"accent":"orange"}"#)),
        },
    ),
    (
        "B18",
        LawText {
            name: ["量の対比", "Contrast of extension"],
            family: SCHEME,
            law: [
                "今の層の面積（mark_size の幅×高さ×count）に合うように色を選ぶ。光の値（黄 9・橙 8・赤 6・緑 6・青 4・紫 3）の高い色を面積の小さい層に、低い色を面積の大きい層に当てる。白・黒・灰は数えない。道具は大きさを変えず、光の値がいちばん高い色の層の面積の平均が、いちばん低い色の層の平均以下かを確かめる。",
                "Choose colors that fit the layers' areas as they are (mark_size's width × height × count): colors of higher light values (yellow 9, orange 8, red 6, green 6, blue 4, purple 3) on the layers of smaller area, those of lower values on the layers of larger area. White, black and gray do not count. The tool changes no size; it checks that the layers in the color of the highest light value are on average no larger than those in the color of the lowest.",
            ],
            choose: [
                "use に true（色は colors に書く。色の付いた閉じた形か弧の層が2つ以上要る）。",
                "use: true (the colors go in colors; it needs two or more colored layers of closed shapes or arcs).",
            ],
            example: Some(both(r#"{"use":true}"#)),
        },
    ),
    (
        "B19",
        LawText {
            name: ["明暗の対比", "Light-dark contrast"],
            family: SCHEME,
            law: [
                "選んだ層を地と明るさで大きく離し（描いた差 0.35 以上）、ほかの層も地と 0.15 以上離す。",
                "The chosen layers stand far from the ground in lightness (a drawn difference of 0.35 or more), and every other layer 0.15 or more.",
            ],
            choose: [
                "地から大きく離す層 layers（一つ以上。層の色は colors に書く）。",
                "The layers to stand far from the ground (layers: one or more; each layer's color goes in colors).",
            ],
            example: None,
        },
    ),
    (
        "B20",
        LawText {
            name: ["寒暖の対比", "Warm-cool contrast"],
            family: SCHEME,
            law: [
                "基準の色（有彩の地か、基準の層の色）と反対の温度の色を、小さな強調に置く。",
                "A small accent takes a color of the temperature opposite to the base color (the ground, or the base layer's color when the ground is achromatic).",
            ],
            choose: [
                "強調の層 accent_layer（色は colors に書く）と、地が無彩の時に基準にする層 layer。",
                "The accent layer (accent_layer; its color goes in colors) and the base layer for an achromatic ground (layer).",
            ],
            example: Some(both(r#"{"accent_layer":2,"layer":0}"#)),
        },
    ),
    (
        "C7",
        LawText {
            name: ["襲の色目", "Kasane no irome"],
            family: CARD,
            law: [
                "色を重ねて、縁に下の色を覗かせる。表・裏（・中）の色の組には季節と名がある（紅梅は表が紅で裏が淡い紅、紅葉は表が紅で裏が濃い紅、卯の花は表が白で裏が青み）。作品の季節と題に合う組を、このカタログの色から選ぶ。",
                "Layer colors so that the lower color shows at the edge. Pairs of an outer and an inner color (and a middle one) have seasons and names (kōbai: a crimson outer and a pale crimson inner; momiji: a crimson outer and a deep crimson inner; u-no-hana: a white outer and a bluish inner). Choose a pair from this catalog's colors that fits the work's season and subject.",
            ],
            choose: [
                "表・裏（・中）の色、その組が思わせる襲の名、組を当てる層（1〜2）、重ねのずれ（小・中）。層は本文に示した中から選ぶ。散らす層と、細い線や小さい形は使えない。",
                "The outer and inner (and middle) colors, the kasane name the pair calls up, one or two layers, and how far the colors are offset (small, medium). Choose from the layers listed in the message. Scattered layers, thin lines and small shapes are unavailable.",
            ],
            example: Some([
                r#"{"targets":[2],"omote":"red","ura":"orange","naka":"none","kasane_name":"紅葉","offset":"small"}"#,
                r#"{"targets":[2],"omote":"red","ura":"orange","naka":"none","kasane_name":"momiji","offset":"small"}"#,
            ]),
        },
    ),
    (
        "C8",
        LawText {
            name: ["色の和音", "Color chord"],
            family: CARD,
            law: [
                "色相環の上で等しく離れた色（補色の2色、三和音の3色、四和音の4色）を組み、地と層に当てる。",
                "Colors evenly spaced on the wheel (two complements, a triad of three, a tetrad of four) go on the ground and the layers.",
            ],
            choose: [
                "和音の型と、層の色（その層の unseen に無い色）。地は和音に数え、地を選べる時は地の色も和音から ground に選べる。",
                "The chord, and the layers' colors (each one not in its layer's unseen). The ground counts in the chord; when the ground may be chosen, its color may be one of the chord's, in ground.",
            ],
            example: Some(both(
                r#"{"chord":"triad","assignments":[{"layer":0,"color":"orange"},{"layer":1,"color":"blue"}]}"#,
            )),
        },
    ),
    (
        "C9",
        LawText {
            name: ["強い色の面積", "Area of the strong color"],
            family: CARD,
            law: [
                "最も強い色に、画面の大きな面積を与える（今のままで十分に大きい層を、その色で塗る。大きさは変えない）。",
                "The strongest color takes a large area of the canvas (a layer already large enough is filled with it; no size changes).",
            ],
            choose: [
                "強い色（表の chroma の高い色から）、塗る層（layer。閉じた形の、本文に示した層）、その層が今占める面積（area。本文に示した範囲）、ほかの層の色（無彩に寄せる・そのまま）。",
                "The strong color (among the table's most vivid), the layer to fill (layer: a layer of closed shapes the message offers), the area it covers now (area: a range the message gives it), and the other layers' colors (turn them neutral, or keep them).",
            ],
            example: Some(both(
                r#"{"color":"red","layer":0,"area":"30-50","others":"neutral"}"#,
            )),
        },
    ),
    (
        "D1",
        LawText {
            name: ["色相の対比", "Contrast of hue"],
            family: SCHEME,
            law: [
                "混ぜない鮮やかな色を3色以上並べ、色相の違いそのもので画を強くする。三原色がいちばん強く、三間色が次に強い。",
                "Three or more unmixed vivid colors side by side make the picture strong by the difference of hue itself. The primaries are the strongest, the secondaries next.",
            ],
            choose: [
                "主の色相（hue。この作品の有彩色の名）と、それを置く層（layer）。道具が、主の色相と互いに 90° 以上離れた鮮やかな色（表の chroma 25 以上）をほかの層に当て、有彩色を3色以上にする。白・黒・灰はほかに使ってよい。",
                "One main hue (hue: a chromatic name of this work) and the layer that takes it (layer). The tool gives the other layers vivid colors (table chroma 25 or more) 90° or more apart from it and from each other, three chromatic colors or more. White, black and gray may be used besides.",
            ],
            example: Some(both(r#"{"hue":"red","layer":0}"#)),
        },
    ),
    (
        "D2",
        LawText {
            name: ["彩度の対比", "Contrast of saturation"],
            family: SCHEME,
            law: [
                "選んだ層だけを最も鮮やかな色にし、ほかの色の層をくすんだ色か無彩にして、いっそう鮮やかに見せる。全ての法則を当てた後に、選んだ層の描いた鮮やかさが、ほかの全ての層（替えない層も含む）の2倍以上であること。",
                "Only the chosen layer takes the most vivid color; the other colored layers turn dull or achromatic, so that it looks more vivid still. Once every law is applied, the chosen layer, drawn, is at least twice as vivid as every other layer (a layer whose color does not change included).",
            ],
            choose: [
                "最も鮮やかにする層 layer とその色 vivid（この作品の有彩色で表の chroma が 25 以上の色だけ。記述が色を言った層は、その色だけ）。ほかの層のうち、その色の半分より鮮やかな層は、道具が白・灰・黒のうち、描いて地から見え、調和の高いものに替える。",
                "The layer to make the most vivid (layer) and its color (vivid): only chromatic colors of this work with a table chroma of 25 or more (on a layer whose color the description states, only that color). Any other layer more vivid than half of it is turned by the tool to white, gray or black, whichever is seen against the ground when drawn and harmonizes best.",
            ],
            example: Some(both(r#"{"vivid":"red","layer":1}"#)),
        },
    ),
    (
        "D3",
        LawText {
            name: [
                "補色の対比・同時対比",
                "Complementary and simultaneous contrast",
            ],
            family: SCHEME,
            law: [
                "隣り合う二つの層を補色にして、互いを強める。または、強い色の層の隣を灰にして、灰をその補色の側に見せる。",
                "Two neighbouring layers take complementary colors and strengthen each other. Or the neighbour of a strongly colored layer turns gray, and the gray looks tinted toward its complement.",
            ],
            choose: [
                "接する層の組（pair。\"強い色の層-隣の層\" の形で、選べる組だけが並ぶ。強い色の層は一色の有彩色の層）と、隣の層の色（色の表の位置が強い色の向かいにある色か gray）。",
                "A pair of touching layers (pair, as \"strong layer-neighbour\"; only the pairs offered; the strong layer is one chromatic color) and the neighbour's color (a color opposite the strong one in the table's places, or gray).",
            ],
            example: Some(both(r#"{"pair":"1-0","partner_color":"green"}"#)),
        },
    ),
    (
        "D4",
        LawText {
            name: ["濃淡の調和", "Harmony of shades"],
            family: SCHEME,
            law: [
                "色の付いた層を一つの色にまとめ、層ごとに濃さを変えて、同じ色の濃淡だけで画を組む。",
                "The colored layers share one color, and each takes its own handling, so that the picture is made of the shades of one color.",
            ],
            choose: [
                "一つの色（当てるどの層の unseen にも無い色）と、その色にする層（2つ以上）ごとの濃さ handling（2種以上を使う）。",
                "One color (not in the unseen of any layer that takes it) and, for each layer that takes it (two or more), its handling (two kinds or more).",
            ],
            example: Some(both(
                r#"{"color":"blue","layers":[{"layer":0,"handling":"dense"},{"layer":1,"handling":"faint"}]}"#,
            )),
        },
    ),
    (
        "D5",
        LawText {
            name: ["類似色の調和", "Harmony of analogous colors"],
            family: SCHEME,
            law: [
                "色相環で隣り合う色だけで画をまとめ、穏やかなつながりを作る。",
                "Only neighbouring colors on the wheel make up the picture, a quiet continuity.",
            ],
            choose: [
                "主の色相 hue と、それを置く層 layer（D1 と同じ）。道具が、主の色相と同じ 120° の弧に収まる色をほかの層に当てる（有彩色は2色以上）。白・黒・灰はほかに使ってよい。",
                "One main hue (hue) and the layer that takes it (layer), as for D1. The tool gives the other layers colors inside the same 120° arc (two chromatic colors or more). White, black and gray may be used besides.",
            ],
            example: None,
        },
    ),
    (
        "D6",
        LawText {
            name: ["視覚混合", "Optical mixing"],
            family: SCHEME,
            law: [
                "散らした小さな物の色を順に巡らせ、混ぜずに並べた色を目の中で混ぜる。",
                "Small scattered marks take colors in turn, so that colors laid side by side unmixed mix in the eye.",
            ],
            choose: [
                "B11 と同じ形で、散らす層（scatter、物が6つ以上、物の幅 0.08 以下）と、巡らせる 2〜3 色（違う色で、どれもその層の unseen に無い色）。",
                "As for B11, a scattered layer (scatter, six marks or more, each 0.08 wide at most) and the two or three colors it takes in turn (different colors, none in the layer's unseen).",
            ],
            example: None,
        },
    ),
    (
        "D7",
        LawText {
            name: ["明暗の塊", "Masses of light and dark"],
            family: SCHEME,
            law: [
                "地と層を、明・中・暗の三つの明るさの段にまとめ、画面を少数の大きな明暗の塊で組む。",
                "The ground and the layers come together in three levels of lightness, light, middle and dark, so that the canvas is built of a few large masses of light and dark.",
            ],
            choose: [
                "地の段 level（light 明・middle 中・dark 暗）を一つ。地を選べる時は、その段に合う地の色を ground に選べる。道具が、層と地の描いた明るさを、ちょうど三つの段（隣の段とは 0.25 以上、同じ段の中は 0.10 以内）に分け、地をその段に入れる。",
                "The level of the ground, the largest area (level: light, middle, dark). When the ground may be chosen, a ground color that fits the level may be chosen in ground. The tool chooses the layers' colors so that their drawn lightness and the ground's fall in exactly three levels (0.25 or more apart from the next, within 0.10 inside one), with the ground in that level.",
            ],
            example: Some(both(r#"{"level":"dark"}"#)),
        },
    ),
];

const SYSTEM_JA: &str = "あなたは、作品の配色を決める係です。
作品は、記述（作者の文）から作った楽譜です。楽譜の層（物）の置き場・並び・大きさは、前の段（法則の段）がすでに決めました。
配色の法則の一覧（18）から、この作品に使う法則を選び、法則ごとの値を選択肢から選んでください。明るさ・面積・濃さの計算と、決まりの検査は、道具がします。

決まり:
1. 主の配色の法則（main_law）を一つ決めます。画を見た人が最初に感じ取る、色の骨組みになる法則です。支える法則の数は決めません。この画ですでに成り立っている法則（本文の「この作品で当てられる法則と選べる値」に印がある）は、主には選べません。支えには使えます。主には、画の色を変える法則を選びます。画を何も変えない答えは退けられます（B18 を主にし、今の色が面積に合っている時だけは、そのままで通ります）。
2. C9・D1・D2・D5・B19・B20 は、当てる層を法則の値（layer・layers）で選びます。
3. 記述が色の言葉で言った層と地は、道具が決めました（「記述の色」に書いたもの）。その色は、どの法則でも替えません（替える答えは退けられます）。
4. 層の要約に fixed がある層は、前の段が色を決めた層です。色を替えてかまいませんが、空気遠近 B15 の遠い層は、地との描いた明るさの差を 0.2 以上で、遠くない層のうち地との差がいちばん大きい層より小さく保ちます（遠い物ほど地に溶けます）。文様 C2 の層は、地から見えるように保ちます。情景の語の層（arranged が plugin）は、色を替えられません。
5. 色の元は一つです: colors（各層の色。B17〜B20 のどれかを使う時だけ書く）か、C8 か、どちらも無し（楽譜の色のまま）。D1・D5・D7 は値を一つ選ぶだけで、ほかの層の色は道具が色相環の位置と描いた明るさで決めます。その上に、B11・B13・B14・B16・C7・C9・D2・D3・D4・D6 が重なります。
6. 地（背景）は画面の大部分を占め、画の色の印象をほとんど決めます（「画面」に割合を書きました）。記述が地の色を言っていない時は、地の色も選べます（ground）。地を替えると、道具が全ての層を新しい地の上で見て確かめます。
7. 色の表の looks（見え方）と wheel・place（色相環の位置）は、その名が実際に描く絵具のものです。名と違う色に見える絵具があります（暗い黄がオリーブに見える、など）。補色・類似色・色相の対比・色の和音・寒暖は、名でなく、この位置で決まります。二つの名が同じ絵具の時は、一つの色と数えます。
8. 描いた痕は、表の色より地に近く見えます。細い線ほど、明るさの差も鮮やかさも消えます。層の要約の contrast と chroma は、その層を今の色で描いた時の、地との明るさの差と鮮やかさです。unseen は、その層をその色で描くと見えない色です。地から見えず（描いた明るさの差が 0.15 未満）、ほかの層の上に載る層では、その下の層の今の色からも見分けられない色を言います。ほかの層の上に載る層の今の色は、B19 を使う時と、どの色でも見えない層のほかは、名指せます。答えが名指した層の色が見えない時は、退けられます。名指さない層が見えない時は、道具が、主の法則の色の考えに合う、見える色に替えます。ただし、ほかの層の上に載る層は、名指さなければ今の色のまま残します。C8・B17・B19・D1・D2・D5・D7 と、C9 の others: neutral では、その層も道具が替えることがあります。C8 と B17 で残したい層は、今の色を名指します。
9. 道具は、濃さ（B13・B14）→ 色（colors か C8 → B11・B16・C9・C7）→ D1〜D7 → 見え方 → 検査 の順に当てます。明るさの決まり（B19・D7）は、描いた明るさで確かめます。決まりに合わない答えは、理由を添えて返されます。
10. reason には、記述の言葉を「」で引いて、主の配色の法則を選んだ理由を1〜2行で書きます。
答えは決まった形の JSON で返します。laws には、使う法則の番号を鍵にして、法則ごとの値を書きます。";

const SYSTEM_EN: &str = "You decide the colors of a work.
The work is a Score made from the description (the author's words). The previous stage (the laws stage) has already decided where the Score's layers (things) are, how they are arranged and how large they are.
From the list of color laws (18), choose the laws this work uses and, for each law, its values from the choices. The tool computes lightness, area and handling and checks the rules.

Rules:
1. Choose one main color law (main_law): the color framework a viewer feels first. The number of laws that support it is not fixed. A law that already holds in this picture (marked in “The laws this work can take and their values” in the message) cannot be the main law; it can support. As the main law, choose a law that changes the picture's colors. An answer that changes nothing in the picture is refused (except with B18 as the main law, when the present colors already fit the areas).
2. C9, D1, D2, D5, B19 and B20 choose the layers they work on by their values (layer, layers).
3. The tool has decided the layers and the ground whose colors the description states in color words (listed under “Stated colors”). No law changes those colors; an answer that does is refused.
4. A layer with fixed in its summary got its color from the previous stage. It may be recolored, but a distant layer of aerial perspective B15 keeps a drawn lightness difference from the ground of 0.2 or more and less than that of the layer, among the ones not distant, farthest from the ground (distant things melt into the ground), and a pattern layer of C2 stays seen against the ground. A scene word layer (arranged plugin) cannot change its color.
5. The colors come from one source: colors (each layer's color, written only with one of B17 to B20), or C8, or neither (the Score's colors stay). D1, D5 and D7 take one value, and the tool decides the other layers' colors by their places on the color wheel and their drawn lightness. B11, B13, B14, B16, C7, C9, D2, D3, D4 and D6 come on top.
6. The ground (the background) covers most of the canvas and decides most of the picture's impression of color (its share is under “Canvas”). When the description does not state the ground's color, the ground's color may be chosen too (ground). On a new ground, the tool looks at every layer on it again and checks them.
7. In the color table, looks (how it looks) and wheel and place (its place on the color wheel) describe the paint the name actually draws. Some paints look like another color than their name (a dark yellow looks olive, for one). Complements, analogous colors, hue contrast, chords and warm and cool go by these places, not by the names. Two names that draw one paint count as one color.
8. A drawn mark looks closer to the ground than the table says; the thinner the line, the more of its lightness difference and vividness it loses. In a layer's summary, contrast and chroma are the drawn lightness difference from the ground and the drawn vividness of the layer in its current color; unseen lists the colors in which the layer, drawn, would not be seen: not against the ground (a drawn lightness difference under 0.15) and, for a layer on top of another layer, not against the present color of that layer below either. The present color of a layer on top of another may be named, except with B19 and for a layer seen in no color. An answer that names a layer in a color that is not seen is refused. A layer the answer does not name that is not seen is recolored by the tool, to a seen color that keeps to the main law's idea of color. A layer on top of another layer, though, keeps its present color when the answer does not name it. With C8, B17, B19, D1, D2, D5 or D7, or with others: neutral in C9, the tool may recolor such a layer too. To keep one with C8 or B17, name its present color.
9. The tool applies handling (B13, B14), then color (colors or C8, then B11, B16, C9, C7), then D1 to D7, then what is seen, then the checks. The lightness laws (B19, D7) are checked by the drawn lightness. An answer that breaks the rules comes back with the reason.
10. In reason, quote the description's words in “ ” and say in one or two lines why you chose the main color law.
Return the answer as JSON of the given shape. In laws, key each law you use by its number and write its values.";

/// The legend of the Score's layers, a table since 2026-10-25 (one line a
/// layer instead of a JSON object repeating every key).
const LAYER_NOTE: [&str; 2] = [
    "## 楽譜の層の表\n本文の楽譜の層は表で示す。1 行目が欄の名で、2 行目から 1 層 1 行。欄は | で、一つの欄の中の値はコンマで区切る（- は無し）。box は層の痕が占める矩形 x0,y0,x1,y1（画面を 0〜1 とする）、mark_size は痕1つの幅,高さ。arranged は並べ方: place は1か所に置く（数が2以上なら同じ所に重ねた束）、row_horizontal・row_vertical・row_diagonal は列、grid は格子、scatter は散らす、fill はほかの形の中に塗り込める形、plugin は情景の語（色を替えられない）。",
    "## The table of the Score's layers\nThe message shows the Score's layers as a table: the first line names the columns, and each line after it is one layer. Columns are separated by |, and the values inside one column by commas (- is none). box is the rectangle x0,y0,x1,y1 the layer's marks cover (the canvas is 0 to 1); mark_size is the width,height of one mark. arranged is how the layer is arranged: place puts it at one spot (with a count of 2 or more, a bundle at that spot), row_horizontal, row_vertical and row_diagonal are rows, grid is a grid, scatter scatters, fill is a shape filled inside another shape, and plugin is a scene word (its color cannot change).",
];

/// The columns of the message's table of the layers the stage may recolor,
/// and of the system's example table. The message's table has no
/// `neighbors` since 2026-12-08 (BII): D3's pairs list every touching pair the
/// work offers, and no other law reads the column. The system's example and
/// its legend dropped it on 2026-12-09 (BIII).
const MESSAGE_LAYER_COLUMNS: &str = "layer | shape | tool | count | color | filled | arranged | box | mark_size | handling | area | contrast | chroma | unseen | fixed | stated";

/// The layers whose color cannot change (a stated color, a scene word, an
/// object word without a color) in their own table since 2026-12-08 (BII),
/// with the columns the laws still read of them: D3's strong layer (color,
/// chroma), B19 and D7 (contrast), B17 (area), and why (rules 3 and 4).
const FIXED_LAYER_HEAD: [&str; 2] = [
    "## 色を替えられない層（記述の色・情景の語）",
    "## The layers whose color cannot change (stated colors, scene words)",
];

/// Written under the head only when the work has a board.
const BOARD_NOTE: [&str; 2] = [
    "reason が board の層は、二色を交互に敷いた一枚の盤の行。",
    "The layers whose reason is board are the rows of one board of two colors in turn.",
];

const PART_NOTE: [&str; 2] = [
    "reason が part の層は、地の色の線・輪郭・薄い面・細い面、地の続きの面（広いか紙の端に届く）、下の色が透ける幕、別の色の線の下に引いた線、物の上の小さな点のどれか。",
    "A layer whose reason is part is a line, outline, sheer face or narrow face in the ground's color, a broad or edge-reaching area continuing the ground, a see-through veil over another color, a line under a line of another color, or a small point on an object.",
];

const FIXED_LAYER_COLUMNS: &str = "layer | shape | color | area | contrast | chroma | reason";

const FACTS_NOTE: [&str; 2] = [
    "handling は濃さ（さばき: dense 濃い・temperate 程よい・faint 薄い）。area は層の痕が画面に占める割合（%）。contrast は今の色で描いた層の痕と地の明るさの差（0〜1）、chroma はその鮮やかさ。unseen は決まり 8 の見えない色。fixed は前の段が色を決めた層（B15 空気遠近・C2 文様。決まり4）。stated は記述が色を言った層。",
    "handling is how densely the marks are laid (dense, temperate, faint). area is the share of the canvas the layer's marks cover (%). contrast is the lightness difference of the layer's marks from the ground, drawn in its current color (0 to 1), and chroma their vividness. unseen is as rule 8 says. fixed is a layer whose color the previous stage decided (B15 aerial perspective, C2 pattern; rule 4). stated is a layer whose color the description states.",
];

/// The legend of the work's color table; the table is the message's.
const TABLE_NOTE: [&str; 2] = [
    "## 色の表\n本文の「この作品の色の表」は、9つの名が描く絵具の表（欄は楽譜の層の表と同じく | で区切る）。paint は絵具の名、looks は見え方、wheel は色相環の12色の名、place は色相環の位置（度）、lightness は明るさ 0〜1、chroma は鮮やかさ、ground_diff は今の地との明るさの差（表の値）、same_paint_as は同じ絵具を描く名。",
    "## The color table\n“This work's color table” in the message is a table of the paints the nine names draw (columns separated by |, as in the table of the Score's layers): paint is the paint's name, looks how it looks, wheel its hue among the wheel's twelve, place its place on the wheel in degrees, lightness its lightness from 0 to 1, chroma its vividness, ground_diff its lightness difference from the ground in the table, same_paint_as the names that draw the same paint.",
];

const TABLE_HEAD: [&str; 2] = ["## この作品の色の表", "## This work's color table"];

const TABLE_COLUMNS: &str =
    "name | paint | looks | wheel | place | lightness | chroma | ground_diff | same_paint_as";

const CHOICES_HEAD: [&str; 2] = [
    "## この作品で当てられる法則と選べる値",
    "## The laws this work can take and their values",
];

const WHEEL_NOTE: [&str; 2] = [
    "## 色相環（イッテンの12色）\n黄 0°・黄橙 30°・橙 60°・赤橙 90°・赤 120°・赤紫 150°・紫 180°・青紫 210°・青 240°・青緑 270°・緑 300°・黄緑 330° の順に並ぶ。向かい（150° 以上離れた位置）が補色（黄と紫、橙と青、赤と緑）。120° の弧に収まる色が類似色。互いに 90° 以上離れた3色は色相の対比（三原色 黄・赤・青、三間色 橙・紫・緑）。暖は黄から赤紫まで、寒は紫から黄緑まで。白・黒・灰（wheel が無彩）は位置を持たない。",
    "## The color wheel (Itten's twelve hues)\nYellow 0°, yellow-orange 30°, orange 60°, red-orange 90°, red 120°, red-purple 150°, purple 180°, blue-purple 210°, blue 240°, blue-green 270°, green 300° and yellow-green 330°, in this order. Opposite places (150° or more apart) are complements (yellow and purple, orange and blue, red and green). Colors inside a 120° arc are analogous. Three colors each 90° or more apart make a hue contrast (the primaries yellow, red and blue; the secondaries orange, purple and green). Warm runs from yellow to red-purple, cool from purple to yellow-green. White, black and gray (wheel achromatic) have no place.",
];

const ACHROMATIC_WHEEL: [&str; 2] = ["無彩", "achromatic"];

const EXAMPLE_DESCRIPTION: [&str; 2] = [
    "冬の朝、雪の野に一本の木が立ち、枝の実だけが光っていた。",
    "On a winter morning a single tree stood in a snowy field, and only the berries on its branches shone.",
];

/// The example's layers (the prototype's, with what the product shows), in the
/// table the request prints.
const EXAMPLE_LAYERS: [&str; 4] = [
    MESSAGE_LAYER_COLUMNS,
    "0 | line | gouache | 1 | black | false | place | 0.3,0.2,0.7,0.9 | 0.7,0.0 | dense | 2.1 | 0.31 | 1 | gray | - | -",
    "1 | circle | watercolor | 7 | orange | true | place | 0.4,0.2,0.6,0.4 | 0.03,0.03 | temperate | 0.6 | 0.12 | 38 | white,yellow,orange | - | -",
    "2 | point | chalk | 40 | white | true | scatter | 0.0,0.0,1.0,1.0 | 0.004,0.004 | faint | 0.3 | 0.35 | 2 | yellow | - | -",
];

const EXAMPLE_ANSWER: [&str; 2] = [
    r#"{"main_law":"D2","laws":{"D2":{"vivid":"red","layer":1},"B19":{"layers":[1]}},"colors":{"layers":[{"layer":0,"color":"black"},{"layer":2,"color":"white"}]},"reason":"「実だけが光っていた」を見せるため、実だけを鮮やかな赤にし、幹と雪は無彩のまま、明暗で地から離した。"}"#,
    r#"{"main_law":"D2","laws":{"D2":{"vivid":"red","layer":1},"B19":{"layers":[1]}},"colors":{"layers":[{"layer":0,"color":"black"},{"layer":2,"color":"white"}]},"reason":"To show “only the berries shone”, only the berries take a vivid red; the trunk and the snow stay achromatic and stand apart from the ground in lightness."}"#,
];

const RULE: [&str; 2] = [
    "## この答えの決まり\n主の配色の法則を1つと、それを支える法則を選ぶ（数は決めない）。主には、「この画ですでに成り立っている」の印の無い法則を選ぶ。法則と、その値（層・色・色相・明るさ・組）は、本文の「この作品で当てられる法則と選べる値」から選ぶ。",
    "## The rule of this answer\nChoose one main color law and the laws that support it (their number is not fixed). As the main law, choose a law without the mark “already holds in this picture”. Take the laws and their values (layers, colors, hues, levels, pairs) from “The laws this work can take and their values” in the message.",
];

fn color_enum() -> Value {
    json!({"type": "string", "enum": COLORS.iter().map(|color| color.as_str()).collect::<Vec<_>>()})
}

fn layer_enum(layers: &[usize]) -> Value {
    json!({"type": "integer", "enum": layers})
}

fn targets(item: Value) -> Value {
    json!({"type": "array", "minItems": 1, "items": item})
}

fn open_layer() -> Value {
    json!({"type": "integer", "minimum": 0})
}

fn wheel_enum() -> Value {
    json!({"type": "string", "enum": WHEEL.iter().map(|color| color.as_str()).collect::<Vec<_>>()})
}

/// What a color law's values may name. The check reads the answer against
/// the work's own (`ColorsContext::choices`); the request sends them open,
/// one schema for every work that a provider can keep with the system text,
/// and the message tells the work's (2026-10-25). `None` leaves a law out.
struct ColorChoices {
    /// B11 and B16: the layers of more than one mark.
    multi: Option<Value>,
    /// B13 and B14: the layers a gradation runs through.
    graded: Option<Value>,
    /// B19's layers and B20's layer: every layer but a plugged-in shape.
    nameable: Value,
    /// B20's accent and C8's layers: the layers the stage may recolor.
    colorable: Value,
    /// D4 needs at least two independently writable layers.
    handling: Option<Value>,
    /// C7's layers.
    kasane: Option<Value>,
    /// C9's colors, layers and areas.
    c9: Option<(Value, Value, Value)>,
    /// D1's and D5's hues and layers.
    hued: [Option<(Value, Value)>; 2],
    /// D7's levels.
    levels: Option<Value>,
    /// D2's vivid colors and layers.
    d2: Option<(Value, Value)>,
    /// D3's pairs.
    pairs: Option<Value>,
    /// D6's layers.
    scattered: Option<Value>,
}

impl ColorChoices {
    fn open() -> Self {
        Self {
            multi: Some(open_layer()),
            graded: Some(open_layer()),
            nameable: open_layer(),
            colorable: open_layer(),
            handling: Some(open_layer()),
            kasane: Some(open_layer()),
            c9: Some((
                color_enum(),
                open_layer(),
                json!({"type": "string", "enum": C9_AREAS.map(|(area, _)| area)}),
            )),
            hued: [
                Some((wheel_enum(), open_layer())),
                Some((wheel_enum(), open_layer())),
            ],
            levels: Some(json!({"type": "string", "enum": ["light", "middle", "dark"]})),
            d2: Some((wheel_enum(), open_layer())),
            pairs: Some(json!({"type": "string"})),
            scattered: Some(open_layer()),
        }
    }
}

/// The schema of one law's values over the given choices, or `None` when
/// they leave it out.
#[allow(clippy::too_many_lines)]
fn law_shape(law: &str, choices: &ColorChoices) -> Option<Value> {
    let color = color_enum();
    let colors = |least: usize, most: usize| json!({"type": "array", "minItems": least, "maxItems": most, "items": color_enum()});
    Some(match law {
        "B11" | "B16" => {
            let (least, most) = if law == "B11" { (2, 2) } else { (2, 4) };
            json!({
                "type": "object",
                "properties": {"targets": targets(json!({
                    "type": "object",
                    "properties": {"layer": choices.multi.clone()?, "colors": colors(least, most)},
                    "required": ["layer", "colors"]
                }))},
                "required": ["targets"]
            })
        }
        "B13" => json!({
            "type": "object",
            "properties": {"targets": targets(json!({
                "type": "object",
                "properties": {
                    "layer": choices.graded.clone()?,
                    "direction": {"type": "string", "enum": ["left_to_right", "right_to_left", "top_to_bottom", "bottom_to_top"]}
                },
                "required": ["layer", "direction"]
            }))},
            "required": ["targets"]
        }),
        "B14" => json!({
            "type": "object",
            "properties": {"layers": {"type": "array", "minItems": 1, "items": choices.graded.clone()?}},
            "required": ["layers"]
        }),
        "B17" => {
            json!({"type": "object", "properties": {"accent": color}, "required": ["accent"]})
        }
        "B18" => json!({
            "type": "object",
            "properties": {"use": {"type": "boolean"}},
            "required": ["use"]
        }),
        "B19" => json!({
            "type": "object",
            "properties": {"layers": {"type": "array", "minItems": 1, "items": choices.nameable}},
            "required": ["layers"]
        }),
        "B20" => json!({
            "type": "object",
            "properties": {
                "accent_layer": choices.colorable,
                "layer": choices.nameable
            },
            "required": ["accent_layer", "layer"]
        }),
        "C7" => {
            let layers = choices.kasane.clone()?;
            let mut under: Vec<&str> = COLORS.iter().map(|color| color.as_str()).collect();
            under.push("none");
            json!({
                "type": "object",
                "properties": {
                    "targets": {"type": "array", "minItems": 1, "maxItems": 2, "items": layers},
                    "omote": color,
                    "ura": color_enum(),
                    "naka": {"type": "string", "enum": under},
                    "kasane_name": {"type": "string"},
                    "offset": {"type": "string", "enum": ["small", "medium"]}
                },
                "required": ["targets", "omote", "ura", "naka", "kasane_name", "offset"]
            })
        }
        "C8" => json!({
            "type": "object",
            "properties": {
                "chord": {"type": "string", "enum": ["complement", "triad", "tetrad"]},
                "assignments": targets(json!({
                    "type": "object",
                    "properties": {"layer": choices.colorable, "color": color},
                    "required": ["layer", "color"]
                }))
            },
            "required": ["chord", "assignments"]
        }),
        "C9" => {
            let (colors, layers, areas) = choices.c9.clone()?;
            json!({
                "type": "object",
                "properties": {
                    "color": colors,
                    "layer": layers,
                    "area": areas,
                    "others": {"type": "string", "enum": ["neutral", "keep"]}
                },
                "required": ["color", "layer", "area", "others"]
            })
        }
        "D1" | "D5" => {
            let (hues, layers) = choices.hued[usize::from(law == "D5")].clone()?;
            json!({
                "type": "object",
                "properties": {
                    "hue": hues,
                    "layer": layers
                },
                "required": ["hue", "layer"]
            })
        }
        "D7" => json!({
            "type": "object",
            "properties": {"level": choices.levels.clone()?},
            "required": ["level"]
        }),
        "D2" => {
            let (vivid, layers) = choices.d2.clone()?;
            json!({
                "type": "object",
                "properties": {
                    "vivid": vivid,
                    "layer": layers
                },
                "required": ["vivid", "layer"]
            })
        }
        "D3" => {
            let pairs = choices.pairs.clone()?;
            let mut partners: Vec<&str> = WHEEL.iter().map(|color| color.as_str()).collect();
            partners.push("gray");
            json!({
                "type": "object",
                "properties": {
                    "pair": pairs,
                    "partner_color": {"type": "string", "enum": partners}
                },
                "required": ["pair", "partner_color"]
            })
        }
        "D4" => {
            let handling = choices.handling.as_ref()?;
            json!({
                "type": "object",
                "properties": {
                    "color": color,
                    "layers": {"type": "array", "minItems": 2, "items": {
                        "type": "object",
                        "properties": {
                            "layer": handling,
                            "handling": {"type": "string", "enum": ["dense", "temperate", "faint"]}
                        },
                        "required": ["layer", "handling"]
                    }}
                },
                "required": ["color", "layers"]
            })
        }
        "D6" => json!({
            "type": "object",
            "properties": {"targets": targets(json!({
                "type": "object",
                "properties": {"layer": choices.scattered.clone()?, "colors": colors(2, 3)},
                "required": ["layer", "colors"]
            }))},
            "required": ["targets"]
        }),
        _ => return None,
    })
}

impl ColorsContext {
    /// Apply source-line restrictions to this copy of the cached context.
    /// Score placement groups can also join separately writable sentences.
    pub(crate) fn with_shared_lines(mut self, shared: &[bool]) -> Self {
        self.shared_lines = shared
            .iter()
            .enumerate()
            .filter_map(|(i, &v)| v.then_some(i))
            .collect();
        for layers in [
            &mut self.multi,
            &mut self.graded,
            &mut self.deterministic,
            &mut self.scatter_small,
        ] {
            layers.retain(|layer| !self.shared_lines.contains(layer));
        }
        if !self.shared_lines.is_empty() && !self.holds("D4") {
            self.already.remove("D4");
        }
        self
    }

    fn handling_layers(&self) -> Vec<usize> {
        self.colorable
            .iter()
            .copied()
            .filter(|i| !self.shared_lines.contains(i))
            .collect()
    }

    /// The work's own choices, or `None` when no layer may be recolored (no
    /// color law can take the work).
    fn choices(&self) -> Option<ColorChoices> {
        if self.colorable.is_empty() {
            return None;
        }
        let some_layers = |layers: &[usize]| (!layers.is_empty()).then(|| layer_enum(layers));
        let hued = |law: &'static str| -> Option<(Value, Value)> {
            let hues = self.feasible.get(law).filter(|values| !values.is_empty())?;
            let mut layers: BTreeSet<usize> = BTreeSet::new();
            for hue in hues {
                layers.extend(
                    self.hue_layers
                        .get(&(law_key(law)?, *hue))
                        .into_iter()
                        .flatten(),
                );
            }
            Some((
                json!({"type": "string", "enum": hues}),
                layer_enum(&layers.into_iter().collect::<Vec<_>>()),
            ))
        };
        let d2 = self.d2_choices();
        let d2 = (!d2.is_empty()).then(|| {
            let vivid: Vec<&str> = WHEEL
                .iter()
                .map(|color| color.as_str())
                .filter(|color| d2.values().any(|colors| colors.contains(color)))
                .collect();
            (
                json!({"type": "string", "enum": vivid}),
                layer_enum(&d2.keys().copied().collect::<Vec<_>>()),
            )
        });
        // The ground stays (V1), so C9's strong color takes a layer: a closed
        // shape the stage may recolor, as large as a range asks.
        let c9 = self.c9_layers();
        let c9 = some_layers(&c9.keys().copied().collect::<Vec<_>>()).map(|layers| {
            let areas: BTreeSet<&str> = c9.values().flatten().copied().collect();
            (
                json!({"type": "string", "enum": self.vivid.iter().map(|color| color.as_str()).collect::<Vec<_>>()}),
                layers,
                json!({"type": "string", "enum": areas}),
            )
        });
        let pairs: Vec<String> = self.pairs.iter().map(|(a, b)| format!("{a}-{b}")).collect();
        Some(ColorChoices {
            multi: some_layers(&self.multi),
            graded: some_layers(&self.graded),
            nameable: layer_enum(&self.nameable()),
            colorable: layer_enum(&self.colorable),
            handling: {
                let layers = self.handling_layers();
                (layers.len() >= 2).then(|| layer_enum(&layers))
            },
            kasane: some_layers(&self.kasane_layers()),
            c9,
            hued: [hued("D1"), hued("D5")],
            levels: self
                .feasible
                .get("D7")
                .filter(|values| !values.is_empty())
                .map(|values| json!({"type": "string", "enum": values})),
            d2,
            pairs: (!pairs.is_empty()).then(|| json!({"type": "string", "enum": pairs})),
            scattered: some_layers(&self.scatter_small),
        })
    }

    fn find_small_overlays(&self) -> BTreeSet<usize> {
        let layers = laws::layers(&self.score);
        let limit = KASANE_SMALL_AREA * self.units.x * self.units.y;
        self.deterministic
            .iter()
            .filter_map(|&layer| {
                let positions = layers.get(&layer)?;
                let below = layers.get(&self.rests_on(layer)?)?;
                (positions
                    .iter()
                    .all(|&i| kasane_area(&self.score.instructions[i], self.units) < limit)
                    && layer_colors(&self.score, positions) != layer_colors(&self.score, below))
                .then_some(layer)
            })
            .collect()
    }

    fn dark_under(&self, outer: Color, under: Color) -> bool {
        self.paint(outer).lightness - self.paint(under).lightness + f64::EPSILON
            >= KASANE_LIGHTNESS_GAP
    }

    fn kasane_hint(&self, layers: &[usize], ja: bool) -> String {
        let small: Vec<_> = layers
            .iter()
            .filter(|l| self.small_overlays.contains(l))
            .map(ToString::to_string)
            .collect();
        let Some((last, others)) = small.split_last() else {
            return String::new();
        };
        if ja {
            return format!(
                "（{} は小さい層。裏と中は、表より lightness が 0.09 以上低い色にする）",
                small.join(", ")
            );
        }
        let subject = if others.is_empty() {
            format!("{last} is a small layer")
        } else {
            format!("{} and {last} are small layers", others.join(", "))
        };
        format!(
            " ({subject}: take an inner and a middle color at least 0.09 lower in lightness than the outer)"
        )
    }

    /// The layers a kasane may take: deterministic ones whose sentence has no
    /// joint (the copies printed before a sentence would become the previous
    /// shape its joint names). Each mark must cover more than half its copy.
    fn kasane_layers(&self) -> Vec<usize> {
        let first = self.first_plan_layer();
        let layers = laws::layers(&self.score);
        self.deterministic
            .iter()
            .copied()
            .filter(|layer| {
                layer
                    .checked_sub(first)
                    .and_then(|k| self.printed.joints.get(k))
                    .is_some_and(Option::is_none)
                    && layers.get(layer).is_some_and(|positions| {
                        positions.iter().all(|&position| {
                            let mark = &self.score.instructions[position];
                            !thin_outline(mark, self.units)
                                && kasane_shows(mark, self.units, KASANE_SMALL) < KASANE_LIMIT
                        })
                    })
            })
            .filter(|layer| {
                !self.small_overlays.contains(layer)
                    || self
                        .nameable_colors(*layer)
                        .into_iter()
                        .filter_map(color_named)
                        .any(|outer| COLORS.iter().any(|&under| self.dark_under(outer, under)))
            })
            .collect()
    }

    fn first_primitive(&self, layer: usize) -> Option<Primitive> {
        let positions = laws::layers(&self.score).remove(&layer)?;
        Some(self.score.instructions[*positions.first()?].primitive)
    }

    /// D2's layers and the vivid colors each may take: the chromatic names of
    /// a table chroma of 25 or more whose half the ground is not more vivid
    /// than (the ground stays), on a layer the stage may recolor when another
    /// one may be dulled; a stated layer only its own. A layer with no color
    /// is left out.
    fn d2_choices(&self) -> BTreeMap<usize, Vec<&'static str>> {
        let ground = self.paint(self.ground());
        let ground_allows = |vivid: Color| {
            ground.place.is_none() || ground.chroma <= MUTED_SHARE * self.paint(vivid).chroma
        };
        let vivid =
            |color: &Color| self.paint(*color).chroma >= VIVID_CHROMA && ground_allows(*color);
        let mut choices = BTreeMap::new();
        for layer in self.nameable() {
            let colors: Vec<&'static str> = if self.stated.contains_key(&layer) {
                self.first_color(layer)
                    .filter(|own| WHEEL.contains(own) && vivid(own))
                    .map(Color::as_str)
                    .into_iter()
                    .collect()
            } else if self.colorable.contains(&layer) && self.colorable.len() >= 2 {
                WHEEL
                    .iter()
                    .filter(|color| vivid(color))
                    .map(|color| color.as_str())
                    .collect()
            } else {
                Vec::new()
            };
            if !colors.is_empty() {
                choices.insert(layer, colors);
            }
        }
        choices
    }

    /// The layers C9 may fill, with the ranges each reaches: closed shapes the
    /// stage may recolor, but the canvas filled whole, whose area as it is is
    /// the least of a range or more. The tool resizes nothing (2026-12-26;
    /// before, it enlarged a smaller layer).
    fn c9_layers(&self) -> BTreeMap<usize, Vec<&'static str>> {
        let canvas = self.units.x * self.units.y;
        let positions = laws::layers(&self.score);
        self.colorable
            .iter()
            .copied()
            .filter(|layer| {
                self.movable(*layer)
                    && !positions.get(layer).is_some_and(|ps| {
                        ps.iter()
                            .any(|&i| self.score.instructions[i].ring_width().is_some())
                    })
                    && (self.first_primitive(*layer).and_then(area_factor).is_some()
                        || positions.get(layer).is_some_and(|ps| {
                            ps.iter()
                                .all(|&i| self.score.instructions[i].is_outline_face())
                        }))
            })
            .filter_map(|layer| {
                let area = marks_area(&self.score, positions.get(&layer)?, self.units);
                let reached: Vec<&'static str> = C9_AREAS
                    .iter()
                    .filter(|(_, least)| area >= least * canvas)
                    .map(|(name, _)| *name)
                    .collect();
                (!reached.is_empty()).then_some((layer, reached))
            })
            .collect()
    }

    /// The layers C9 would lay flat (those it may fill whose marks are not
    /// filled yet), with how far each then stands from the ground in the
    /// strong colors: C9 leaves no texture, so its candidates are not read
    /// from the marks as they are.
    fn find_flat(&self) -> BTreeMap<(usize, usize), f64> {
        let positions = laws::layers(&self.score);
        let marks: BTreeMap<usize, &Vec<usize>> = self
            .c9_layers()
            .into_keys()
            .filter_map(|layer| Some((layer, positions.get(&layer)?)))
            .filter(|(_, marks)| marks.iter().any(|k| !self.score.instructions[*k].filled))
            .collect();
        let mut flat = BTreeMap::new();
        if marks.is_empty() {
            return flat;
        }
        let mut shares = Shares::default();
        for color in &self.vivid {
            let mut score = self.score.clone();
            for position in marks.values().copied().flatten() {
                let instruction = &mut score.instructions[*position];
                paint_instruction(instruction, *color);
                lay_flat(instruction);
            }
            let Some(drawing) = self.painter.drawing(&score, &mut shares) else {
                continue;
            };
            for layer in marks.keys() {
                if let Some(look) = drawing.looks.get(layer) {
                    flat.insert((*layer, index_of(*color)), look.contrast);
                }
            }
        }
        flat
    }

    /// How far a layer C9 fills stands from the ground in a strong color. A
    /// face the estimate does not read still shows its paint, so it is taken
    /// as that far, not as seen.
    fn seen_flat(&self, layer: usize, color: Color) -> f64 {
        self.flat
            .get(&(layer, index_of(color)))
            .copied()
            .or_else(|| self.look(layer, color).map(|look| look.contrast))
            .unwrap_or(1.0)
    }

    /// The layer a layer lies on, but a distant layer of aerial perspective
    /// (B15), which is measured from the ground.
    fn rests_on(&self, layer: usize) -> Option<usize> {
        self.now
            .resting
            .get(&layer)
            .copied()
            .filter(|_| self.fixed.get(&layer).is_none_or(|law| law != "B15"))
    }

    /// The same for what a color is seen against: not a layer the laws stage
    /// fixed (a pattern stays seen against the ground), and not on an object
    /// word, whose box says no color.
    fn seen_against(&self, layer: usize) -> Option<usize> {
        self.rests_on(layer)
            .filter(|on| !self.fixed.contains_key(&layer) && !self.object_labels.contains_key(on))
    }

    /// The color whose paint is farthest from the ground.
    fn farthest(&self) -> Color {
        let ground = self.paint(self.ground()).lab;
        let far = |color: &Color| appearance::distance(self.paint(*color).lab, ground);
        COLORS
            .into_iter()
            .max_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or(Color::Black)
    }

    /// How much of its paint's difference from what is under it a layer keeps
    /// when drawn (0 to 1), from its look in the color farthest from the ground.
    fn strength_of(&self, look: Option<&Look>) -> f64 {
        let ground = self.paint(self.ground()).lab;
        match look {
            Some(look) if look.read => look.lab.map_or(0.0, |lab| {
                let whole = appearance::distance(self.paint(self.farthest()).lab, ground);
                (appearance::distance(lab, ground) / whole).min(1.0)
            }),
            _ => 1.0,
        }
    }

    fn strength(&self, layer: usize) -> f64 {
        self.strength_of(self.look(layer, self.farthest()))
    }

    /// Whether a layer in a color is seen against the layer it lies on, that
    /// one in the colors given: by lightness, or by color alone as a tile is.
    fn seen_on(&self, layer: usize, color: Color, below: &[Color]) -> bool {
        let Some(on) = self.seen_against(layer) else {
            return false;
        };
        let strength = self.strength(layer);
        let ink = self.paint(color).lab;
        !below.is_empty()
            && below
                .iter()
                .all(|under| told_apart(ink, strength, self.under_lab(on, *under)))
    }

    /// A lower layer's color as it is drawn: the ground's when it is too thin
    /// to leave ink, its paint when the estimate does not read it or draws it
    /// in another color (a layer the stage may not recolor shows its first).
    fn under_lab(&self, on: usize, under: Color) -> [f64; 3] {
        let drawn = self.colorable.contains(&on) || self.first_color(on) == Some(under);
        match self.look(on, under) {
            Some(look) if look.read && drawn => {
                look.lab.unwrap_or_else(|| self.paint(self.ground()).lab)
            }
            _ => self.paint(under).lab,
        }
    }

    /// The colors of a layer now.
    fn colors_now(&self, layer: usize) -> Vec<Color> {
        let positions = laws::layers(&self.score);
        layer_colors(
            &self.score,
            positions.get(&layer).map_or(&[][..], Vec::as_slice),
        )
        .into_iter()
        .filter_map(color_named)
        .collect()
    }

    /// The colors an answer may name for a layer: those it is seen in and, on
    /// another layer, the one it has. None for a layer seen in no color.
    fn nameable_colors(&self, layer: usize) -> Vec<&'static str> {
        let seen = self.seen_colors(layer);
        if seen.is_empty() || self.seen_against(layer).is_none() {
            return seen;
        }
        let now = self.colors_now(layer);
        COLORS
            .iter()
            .filter(|color| seen.contains(&color.as_str()) || now.contains(color))
            .map(|color| color.as_str())
            .collect()
    }

    /// The colors a layer is seen in, against the ground or the layer it lies
    /// on in its present color.
    fn seen_colors(&self, layer: usize) -> Vec<&'static str> {
        let below = self
            .seen_against(layer)
            .map_or_else(Vec::new, |on| self.colors_now(on));
        COLORS
            .iter()
            .filter(|color| {
                self.seen(layer, **color) >= VISIBLE || self.seen_on(layer, **color, &below)
            })
            .map(|color| color.as_str())
            .collect()
    }

    /// B19's far layers on the present ground, or `None` when B19 cannot hold
    /// there: it keeps every layer at least seen and its far layers farther
    /// (`B19_MAIN`), so a layer that no color it may take shows leaves it out
    /// (2026-10-25: in the step 3b send most of B19's refusals were such
    /// layers, named or not).
    fn b19_far_layers(&self) -> Option<Vec<usize>> {
        let reach = |layer: usize, need: f64| {
            if self.colorable.contains(&layer) {
                COLORS.iter().any(|color| self.seen(layer, *color) >= need)
            } else {
                self.now
                    .looks
                    .get(&layer)
                    .is_none_or(|look| !look.read || look.contrast >= need)
            }
        };
        if !self.layers().all(|layer| reach(layer, VISIBLE)) {
            return None;
        }
        Some(
            self.nameable()
                .into_iter()
                .filter(|layer| reach(*layer, B19_MAIN))
                .collect(),
        )
    }

    /// The layers seen in `least` colors or more.
    fn seen_in(&self, layers: &[usize], least: usize) -> Vec<usize> {
        layers
            .iter()
            .copied()
            .filter(|layer| self.seen_colors(*layer).len() >= least)
            .collect()
    }

    /// The laws this work can take, in the request's order.
    fn offered(&self) -> Vec<&'static str> {
        let Some(choices) = self.choices() else {
            return Vec::new();
        };
        COLOR_LAWS
            .iter()
            .copied()
            .filter(|law| law_shape(law, &choices).is_some())
            .collect()
    }

    fn handling_of(&self, layer: usize) -> &'static str {
        let positions = laws::layers(&self.score).remove(&layer).unwrap_or_default();
        match positions
            .first()
            .map(|position| self.score.instructions[*position].surface_intensity)
        {
            Some(SurfaceIntensity::Dense) => "dense",
            Some(SurfaceIntensity::Faint) => "faint",
            _ => "temperate",
        }
    }

    /// The Score's layers as the request's tables: the layers the stage may
    /// recolor, then (when there are any) the layers whose color cannot
    /// change, each table its columns and then a row a layer (2026-10-25: a
    /// table instead of a JSON object a row; 2026-12-08 (BII): without the
    /// `neighbors` column, the fixed layers in their own shorter table).
    fn layer_lines(&self, language: ResolvedInstructionLanguage) -> Vec<String> {
        let at = laws::language_index(language);
        let mut rows = vec![MESSAGE_LAYER_COLUMNS.to_owned()];
        let mut fixed_rows = Vec::new();
        for summary in &self.summaries {
            let layer = summary.layer;
            let look = self.now.looks.get(&layer);
            let colorable = self.colorable.contains(&layer);
            let unseen = if colorable {
                let named = self.nameable_colors(layer);
                COLORS
                    .iter()
                    .map(|color| color.as_str())
                    .filter(|color| !named.contains(color))
                    .collect()
            } else {
                Vec::new()
            };
            let line = ColorLayer {
                summary: summary.clone(),
                handling: self.handling_of(layer),
                area: round1(100.0 * look.map_or(0.0, |look| look.ink)),
                contrast: laws::round3(look.map_or(0.0, |look| look.contrast)),
                chroma: laws::round_int(look.map_or(0.0, |look| look.chroma)),
                unseen,
                fixed: self.fixed.get(&layer).cloned(),
                stated: self.stated.get(&layer).cloned(),
            };
            let summary = &line.summary;
            let object = self.object_labels.get(&summary.layer);
            let shape = object.map_or_else(
                || summary.shape.to_owned(),
                |(ja, en)| match language {
                    ResolvedInstructionLanguage::Ja => ja.clone(),
                    ResolvedInstructionLanguage::En => en.clone(),
                },
            );
            let color = if object.is_some() { "" } else { summary.color };
            if !colorable {
                // Keep the same precedence as the decisions in ColorsContext.
                let reason = if line.stated.is_some() {
                    "stated"
                } else if self.boards.contains(&layer) {
                    "board"
                } else if self.held.contains_key(&layer) {
                    "part"
                } else {
                    "plugin"
                };
                fixed_rows.push(laws::table_row(&[
                    json!(summary.layer),
                    json!(shape),
                    json!(color),
                    json!(line.area),
                    json!(line.contrast),
                    json!(line.chroma),
                    json!(reason),
                ]));
                continue;
            }
            rows.push(laws::table_row(&[
                json!(summary.layer),
                json!(shape),
                json!(summary.tool),
                json!(summary.count),
                json!(color),
                json!(summary.filled),
                json!(summary.arranged),
                json!(summary.covered),
                json!(summary.mark_size),
                json!(line.handling),
                json!(line.area),
                json!(line.contrast),
                json!(line.chroma),
                json!(line.unseen),
                json!(line.fixed),
                json!(line.stated),
            ]));
        }
        if !fixed_rows.is_empty() {
            rows.push(String::new());
            rows.push(FIXED_LAYER_HEAD[at].to_owned());
            if !self.boards.is_empty() {
                rows.push(BOARD_NOTE[at].to_owned());
            }
            if !self.held.is_empty() {
                rows.push(PART_NOTE[at].to_owned());
            }
            rows.push(FIXED_LAYER_COLUMNS.to_owned());
            rows.extend(fixed_rows);
        }
        rows
    }

    fn table_lines(&self, at: usize) -> Vec<String> {
        let mut rows = vec![TABLE_COLUMNS.to_owned()];
        rows.extend(self.table(at).iter().map(|row| {
            laws::table_row(&[
                json!(row.name),
                json!(row.paint),
                json!(row.looks),
                json!(row.wheel),
                json!(row.place),
                json!(row.lightness),
                json!(row.chroma),
                json!(row.ground_diff),
                json!(row.same_paint_as),
            ])
        }));
        rows
    }

    /// The laws this work can take and the values each may choose. The schema
    /// the request sends is the same for every work, so the work's choices
    /// are told here (2026-10-25).
    fn choice_lines(&self, at: usize) -> Vec<String> {
        let ja = at == 0;
        let between = if ja { "／" } else { "; " };
        let listed = |value: &Value| {
            value["enum"]
                .as_array()
                .map(|items| {
                    items
                        .iter()
                        .map(|item| match item {
                            Value::String(text) => text.clone(),
                            other => other.to_string(),
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default()
        };
        let optional = |value: &Option<Value>| value.as_ref().map(listed).unwrap_or_default();
        let joined = |layers: &[usize]| {
            layers
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        };
        // A law that names a layer's color offers only the layers seen in
        // enough colors, and C9 only the strong colors each is seen in: every
        // refused color of the efficiency send was one the table listed as
        // unseen (2026-10-25). The check reads the answer as before.
        let unseeable = if ja {
            "なし（この作品では、見える色で塗れる層が無い）"
        } else {
            "none (no layer here can be painted in a seen color)"
        };
        let seen_line = |label: &str, layers: Vec<usize>| {
            if layers.is_empty() {
                unseeable.to_owned()
            } else {
                format!("{label}{}", joined(&layers))
            }
        };
        let choices = self.choices();
        let mut lines = vec![CHOICES_HEAD[at].to_owned()];
        for law in COLOR_LAWS {
            let Some(choices) = choices
                .as_ref()
                .filter(|choices| law_shape(law, choices).is_some())
            else {
                lines.push(format!(
                    "- {law}: {}",
                    if ja {
                        "なし（この作品では当てられない）"
                    } else {
                        "none (this work cannot take it)"
                    }
                ));
                continue;
            };
            let values = match law {
                "B11" | "B16" => seen_line("layer: ", self.seen_in(&self.multi, 2)),
                "B13" => format!("layer: {}", optional(&choices.graded)),
                "B14" => format!("layers: {}", optional(&choices.graded)),
                "B19" => match self.b19_far_layers() {
                    Some(layers) => {
                        let mut line = seen_line("layers: ", layers);
                        // B19 measures every layer from the ground, whatever
                        // it lies on.
                        if self
                            .colorable
                            .iter()
                            .any(|layer| self.seen_against(*layer).is_some())
                        {
                            line.push_str(if ja {
                                "。「layer N の上でだけ」の色は当てない"
                            } else {
                                "; no color listed “only on layer N”"
                            });
                        }
                        line
                    }
                    None => (if ja {
                        "なし（B19 は全ての層が地から見えることを求めるが、今の地では、どの色でも見えない層がある）"
                    } else {
                        "none (B19 needs every layer seen against the ground, and on the present ground some layer is seen in no color)"
                    })
                    .to_owned(),
                },
                "B20" => {
                    // The accent reads as chromatic when drawn (`b20_accent`).
                    let mut accent = self.seen_in(&self.colorable, 1);
                    accent.retain(|layer| {
                        let seen = self.nameable_colors(*layer);
                        WHEEL.iter().any(|color| {
                            seen.contains(&color.as_str())
                                && self.paint(*color).place.is_some()
                                && self
                                    .look(*layer, *color)
                                    .filter(|look| look.read)
                                    .map_or(self.paint(*color).chroma, |look| look.chroma)
                                    >= CHROMATIC
                        })
                    });
                    if accent.is_empty() {
                        unseeable.to_owned()
                    } else {
                        format!(
                            "accent_layer: {}{between}layer: {}",
                            joined(&accent),
                            listed(&choices.nameable)
                        )
                    }
                }
                "C7" => {
                    let layers=self.seen_in(&self.kasane_layers(), 1);
                    let hint=self.kasane_hint(&layers,ja);
                    seen_line("targets: ", layers) + &hint
                },
                "C8" => seen_line(
                    if ja {
                        "assignments の layer: "
                    } else {
                        "assignments' layer: "
                    },
                    self.seen_in(&self.colorable, 1),
                ),
                "C9" => {
                    let pairs: Vec<String> = self
                        .c9_layers()
                        .into_iter()
                        .filter_map(|(layer, areas)| {
                            // Against the ground alone: the tool may turn the
                            // layers below neutral with the same answer.
                            let colors: Vec<&str> = self
                                .vivid
                                .iter()
                                .filter(|color| self.seen_flat(layer, **color) >= VISIBLE)
                                .map(|color| color.as_str())
                                .collect();
                            (!colors.is_empty()).then(|| {
                                format!("{layer} ({}) → {}", areas.join(", "), colors.join(", "))
                            })
                        })
                        .collect();
                    if pairs.is_empty() {
                        unseeable.to_owned()
                    } else {
                        format!(
                            "{}{}",
                            if ja {
                                "layer (area) と color: "
                            } else {
                                "layer (area) and color: "
                            },
                            pairs.join(between)
                        )
                    }
                }
                "D1" | "D5" => {
                    let hues: Vec<String> = self
                        .feasible
                        .get(law)
                        .into_iter()
                        .flatten()
                        .filter_map(|hue| {
                            let layers = self.hue_layers.get(&(law_key(law)?, *hue))?;
                            Some(format!("{hue} → {}", joined(layers)))
                        })
                        .collect();
                    format!(
                        "{}{}",
                        if ja {
                            "hue と layer: "
                        } else {
                            "hue and layer: "
                        },
                        hues.join(between)
                    )
                }
                // The pairs the tool realizes with D2 alone (2026-10-25).
                "D2" if self.d2_alone.is_empty() => (if ja {
                    "なし（この作品では、D2 だけでは道具が成り立たせられない）"
                } else {
                    "none (the tool cannot realize D2 alone in this work)"
                })
                .to_owned(),
                "D2" => {
                    let vivid: Vec<String> = self
                        .d2_alone
                        .iter()
                        .map(|(layer, colors)| format!("{layer} → {}", colors.join(", ")))
                        .collect();
                    format!(
                        "{}{}",
                        if ja {
                            "layer と vivid: "
                        } else {
                            "layer and vivid: "
                        },
                        vivid.join(between)
                    )
                }
                // The pairs grouped by the strong layer (2026-12-08, BII): the
                // same pairs as the check's, one strong layer and its
                // neighbours a group; the answer still names one pair.
                "D3" => {
                    let first = self
                        .pairs
                        .first()
                        .map_or_else(String::new, |(a, b)| format!("{a}-{b}"));
                    let grouped = grouped_pairs(&self.pairs, between);
                    if ja {
                        format!(
                            "pair（強い色の層-隣の層。下は強い色の層ごとに隣の層をまとめた。答えの pair は \"{first}\" のように 1 組で書く）: {grouped}"
                        )
                    } else {
                        format!(
                            "pair (strong layer-neighbour; below, each strong layer with its neighbours; write the answer's pair as one pair, such as \"{first}\"): {grouped}"
                        )
                    }
                }
                "D4" => {
                    let layers = self.seen_in(&self.handling_layers(), 1);
                    if layers.len() < 2 {
                        unseeable.to_owned()
                    } else {
                        format!(
                            "{}{}",
                            if ja {
                                "layers の layer（2 つ以上）: "
                            } else {
                                "layers' layer (two or more): "
                            },
                            joined(&layers)
                        )
                    }
                }
                "D6" => seen_line("layer: ", self.seen_in(&self.scatter_small, 2)),
                "D7" => format!("level: {}", optional(&choices.levels)),
                // B17 and B18 choose no layer.
                _ => (if ja {
                    "当てられる（層は選ばない）"
                } else {
                    "can be taken (no layer to choose)"
                })
                .to_owned(),
            };
            let held = if !self.already.contains(&law) {
                ""
            } else if ja {
                "（この画ですでに成り立っている。主には選べない）"
            } else {
                " (already holds in this picture; it cannot be the main law)"
            };
            lines.push(format!("- {law}: {values}{held}"));
        }
        lines.push(match (ja, self.ground_free()) {
            (true, true) => "地: 選べる（ground に書く。記述は地の色を言っていない）。".to_owned(),
            (true, false) => "地: 記述が言った色なので替えない（ground は書かない）。".to_owned(),
            (false, true) => "Ground: it may be chosen (write it in ground; the description does not state it).".to_owned(),
            (false, false) => "Ground: in a color the description states, so it does not change (leave ground out).".to_owned(),
        });
        let sourced = self.offered().iter().any(|law| SOURCE_LAWS.contains(law));
        let paintable = seen_line("", self.seen_in(&self.colorable, 1));
        lines.push(match (ja, sourced) {
            (true, true) => format!("colors の layer（B17〜B20 を使う時）: {paintable}"),
            (true, false) => "colors: 書かない（この作品は B17〜B20 を取れない）。".to_owned(),
            (false, true) => format!("colors' layer (with B17 to B20): {paintable}"),
            (false, false) => "colors: leave it out (this work cannot take B17 to B20).".to_owned(),
        });
        let seen: Vec<String> = self
            .colorable
            .iter()
            .filter_map(|layer| {
                let (ground, above): (Vec<&str>, Vec<&str>) =
                    self.nameable_colors(*layer).into_iter().partition(|name| {
                        color_named(name).is_some_and(|color| self.seen(*layer, color) >= VISIBLE)
                    });
                let mut line = ground.join(", ");
                if let Some(on) = self.seen_against(*layer).filter(|_| !above.is_empty()) {
                    let above = above.join(", ");
                    line.push_str(&if ja {
                        format!("（layer {on} の上でだけ: {above}）")
                    } else {
                        format!(" (only on layer {on}: {above})")
                    });
                }
                (!line.is_empty()).then(|| format!("{layer} → {}", line.trim_start()))
            })
            .collect();
        if !seen.is_empty() {
            lines.push(format!(
                "{}{}",
                if ja {
                    "名指せる色（答えが層の色を名指す時は、その層の色から選ぶ。「layer N の上でだけ」の色は、地からは見えず、下の layer N が今の色の時に見える色か、その層の今の色）: "
                } else {
                    "Colors that may be named (when the answer names a layer's color, take one of that layer's; the colors “only on layer N” are not seen against the ground: they are seen while layer N below keeps its present color, or are the layer's own present color): "
                },
                seen.join(between)
            ));
        }
        let hidden: Vec<usize> = self
            .colorable
            .iter()
            .copied()
            .filter(|layer| self.seen_colors(*layer).is_empty())
            .collect();
        if !hidden.is_empty() {
            lines.push(if ja {
                format!(
                    "どの色でも見えない層: {}（色を名指さない。今の色のまま残る）",
                    joined(&hidden)
                )
            } else {
                format!(
                    "Layers seen in no color: {} (name no color for them; they keep their present colors)",
                    joined(&hidden)
                )
            });
        }
        lines
    }

    fn table(&self, at: usize) -> Vec<ColorRow> {
        let ground = self.paint(self.ground()).lightness;
        self.paints
            .iter()
            .map(|paint| ColorRow {
                name: paint.color.as_str(),
                paint: paint.name.clone(),
                looks: paint.looks(at),
                wheel: paint
                    .place
                    .map_or(ACHROMATIC_WHEEL[at], |place| TWELVE[twelve(place)][at]),
                place: paint.place,
                lightness: laws::round2(paint.lightness),
                chroma: laws::round_int(paint.chroma),
                ground_diff: laws::round2((paint.lightness - ground).abs()),
                same_paint_as: self
                    .paints
                    .iter()
                    .filter(|other| other.color != paint.color && other.rgb == paint.rgb)
                    .map(|other| other.color.as_str())
                    .collect(),
            })
            .collect()
    }

    fn message(&self, description: &str, language: ResolvedInstructionLanguage) -> String {
        let at = laws::language_index(language);
        let ja = at == 0;
        let ground = self.ground().as_str();
        let mut lines: Vec<String> = Vec::new();
        lines.push(if ja { "## 記述" } else { "## Description" }.to_owned());
        lines.push(description.to_owned());
        lines.push(String::new());
        lines.push(
            if ja {
                "## 記述の色（道具が決めた。替えない）"
            } else {
                "## Stated colors (decided by the tool; they do not change)"
            }
            .to_owned(),
        );
        let positions = laws::layers(&self.score);
        let mut stated: Vec<String> = self
            .stated
            .iter()
            .map(|(layer, word)| {
                let names: Vec<&str> = layer_colors(
                    &self.score,
                    positions.get(layer).map_or(&[][..], Vec::as_slice),
                )
                .into_iter()
                .collect();
                if ja {
                    format!("- layer {layer}: 「{word}」（{}）", names.join("・"))
                } else {
                    format!("- layer {layer}: “{word}” ({})", names.join(", "))
                }
            })
            .collect();
        if let Some(word) = &self.stated_ground {
            stated.push(if ja {
                format!("- 地: 「{word}」（{ground}）")
            } else {
                format!("- ground: “{word}” ({ground})")
            });
        }
        if stated.is_empty() {
            stated.push(if ja { "- なし" } else { "- none" }.to_owned());
        }
        lines.extend(stated);
        lines.push(String::new());
        let ink: f64 = self
            .now
            .looks
            .values()
            .map(|look| look.ink)
            .sum::<f64>()
            .min(1.0);
        lines.push(if ja {
            format!(
                "## 画面（今の画の見積もり）: 層の痕が {}%、地が {}%",
                round1(100.0 * ink),
                round1(100.0 * (1.0 - ink))
            )
        } else {
            format!(
                "## Canvas (estimated from the picture now): the layers' marks {}%, the ground {}%",
                round1(100.0 * ink),
                round1(100.0 * (1.0 - ink))
            )
        });
        lines.push(String::new());
        lines.push(
            if ja {
                "## 楽譜の層（配色の前）"
            } else {
                "## The Score's layers (before the colors)"
            }
            .to_owned(),
        );
        lines.extend(self.layer_lines(language));
        if !self.object_labels.is_empty() {
            lines.push(match language {
                ResolvedInstructionLanguage::Ja => "shape が ｛名｝ の層は物の語（見えない四角の中の絵）。色の引数か主の色があるとき色を替えられる。色の欄が空でも、箱の仮の黒を描いた色として数えない。".to_owned(),
                ResolvedInstructionLanguage::En => "A layer whose shape is {name} is an object word (a picture inside an invisible square). Recolor it when its definition has a color parameter or a primary color. An empty color cell does not count the box's placeholder black as a drawn color.".to_owned(),
            });
        }
        lines.push(String::new());
        let table = self.table(at);
        let row = table.iter().find(|row| row.name == ground);
        let paint = row.and_then(|row| row.paint.clone());
        let looks = row.map_or(String::new(), |row| row.looks.clone());
        lines.push(match (ja, paint) {
            (true, Some(paint)) => format!("## 地: {ground}（{paint}、{looks}）"),
            (true, None) => format!("## 地: {ground}（{looks}）"),
            (false, Some(paint)) => format!("## Ground: {ground} ({paint}, {looks})"),
            (false, None) => format!("## Ground: {ground} ({looks})"),
        });
        lines.push(String::new());
        lines.push(TABLE_HEAD[at].to_owned());
        lines.extend(self.table_lines(at));
        lines.push(String::new());
        lines.extend(self.choice_lines(at));
        lines.join("\n")
    }
}

/// The system text: the stage's rules and everything the request shows that
/// is the same for every work (the tables' legends, the color wheel, the
/// laws, the whole answer's example and the answer's rule). It comes first
/// and does not change, so that a provider can keep it from one request to
/// the next (2026-10-25).
fn system(language: ResolvedInstructionLanguage) -> String {
    let at = laws::language_index(language);
    let ja = at == 0;
    let mut lines: Vec<String> = vec![[SYSTEM_JA, SYSTEM_EN][at].to_owned(), String::new()];
    lines.push(if ja {
        format!("{}{}", LAYER_NOTE[at], FACTS_NOTE[at])
    } else {
        format!("{} {}", LAYER_NOTE[at], FACTS_NOTE[at])
    });
    lines.push(String::new());
    lines.push(TABLE_NOTE[at].to_owned());
    lines.push(String::new());
    lines.push(WHEEL_NOTE[at].to_owned());
    lines.push(String::new());
    lines.push(
        if ja {
            "## 配色の法則の一覧（18）"
        } else {
            "## The color laws (18)"
        }
        .to_owned(),
    );
    let labels = if ja {
        ["法則: ", "選ぶもの: ", "例: "]
    } else {
        ["Law: ", "Choose: ", "Example: "]
    };
    for (law, text) in &LAW_TEXTS {
        lines.push(if ja {
            format!("### {law} {}（{}）", text.name[0], text.family[0])
        } else {
            format!("### {law} {} ({})", text.name[1], text.family[1])
        });
        lines.push(format!("{}{}", labels[0], text.law[at]));
        lines.push(format!("{}{}", labels[1], text.choose[at]));
        if let Some(example) = text.example {
            lines.push(format!("{}{}", labels[2], example[at]));
        }
    }
    lines.push(String::new());
    lines.push(
        if ja {
            "## 答え全体の例（この作品と別の記述）"
        } else {
            "## A whole answer (for another description)"
        }
        .to_owned(),
    );
    let labels = if ja {
        ["記述: ", "層:", "答え: "]
    } else {
        ["Description: ", "Layers:", "Answer: "]
    };
    lines.push(format!("{}{}", labels[0], EXAMPLE_DESCRIPTION[at]));
    lines.push(labels[1].to_owned());
    lines.extend(EXAMPLE_LAYERS.iter().map(|layer| (*layer).to_owned()));
    lines.push(format!("{}{}", labels[2], EXAMPLE_ANSWER[at]));
    lines.push(String::new());
    lines.push(RULE[at].to_owned());
    lines.join("\n")
}

/// The answer's schema for this work: the main law among the laws that do not
/// already hold, the laws, the ground when the description does not state it,
/// the layers' colors for B17 to B20 and the reason. The check reads the
/// answer against it.
#[must_use]
pub fn colors_response_schema(context: &ColorsContext) -> Value {
    let given: Vec<(&'static str, Value)> = context
        .choices()
        .map(|choices| {
            COLOR_LAWS
                .iter()
                .filter_map(|law| law_shape(law, &choices).map(|schema| (*law, schema)))
                .collect()
        })
        .unwrap_or_default();
    let main: Vec<&'static str> = given
        .iter()
        .map(|(law, _)| *law)
        .filter(|law| !context.already.contains(law))
        .collect();
    let colors = given
        .iter()
        .any(|(law, _)| SOURCE_LAWS.contains(law))
        .then(|| layer_enum(&context.colorable));
    // The ground a description does not state may be chosen (2026-10-21).
    answer_schema(given, &main, context.ground_free(), colors)
}

/// The answer's schema as the request sends it: every color law, the ground
/// and the layers' colors, their values open. It is the same for every work,
/// so that a provider can keep it with the system text; the message tells the
/// work's choices, and the check narrows the answer to them
/// (`colors_response_schema`, 2026-10-25).
#[must_use]
pub fn colors_request_schema() -> Value {
    let given: Vec<(&'static str, Value)> = COLOR_LAWS
        .iter()
        .filter_map(|law| law_shape(law, &ColorChoices::open()).map(|schema| (*law, schema)))
        .collect();
    answer_schema(given, &COLOR_LAWS, true, Some(open_layer()))
}

fn answer_schema(
    given: Vec<(&'static str, Value)>,
    main: &[&'static str],
    ground: bool,
    colors: Option<Value>,
) -> Value {
    let mut laws = Map::new();
    let mut order = Vec::new();
    for (law, schema) in given {
        laws.insert(law.to_owned(), schema);
        order.push(law);
    }
    let mut properties = Map::new();
    properties.insert(
        "main_law".to_owned(),
        json!({"type": "string", "enum": main}),
    );
    properties.insert(
        "laws".to_owned(),
        json!({"type": "object", "propertyOrdering": order, "properties": laws}),
    );
    let mut ordering = vec!["main_law", "laws"];
    if ground {
        properties.insert("ground".to_owned(), color_enum());
        ordering.push("ground");
    }
    if let Some(layer) = colors {
        properties.insert(
            "colors".to_owned(),
            json!({
                "type": "object",
                "properties": {"layers": {"type": "array", "items": {
                    "type": "object",
                    "properties": {"layer": layer, "color": color_enum()},
                    "required": ["layer", "color"]
                }}},
                "required": ["layers"]
            }),
        );
        ordering.push("colors");
    }
    properties.insert("reason".to_owned(), json!({"type": "string"}));
    ordering.push("reason");
    json!({
        "type": "object",
        "propertyOrdering": ordering,
        "properties": properties,
        "required": ["main_law", "laws", "reason"]
    })
}

/// Build the `choose_colors` request for a work. It fails when the work has
/// no law to take as the main law: there is nothing to choose.
pub fn build_colors_prompt(
    description: &str,
    context: &ColorsContext,
    language: ResolvedInstructionLanguage,
    limits: PromptLimits,
) -> Result<LlmPrompt, PromptError> {
    crate::prompts::require_nonempty("description", description)?;
    crate::prompts::require_within("description", description.len(), limits.max_source_bytes)?;
    // The work's own schema tells whether there is a main law to choose; the
    // request sends the schema that is the same for every work (2026-10-25).
    if colors_response_schema(context)["properties"]["main_law"]["enum"]
        .as_array()
        .is_none_or(Vec::is_empty)
    {
        return Err(PromptError::EmptyField { field: "colors" });
    }
    crate::prompts::finish_prompt(LlmPrompt {
        schema_id: crate::prompts::LLM_PROMPT_SCHEMA_ID.to_owned(),
        prompt_id: COLORS_PROMPT_ID.to_owned(),
        stage: LlmStage::ChooseColors,
        action_name: LlmStage::ChooseColors.action_name().to_owned(),
        instruction_language: language,
        system: system(language),
        message: context.message(description, language),
        response_schema: colors_request_schema(),
        prompt_digest: String::new(),
        saijiki_asset_id: None,
        saijiki_asset_digest: None,
        macro_catalog_digest: None,
        base_source_digest: None,
        base_compiler_lock_digest: None,
        images: Vec::new(),
    })
}

/// The request again with the tool's reply to the answer it refused: the
/// original message and the latest reason only, as the prototype resent it
/// (the laws stage also repeats the refused answer; this stage does not).
pub(crate) fn with_colors_feedback(
    prompt: LlmPrompt,
    refusal: &Refusal,
    limits: PromptLimits,
) -> Result<LlmPrompt, PromptError> {
    laws::with_laws_feedback(prompt, refusal, None, &[], limits)
}

// --- the answer --------------------------------------------------------------------------------

/// A note the tool keeps about how it applied the color laws.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ColorNote {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<&'static str>,
}

/// A conformed answer.
#[derive(Clone, Debug, PartialEq)]
struct Answer {
    main_law: String,
    laws: BTreeMap<&'static str, Value>,
    /// The layers' colors, read only with one of B17 to B20.
    colors: Option<Vec<(usize, Color)>>,
}

fn law_key(law: &str) -> Option<&'static str> {
    COLOR_LAWS.iter().copied().find(|found| *found == law)
}

fn color_of(value: &Value) -> Option<Color> {
    value.as_str().and_then(color_named)
}

fn list_layers(value: &Value) -> Vec<usize> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(layer_number)
        .collect()
}

fn target_layers(value: &Value) -> Vec<usize> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|target| layer_number(&target["layer"]))
        .collect()
}

/// The layers a law names, as the prototype collected them for a law that
/// names one layer twice; D4 and D6 too, which it did not check.
fn law_layers(law: &str, value: &Value) -> Vec<usize> {
    match law {
        "B11" | "B13" | "B16" | "D6" => target_layers(&value["targets"]),
        "B14" | "B19" => list_layers(&value["layers"]),
        "B20" => vec![layer_number(&value["accent_layer"])],
        "C7" => list_layers(&value["targets"]),
        "C8" => target_layers(&value["assignments"]),
        "D4" => target_layers(&value["layers"]),
        _ => Vec::new(),
    }
}

/// The two layers of a D3 pair, `"strong-partner"`.
fn pair_of(value: &Value) -> Option<(usize, usize)> {
    let (strong, partner) = value["pair"].as_str()?.split_once('-')?;
    Some((strong.parse().ok()?, partner.parse().ok()?))
}

/// The one layer a law names by its `layer` (C9, D1, D2, D5, B20's base).
fn one_layer(answer: &Answer, law: &str) -> Option<usize> {
    answer
        .laws
        .get(law)
        .map(|value| layer_number(&value["layer"]))
}

/// The layers an answer recolors, each by the first law that names it.
fn named(answer: &Answer) -> BTreeMap<usize, &'static str> {
    let mut out: BTreeMap<usize, &'static str> = BTreeMap::new();
    for (layer, _) in answer.colors.iter().flatten() {
        out.entry(*layer).or_insert("colors");
    }
    for law in ["B11", "B16", "D6"] {
        if let Some(value) = answer.laws.get(law) {
            for layer in target_layers(&value["targets"]) {
                out.entry(layer).or_insert(law);
            }
        }
    }
    if let Some(value) = answer.laws.get("C8") {
        for layer in target_layers(&value["assignments"]) {
            out.entry(layer).or_insert("C8");
        }
    }
    if let Some(value) = answer.laws.get("C7") {
        for layer in list_layers(&value["targets"]) {
            out.entry(layer).or_insert("C7");
        }
    }
    if let Some((_, partner)) = answer.laws.get("D3").and_then(pair_of) {
        out.entry(partner).or_insert("D3");
    }
    if let Some(value) = answer.laws.get("D4") {
        for layer in target_layers(&value["layers"]) {
            out.entry(layer).or_insert("D4");
        }
    }
    for law in ["D2", "C9"] {
        if let Some(layer) = one_layer(answer, law) {
            out.entry(layer).or_insert(law);
        }
    }
    out
}

/// The layers that are the rows of one board: two or more in order, each one
/// row of the same tiles in two colors in turn, laid under the one before and
/// beginning with the other color. A color given to one row would break the
/// alternation of the board, so the stage recolors none.
fn board_rows(score: &Score) -> BTreeSet<usize> {
    let layers = laws::layers(score);
    let row = |layer: usize| -> Option<(&Instruction, [f64; 4], [Color; 2])> {
        let [position] = layers.get(&layer)?.as_slice() else {
            return None;
        };
        let instruction = &score.instructions[*position];
        let one_row = matches!(
            laws::recipe(instruction),
            Some(inku_score::ResolvedPlacementRecipe::Grid { rows: 1, .. })
        );
        let cycle = instruction.arrangement.as_ref()?.color_cycle.as_slice();
        let [a, b] = cycle else { return None };
        one_row.then_some((instruction, laws::anchor_region(instruction)?, [*a, *b]))
    };
    let mut found = BTreeSet::new();
    for layer in layers.keys().copied() {
        let (Some((above, over, [a, b])), Some((below, under, cycle))) =
            (row(layer), row(layer + 1))
        else {
            continue;
        };
        let near = |x: f64, y: f64| (x - y).abs() < 1e-5;
        if cycle == [b, a]
            && above.primitive == below.primitive
            && above.size == below.size
            && count_of(above) == count_of(below)
            && near(over[0], under[0])
            && near(over[2], under[2])
            && near(over[3], under[1])
        {
            found.extend([layer, layer + 1]);
        }
    }
    found
}

fn filled_tile(mark: &Instruction) -> bool {
    mark.filled && matches!(mark.primitive, Primitive::Square | Primitive::Triangle)
}

/// Keep actual lightness in the prompt. The per-paint estimates used for
/// checks can credit color separation on the fixed rows of a filled board.
fn see_boards(
    boards: &BTreeSet<usize>,
    score: &Score,
    paints: &[Paint],
    now: &mut Drawing,
    by_color: &mut [Drawing],
) {
    let ground = &paints[index_of(score.background)];
    let layers = laws::layers(score);
    for layer in boards {
        let positions = &layers[layer];
        let tiles = positions
            .iter()
            .all(|&p| filled_tile(&score.instructions[p]));
        let mut lightness = 0.0_f64;
        let mut contrast = 0.0_f64;
        for color in layer_colors(score, positions)
            .into_iter()
            .filter_map(color_named)
        {
            let paint = &paints[index_of(color)];
            lightness = lightness.max((paint.lightness - ground.lightness).abs());
            if tiles {
                contrast = contrast.max(laws::tile_contrast(paint.lab, ground.lab));
            }
        }
        if let Some(look) = now.looks.get_mut(layer) {
            look.contrast = lightness;
        }
        for drawing in &mut *by_color {
            if let Some(look) = drawing.looks.get_mut(layer) {
                look.contrast = contrast.max(lightness);
            }
        }
    }
}

/// Why a layer's color is kept, in both languages.
fn kept_because(context: &ColorsContext, layer: usize) -> Option<(String, String)> {
    if let Some(word) = context.stated.get(&layer) {
        return Some((
            format!("記述が言った色（「{word}」）"),
            format!("in a color the description states (“{word}”)"),
        ));
    }
    if context.boards.contains(&layer) {
        return Some((
            "二色の盤の行".to_owned(),
            "a row of a board of two colors".to_owned(),
        ));
    }
    if let Some(held) = context.held.get(&layer) {
        let (ja, en) = match held {
            Held::Ground => ("地の色の線や面", "a line or an area in the ground's color"),
            Held::Veil => (
                "下の色が透ける幕",
                "a see-through veil over the color under it",
            ),
            Held::Beneath => (
                "別の色の線の下に引いた線",
                "a line under a line of another color",
            ),
            Held::Point => ("物の上の小さな点", "a small point on another layer"),
        };
        return Some((ja.to_owned(), en.to_owned()));
    }
    context.plugins.contains(&layer).then(|| {
        (
            "情景の語の色".to_owned(),
            "a plugged-in shape whose color cannot change".to_owned(),
        )
    })
}

/// A gradation (B13, B14) runs through three marks or more.
fn few_marks(law: &str, layer: usize, instruction: &Instruction) -> Result<(), Refusal> {
    let count = count_of(instruction);
    if u64::from(count) >= GRADED_MARKS {
        return Ok(());
    }
    Err(refusal(
        "few_marks",
        format!("{law}: layer {layer} の痕は {count} 個。薄れの推移には3個以上の痕が要る"),
        format!("{law}: layer {layer} has {count} marks; a gradation needs three or more"),
    ))
}

/// D1's and D5's main hue on the layer the answer puts it on: one the tool
/// found a combination for (the schema's hues each fit some layer).
fn hue_on_layer(
    laws: &BTreeMap<&'static str, Value>,
    context: &ColorsContext,
) -> Result<(), Refusal> {
    for law in ["D1", "D5"] {
        let Some(value) = laws.get(law) else {
            continue;
        };
        let Some(hue) = WHEEL
            .iter()
            .map(|hue| hue.as_str())
            .find(|hue| value["hue"].as_str() == Some(*hue))
        else {
            continue;
        };
        let layer = layer_number(&value["layer"]);
        let fit = context
            .hue_layers
            .get(&(law, hue))
            .map_or(&[][..], Vec::as_slice);
        if !fit.contains(&layer) {
            let names: Vec<String> = fit.iter().map(ToString::to_string).collect();
            let (ja, en) = if names.is_empty() {
                (
                    format!("この地では {hue} はどの層にも置けない"),
                    format!("on this ground {hue} fits no layer"),
                )
            } else {
                (
                    format!("{hue} を置ける層は {}", names.join("・")),
                    format!("the layers that can take {hue} are {}", names.join(", ")),
                )
            };
            return Err(refusal(
                "hue_layer",
                format!(
                    "{law}: 主の色相 {hue} を layer {layer} に置くと、決まりを満たし、どの層も地から見える色の組が無い。{ja}"
                ),
                format!(
                    "{law}: with the main hue {hue} on layer {layer}, no combination keeps the rule with every layer seen; {en}"
                ),
            ));
        }
    }
    Ok(())
}

/// D2's vivid color on the layer the answer makes the most vivid: one that
/// layer may take (a stated layer only its own).
fn vivid_on_layer(
    laws: &BTreeMap<&'static str, Value>,
    context: &ColorsContext,
) -> Result<(), Refusal> {
    let Some(value) = laws.get("D2") else {
        return Ok(());
    };
    let Some(vivid) = value["vivid"].as_str() else {
        return Ok(());
    };
    let layer = layer_number(&value["layer"]);
    let choices = context.d2_choices();
    let allowed = choices.get(&layer).map_or(&[][..], Vec::as_slice);
    if allowed.contains(&vivid) {
        return Ok(());
    }
    Err(refusal(
        "d2_layer",
        format!(
            "D2: layer {layer} は {vivid} にできない（記述が色を言った層は、その色だけ）。layer {layer} の鮮やかな色にできるのは {}",
            allowed.join("・")
        ),
        format!(
            "D2: layer {layer} cannot take {vivid} (a layer whose color the description states, only that color); layer {layer} can take {}",
            allowed.join(", ")
        ),
    ))
}

/// The ground an answer changes the work to, `None` when it keeps the ground
/// (2026-10-21). A ground the description states does not change.
fn chosen_ground(answer: &Value, context: &ColorsContext) -> Result<Option<Color>, Refusal> {
    let Some(ground) = answer.get("ground").and_then(color_of) else {
        return Ok(None);
    };
    if ground == context.ground() {
        return Ok(None);
    }
    if let Some(word) = &context.stated_ground {
        return Err(refusal(
            "ground_stated",
            format!("地は記述が言った色（「{word}」）なので替えない。ground を外す"),
            format!(
                "the ground is in a color the description states (“{word}”), so it does not change; leave ground out"
            ),
        ));
    }
    Ok(Some(ground))
}

/// Whether a paint drawn at a strength on a color is told from it: by
/// lightness, or by color alone as a tile is.
fn told_apart(ink: [f64; 3], strength: f64, under: [f64; 3]) -> bool {
    let drawn = [0, 1, 2].map(|k| under[k] + strength * (ink[k] - under[k]));
    laws::tile_contrast(drawn, under) >= VISIBLE
}

/// Whether each color of a layer is told apart from each of the layer under it.
fn all_apart(apart: &[[bool; 9]; 9], top: &[Color], below: &[Color]) -> bool {
    top.iter().all(|color| {
        below
            .iter()
            .all(|under| apart[index_of(*color)][index_of(*under)])
    })
}

/// A new ground that hides a layer seen on the work's ground (2026-10-21): a
/// layer the stage may not recolor (a stated color, a plugged-in shape), or a
/// pattern (C2) the answer does not recolor, would stay unseen.
fn ground_hides(
    context: &ColorsContext,
    on: &ColorsContext,
    answer: &Answer,
) -> Result<(), Refusal> {
    let Some(from) = on.ground_from else {
        return Ok(());
    };
    let named = named(answer);
    let positions = laws::layers(&context.score);
    for layer in context.layers() {
        // A layer on other layers is seen against them.
        if context.now.resting.contains_key(&layer) {
            continue;
        }
        let pattern = context.fixed.get(&layer).is_some_and(|law| law == "C2");
        let reason = match kept_because(context, layer) {
            Some(reason) => reason,
            None if pattern && !named.contains_key(&layer) => {
                ("文様（C2）".to_owned(), "a pattern (C2)".to_owned())
            }
            None => continue,
        };
        let colors = layer_colors(
            &context.score,
            positions.get(&layer).map_or(&[][..], Vec::as_slice),
        );
        for color in colors.into_iter().filter_map(color_named) {
            let was = context.seen(layer, color);
            let now = on.seen(layer, color);
            if was >= VISIBLE && now < VISIBLE {
                let (ground, before) = (on.ground().as_str(), from.as_str());
                return Err(refusal(
                    "ground_hides",
                    format!(
                        "地を {ground} にすると、layer {layer}（{}、{}）が地から見えなくなる（描いた明るさの差 {before} の上で {was:.2}、{ground} の上で {now:.2}）。この層は色を替えられないので、別の地にするか地を替えない",
                        reason.0,
                        color.as_str()
                    ),
                    format!(
                        "on a {ground} ground, layer {layer} ({}, {}) would not be seen (a drawn lightness difference of {was:.2} on {before}, {now:.2} on {ground}); its color cannot change, so take another ground or keep it",
                        reason.1,
                        color.as_str()
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Read an answer and check it against the request's schema (`context`) and
/// the prototype's rules on the work as the answer leaves its ground (`on`).
fn check(
    answer: &Value,
    context: &ColorsContext,
    on: &ColorsContext,
) -> Result<(Answer, Vec<ColorNote>), Refusal> {
    let schema = colors_response_schema(context);
    conform(answer, &schema, "answer")?;
    let allowed = &schema["properties"]["laws"]["properties"];
    let given = answer["laws"].as_object().cloned().unwrap_or_default();
    let main_law = answer["main_law"].as_str().unwrap_or_default().to_owned();
    let mut notes = Vec::new();
    let mut laws: BTreeMap<&'static str, Value> = BTreeMap::new();
    if given.is_empty() {
        return Err(refusal(
            "no_laws",
            "laws が空。主の配色の法則を入れる".to_owned(),
            "laws is empty; put the main color law in it".to_owned(),
        ));
    }
    for (law, value) in &given {
        let Some(key) = law_key(law).filter(|key| allowed.get(*key).is_some()) else {
            return Err(refusal(
                "unknown_law",
                format!(
                    "{law} はこの作品の配色の段では使えない（当てる層が無いか、配色の段の法則でない）"
                ),
                format!(
                    "{law} cannot be used in this work's color stage (no layer can take it, or it is no color law)"
                ),
            ));
        };
        laws.insert(key, value.clone());
    }
    if !laws.keys().any(|law| *law == main_law) {
        return Err(refusal(
            "main_absent",
            format!("主の配色の法則 {main_law} が laws に無い"),
            format!("the main color law {main_law} is not in laws"),
        ));
    }
    if laws
        .get("B18")
        .is_some_and(|value| value["use"] != Value::Bool(true))
    {
        return Err(refusal(
            "use_false",
            "B18 の use は true にする（使わないなら laws から外す）".to_owned(),
            "B18's use is true (drop it from laws to leave it out)".to_owned(),
        ));
    }
    let colors: Option<Vec<(usize, Color)>> =
        answer["colors"]["layers"].as_array().map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    Some((layer_number(&entry["layer"]), color_of(&entry["color"])?))
                })
                .collect()
        });
    // The layers' colors are read only with a law that takes them.
    let colors = if colors.is_some() && !laws.keys().any(|law| SOURCE_LAWS.contains(law)) {
        notes.push(ColorNote {
            code: "colors_unread",
            layer: None,
            color: None,
        });
        None
    } else {
        colors
    };
    if colors.is_some() && laws.contains_key("C8") {
        return Err(refusal(
            "two_sources",
            "色の元は一つ。colors と C8 を両方は使えない".to_owned(),
            "one source of colors: colors and C8 cannot both be used".to_owned(),
        ));
    }
    for (law, value) in &laws {
        let layers = law_layers(law, value);
        let distinct: BTreeSet<&usize> = layers.iter().collect();
        if distinct.len() != layers.len() {
            return Err(refusal(
                "named_twice",
                format!("{law} が同じ層を二度名指している"),
                format!("{law} names the same layer twice"),
            ));
        }
    }
    if let (Some(d1), Some(d5)) = (laws.get("D1"), laws.get("D5"))
        && (d1["hue"] != d5["hue"] || d1["layer"] != d5["layer"])
    {
        return Err(refusal(
            "two_hues",
            "D1 と D5 の主の色相か、それを置く層が違う。主の色相とその層は一つ".to_owned(),
            "D1 and D5 name different main hues or layers for it; the main hue and its layer are one".to_owned(),
        ));
    }
    hue_on_layer(&laws, on)?;
    vivid_on_layer(&laws, on)?;
    let answer = Answer {
        main_law,
        laws,
        colors,
    };
    // A layer named with exactly the one color it has keeps it.
    let mut keeps: BTreeMap<usize, Color> = BTreeMap::new();
    for (layer, color) in answer.colors.iter().flatten() {
        keeps.entry(*layer).or_insert(*color);
    }
    if let (Some(vivid), Some(layer)) = (
        answer
            .laws
            .get("D2")
            .and_then(|value| color_of(&value["vivid"])),
        one_layer(&answer, "D2"),
    ) {
        keeps.entry(layer).or_insert(vivid);
    }
    let positions = laws::layers(&context.score);
    for (layer, law) in named(&answer) {
        let Some((ja, en)) = kept_because(context, layer) else {
            continue;
        };
        let now = layer_colors(
            &context.score,
            positions.get(&layer).map_or(&[][..], Vec::as_slice),
        );
        let same = keeps
            .get(&layer)
            .is_some_and(|color| now.len() == 1 && now.contains(color.as_str()));
        if !same {
            return Err(refusal(
                "kept_color",
                format!("layer {layer} は{ja}なので、{law} で色を替えない"),
                format!("layer {layer} is {en}, so {law} does not recolor it"),
            ));
        }
    }
    Ok((answer, notes))
}

/// What the color laws left: the Score and what the print writes of it.
#[derive(Clone, Debug)]
struct Painted {
    score: Score,
    notes: Vec<ColorNote>,
    /// Colors in turn (the colors, and whether they shift once).
    cycles: BTreeMap<usize, (Vec<Color>, bool)>,
    fades: BTreeMap<usize, FadeDirection>,
    handled: BTreeSet<usize>,
    filled: BTreeSet<usize>,
    /// The colors a kasane lays under a layer, from the lowest.
    kasane: BTreeMap<usize, Vec<Color>>,
}

/// How the tool ranks colors it chooses: the estimated harmony (nine
/// decimals), then how many layers change.
type SearchKey = (f64, usize);

/// The tool applying one answer to a copy of the Score.
struct Painting<'a> {
    context: &'a ColorsContext,
    answer: &'a Answer,
    /// A trial of a value the tool decides: no layer is drawn again.
    trial: bool,
    out: Painted,
    tool_assigned: BTreeSet<usize>,
    chosen_by_answer: BTreeSet<usize>,
    /// C7's targets that keep their own color on top (`outer_merges`).
    own_outer: BTreeSet<usize>,
    /// The layers whose handling, size or surface changed, drawn again, and
    /// the first color of each layer it was drawn with.
    redrawn: Option<Drawing>,
    redrawn_first: BTreeMap<usize, Color>,
    /// The strength of each layer drawn again.
    strengths: BTreeMap<usize, f64>,
    /// The colors each layer had before the colors.
    before: std::borrow::Cow<'a, BTreeMap<usize, Vec<Color>>>,
    positions: BTreeMap<usize, Vec<usize>>,
}

/// What every `Painting` of one context starts from: the instruction positions
/// of each layer, and the colors each layer had, both read from the context's
/// own Score. A run of trials makes it once.
struct Beginning {
    positions: BTreeMap<usize, Vec<usize>>,
    before: BTreeMap<usize, Vec<Color>>,
}

impl Beginning {
    fn of(context: &ColorsContext) -> Self {
        let positions = laws::layers(&context.score);
        let before = context
            .layers()
            .map(|layer| {
                let colors = layer_colors(
                    &context.score,
                    positions.get(&layer).map_or(&[][..], Vec::as_slice),
                )
                .into_iter()
                .filter_map(color_named)
                .collect();
                (layer, colors)
            })
            .collect();
        Self { positions, before }
    }
}

impl<'a> Painting<'a> {
    fn new(context: &'a ColorsContext, answer: &'a Answer, trial: bool) -> Self {
        let Beginning { positions, before } = Beginning::of(context);
        Self::begin(
            context,
            answer,
            trial,
            positions,
            std::borrow::Cow::Owned(before),
        )
    }

    /// A painting that starts from a `Beginning` the caller already made of
    /// this context.
    fn new_from(
        context: &'a ColorsContext,
        answer: &'a Answer,
        trial: bool,
        beginning: &'a Beginning,
    ) -> Self {
        Self::begin(
            context,
            answer,
            trial,
            beginning.positions.clone(),
            std::borrow::Cow::Borrowed(&beginning.before),
        )
    }

    fn begin(
        context: &'a ColorsContext,
        answer: &'a Answer,
        trial: bool,
        positions: BTreeMap<usize, Vec<usize>>,
        before: std::borrow::Cow<'a, BTreeMap<usize, Vec<Color>>>,
    ) -> Self {
        Self {
            context,
            answer,
            trial,
            out: Painted {
                score: context.score.clone(),
                notes: Vec::new(),
                cycles: BTreeMap::new(),
                fades: BTreeMap::new(),
                handled: BTreeSet::new(),
                filled: BTreeSet::new(),
                kasane: BTreeMap::new(),
            },
            tool_assigned: BTreeSet::new(),
            chosen_by_answer: BTreeSet::new(),
            own_outer: BTreeSet::new(),
            redrawn: None,
            redrawn_first: BTreeMap::new(),
            strengths: BTreeMap::new(),
            before,
            positions,
        }
    }

    fn law(&self, law: &str) -> Option<&'a Value> {
        self.answer.laws.get(law)
    }

    fn positions(&self, layer: usize) -> Vec<usize> {
        self.positions.get(&layer).cloned().unwrap_or_default()
    }

    /// A layer's colors, by name.
    fn colors_of(&self, layer: usize) -> Vec<Color> {
        layer_colors(&self.out.score, &self.positions(layer))
            .into_iter()
            .filter_map(color_named)
            .collect()
    }

    fn first_color(&self, layer: usize) -> Option<Color> {
        Some(self.out.score.instructions[*self.positions(layer).first()?].color)
    }

    fn protected(&self, layer: usize) -> bool {
        kept_because(self.context, layer).is_some()
    }

    fn note(&mut self, code: &'static str, layer: Option<usize>, color: Option<Color>) {
        self.out.notes.push(ColorNote {
            code,
            layer,
            color: color.map(Color::as_str),
        });
    }

    fn set_layer_color(&mut self, layer: usize, color: Color) {
        for position in self.positions(layer) {
            paint_instruction(&mut self.out.score.instructions[position], color);
            if let Some(from) = self.context.object_sources.get(&layer) {
                paint_object_template(&mut self.out.score, position, *from, color);
            }
        }
        self.out.cycles.remove(&layer);
    }

    fn only(&self, layer: usize, law: &str) -> Result<usize, Refusal> {
        let found = self.positions(layer);
        match found.as_slice() {
            [position] => Ok(*position),
            _ => Err(refusal(
                "layer_split",
                format!(
                    "{law}: layer {layer} はすでに {} 個の指示に分かれていて、この法則を当てられない",
                    found.len()
                ),
                format!(
                    "{law}: layer {layer} is already {} instructions and this law cannot take it",
                    found.len()
                ),
            )),
        }
    }

    /// Whether a layer's handling, size or surface changed, so that it is
    /// drawn again. A faded layer is not: the estimate reads a layer's marks
    /// by one opacity, which a fade's faintest marks would set.
    fn reshaped(&self, layer: usize) -> bool {
        self.out.handled.contains(&layer) || self.out.filled.contains(&layer)
    }

    /// Draw the Score as painted so far, for the layers it reshaped.
    fn redraw(&mut self) {
        let mut shares = Shares::default();
        self.redrawn = self.context.painter.drawing(&self.out.score, &mut shares);
        self.redrawn_first = self.colors_now();
        // Once more in the color farthest from the ground, for the strength.
        let layers: Vec<usize> = self
            .context
            .layers()
            .filter(|layer| self.reshaped(*layer) && self.context.seen_against(*layer).is_some())
            .collect();
        if layers.is_empty() {
            return;
        }
        let mut score = self.out.score.clone();
        for position in layers.iter().flat_map(|layer| self.positions(*layer)) {
            paint_instruction(&mut score.instructions[position], self.context.farthest());
        }
        if let Some(drawing) = self.context.painter.drawing(&score, &mut shares) {
            self.strengths = layers
                .into_iter()
                .map(|layer| (layer, self.context.strength_of(drawing.looks.get(&layer))))
                .collect();
        }
    }

    /// How a layer drawn again looks in a color: when it was reshaped and the
    /// color is the one it was drawn again in.
    fn redrawn_look(&self, layer: usize, color: Color) -> Option<&Look> {
        if !self.reshaped(layer) || self.redrawn_first.get(&layer) != Some(&color) {
            return None;
        }
        self.redrawn
            .as_ref()
            .and_then(|drawing| drawing.looks.get(&layer))
    }

    /// How far a layer drawn in a color stands from the ground: drawn again
    /// when its handling, size or surface changed.
    fn seen(&self, layer: usize, color: Color) -> f64 {
        if let Some(look) = self.redrawn_look(layer, color) {
            let shown = look.read || self.out.filled.contains(&layer);
            return if shown { look.contrast } else { 1.0 };
        }
        self.context.seen(layer, color)
    }

    /// The drawn chroma of a layer in a color.
    fn chroma(&self, layer: usize, color: Color) -> f64 {
        match self.context.look(layer, color) {
            Some(look) if look.read => look.chroma,
            _ => self.context.paint(color).chroma,
        }
    }

    /// The drawn chroma of a layer's most vivid color, from the picture drawn
    /// again when the layer was.
    fn drawn_chroma(&self, layer: usize) -> f64 {
        self.colors_of(layer)
            .into_iter()
            .map(|color| match self.redrawn_look(layer, color) {
                Some(look) if look.read => look.chroma,
                _ => self.chroma(layer, color),
            })
            .fold(0.0, f64::max)
    }

    fn ground(&self) -> Color {
        self.out.score.background
    }

    /// A refusal for a color that is not seen.
    fn unseen(&self, layer: usize, color: Color) -> Refusal {
        let ground = self.ground().as_str();
        let drawn = self.seen(layer, color);
        let table = self.context.table_difference(color);
        let name = color.as_str();
        if let Some(on) = self
            .context
            .seen_against(layer)
            .filter(|_| self.law("B19").is_none())
        {
            let below: Vec<&str> = self.colors_of(on).iter().map(|c| c.as_str()).collect();
            let by_tool = self.tool_assigned.contains(&on);
            return refusal(
                "invisible_color",
                format!(
                    "layer {layer} の {name} は、描くと、地 {ground} からも、下の layer {on}（{}{}）からも見分けられない。どちらかと明るさがもっと違う色にする",
                    below.join("・"),
                    if by_tool {
                        "、道具が替えた色"
                    } else {
                        ""
                    }
                ),
                format!(
                    "layer {layer} in {name}, drawn, cannot be told from the ground {ground} or from layer {on} below it ({}{}); take a color farther in lightness from one of them",
                    below.join(", "),
                    if by_tool {
                        ", as the tool recolored it"
                    } else {
                        ""
                    }
                ),
            );
        }
        refusal(
            "invisible_color",
            format!(
                "layer {layer} の {name} は、描くと地 {ground} からの明るさの差がおよそ {drawn:.2} で見えない（表の差 {table:.2}）。地と明るさがもっと違う色にする"
            ),
            format!(
                "layer {layer} in {name}, drawn, stands about {drawn:.2} from the ground {ground} in lightness and is not seen (the table says {table:.2}); take a color farther from the ground"
            ),
        )
    }

    fn run(mut self) -> Result<Painted, Refusal> {
        self.gradation()?;
        self.color()?;
        self.d_laws()?;
        let layers: Vec<usize> = self.context.layers().collect();
        if !self.trial && layers.iter().any(|layer| self.reshaped(*layer)) {
            self.redraw();
        }
        self.visible_fix()?;
        // A reshaped layer the tool recolored to be seen is drawn again in
        // its new color before the checks read it.
        if self.redrawn.is_some()
            && layers.iter().any(|layer| {
                self.reshaped(*layer)
                    && self.redrawn_first.get(layer) != self.first_color(*layer).as_ref()
            })
        {
            self.redraw();
        }
        self.check_kept()?;
        self.check_colors()?;
        self.check_aerial()?;
        self.check_d2()?;
        self.check_limits()?;
        // A new ground changes the picture by itself, and colors that already
        // fit the areas are B18's answer as they are.
        if !self.trial
            && self.out.score == self.context.score
            && self.context.ground_from.is_none()
            && self.answer.main_law != "B18"
        {
            return Err(refusal(
                "no_change",
                "答えは画を何も変えない。画の色か濃さを変える法則と値にする".to_owned(),
                "the answer changes nothing in the picture; choose laws and values that change its colors or handling".to_owned(),
            ));
        }
        Ok(self.out)
    }

    // --- handling (B13, B14) --------------------------------------------------------------------

    fn gradation(&mut self) -> Result<(), Refusal> {
        let units = self.context.units;
        if let Some(value) = self.law("B13") {
            for target in value["targets"].as_array().into_iter().flatten() {
                let layer = layer_number(&target["layer"]);
                let direction = target["direction"].as_str().unwrap_or_default();
                let position = self.only(layer, "B13")?;
                let instruction = &self.out.score.instructions[position];
                if !laws::is_row(instruction) {
                    return Err(refusal(
                        "not_row",
                        format!(
                            "B13: layer {layer} は列でない（格子・1個・散らす・一つずつに開いた層には使えない）"
                        ),
                        format!(
                            "B13: layer {layer} is not a row (a grid, a single mark, a scatter or a layer opened into marks cannot take it)"
                        ),
                    ));
                }
                few_marks("B13", layer, instruction)?;
                let centers = laws::mark_centers(instruction, units).unwrap_or_default();
                let (Some(first), Some(last)) = (centers.first(), centers.last()) else {
                    return Err(refusal(
                        "not_row",
                        format!("B13: layer {layer} は列でない"),
                        format!("B13: layer {layer} is not a row"),
                    ));
                };
                let (toward, along) = match direction {
                    "left_to_right" => ("right", last[0] - first[0]),
                    "right_to_left" => ("left", last[0] - first[0]),
                    "top_to_bottom" => ("bottom", last[1] - first[1]),
                    _ => ("top", last[1] - first[1]),
                };
                if along.abs() < 1e-6 {
                    return Err(refusal(
                        "no_direction",
                        format!(
                            "B13: 列の向きに {toward} が無い（横の列には left・right、縦の列には top・bottom）"
                        ),
                        format!(
                            "B13: the row does not run toward {toward} (a horizontal row takes left or right, a vertical one top or bottom)"
                        ),
                    ));
                }
                let fade = FadeDirection::ALL
                    .into_iter()
                    .find(|fade| fade.as_str() == direction)
                    .unwrap_or(FadeDirection::LeftToRight);
                if let Some(arrangement) =
                    self.out.score.instructions[position].arrangement.as_mut()
                {
                    arrangement.fade = Fade::Directional;
                }
                self.out.fades.insert(layer, fade);
            }
        }
        if let Some(value) = self.law("B14") {
            for layer in list_layers(&value["layers"]) {
                let position = self.only(layer, "B14")?;
                let instruction = &self.out.score.instructions[position];
                if !(laws::is_row(instruction) || laws::is_scatter(instruction))
                    || count_of(instruction) < 2
                {
                    return Err(refusal(
                        "not_row_or_scatter",
                        format!("B14: layer {layer} は散らす層か列でない"),
                        format!("B14: layer {layer} is neither a scattered layer nor a row"),
                    ));
                }
                few_marks("B14", layer, instruction)?;
                if let Some(arrangement) =
                    self.out.score.instructions[position].arrangement.as_mut()
                {
                    arrangement.fade = Fade::Outward;
                }
                self.out.fades.insert(layer, FadeDirection::Outward);
            }
        }
        Ok(())
    }

    // --- color --------------------------------------------------------------------------------

    fn row_or_grid(instruction: &Instruction) -> bool {
        laws::is_row(instruction)
            || matches!(
                laws::recipe(instruction),
                Some(inku_score::ResolvedPlacementRecipe::Grid { .. })
            ) && count_of(instruction) >= 2
    }

    fn color(&mut self) -> Result<(), Refusal> {
        if let Some(colors) = &self.answer.colors {
            let mut seen = BTreeSet::new();
            for (layer, color) in colors {
                if !seen.insert(*layer) {
                    return Err(refusal(
                        "colored_twice",
                        format!("colors で layer {layer} に色を二度当てている"),
                        format!("colors gives layer {layer} a color twice"),
                    ));
                }
                self.set_layer_color(*layer, *color);
            }
        } else if let Some(value) = self.law("C8") {
            let mut assigned: Vec<(usize, Color)> = Vec::new();
            for entry in value["assignments"].as_array().into_iter().flatten() {
                let layer = layer_number(&entry["layer"]);
                let Some(color) = color_of(&entry["color"]) else {
                    continue;
                };
                if assigned.iter().any(|(found, _)| *found == layer) {
                    return Err(refusal(
                        "colored_twice",
                        format!("layer {layer} に色を二度当てている"),
                        format!("layer {layer} takes a color twice"),
                    ));
                }
                // A layer on another waits for that one's color (`visible_fix`).
                if self.context.seen_against(layer).is_none() && self.seen(layer, color) < VISIBLE {
                    return Err(self.unseen(layer, color));
                }
                assigned.push((layer, color));
            }
            for (layer, color) in assigned {
                self.set_layer_color(layer, color);
            }
        }
        if let Some(value) = self.law("B11") {
            for target in value["targets"].as_array().into_iter().flatten() {
                let layer = layer_number(&target["layer"]);
                let position = self.only(layer, "B11")?;
                if !Self::row_or_grid(&self.out.score.instructions[position]) {
                    let arranged = self
                        .context
                        .summary(layer)
                        .and_then(|summary| summary.arranged)
                        .unwrap_or("");
                    return Err(refusal(
                        "not_row_or_grid",
                        format!(
                            "B11: layer {layer} は列か格子でない（{arranged}）。ほかの層を選ぶ"
                        ),
                        format!(
                            "B11: layer {layer} is not a row or a grid ({arranged}); choose another layer"
                        ),
                    ));
                }
                let colors: Vec<Color> = target["colors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(color_of)
                    .collect();
                let [first, second] = colors.as_slice() else {
                    continue;
                };
                if first == second {
                    return Err(refusal(
                        "same_colors",
                        "B11 の2色は違う色にする".to_owned(),
                        "B11's two colors are different colors".to_owned(),
                    ));
                }
                let instruction = &mut self.out.score.instructions[position];
                instruction.color = *first;
                if let Some(arrangement) = instruction.arrangement.as_mut() {
                    arrangement.color_cycle = vec![*first, *second];
                }
                self.out
                    .cycles
                    .insert(layer, (vec![*first, *second], false));
            }
        }
        if let Some(value) = self.law("B16") {
            for target in value["targets"].as_array().into_iter().flatten() {
                let layer = layer_number(&target["layer"]);
                let position = self.only(layer, "B16")?;
                if !Self::row_or_grid(&self.out.score.instructions[position]) {
                    return Err(refusal(
                        "not_row_or_grid",
                        format!(
                            "B16: layer {layer} は列か格子でない（散らす層では色の順が画面の順にならない）"
                        ),
                        format!(
                            "B16: layer {layer} is not a row or a grid (a scatter's colors do not follow the canvas)"
                        ),
                    ));
                }
                let mut ordered: Vec<Color> = Vec::new();
                for color in target["colors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(color_of)
                {
                    if !ordered.contains(&color) {
                        ordered.push(color);
                    }
                }
                // Light to dark (a stable sort keeps the answer's order of equals).
                ordered.sort_by(|a, b| {
                    self.context
                        .paint(*b)
                        .lightness
                        .total_cmp(&self.context.paint(*a).lightness)
                });
                if ordered.len() < 2 {
                    if let Some(color) = ordered.first() {
                        self.set_layer_color(layer, *color);
                    }
                    continue;
                }
                let count = count_of(&self.out.score.instructions[position]) as usize;
                let n = ordered.len();
                let blocks: Vec<Color> = (0..count)
                    .map(|k| ordered[(k * n / count.max(1)).min(n - 1)])
                    .collect();
                let instruction = &mut self.out.score.instructions[position];
                instruction.color = blocks[0];
                if let Some(arrangement) = instruction.arrangement.as_mut() {
                    arrangement.color_cycle = blocks;
                }
                self.out.cycles.insert(layer, (ordered, true));
            }
        }
        if self.law("C9").is_some() {
            self.c9()?;
        }
        if self.law("C7").is_some() {
            self.c7()?;
        }
        if self.law("B18").is_some() {
            self.b18()?;
        }
        Ok(())
    }

    /// The area of a layer's marks.
    fn area(&self, layer: usize) -> f64 {
        marks_area(&self.out.score, &self.positions(layer), self.context.units)
    }

    /// The neutral farthest from the ground in lightness.
    fn neutral_for_ground(&self) -> Color {
        let ground = self.context.paint(self.ground()).lightness;
        let mut best = Color::White;
        for color in [Color::White, Color::Black, Color::Gray] {
            let far = |c: Color| (self.context.paint(c).lightness - ground).abs();
            if far(color) > far(best) {
                best = color;
            }
        }
        best
    }

    fn c9(&mut self) -> Result<(), Refusal> {
        let value = self.law("C9").cloned().unwrap_or_default();
        let Some(color) = color_of(&value["color"]) else {
            return Ok(());
        };
        let main = layer_number(&value["layer"]);
        let chosen = value["area"].as_str().unwrap_or_default();
        let areas = self.context.c9_layers().remove(&main).unwrap_or_default();
        if !areas.contains(&chosen) {
            let areas = areas.join(", ");
            return Err(refusal(
                "c9_area",
                format!(
                    "C9: layer {main} の今の面積は範囲 {chosen} に届かない。大きさは変えないので、area は {areas} にするか、ほかの層か法則にする"
                ),
                format!(
                    "C9: layer {main} as it is does not reach the range {chosen}; no size changes, so make area {areas}, or take another layer or law"
                ),
            ));
        }
        for position in self.positions(main) {
            let instruction = &mut self.out.score.instructions[position];
            paint_instruction(instruction, color);
            lay_flat(instruction);
        }
        self.out.cycles.remove(&main);
        self.out.filled.insert(main);
        let ground = self.context.paint(self.ground()).lightness;
        let neutral = self.neutral_for_ground();
        let neutralize = value["others"] == "neutral";
        let others: Vec<usize> = self
            .context
            .layers()
            .filter(|layer| *layer != main)
            .collect();
        let mut turned = Vec::new();
        for layer in others {
            // A layer whose color is kept keeps it (the prototype turned a stated
            // color neutral and then refused the answer for it).
            if self.protected(layer) {
                continue;
            }
            if !neutralize && self.stays_on_layers(layer) {
                continue;
            }
            let mut changed = false;
            let before: Vec<(usize, Instruction)> = self
                .positions(layer)
                .into_iter()
                .map(|position| (position, self.out.score.instructions[position].clone()))
                .collect();
            let cycle = self.out.cycles.get(&layer).cloned();
            for position in self.positions(layer) {
                let instruction = &mut self.out.score.instructions[position];
                let lightness = self.context.paints[index_of(instruction.color)].lightness;
                if neutralize || (lightness - ground).abs() < C9_NEUTRAL {
                    paint_instruction(instruction, neutral);
                    changed = true;
                }
            }
            if changed {
                self.out.cycles.remove(&layer);
                turned.push((layer, before, cycle));
            }
        }
        // A layer the neutral would hide keeps its color: the answer does not
        // name it and could not mend it.
        for (layer, before, cycle) in turned {
            if self.shown(layer, neutral)
                || !(self.context.rests_on(layer).is_some()
                    || self.context.seen_colors(layer).is_empty())
            {
                continue;
            }
            for (position, instruction) in before {
                self.out.score.instructions[position] = instruction;
            }
            if let Some(cycle) = cycle {
                self.out.cycles.insert(layer, cycle);
            }
        }
        Ok(())
    }

    /// Whether C7's outer color would make a broad layer one color with a
    /// broad neighbor that was of another color.
    fn outer_merges(&self, layer: usize, omote: Color) -> bool {
        let score = &self.context.score;
        let positions = laws::layers(score);
        let broad = |own: &[usize]| marks_area(score, own, self.context.units) >= KASANE_BROAD;
        let outer = BTreeSet::from([omote.as_str()]);
        let Some(own) = positions.get(&layer).filter(|own| broad(own)) else {
            return false;
        };
        let before = layer_colors(score, own);
        before != outer
            && self
                .context
                .now
                .neighbors
                .get(&layer)
                .into_iter()
                .flatten()
                .any(|other| {
                    positions
                        .get(other)
                        .is_some_and(|near| broad(near) && layer_colors(score, near) != before)
                        && layer_colors(&self.out.score, &self.positions(*other)) == outer
                })
    }

    /// Whether a layer C7 left in its own color still has it on top. The
    /// drawer chose that color, so it is not refused for not being seen.
    fn keeps_own_outer(&self, layer: usize) -> bool {
        self.own_outer.contains(&layer)
            && self.positions(layer).last().is_some_and(|&top| {
                laws::layers(&self.context.score)
                    .get(&layer)
                    .is_some_and(|own| {
                        layer_colors(&self.context.score, own)
                            == layer_colors(&self.out.score, &[top])
                    })
            })
    }

    fn c7(&mut self) -> Result<(), Refusal> {
        let value = self.law("C7").cloned().unwrap_or_default();
        let offset = if value["offset"] == "medium" {
            KASANE_MEDIUM
        } else {
            KASANE_SMALL
        };
        let (Some(omote), Some(ura)) = (color_of(&value["omote"]), color_of(&value["ura"])) else {
            return Ok(());
        };
        // Fractions of each layer's final offset, from the lowest color up.
        let mut under: Vec<(Color, f64)> = vec![(ura, 1.0)];
        if let Some(naka) = color_of(&value["naka"]) {
            under.push((naka, 0.5));
        }
        let mut targets: Vec<usize> = Vec::new();
        for layer in list_layers(&value["targets"]) {
            if !targets.contains(&layer) {
                targets.push(layer);
            }
        }
        let mut too_light = Vec::new();
        for (role, &(color, _)) in under.iter().enumerate() {
            if !self.context.dark_under(omote, color) {
                too_light.push((
                    if role == 0 {
                        ("裏", "inner")
                    } else {
                        ("中", "middle")
                    },
                    color.as_str(),
                ));
            }
        }
        if !too_light.is_empty() {
            let mut removed = Vec::new();
            targets.retain(|layer| {
                if self.context.small_overlays.contains(layer) {
                    self.note("c7_light_under", Some(*layer), None);
                    removed.push(layer.to_string());
                    false
                } else {
                    true
                }
            });
            if targets.is_empty() {
                let layers = removed.join(", ");
                let colors = |ja: bool| {
                    too_light
                        .iter()
                        .map(|&((j, e), name)| format!("{} {name}", if ja { j } else { e }))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let outer = omote.as_str();
                return Err(refusal(
                    "c7_light_under",
                    format!(
                        "C7: 層 {layers} の{}が明るすぎる。表 {outer} より lightness が 0.09 以上低い色にする",
                        colors(true)
                    ),
                    format!(
                        "C7: Too light for layer {layers}: {}. Choose colors at least 0.09 lower in lightness than the outer {outer}.",
                        colors(false)
                    ),
                ));
            }
        }
        let marks = |painting: &Self, layer: usize| -> u64 {
            painting
                .positions(layer)
                .into_iter()
                .map(|position| u64::from(count_of(&painting.out.score.instructions[position])))
                .sum()
        };
        let total: u64 = self
            .out
            .score
            .instructions
            .iter()
            .map(|instruction| u64::from(count_of(instruction)))
            .sum();
        let layers_under = under.len() as u64;
        let added: u64 = targets
            .iter()
            .map(|layer| marks(self, *layer) * layers_under)
            .sum();
        let max_marks = self.context.limits.max_marks;
        if total + added > max_marks {
            targets.truncate(1);
            self.note("c7_first_only", targets.first().copied(), None);
            let first = targets.first().map_or(0, |layer| marks(self, *layer));
            if total + first * layers_under > max_marks {
                return Err(refusal(
                    "too_many_marks",
                    format!("C7: 重ねると痕の上限 {max_marks} を超える。数の少ない層を選ぶ"),
                    format!(
                        "C7: the layered copies pass the limit of {max_marks} marks; choose a layer of fewer marks"
                    ),
                ));
            }
        }
        // Read before any target is painted.
        let merging: BTreeSet<usize> = targets
            .iter()
            .copied()
            .filter(|layer| self.outer_merges(*layer, omote))
            .collect();
        for layer in targets {
            let position = self.only(layer, "C7")?;
            if merging.contains(&layer) {
                // Its own color again, whatever the answer gave it.
                let own = laws::layers(&self.context.score)[&layer][0];
                let own = self.context.score.instructions[own].clone();
                let top = &mut self.out.score.instructions[position];
                top.color = own.color;
                if let (Some(now), Some(was)) = (top.arrangement.as_mut(), own.arrangement) {
                    now.color_cycle = was.color_cycle;
                }
                self.own_outer.insert(layer);
                self.note("c7_own_outer", Some(layer), None);
            }
            let top = &mut self.out.score.instructions[position];
            let offset = if offset == KASANE_MEDIUM
                && kasane_shows(top, self.context.units, offset) >= KASANE_LIMIT
            {
                KASANE_SMALL
            } else {
                offset
            };
            if !merging.contains(&layer) {
                paint_instruction(top, omote);
            }
            let top = top.clone();
            let clones: Vec<Instruction> = under
                .iter()
                .map(|(color, fraction)| {
                    let mut clone = top.clone();
                    if let Some(region) = laws::placed_region(&clone) {
                        let [dx, dy] = kasane_shift(region, fraction * offset, offset);
                        let moved = [
                            region[0] + dx,
                            region[1] + dy,
                            region[2] + dx,
                            region[3] + dy,
                        ];
                        laws::shift_geometry(&mut clone, dx, dy);
                        clone.at = Some(inku_score::AtRegion { region: moved });
                        if let Some(resolved) = laws::resolved_mut(&mut clone) {
                            resolved.anchor =
                                inku_score::ResolvedPlacementAnchor::Named { region: moved };
                        }
                    }
                    paint_instruction(&mut clone, *color);
                    clone
                })
                .collect();
            self.out
                .score
                .instructions
                .splice(position..position, clones);
            self.positions = laws::layers(&self.out.score);
            self.out.cycles.remove(&layer);
            self.out
                .kasane
                .insert(layer, under.iter().map(|(color, _)| *color).collect());
        }
        Ok(())
    }

    /// B18: the colors fit the areas as they are. The tool resizes nothing
    /// (2026-12-26; before, it scaled each colored layer toward the inverse of
    /// its color's light value) and checks that the layers of the color of the
    /// highest light value are on average no larger than those of the lowest.
    fn b18(&self) -> Result<(), Refusal> {
        let mut colored = 0;
        // By light value: a color of that value, the layers' areas, and whether
        // the answer may recolor one of them.
        let mut areas: Vec<(f64, Color, Vec<f64>, bool)> = Vec::new();
        for layer in self.context.layers() {
            let shape = self.context.summary(layer).map(|summary| summary.shape);
            if !shape.is_some_and(|shape| laws::SIZED.iter().any(|sized| sized.as_str() == shape)) {
                continue;
            }
            let colors = self.colors_of(layer);
            let [color] = colors.as_slice() else { continue };
            let Some(value) = light_value(*color) else {
                continue;
            };
            colored += 1;
            let area = self.area(layer);
            #[allow(clippy::float_cmp)]
            match areas.iter_mut().find(|(found, ..)| *found == value) {
                Some((.., found, open)) => {
                    found.push(area);
                    *open |= !self.protected(layer);
                }
                None => areas.push((value, *color, vec![area], !self.protected(layer))),
            }
        }
        if colored < 2 {
            return Err(refusal(
                "b18_two",
                "B18 は、色の付いた閉じた形か弧の層が2つ以上ある時に使う".to_owned(),
                "B18 takes two or more colored layers of closed shapes or arcs".to_owned(),
            ));
        }
        areas.sort_by(|a, b| a.0.total_cmp(&b.0));
        #[allow(clippy::cast_precision_loss)]
        let mean = |found: &[f64]| found.iter().sum::<f64>() / found.len() as f64;
        if let [(_, dark, low, dark_open), .., (_, light, high, light_open)] = areas.as_slice() {
            let (low, high) = (mean(low), mean(high));
            // Equal areas fit (the slack is the rounding of printed sizes), and
            // colors the answer cannot change are not its fault.
            if high > low * 1.001 && (*dark_open || *light_open) {
                let (light, dark) = (light.as_str(), dark.as_str());
                return Err(refusal(
                    "b18_areas",
                    format!(
                        "B18: 光の値の高い {light} の層の面積（平均 {high:.4}）が、低い {dark} の層（平均 {low:.4}）より大きい。明るい色を小さい層に、暗い色を大きい層に当てる"
                    ),
                    format!(
                        "B18: the layers in {light}, of a higher light value, are larger (on average {high:.4}) than those in {dark}, of a lower one ({low:.4}); put the lighter colors on the smaller layers and the darker ones on the larger"
                    ),
                ));
            }
        }
        Ok(())
    }

    // --- D1 to D7 -----------------------------------------------------------------------------

    /// Each layer's first color now.
    fn colors_now(&self) -> BTreeMap<usize, Color> {
        self.context
            .layers()
            .filter_map(|layer| Some((layer, self.first_color(layer)?)))
            .collect()
    }

    /// The harmony of the drawing estimated for these layer colors.
    fn harmony_of(&self, colors: &BTreeMap<usize, Color>) -> f64 {
        let layers: BTreeMap<usize, [f64; 3]> = colors
            .iter()
            .filter(|(layer, _)| {
                self.context
                    .now
                    .looks
                    .get(layer)
                    .is_some_and(|look| look.ink >= MIN_INK)
            })
            .filter_map(|(layer, color)| Some((*layer, self.context.look(*layer, *color)?.lab?)))
            .collect();
        harmony(
            self.context.paint(self.ground()).lab,
            &layers,
            &self.context.now.neighbors,
        )
        .unwrap_or(f64::MIN)
    }

    fn d_laws(&mut self) -> Result<(), Refusal> {
        if let Some(value) = self.law("D2") {
            let main = layer_number(&value["layer"]);
            let Some(vivid) = color_of(&value["vivid"]) else {
                return Ok(());
            };
            let chroma = self.context.paint(vivid).chroma;
            if !WHEEL.contains(&vivid) || chroma < VIVID_CHROMA {
                return Err(refusal(
                    "not_vivid",
                    format!(
                        "D2: {} は鮮やかな色でない（表の chroma {chroma:.0}、{VIVID_CHROMA} 以上の有彩色にする）",
                        vivid.as_str()
                    ),
                    format!(
                        "D2: {} is not vivid (table chroma {chroma:.0}; take a chromatic color of {VIVID_CHROMA} or more)",
                        vivid.as_str()
                    ),
                ));
            }
            self.set_layer_color(main, vivid);
            let layers: Vec<usize> = self.context.layers().collect();
            for layer in layers {
                if layer == main || self.protected(layer) {
                    continue;
                }
                let colors = self.colors_of(layer);
                if !colors
                    .iter()
                    .any(|color| self.context.paint(*color).chroma > MUTED_SHARE * chroma)
                {
                    continue;
                }
                let seen: Vec<Color> = NEUTRAL
                    .iter()
                    .copied()
                    .filter(|neutral| self.seen(layer, *neutral) >= VISIBLE)
                    .collect();
                if seen.is_empty() {
                    return Err(refusal(
                        "no_neutral",
                        format!("D2: layer {layer} を無彩にすると、描いた時に地から見えない"),
                        format!(
                            "D2: layer {layer} would not be seen against the ground in any neutral"
                        ),
                    ));
                }
                // A distant layer of the laws stage's aerial perspective keeps
                // its order (B15).
                let all: BTreeMap<usize, Vec<Color>> = self
                    .context
                    .layers()
                    .map(|other| (other, self.colors_of(other)))
                    .collect();
                let choices: Vec<Color> = seen
                    .into_iter()
                    .filter(|neutral| {
                        let mut trial = all.clone();
                        trial.insert(layer, vec![*neutral]);
                        self.aerial_broken(&trial).is_none()
                    })
                    .collect();
                if choices.is_empty() {
                    return Err(refusal(
                        "aerial_order",
                        format!(
                            "D2: 遠い layer {layer} を無彩にすると、空気遠近（B15）の明るさの順（地との差 {AERIAL_FAR} 以上で、遠くない層のうち地との差がいちばん大きい層より小さい）が崩れる"
                        ),
                        format!(
                            "D2: turning the distant layer {layer} neutral breaks the aerial perspective's order (B15: {AERIAL_FAR} or more from the ground and less than the layer, among the ones not distant, farthest from it)"
                        ),
                    ));
                }
                let now = self.colors_now();
                let mut best: Option<(f64, Color)> = None;
                for neutral in choices {
                    let mut trial = now.clone();
                    trial.insert(layer, neutral);
                    let value = self.harmony_of(&trial);
                    if best.is_none_or(|(found, _)| value > found) {
                        best = Some((value, neutral));
                    }
                }
                if let Some((_, neutral)) = best {
                    self.set_layer_color(layer, neutral);
                    self.tool_assigned.insert(layer);
                    self.note("d2_neutral", Some(layer), Some(neutral));
                }
            }
            let ground = self.context.paint(self.ground());
            if ground.place.is_some() && ground.chroma > MUTED_SHARE * chroma {
                return Err(refusal(
                    "ground_vivid",
                    format!(
                        "D2: 地 {} が {} の半分より鮮やか。もっと鮮やかな色にするか、記述が地を言っていない時は地を替える",
                        self.ground().as_str(),
                        vivid.as_str()
                    ),
                    format!(
                        "D2: the ground {} is more vivid than half of {}; take a more vivid color or, when the description does not state the ground, another ground",
                        self.ground().as_str(),
                        vivid.as_str()
                    ),
                ));
            }
        }
        if let Some(value) = self.law("D3") {
            let Some((strong, partner)) = pair_of(value) else {
                return Ok(());
            };
            if !self.context.pairs.contains(&(strong, partner)) {
                return Err(refusal(
                    "not_touching",
                    format!(
                        "D3: layer {strong} と layer {partner} は接していない（pair の選択肢から選ぶ）"
                    ),
                    format!(
                        "D3: layer {strong} and layer {partner} do not touch (choose pair from its choices)"
                    ),
                ));
            }
            let found = self.colors_of(strong);
            let strong_color = match found.as_slice() {
                [color]
                    if self.context.paint(*color).place.is_some()
                        && self.chroma(strong, *color) >= CHROMATIC =>
                {
                    Some(*color)
                }
                _ => None,
            };
            let Some(strong_color) = strong_color else {
                let names: Vec<&str> = found.iter().map(|color| color.as_str()).collect();
                return Err(refusal(
                    "strong_not_chromatic",
                    format!(
                        "D3: 強い色の layer {strong} が、描いて一色の有彩色に見える層でない（{}）",
                        names.join(", ")
                    ),
                    format!(
                        "D3: the strong layer {strong} does not read as one chromatic color when drawn ({})",
                        names.join(", ")
                    ),
                ));
            };
            let place = self.context.paint(strong_color).place;
            let partner_color = value["partner_color"].as_str().and_then(color_named);
            if let Some(partner_color) = partner_color {
                if partner_color != Color::Gray
                    && !complement(place, self.context.paint(partner_color).place)
                {
                    let opposite: Vec<&str> = WHEEL
                        .iter()
                        .filter(|color| complement(place, self.context.paint(**color).place))
                        .map(|color| color.as_str())
                        .collect();
                    let degrees = place.unwrap_or(0.0);
                    let name = strong_color.as_str();
                    return Err(refusal(
                        "not_complement",
                        format!(
                            "D3: {name}（色相環の位置 {degrees:.0}°）の向かいの色は {}。partner_color をそのどれかか gray にする",
                            if opposite.is_empty() {
                                "この作品には無い".to_owned()
                            } else {
                                opposite.join("・")
                            }
                        ),
                        format!(
                            "D3: the colors opposite {name} (at {degrees:.0}° on the wheel) are {}; make partner_color one of them or gray",
                            if opposite.is_empty() {
                                "none in this work".to_owned()
                            } else {
                                opposite.join(", ")
                            }
                        ),
                    ));
                }
                self.set_layer_color(partner, partner_color);
            }
        }
        if let Some(value) = self.law("D4") {
            let entries: Vec<(usize, &str)> = value["layers"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|entry| {
                    (
                        layer_number(&entry["layer"]),
                        entry["handling"].as_str().unwrap_or("temperate"),
                    )
                })
                .collect();
            let handlings: BTreeSet<&str> = entries.iter().map(|(_, handling)| *handling).collect();
            if handlings.len() < 2 {
                return Err(refusal(
                    "one_handling",
                    "D4: 濃さは2種以上にする（dense・temperate・faint）".to_owned(),
                    "D4: take two kinds of handling or more (dense, temperate, faint)".to_owned(),
                ));
            }
            let Some(color) = color_of(&value["color"]) else {
                return Ok(());
            };
            for (layer, handling) in entries {
                self.set_layer_color(layer, color);
                let intensity = match handling {
                    "dense" => SurfaceIntensity::Dense,
                    "faint" => SurfaceIntensity::Faint,
                    _ => SurfaceIntensity::Normal,
                };
                for position in self.positions(layer) {
                    self.out.score.instructions[position].surface_intensity = intensity;
                }
                self.out.handled.insert(layer);
            }
        }
        if let Some(value) = self.law("D6") {
            for target in value["targets"].as_array().into_iter().flatten() {
                let layer = layer_number(&target["layer"]);
                let colors: Vec<Color> = target["colors"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(color_of)
                    .collect();
                let distinct: BTreeSet<&str> = colors.iter().map(|color| color.as_str()).collect();
                if distinct.len() != colors.len() {
                    return Err(refusal(
                        "same_colors",
                        "D6: 巡らせる色は違う色にする".to_owned(),
                        "D6: the colors in turn are different colors".to_owned(),
                    ));
                }
                let position = self.only(layer, "D6")?;
                let Some(first) = colors.first() else {
                    continue;
                };
                let instruction = &mut self.out.score.instructions[position];
                instruction.color = *first;
                if let Some(arrangement) = instruction.arrangement.as_mut() {
                    arrangement.color_cycle = colors.clone();
                }
                self.out.cycles.insert(layer, (colors, false));
            }
        }
        if TOOL_LAWS
            .iter()
            .any(|law| self.answer.laws.contains_key(law))
        {
            self.assign_by_tool()?;
        }
        Ok(())
    }

    fn tool_names(&self) -> String {
        TOOL_LAWS
            .iter()
            .filter(|law| self.answer.laws.contains_key(*law))
            .copied()
            .collect::<Vec<_>>()
            .join("・")
    }

    /// Whether these colors keep the rules of the laws whose colors the tool
    /// decides: hue relations by the drawn places, D7's levels by the drawn
    /// lightness with the ground at the level chosen.
    fn tool_predicate(&self, colors: &BTreeMap<usize, Vec<Color>>) -> bool {
        let mut places: Vec<f64> = Vec::new();
        let mut dull = false;
        for (layer, found) in colors {
            for color in found {
                let paint = self.context.paint(*color);
                if let Some(place) = paint.place
                    && self.chroma(*layer, *color) >= CHROMATIC
                {
                    places.push(place);
                    dull |= paint.chroma < VIVID_CHROMA;
                }
            }
        }
        let ground = self.context.paint(self.ground());
        if let Some(place) = self.context.ground_place() {
            places.push(place);
            dull |= ground.chroma < VIVID_CHROMA;
        }
        if self.answer.laws.contains_key("D1") && (dull || !hue_contrast(&places)) {
            return false;
        }
        if self.answer.laws.contains_key("D5") && !analogous(&places) {
            return false;
        }
        if let Some(value) = self.law("D7") {
            let mut values = vec![ground.lightness];
            for (layer, found) in colors {
                for color in found {
                    values.push(match self.context.look(*layer, *color) {
                        Some(look) if look.read => {
                            look.lab.map_or(ground.lightness, |lab| lab[0] / 100.0)
                        }
                        _ => self.context.paint(*color).lightness,
                    });
                }
            }
            let rank = three_levels(&level_values(values), ground.lightness);
            if rank.is_none_or(|rank| Some(LEVELS[rank]) != value["level"].as_str()) {
                return false;
            }
        }
        true
    }

    /// The colors of the free layers that keep the tool's laws with every one
    /// of them seen: the combination of the highest estimated harmony, then
    /// the one that changes the most layers (the first of equals). A trial,
    /// which asks only whether one does, takes the first found. `None` when no
    /// combination does.
    fn search(
        &self,
        free: &[usize],
        fixed: &BTreeMap<usize, Vec<Color>>,
        candidates: Option<&[Color]>,
    ) -> Option<BTreeMap<usize, Color>> {
        let before = self.colors_now();
        let options: Vec<Vec<Color>> = free
            .iter()
            .map(|layer| {
                candidates
                    .unwrap_or(&COLORS)
                    .iter()
                    .copied()
                    .filter(|color| {
                        self.seen(*layer, *color) >= VISIBLE
                            || self.stays_on_layers(*layer) && self.shown(*layer, *color)
                    })
                    .collect()
            })
            .collect();
        if options.iter().any(Vec::is_empty) {
            return None;
        }
        // The layers a free layer lies on, when the two are told apart now,
        // with the pairs of colors that tell them apart: a color the tool picks
        // does not melt a layer into the one under it.
        let over: Vec<(usize, usize, [[bool; 9]; 9])> = free
            .iter()
            .filter(|layer| self.stays_on_layers(**layer))
            .filter_map(|&layer| {
                let on = self.on(layer)?;
                let strength = self.context.strength(layer);
                let apart = COLORS.map(|color| {
                    COLORS.map(|under| {
                        told_apart(
                            self.context.paint(color).lab,
                            strength,
                            self.context.under_lab(on, under),
                        )
                    })
                });
                let now = (self.context.colors_now(layer), self.context.colors_now(on));
                all_apart(&apart, &now.0, &now.1).then_some((layer, on, apart))
            })
            .collect();
        let melts = |colors: &BTreeMap<usize, Vec<Color>>| {
            over.iter().any(
                |(layer, on, apart)| match (colors.get(layer), colors.get(on)) {
                    (Some(top), Some(below)) => !all_apart(apart, top, below),
                    _ => false,
                },
            )
        };
        let before_near = if self.context.ground_from.is_none()
            && self.context.fixed.values().any(|law| law == "B15")
        {
            self.aerial_near(&self.before)
        } else {
            None
        };
        let mut colors = fixed.clone();
        let valid = |chosen: &BTreeMap<usize, Color>, colors: &mut BTreeMap<usize, Vec<Color>>| {
            let mut prior = Vec::with_capacity(chosen.len());
            for (layer, color) in chosen {
                prior.push((*layer, colors.insert(*layer, vec![*color])));
            }
            let result = !melts(colors)
                && self.tool_predicate(colors)
                && self
                    .aerial_broken_with_before(colors, || before_near)
                    .is_none();
            for (layer, old) in prior {
                if let Some(old) = old {
                    colors.insert(layer, old);
                } else {
                    colors.remove(&layer);
                }
            }
            result
        };
        let evaluate = |chosen: &BTreeMap<usize, Color>,
                        colors: &mut BTreeMap<usize, Vec<Color>>|
         -> Option<SearchKey> {
            if !valid(chosen, colors) {
                return None;
            }
            let mut all = before.clone();
            all.extend(chosen.iter().map(|(layer, color)| (*layer, *color)));
            let changed = chosen
                .iter()
                .filter(|(layer, color)| before.get(layer) != Some(color))
                .count();
            Some((round9(self.harmony_of(&all)), changed))
        };
        // Strictly better: the harmony, then the changed layers; an equal key
        // keeps the first found.
        let better = |key: SearchKey, best: Option<SearchKey>| {
            best.is_none_or(|best| match key.0.total_cmp(&best.0) {
                std::cmp::Ordering::Greater => true,
                std::cmp::Ordering::Less => false,
                std::cmp::Ordering::Equal => key.1 > best.1,
            })
        };
        let combinations = options
            .iter()
            .try_fold(1usize, |product, option| product.checked_mul(option.len()))
            .unwrap_or(usize::MAX);
        if combinations <= SEARCH_LIMIT {
            let mut best: Option<(SearchKey, BTreeMap<usize, Color>)> = None;
            let mut digits = vec![0usize; free.len()];
            loop {
                let chosen: BTreeMap<usize, Color> = free
                    .iter()
                    .zip(&digits)
                    .enumerate()
                    .map(|(k, (layer, digit))| (*layer, options[k][*digit]))
                    .collect();
                if self.trial {
                    if valid(&chosen, &mut colors) {
                        return Some(chosen);
                    }
                } else if let Some(key) = evaluate(&chosen, &mut colors)
                    && better(key, best.as_ref().map(|(key, _)| *key))
                {
                    best = Some((key, chosen));
                }
                // The next combination, the last layer turning fastest.
                let mut k = free.len();
                loop {
                    if k == 0 {
                        return best.map(|(_, chosen)| chosen);
                    }
                    k -= 1;
                    digits[k] += 1;
                    if digits[k] < options[k].len() {
                        break;
                    }
                    digits[k] = 0;
                }
            }
        }
        // Too many to try: each layer in turn takes its best color with the
        // ones before it chosen and the ones after it as they are.
        let mut chosen: BTreeMap<usize, Color> = BTreeMap::new();
        for (k, layer) in free.iter().enumerate() {
            let mut best: Option<(SearchKey, Color)> = None;
            for color in &options[k] {
                let mut trial = chosen.clone();
                trial.insert(*layer, *color);
                let all_free: BTreeMap<usize, Color> = free
                    .iter()
                    .map(|other| {
                        (
                            *other,
                            trial
                                .get(other)
                                .copied()
                                .or_else(|| before.get(other).copied())
                                .unwrap_or(*color),
                        )
                    })
                    .collect();
                let key = evaluate(&all_free, &mut colors).unwrap_or((f64::MIN, 0));
                if better(key, best.map(|(key, _)| key)) {
                    best = Some((key, *color));
                }
            }
            chosen.insert(*layer, best.map_or(options[k][0], |(_, color)| color));
        }
        evaluate(&chosen, &mut colors).map(|_| chosen)
    }

    fn assign_by_tool(&mut self) -> Result<(), Refusal> {
        let tool = self.tool_names();
        // D1 and D5 name one hue on one layer (the check refuses two).
        let hue = ["D1", "D5"].iter().find_map(|law| {
            let value = self.law(law)?;
            Some((color_of(&value["hue"])?, layer_number(&value["layer"])))
        });
        let named = named(self.answer);
        let mut free: Vec<usize> = self
            .context
            .colorable
            .iter()
            .copied()
            .filter(|layer| !named.contains_key(layer))
            .collect();
        let mut fixed: BTreeMap<usize, Vec<Color>> = self
            .context
            .layers()
            .filter(|layer| !free.contains(layer))
            .map(|layer| (layer, self.colors_of(layer)))
            .collect();
        if let Some((hue, main)) = hue {
            if free.contains(&main) {
                let seen = self.seen(main, hue);
                if seen < VISIBLE {
                    let ground = self.ground().as_str();
                    let name = hue.as_str();
                    return Err(refusal(
                        "hue_unseen",
                        format!(
                            "{tool}: 主の色相 {name} は、layer {main} に描くと地 {ground} から見えない（見積もりの差 {seen:.2}）。別の色相か層にする"
                        ),
                        format!(
                            "{tool}: the main hue {name}, drawn on layer {main}, is not seen against the ground {ground} (an estimated difference of {seen:.2}); take another hue or layer"
                        ),
                    ));
                }
                free.retain(|layer| *layer != main);
                fixed.insert(main, vec![hue]);
                self.set_layer_color(main, hue);
                self.tool_assigned.insert(main);
                self.chosen_by_answer.insert(main);
            } else if self.colors_of(main) != vec![hue] {
                let names: Vec<&str> = self
                    .colors_of(main)
                    .iter()
                    .map(|color| color.as_str())
                    .collect();
                return Err(refusal(
                    "main_kept",
                    format!(
                        "{tool}: layer {main} の色は {} のまま（記述が言った色か、ほかの法則の色）なので、主の色相（hue）をその色にするか、ほかの層に置く",
                        names.join("・")
                    ),
                    format!(
                        "{tool}: layer {main} keeps {} (a stated color, or another law's), so make the main hue that color or put it on another layer",
                        names.join(", ")
                    ),
                ));
            }
        }
        // A neutral on another layer, seen there, stays as it is (a white petal
        // on a blue flower) as long as the rule can be kept with it; the other
        // layers carry the hues.
        let neutral: Vec<usize> = free
            .iter()
            .copied()
            .filter(|layer| {
                let colors = self.colors_of(*layer);
                self.on(*layer).is_some()
                    && !colors.is_empty()
                    && colors
                        .iter()
                        .all(|color| NEUTRAL.contains(color) && self.shown(*layer, *color))
            })
            .collect();
        let found = (!neutral.is_empty())
            .then(|| {
                let rest: Vec<usize> = free
                    .iter()
                    .copied()
                    .filter(|layer| !neutral.contains(layer))
                    .collect();
                let mut kept = fixed.clone();
                kept.extend(neutral.iter().map(|layer| (*layer, self.colors_of(*layer))));
                self.search(&rest, &kept, None)
            })
            .flatten()
            .or_else(|| self.search(&free, &fixed, None));
        let Some(found) = found else {
            return Err(refusal(
                "no_combination",
                format!(
                    "{tool}: 決まりを満たし、どの層も描いた時に地から見える色の組が、この作品の色に無い"
                ),
                format!(
                    "{tool}: no combination of this work's colors keeps the rule with every layer seen against the ground when drawn"
                ),
            ));
        };
        for (layer, color) in found {
            if self.colors_of(layer) != vec![color] {
                self.note("tool_color", Some(layer), Some(color));
                self.set_layer_color(layer, color);
            }
            self.tool_assigned.insert(layer);
        }
        Ok(())
    }

    // --- every layer seen ---------------------------------------------------------------------

    /// The colors the tool may give a layer it recolors to be seen, after the
    /// main law's idea of color.
    fn idea(&self) -> Vec<Color> {
        let mut used: Vec<Color> = vec![self.ground()];
        for layer in self.context.layers() {
            used.extend(self.colors_of(layer));
        }
        let main_law = self.answer.main_law.as_str();
        let all = COLORS.to_vec();
        match main_law {
            "D2" => {
                let vivid = self.law("D2").and_then(|value| color_of(&value["vivid"]));
                let limit =
                    vivid.map_or(0.0, |vivid| MUTED_SHARE * self.context.paint(vivid).chroma);
                all.into_iter()
                    .filter(|color| {
                        NEUTRAL.contains(color) || self.context.paint(*color).chroma <= limit
                    })
                    .collect()
            }
            "D4" => {
                let color = self.law("D4").and_then(|value| color_of(&value["color"]));
                all.into_iter()
                    .filter(|found| NEUTRAL.contains(found) || Some(*found) == color)
                    .collect()
            }
            "B17" => {
                let paints: BTreeSet<[u8; 3]> = used
                    .iter()
                    .map(|color| self.context.paint(*color).rgb)
                    .collect();
                all.into_iter()
                    .filter(|color| paints.contains(&self.context.paint(*color).rgb))
                    .collect()
            }
            "C8" => all
                .into_iter()
                .filter(|color| used.contains(color) || NEUTRAL.contains(color))
                .collect(),
            "B18" => NEUTRAL.to_vec(),
            "C9" if self
                .law("C9")
                .is_some_and(|value| value["others"] == "neutral") =>
            {
                NEUTRAL.to_vec()
            }
            _ => all,
        }
    }

    /// Whether a layer is a board, tiles of two colors in turn, with one of the
    /// two seen: the other is the ground between them.
    fn board_seen(&self, layer: usize) -> bool {
        let positions = self.positions(layer);
        if positions.is_empty()
            || !positions.iter().all(|&position| {
                let instruction = &self.out.score.instructions[position];
                matches!(
                    laws::recipe(instruction),
                    Some(inku_score::ResolvedPlacementRecipe::Grid { .. })
                ) && instruction
                    .arrangement
                    .as_ref()
                    .is_some_and(|a| a.color_cycle.len() == 2)
            })
        {
            return false;
        }
        let tiles = positions
            .iter()
            .all(|&p| filled_tile(&self.out.score.instructions[p]));
        let ground = self.context.paint(self.ground()).lab;
        self.colors_of(layer).into_iter().any(|color| {
            if tiles {
                laws::tile_contrast(self.context.paint(color).lab, ground) >= VISIBLE
            } else {
                self.seen(layer, color) >= VISIBLE
            }
        })
    }

    /// The layer a layer's colors are seen against; B19 reads every layer
    /// against the ground.
    fn on(&self, layer: usize) -> Option<usize> {
        self.context
            .seen_against(layer)
            .filter(|_| self.law("B19").is_none())
    }

    /// Whether a color the answer gives a layer is seen: against the ground
    /// or, but under B19, the layer it lies on in the colors as they are now.
    fn shown(&self, layer: usize, color: Color) -> bool {
        if self.seen(layer, color) >= VISIBLE {
            return true;
        }
        let Some(on) = self.on(layer) else {
            return false;
        };
        // On another layer, a layer may keep a color it had, as one the answer
        // does not name does, unless it is laid in another handling.
        if !self.reshaped(layer) && self.context.colors_now(layer).contains(&color) {
            return true;
        }
        let strength = self
            .strengths
            .get(&layer)
            .copied()
            .unwrap_or_else(|| self.context.strength(layer));
        let below = self.colors_of(on);
        !below.is_empty()
            && below.into_iter().all(|under| {
                let lab = match self.redrawn_look(on, under) {
                    Some(look) if look.read => look
                        .lab
                        .unwrap_or_else(|| self.context.paint(self.ground()).lab),
                    _ => self.context.under_lab(on, under),
                };
                told_apart(self.context.paint(color).lab, strength, lab)
            })
    }

    /// Whether a layer the answer does not name rests on other layers, and so
    /// is seen against them: the ground says nothing of it. Not under a law
    /// that reads every layer against the ground or by its hue.
    fn stays_on_layers(&self, layer: usize) -> bool {
        self.context.rests_on(layer).is_some()
            && ["B17", "B19", "C8"]
                .iter()
                .all(|law| self.law(law).is_none())
    }

    fn visible_fix(&mut self) -> Result<(), Refusal> {
        let named = named(self.answer);
        let layers: Vec<usize> = self.context.layers().collect();
        for layer in layers {
            if self.protected(layer) || self.keeps_own_outer(layer) {
                continue;
            }
            let mut colors = self.colors_of(layer);
            colors.sort_by_key(|color| color.as_str());
            // Marks of several colors in turn are seen by one of them, in
            // lightness or in color; B19 reads the lightness of them all.
            let several = colors.len() > 1
                && self.law("B19").is_none()
                && colors.iter().any(|color| {
                    told_apart(
                        self.context.paint(*color).lab,
                        self.context.strength(layer),
                        self.context.paint(self.ground()).lab,
                    )
                });
            let Some(unseen) = colors
                .into_iter()
                .find(|color| self.seen(layer, *color) < VISIBLE)
            else {
                continue;
            };
            if named.contains_key(&layer) || self.chosen_by_answer.contains(&layer) {
                match self
                    .colors_of(layer)
                    .into_iter()
                    .find(|color| !self.shown(layer, *color))
                {
                    Some(color) => return Err(self.unseen(layer, color)),
                    None => continue,
                }
            }
            // A layer on other layers is seen against them, not the ground.
            if several || self.stays_on_layers(layer) || self.board_seen(layer) {
                continue;
            }
            let fixed: BTreeMap<usize, Vec<Color>> = self
                .context
                .layers()
                .filter(|other| *other != layer)
                .map(|other| (other, self.colors_of(other)))
                .collect();
            let idea = self.idea();
            match self.search(&[layer], &fixed, Some(&idea)) {
                Some(found) => {
                    let color = found[&layer];
                    self.set_layer_color(layer, color);
                    self.tool_assigned.insert(layer);
                    self.note("seen_recolored", Some(layer), Some(color));
                }
                None => self.note("unseen_kept", Some(layer), Some(unseen)),
            }
        }
        Ok(())
    }

    // --- the checks ---------------------------------------------------------------------------

    fn check_kept(&self) -> Result<(), Refusal> {
        let positions = laws::layers(&self.context.score);
        for (layer, word) in &self.context.stated {
            let before = layer_colors(
                &self.context.score,
                positions.get(layer).map_or(&[][..], Vec::as_slice),
            );
            let after = layer_colors(&self.out.score, &self.positions(*layer));
            if before != after {
                let names: Vec<&str> = after.into_iter().collect();
                return Err(refusal(
                    "stated_changed",
                    format!(
                        "layer {layer} は記述が言った色（「{word}」）なのに、色が替わった（{}）",
                        names.join(", ")
                    ),
                    format!(
                        "layer {layer} is in a color the description states (“{word}”) and its color changed ({})",
                        names.join(", ")
                    ),
                ));
            }
        }
        Ok(())
    }

    /// The near layer a distant layer of aerial perspective is measured by:
    /// among the layers that are not distant, the one that stands farthest
    /// from the ground, each by its least seen color, with that difference.
    fn aerial_near(&self, colors: &BTreeMap<usize, Vec<Color>>) -> Option<(usize, f64)> {
        let mut near: Option<(usize, f64)> = None;
        for (layer, found) in colors {
            if self
                .context
                .fixed
                .get(layer)
                .is_some_and(|law| law == "B15")
                || found.is_empty()
            {
                continue;
            }
            let seen = found
                .iter()
                .map(|color| self.seen(*layer, *color))
                .fold(f64::INFINITY, f64::min);
            if near.is_none_or(|(_, best)| seen > best) {
                near = Some((*layer, seen));
            }
        }
        near
    }

    /// The first distant layer of the laws stage's aerial perspective (B15)
    /// these colors take out of its order, with its drawn difference from the
    /// ground, the near layer and the near layer's: a distant layer stands 0.2
    /// or more from the ground and less far than the layer that stands
    /// farthest of those not distant. Only a distant layer whose colors
    /// changed, or every one when the near layer's difference did, is read,
    /// and a layer the estimate does not read is not.
    fn aerial_broken(
        &self,
        colors: &BTreeMap<usize, Vec<Color>>,
    ) -> Option<(usize, f64, usize, f64)> {
        self.aerial_broken_with_before(colors, || self.aerial_near(&self.before))
    }

    fn aerial_broken_with_before(
        &self,
        colors: &BTreeMap<usize, Vec<Color>>,
        before_near: impl FnOnce() -> Option<(usize, f64)>,
    ) -> Option<(usize, f64, usize, f64)> {
        if !self.context.fixed.values().any(|law| law == "B15") {
            return None;
        }
        let (main, near) = self.aerial_near(colors)?;
        // On a new ground every distant layer is read again.
        #[allow(clippy::float_cmp)]
        let near_changed =
            self.context.ground_from.is_some() || before_near().is_none_or(|(_, was)| was != near);
        for (layer, law) in &self.context.fixed {
            if law != "B15" {
                continue;
            }
            let Some(found) = colors.get(layer) else {
                continue;
            };
            if !near_changed && Some(found) == self.before.get(layer) {
                continue;
            }
            for color in found {
                if !self
                    .context
                    .look(*layer, *color)
                    .is_some_and(|look| look.read)
                {
                    continue;
                }
                let far = self.seen(*layer, *color);
                if far < AERIAL_FAR || far >= near {
                    return Some((*layer, far, main, near));
                }
            }
        }
        None
    }

    /// The laws stage's aerial perspective still holds where the colors
    /// changed a distant layer or the near one (the author's answer,
    /// 2026-10-20).
    fn check_aerial(&self) -> Result<(), Refusal> {
        let colors: BTreeMap<usize, Vec<Color>> = self
            .context
            .layers()
            .map(|layer| (layer, self.colors_of(layer)))
            .collect();
        match self.aerial_broken(&colors) {
            None => Ok(()),
            Some((layer, far, main, near)) => Err(refusal(
                "aerial_order",
                format!(
                    "B15: 遠い layer {layer} は、地との描いた明るさの差を {AERIAL_FAR} 以上で、遠くない層のうち地との差がいちばん大きい layer {main}（{near:.2}）より小さくする（今は {far:.2}）"
                ),
                format!(
                    "B15: the distant layer {layer} stands {AERIAL_FAR} or more from the ground in drawn lightness and less than layer {main}, the farthest of the ones not distant ({near:.2}); it stands {far:.2}"
                ),
            )),
        }
    }

    /// D2 once every law is applied: its layer, drawn, at least twice as
    /// vivid as every other layer, a kept one included (the prototype's
    /// measure of D2).
    fn check_d2(&self) -> Result<(), Refusal> {
        let Some(main) = one_layer(self.answer, "D2") else {
            return Ok(());
        };
        let mine = self.drawn_chroma(main);
        for layer in self.context.layers() {
            let theirs = self.drawn_chroma(layer);
            if layer != main && theirs > MUTED_SHARE * mine {
                return Err(refusal(
                    "d2_not_held",
                    format!(
                        "D2: layer {main} の描いた彩度 {mine:.0} が、layer {layer} の {theirs:.0} の2倍に届かない"
                    ),
                    format!(
                        "D2: layer {main}, drawn, has a chroma of {mine:.0}, not twice the {theirs:.0} of layer {layer}"
                    ),
                ));
            }
        }
        Ok(())
    }

    /// The distinct chromatic places of the ground and the layers, as drawn.
    fn drawn_places(&self) -> Vec<f64> {
        let mut places: Vec<f64> = Vec::new();
        if let Some(place) = self.context.ground_place() {
            places.push(place);
        }
        for layer in self.context.layers() {
            for color in self.colors_of(layer) {
                if let Some(place) = self.context.paint(color).place
                    && self.chroma(layer, color) >= CHROMATIC
                {
                    places.push(place);
                }
            }
        }
        distinct_places(&places)
    }

    #[allow(clippy::too_many_lines)]
    fn check_colors(&self) -> Result<(), Refusal> {
        let ground = self.ground();
        let positions = laws::layers(&self.context.score);
        let layers: Vec<usize> = self.context.layers().collect();
        for layer in &layers {
            let before = layer_colors(
                &self.context.score,
                positions.get(layer).map_or(&[][..], Vec::as_slice),
            );
            let after = layer_colors(&self.out.score, &self.positions(*layer));
            if before == after || self.protected(*layer) || self.keeps_own_outer(*layer) {
                continue;
            }
            for color in self.colors_of(*layer) {
                if !self.shown(*layer, color) {
                    return Err(self.unseen(*layer, color));
                }
            }
        }
        let mut used: Vec<Color> = vec![ground];
        for layer in &layers {
            used.extend(self.colors_of(*layer));
        }
        let mut distinct: Vec<Color> = Vec::new();
        for color in COLORS {
            if used.contains(&color)
                && !distinct
                    .iter()
                    .any(|found| self.context.paint(*found).rgb == self.context.paint(color).rgb)
            {
                distinct.push(color);
            }
        }
        if let Some(value) = self.law("B17") {
            if distinct.len() > 3 {
                let names: Vec<&str> = distinct.iter().map(|color| color.as_str()).collect();
                return Err(refusal(
                    "b17_colors",
                    format!(
                        "B17: 地を含めて3色まで（今は {} 色: {}）",
                        distinct.len(),
                        names.join(", ")
                    ),
                    format!(
                        "B17: three colors at most, the ground included (now {}: {})",
                        distinct.len(),
                        names.join(", ")
                    ),
                ));
            }
            if let Some(accent) = color_of(&value["accent"]) {
                let ink = |layer: &usize| {
                    self.context
                        .now
                        .looks
                        .get(layer)
                        .map_or(0.0, |look| look.ink)
                };
                let mut smallest = layers[0];
                for layer in &layers[1..] {
                    if ink(layer) < ink(&smallest) {
                        smallest = *layer;
                    }
                }
                let holders: Vec<usize> = layers
                    .iter()
                    .copied()
                    .filter(|layer| self.colors_of(*layer).contains(&accent))
                    .collect();
                if holders != vec![smallest] {
                    let held = if holders.is_empty() {
                        ["どの層にも無い".to_owned(), "no layer".to_owned()]
                    } else {
                        let list = format!("{holders:?}");
                        [list.clone(), list]
                    };
                    return Err(refusal(
                        "b17_accent",
                        format!(
                            "B17: 強調の色 {} は、面積のいちばん小さい layer {smallest} だけに当てる（今は {}）",
                            accent.as_str(),
                            held[0]
                        ),
                        format!(
                            "B17: the accent color {} goes on the layer of the smallest area, layer {smallest}, alone (now {})",
                            accent.as_str(),
                            held[1]
                        ),
                    ));
                }
            }
        }
        if let Some(value) = self.law("B19") {
            let far = list_layers(&value["layers"]);
            for layer in &layers {
                let need = if far.contains(layer) {
                    B19_MAIN
                } else {
                    VISIBLE
                };
                for color in self.colors_of(*layer) {
                    if self.seen(*layer, color) < need {
                        return Err(refusal(
                            "b19",
                            format!(
                                "B19: layer {layer} の {} と地 {} の描いた明るさの差が {need} 未満",
                                color.as_str(),
                                ground.as_str()
                            ),
                            format!(
                                "B19: layer {layer} in {} stands less than {need} from the ground {} in drawn lightness",
                                color.as_str(),
                                ground.as_str()
                            ),
                        ));
                    }
                }
            }
        }
        if let Some(value) = self.law("B20") {
            let layer = layer_number(&value["accent_layer"]);
            let found = self.colors_of(layer);
            let accent = match found.as_slice() {
                [color]
                    if self.context.paint(*color).place.is_some()
                        && self.chroma(layer, *color) >= CHROMATIC =>
                {
                    Some(*color)
                }
                _ => None,
            };
            let Some(accent) = accent else {
                let names: Vec<&str> = found.iter().map(|color| color.as_str()).collect();
                return Err(refusal(
                    "b20_accent",
                    format!(
                        "B20: 強調の layer {layer} の色が、描いて一色の有彩色に見えない（{}）",
                        names.join(", ")
                    ),
                    format!(
                        "B20: the accent layer {layer} does not read as one chromatic color when drawn ({})",
                        names.join(", ")
                    ),
                ));
            };
            let base = if self.context.ground_place().is_some() {
                Some(ground)
            } else {
                self.first_color(layer_number(&value["layer"]))
            };
            let base_place = base.and_then(|base| self.context.paint(base).place);
            let accent_place = self.context.paint(accent).place.unwrap_or(0.0);
            if base_place.is_none_or(|place| warm(place) == warm(accent_place)) {
                let base_name = base.map_or("", Color::as_str);
                return Err(refusal(
                    "b20_temperature",
                    format!(
                        "B20: 強調の {} は {base_name}（有彩の地か、基準の層 layer の色）と反対の温度にする（色相環の位置で、暖＝黄から赤紫、寒＝紫から黄緑。無彩の基準には温度が無い）",
                        accent.as_str()
                    ),
                    format!(
                        "B20: the accent {} takes the temperature opposite to {base_name} (a chromatic ground, or the base layer's color; on the wheel, warm runs from yellow to red-purple, cool from purple to yellow-green; an achromatic base has no temperature)",
                        accent.as_str()
                    ),
                ));
            }
        }
        if let Some(value) = self.law("C8") {
            let kind = value["chord"].as_str().unwrap_or_default();
            let places = self.drawn_places();
            if !chord(kind, &places) {
                let shown: Vec<String> =
                    places.iter().map(|place| format!("{place:.0}°")).collect();
                return Err(refusal(
                    "c8_chord",
                    format!(
                        "C8: 地と層の有彩色の位置（{}）が {kind} の和音にならない",
                        shown.join(", ")
                    ),
                    format!(
                        "C8: the chromatic places of the ground and the layers ({}) do not make a {kind} chord",
                        shown.join(", ")
                    ),
                ));
            }
        }
        Ok(())
    }

    fn check_limits(&self) -> Result<(), Refusal> {
        let ScoreLimits {
            max_instructions,
            max_marks,
        } = self.context.limits;
        let instructions = self
            .out
            .score
            .counted_instructions_from(&self.context.score);
        if instructions > max_instructions {
            return Err(refusal(
                "too_many_instructions",
                format!(
                    "指示が {instructions} になり上限 {max_instructions} を超える。重ねる層を減らす"
                ),
                format!(
                    "the colors leave {instructions} instructions, over the limit of {max_instructions}; layer fewer layers"
                ),
            ));
        }
        let marks: u64 = self
            .out
            .score
            .instructions
            .iter()
            .map(|instruction| u64::from(count_of(instruction)))
            .sum();
        if marks > max_marks {
            return Err(refusal(
                "too_many_marks",
                format!("痕が {marks} になり上限 {max_marks} を超える。重ねる層を減らす"),
                format!(
                    "the colors leave {marks} marks, over the limit of {max_marks}; layer fewer layers"
                ),
            ));
        }
        Ok(())
    }
}

// --- printing what the colors changed ----------------------------------------------------------

/// The printed plan with what the color laws changed: each layer they changed
/// is edited, and the lower colors of a kasane are printed before it.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorsPrint {
    pub printed: PrintedPlan,
    /// The layer of the plan before the colors each printed layer comes from.
    pub from: Vec<usize>,
    /// The printed layers that are a kasane's lower colors.
    pub under: BTreeSet<usize>,
    /// The printed layers the colors changed.
    pub changed: BTreeSet<usize>,
}

/// How far a kasane's lower copy moves from the mark it lies under: right and
/// down, and on a side where the widest shift (`offset`) would leave the paper,
/// inward. A region with no room either way keeps that side; one with no room
/// on both sides moves off the paper, and the answer is refused.
fn kasane_shift(region: [f64; 4], d: f64, offset: f64) -> [f64; 2] {
    let toward = |low: f64, high: f64| {
        if high + offset <= 1.0 {
            Some(d)
        } else if low - offset >= 0.0 {
            Some(-d)
        } else {
            None
        }
    };
    match (toward(region[0], region[2]), toward(region[1], region[3])) {
        (None, None) => [d, d],
        (x, y) => [x.unwrap_or(0.0), y.unwrap_or(0.0)],
    }
}

fn stroke_width(mark: &Instruction, units: Units) -> f64 {
    inku_render::marks::mark_width(mark, inku_render::types::CanvasSize::new(units.x, units.y))
}

fn thin_outline(mark: &Instruction, units: Units) -> bool {
    !mark.filled
        && mark.surface.is_none()
        && area_factor(mark.primitive).is_some()
        && stroke_width(mark, units) < KASANE_MIN_OUTLINE
}

/// One mark, in square short-side units. A row is judged by each mark,
/// not by its count or the extent of the whole row.
fn kasane_area(mark: &Instruction, units: Units) -> f64 {
    if let Some(stroke) = laws::stroke_metrics(mark, units) {
        return stroke.area();
    }
    if let Some(ring) = laws::ring_area(mark) {
        return ring;
    }
    let (hx, hy) = laws::extent(mark, units);
    let (w, h) = (2.0 * hx, 2.0 * hy);
    match mark.primitive {
        Primitive::Polygon => 0.7 * w * h,
        Primitive::Cloudform => 0.75 * w * h,
        _ => area_factor(mark.primitive).map_or_else(
            || w.max(h) * stroke_width(mark, units),
            |factor| factor * w * h,
        ),
    }
}

/// Fraction of the lower mark exposed by the shift, in short-side units.
fn kasane_shows(mark: &Instruction, units: Units, offset: f64) -> f64 {
    let region = laws::placed_region(mark).unwrap_or([0.5; 4]);
    let [dx, dy] = kasane_shift(region, offset, offset);
    let (dx, dy) = (dx * units.x, dy * units.y);
    if mark.is_outline_face()
        && let Some(path) = &mark.path
    {
        let (s, c) = mark.rotation.unwrap_or_default().to_radians().dsin_cos();
        let points: Vec<_> = path
            .iter()
            .map(|p| inku_score::Point::new(p.x * units.x, p.y * units.y))
            .collect();
        return inku_score::polyline::outline_exposure(
            &points,
            inku_score::Point::new(dx * c + dy * s, dy * c - dx * s),
        );
    }
    if laws::is_line(mark.primitive)
        || mark.primitive == Primitive::Arc
        || mark.ring_width().is_some()
    {
        let width = laws::stroke_metrics(mark, units)
            .map_or_else(|| stroke_width(mark, units), |s| s.mean_width);
        return (dx.abs().max(dy.abs()) / width).min(1.0);
    }
    // Undo the rotation, then normalize to a box of width and height one.
    let (hx, hy) = laws::extent(mark, units);
    let (sin, cos) = mark.rotation.unwrap_or(0.0).to_radians().dsin_cos();
    let x = (dx * cos + dy * sin) / (2.0 * hx);
    let y = (dy * cos - dx * sin) / (2.0 * hy);
    let covered = match mark.primitive {
        Primitive::Square => (1.0 - x.abs()).max(0.0) * (1.0 - y.abs()).max(0.0),
        Primitive::Triangle => {
            // Each inward edge cuts the side of the similar intersection.
            let cut = (-y).max(0.0) + (y / 2.0 + x).max(0.0) + (y / 2.0 - x).max(0.0);
            (1.0 - cut).max(0.0).powi(2)
        }
        _ => {
            // Ellipses (also the approximation for polygons and cloudforms)
            // become circles. The intersection is two circular segments.
            let distance = x.dhypot(y).min(1.0);
            let chord = (1.0 - distance * distance).sqrt();
            (chord.datan2(distance) - distance * chord) * std::f64::consts::FRAC_2_PI
        }
    };
    1.0 - covered
}

/// The place a kasane's lower copy is printed at, and the action it takes.
fn copy_place(
    copy: &Instruction,
    units: Units,
    layer: &mut inku_ddl::work_plan::WorkPlanLayer,
) -> Option<NumericPlace> {
    let count = count_of(copy);
    if laws::is_line(copy.primitive) && count == 1 {
        layer.proportion = None;
        return laws::line_ends(copy, units);
    }
    match laws::recipe(copy)? {
        inku_score::ResolvedPlacementRecipe::Place => Some(NumericPlace::Point {
            at: laws::center_of(copy),
        }),
        inku_score::ResolvedPlacementRecipe::Grid { .. } => {
            layer.action = "tile".to_owned();
            laws::moved_range(copy, units)
        }
        _ if laws::is_row(copy) => {
            layer.action = "line_up".to_owned();
            laws::row_ends(copy, units)
        }
        _ => None,
    }
}

/// Print what the colors changed, or `None` when a changed layer is one the
/// printer cannot write.
#[allow(clippy::too_many_lines)]
fn print_colors(context: &ColorsContext, painted: &Painted) -> Option<ColorsPrint> {
    let printed = &context.printed;
    let units = context.units;
    let first = context.first_plan_layer();
    let before = laws::layers(&context.score);
    let after = laws::layers(&painted.score);
    let mut out = ColorsPrint {
        printed: PrintedPlan {
            plan: WorkPlan {
                layers: Vec::new(),
                ..printed.plan.clone()
            },
            ranges: Vec::new(),
            joints: Vec::new(),
            numeric: Vec::new(),
        },
        from: Vec::new(),
        under: BTreeSet::new(),
        changed: BTreeSet::new(),
    };
    for (k, plan_layer) in printed.plan.layers.iter().enumerate() {
        let layer = first + k;
        let was: Vec<&Instruction> = before
            .get(&layer)?
            .iter()
            .map(|p| &context.score.instructions[*p])
            .collect();
        let is: Vec<&Instruction> = after
            .get(&layer)?
            .iter()
            .map(|p| &painted.score.instructions[*p])
            .collect();
        if was == is {
            out.printed.plan.layers.push(plan_layer.clone());
            out.printed.ranges.push(printed.ranges[k].clone());
            out.printed.joints.push(printed.joints[k].clone());
            out.printed.numeric.push(printed.numeric[k].clone());
            out.from.push(k);
            continue;
        }
        let [before_mark] = was.as_slice() else {
            return None;
        };
        let lower = painted.kasane.get(&layer).map_or(0, Vec::len);
        let (copies, top) = is.split_at(is.len().checked_sub(1)?);
        if copies.len() != lower {
            return None;
        }
        let top = top[0];
        let mut edited = plan_layer.clone();
        let mut numeric = printed.numeric[k].clone().unwrap_or_default();
        laws::write_ring(&mut numeric, top, units);
        let colors_changed = layer_colors(&context.score, &before[&layer])
            != layer_colors(&painted.score, &after[&layer])
            || lower > 0;
        match painted.cycles.get(&layer) {
            Some((colors, shift)) => {
                numeric.cycle = Some(colors.clone());
                numeric.shift = *shift;
                edited
                    .attributes
                    .insert(WorkPlanSlot::Color, colors[0].as_str().to_owned());
            }
            None => {
                if colors_changed {
                    numeric.cycle = None;
                    numeric.shift = false;
                    edited
                        .attributes
                        .insert(WorkPlanSlot::Color, top.color.as_str().to_owned());
                }
            }
        }
        if let Some(fade) = painted.fades.get(&layer) {
            numeric.fade = Some(*fade);
        }
        if painted.handled.contains(&layer) {
            match top.surface_intensity {
                SurfaceIntensity::Dense => {
                    edited
                        .attributes
                        .insert(WorkPlanSlot::Handling, "dense".to_owned());
                }
                SurfaceIntensity::Faint => {
                    edited
                        .attributes
                        .insert(WorkPlanSlot::Handling, "faint".to_owned());
                }
                SurfaceIntensity::Normal => {
                    edited.attributes.remove(&WorkPlanSlot::Handling);
                }
            }
        }
        if painted.filled.contains(&layer) && !before_mark.filled {
            edited.set_untextured_surface("flat");
        }
        // A kasane's lower colors, printed first so that they are drawn under it.
        for copy in copies {
            let mut under = edited.clone();
            under
                .attributes
                .insert(WorkPlanSlot::Color, copy.color.as_str().to_owned());
            let place = copy_place(copy, units, &mut under)?;
            let written = NumericWriting {
                place: Some(place),
                size: numeric.size,
                turn: numeric.turn,
                sides: numeric.sides,
                fade: numeric.fade,
                via: copy.path.as_ref().map_or_else(
                    || numeric.via.clone(),
                    |path| path[1..path.len() - 1].iter().map(|p| [p.x, p.y]).collect(),
                ),
                stroke_width: numeric.stroke_width,
                follow_path: numeric.follow_path,
                ..NumericWriting::default()
            };
            out.under.insert(out.printed.plan.layers.len());
            out.changed.insert(out.printed.plan.layers.len());
            out.printed.plan.layers.push(under);
            out.printed.ranges.push(None);
            out.printed.joints.push(None);
            out.printed.numeric.push(Some(written));
            out.from.push(k);
        }
        out.changed.insert(out.printed.plan.layers.len());
        out.printed.plan.layers.push(edited);
        out.printed.ranges.push(printed.ranges[k].clone());
        out.printed.joints.push(printed.joints[k].clone());
        out.printed.numeric.push(Some(numeric));
        out.from.push(k);
    }
    Some(out)
}

/// The laws a reader chose for the colors and the plan printed with them.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorsChosen {
    pub laws: Vec<&'static str>,
    pub main_law: String,
    /// The ground the colors chose, when they changed it.
    pub ground: Option<Color>,
    pub notes: Vec<ColorNote>,
    pub print: ColorsPrint,
    /// For each printed layer of the plan after the colors, the colors its
    /// instructions should compile to and its fade.
    expected: Vec<(BTreeSet<&'static str>, LayerFade)>,
}

impl ColorsChosen {
    #[cfg(test)]
    pub(crate) fn for_print_test(print: ColorsPrint) -> Self {
        Self {
            laws: vec![],
            main_law: "D5".into(),
            ground: None,
            notes: vec![],
            print,
            expected: vec![],
        }
    }

    /// Whether a compiled Score of the printed document draws what the colors
    /// chose: the ground they chose, and each printed layer's colors and fade.
    #[must_use]
    pub fn compiled_as_chosen(&self, score: &Score) -> bool {
        self.compiled_with_retained(score, None, None)
    }

    /// A rejected print leaves one original layer in place, including when
    /// several lower copies had been proposed for that layer.
    pub(crate) fn compiled_with_retained(
        &self,
        score: &Score,
        retained: Option<(&ColorsContext, &BTreeSet<usize>)>,
        regrounded: Option<&Score>,
    ) -> bool {
        if self.ground.is_some_and(|ground| score.background != ground) {
            return false;
        }
        let layers = laws::layers(score);
        let first = self.print.printed.first_plan_layer();
        let baseline = regrounded.or_else(|| retained.map(|(context, _)| &context.score));
        let original = baseline.map(laws::layers);
        let mut next = first;
        self.expected.iter().enumerate().all(|(k, (colors, fade))| {
            let source = self.print.from[k];
            if retained.is_some_and(|(_, skipped)| skipped.contains(&source)) {
                if self.print.under.contains(&k) {
                    return true;
                }
                let Some((base, before)) =
                    baseline.zip(original.as_ref().and_then(|m| m.get(&(first + source))))
                else {
                    return false;
                };
                let current = layers.get(&next);
                next += 1;
                return current.is_some_and(|after| {
                    // A copy inserted in a previous layer can shift source indices.
                    let fades = |s: &Score, positions: &[usize]| {
                        positions
                            .iter()
                            .map(|i| {
                                (
                                    s.instructions[*i].arrangement.as_ref().map(|a| a.fade),
                                    s.instructions[*i].fade_within,
                                )
                            })
                            .collect::<Vec<_>>()
                    };
                    compiled_colors(base, before) == compiled_colors(score, after)
                        && fades(base, before) == fades(score, after)
                });
            }
            let Some(positions) = layers.get(&next) else {
                return false;
            };
            next += 1;
            if let Some(base) = regrounded
                && !self.print.changed.contains(&k)
            {
                // A leaf word can draw a different number of marks when another
                // line changes. Compare the layer's ink and fade, not its count.
                let Some(before) = original.as_ref().and_then(|m| m.get(&(first + source))) else {
                    return false;
                };
                return compiled_colors(score, positions) == compiled_colors(base, before)
                    && layer_fade(score, positions) == layer_fade(base, before);
            }
            compiled_colors(score, positions) == *colors && layer_fade(score, positions) == *fade
        })
    }
}

/// Read a reply to the color request, check it and apply it.
pub fn choose_colors(
    response: &str,
    context: &ColorsContext,
    limits: PromptLimits,
) -> Result<ColorsChosen, Refusal> {
    if response.len() > limits.max_response_bytes {
        return Err(refusal(
            "too_long",
            "答えが長すぎる".to_owned(),
            "the answer is too long".to_owned(),
        ));
    }
    let Ok(answer) = serde_json::from_str::<Value>(response) else {
        return Err(refusal(
            "not_json",
            "答えが JSON として読めない".to_owned(),
            "the answer does not read as JSON".to_owned(),
        ));
    };
    apply_colors(&answer, context)
}

/// Check an answer value and paint the Score with it.
///
/// An answer that changes the ground is checked and painted on the work on
/// that ground, which comes back with it (2026-10-21).
fn painted(
    answer: &Value,
    context: &ColorsContext,
) -> Result<(Answer, Painted, Option<ColorsContext>), Refusal> {
    let regrounded = match chosen_ground(answer, context)? {
        Some(ground) => Some(context.regrounded(ground).ok_or_else(|| {
            refusal(
                "ground_undrawn",
                format!("地を {} にした画を描けない", ground.as_str()),
                format!(
                    "the picture cannot be drawn on a {} ground",
                    ground.as_str()
                ),
            )
        })?),
        None => None,
    };
    let on = regrounded.as_ref().unwrap_or(context);
    let (answer, mut notes) = check(answer, context, on)?;
    ground_hides(context, on, &answer)?;
    let mut painted = Painting::new(on, &answer, false).run()?;
    notes.append(&mut painted.notes);
    painted.notes = notes;
    Ok((answer, painted, regrounded))
}

/// The Score an answer value paints, before it is printed, and the tool's
/// notes (the recorded answers' replay compares it with the prototype's
/// Score).
#[doc(hidden)] // observed by tests/color_replay.rs only
pub fn paint_colors(
    answer: &Value,
    context: &ColorsContext,
) -> Result<(Score, Vec<ColorNote>), Refusal> {
    let (_, painted, _) = painted(answer, context)?;
    Ok((painted.score, painted.notes))
}

/// Apply an answer value and print what it changed, the ground it chose in
/// the background sentence (added when the plan had none).
pub fn apply_colors(answer: &Value, context: &ColorsContext) -> Result<ColorsChosen, Refusal> {
    let (answer, painted, regrounded) = painted(answer, context)?;
    let on = regrounded.as_ref().unwrap_or(context);
    let notes = painted.notes.clone();
    let mut print = print_colors(on, &painted).ok_or_else(|| {
        refusal(
            "unprintable",
            "配色が変えた層を書けない".to_owned(),
            "a layer the colors changed cannot be written".to_owned(),
        )
    })?;
    let ground = on.ground_from.map(|_| on.ground());
    if let Some(ground) = ground {
        print.printed.plan.background = Some(ground.as_str().to_owned());
    }
    let first = context.first_plan_layer();
    let before = laws::layers(&context.score);
    let after = laws::layers(&painted.score);
    let mut expected = Vec::new();
    let mut copy = 0;
    for (j, &k) in print.from.iter().enumerate() {
        let layer = first + k;
        // print_colors emits the lower copies in order before the layer itself.
        let positions = &after[&layer];
        let marks = if print.under.contains(&j) {
            let mark = &positions[copy..=copy];
            copy += 1;
            mark
        } else {
            let lower = painted.kasane.get(&layer).map_or(0, Vec::len);
            copy = 0;
            &positions[lower..]
        };
        // Every copy uses the original template. Its index in the painted
        // score can be stale after inserting lower copies.
        let colors = if let Some(mut colors) = template_colors(&context.score, &before[&layer]) {
            if print.changed.contains(&j)
                && let Some(from) = context.object_sources.get(&layer)
                && colors.remove(from.as_str())
            {
                colors.insert(painted.score.instructions[marks[0]].color.as_str());
            }
            colors
        } else {
            layer_colors(&painted.score, marks)
        };
        let mut fade = layer_fade(&painted.score, positions);
        if let Some(direction) = painted.fades.get(&layer) {
            fade.row = if matches!(direction, FadeDirection::Outward) {
                Fade::Outward
            } else {
                Fade::Directional
            };
        }
        expected.push((colors, fade));
    }
    let laws: Vec<&'static str> = COLOR_LAWS
        .iter()
        .copied()
        .filter(|law| answer.laws.contains_key(law))
        .collect();
    Ok(ColorsChosen {
        laws,
        main_law: answer.main_law.clone(),
        ground,
        notes,
        print,
        expected,
    })
}

/// The laws record with the sentences the colors printed again: a recorded
/// sentence of a layer the colors changed becomes its new sentence, and a
/// kasane's lower copies join their layer. `old` and `new` are the documents'
/// sources before and after the colors.
#[must_use]
pub fn reprinted_record(
    record: &crate::laws_record::LawsLayerRecord,
    print: &ColorsPrint,
    old: &str,
    new: &str,
) -> crate::laws_record::LawsLayerRecord {
    let tail = |source: &str, count: usize| -> Vec<String> {
        let lines: Vec<&str> = source.lines().collect();
        lines[lines.len().saturating_sub(count)..]
            .iter()
            .map(|line| line.trim().to_owned())
            .collect()
    };
    let before_count = print.from.iter().copied().max().map_or(0, |k| k + 1);
    let old_lines = tail(old, before_count);
    let new_lines = tail(new, print.from.len());
    let mut out = record.clone();
    for layer in &mut out.layers {
        let mut sentences: Vec<String> = Vec::new();
        for sentence in &layer.sentences {
            let Some(k) = old_lines.iter().position(|line| line == sentence) else {
                sentences.push(sentence.clone());
                continue;
            };
            for (j, from) in print.from.iter().enumerate() {
                if *from == k
                    && let Some(line) = new_lines.get(j)
                    && !sentences.contains(line)
                {
                    sentences.push(line.clone());
                }
            }
        }
        layer.sentences = sentences;
    }
    out
}

#[cfg(test)]
mod kept_tests;
#[cfg(test)]
mod law_tests;

#[cfg(test)]
pub(crate) mod verification_tests;

#[cfg(test)]
mod regrounded_tests;

#[cfg(test)]
mod message_tests {
    use super::grouped_pairs;

    /// D3's pairs are grouped by the strong layer and keep every pair
    /// (2026-12-08, BII).
    #[test]
    fn d3_pairs_are_grouped_by_the_strong_layer() {
        let pairs = [(3, 1), (3, 4), (3, 7), (5, 3), (8, 2), (8, 9)];
        let grouped = grouped_pairs(&pairs, "／");
        assert_eq!(grouped, "3-1,4,7／5-3／8-2,9");
        let back: Vec<(usize, usize)> = grouped
            .split('／')
            .flat_map(|group| {
                let (strong, nears) = group.split_once('-').unwrap();
                let strong: usize = strong.parse().unwrap();
                nears
                    .split(',')
                    .map(move |near| (strong, near.parse().unwrap()))
            })
            .collect();
        assert_eq!(back, pairs);
        assert_eq!(grouped_pairs(&[(0, 1)], "; "), "0-1");
    }
}

#[cfg(test)]
mod kasane_tests {
    use super::*;
    use inku_ddl::ResolvedInstructionLanguage::{En, Ja};
    fn scene(x: &str, ink: &str) -> ColorsContext {
        let text = format!(
            "画面比1:1。\n背景を白で埋める。\n画面の横0.4、縦0.5の位置に、直径0.6の青の塗りの円を1個置く。\n画面の横{x}、縦0.5の位置に、直径0.1の{ink}の塗りの円を1個置く。"
        );
        law_tests::described_context(&text, Ja, &crate::laws::board_test_palette(false), "").0
    }

    /// A ring (I-875) is counted and kept as a line: nothing fills it, and
    /// the sentence written back keeps its width.
    #[test]
    fn a_ring_is_not_filled_and_keeps_its_width() {
        let text = "画面比1:1。\n背景を白で埋める。\n画面の横0.5、縦0.5の位置に、幅0.8、高さ0.6の、幅0.05の青の空の楕円を1個置く。";
        let ctx =
            law_tests::described_context(text, Ja, &crate::laws::board_test_palette(false), "").0;
        let mut ring = ctx.score.instructions[0].clone();
        let area = kasane_area(&ring, ctx.units);
        // Half a turn's length by half axes 0.4 and 0.3 is about 2.2.
        assert!((area - 2.21 * 0.05).abs() < 0.005, "{area}");
        assert!(ctx.c9_layers().is_empty());
        lay_flat(&mut ring);
        assert!(!ring.filled);
        let mut numeric = NumericWriting::default();
        laws::write_ring(&mut numeric, &ring, ctx.units);
        assert_eq!(numeric.stroke_width, Some([0.05; 2]));
        assert!(numeric.size.is_some());
    }

    #[test]
    fn unchanged_requests_on_bare_paper() {
        use sha2::{Digest, Sha256};
        let ctx = scene("0.88", "赤");
        assert!(ctx.small_overlays.is_empty());
        for (lang, expected) in [
            (
                Ja,
                "dad643d0fca83796f414307c533f2604c8d5d1ef8728d567388801a9600c47e9",
            ),
            (
                En,
                "ded9f8007cf4851aa09675ef2e8bf661fe32a86f73bbdad5cc5fc721de0e50d0",
            ),
        ] {
            assert_eq!(
                Sha256::digest(ctx.message("test", lang))
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>(),
                expected
            );
        }
    }

    #[test]
    fn every_mark_must_be_small_on_a_different_color() {
        let mut ctx = scene("0.4", "赤");
        assert_eq!(ctx.small_overlays, BTreeSet::from([1]));
        assert!(
            ctx.regrounded(Color::Yellow)
                .unwrap()
                .small_overlays
                .contains(&1)
        );
        assert!(scene("0.4", "青").small_overlays.is_empty());
        ctx.fixed.insert(1, "B15".to_owned());
        assert!(ctx.find_small_overlays().is_empty());
        ctx.fixed.clear();
        for (x, y) in [(1., 1.), (1., 2.), (2., 1.)] {
            ctx.units.x = x;
            ctx.units.y = y;
            for (area, small) in [(0.02999, true), (0.03, false), (0.03001, false)] {
                let mark = &mut ctx.score.instructions[1];
                mark.primitive = Primitive::Square;
                mark.radius = None;
                mark.size = Some(inku_score::Point::new(0.25, area * 4. * x * y));
                assert_eq!(ctx.find_small_overlays().contains(&1), small);
            }
        }
        ctx.score
            .instructions
            .push(ctx.score.instructions[1].clone());
        ctx.score.instructions[1].size = Some(inku_score::Point::new(0.1, 0.1));
        assert!(!ctx.find_small_overlays().contains(&1));
    }

    #[test]
    fn closed_outlines_use_the_rendered_stroke_width() {
        use inku_score::{Thinness, Weight};
        let mut ctx = scene("0.88", "赤");
        for shape in [
            Primitive::Circle,
            Primitive::Ellipse,
            Primitive::Square,
            Primitive::Triangle,
            Primitive::Polygon,
            Primitive::Cloudform,
        ] {
            for (weight, thinness, filled, eligible) in [
                (Weight::Pen, Some(Thinness::Fine), false, false),
                (Weight::Gouache, Some(Thinness::Thick), false, true),
                (Weight::Watercolor, None, false, true),
                (Weight::Pen, None, true, true),
            ] {
                let mark = &mut ctx.score.instructions[0];
                mark.primitive = shape;
                mark.weight = weight;
                mark.thinness = thinness;
                mark.filled = filled;
                assert_eq!(
                    ctx.kasane_layers().contains(&0),
                    eligible,
                    "{shape:?} {weight:?}"
                );
            }
        }
    }

    #[test]
    fn textured_faces_are_not_thin_outlines() {
        use inku_score::Weight;
        let mut ctx = scene("0.88", "赤");
        for weight in [Weight::Chalk, Weight::Pencil] {
            let mark = &mut ctx.score.instructions[0];
            mark.weight = weight;
            mark.filled = false;
            mark.surface = None;
            assert!(thin_outline(mark, ctx.units));
            assert!(!ctx.kasane_layers().contains(&0));
            for texture in ["grain", "brushmarks"] {
                ctx.score.instructions[0].surface =
                    Some(serde_json::from_value(json!({"texture": texture})).unwrap());
                assert!(ctx.kasane_layers().contains(&0), "{weight:?} {texture}");
            }
        }
    }

    #[test]
    fn small_targets_are_listed_only_if_a_dark_undercolor_exists() {
        let mut ctx = scene("0.4", "赤");
        assert!(ctx.choice_lines(0).iter().any(|s|s=="- C7: targets: 0, 1（1 は小さい層。裏と中は、表より lightness が 0.09 以上低い色にする）"));
        assert!(ctx.choice_lines(1).iter().any(|s|s=="- C7: targets: 0, 1 (1 is a small layer: take an inner and a middle color at least 0.09 lower in lightness than the outer)"));
        ctx.small_overlays = BTreeSet::from([5, 9]);
        assert_eq!(
            ctx.kasane_hint(&[2, 5, 9], false),
            " (5 and 9 are small layers: take an inner and a middle color at least 0.09 lower in lightness than the outer)"
        );
        ctx.small_overlays = BTreeSet::from([1]);
        for paint in &mut ctx.paints {
            paint.lightness = 0.5;
        }
        ctx.paints[index_of(Color::Red)].lightness = 0.59;
        assert!(ctx.dark_under(Color::Red, Color::Black));
        assert!(ctx.kasane_layers().contains(&1));
        ctx.paints[index_of(Color::Red)].lightness = 0.58999;
        assert_eq!(ctx.kasane_layers(), [0]);
    }

    #[test]
    fn only_the_small_target_loses_a_light_undercolor() {
        let ctx = scene("0.4", "赤");
        let answer = |targets: Value, inner: &str, middle: &str| json!({"main_law":"C7","laws":{"C7":{"targets":targets,"omote":"red","ura":inner,"naka":middle,"kasane_name":"test","offset":"small"}},"reason":""});
        let (_, mixed, _) = painted(&answer(json!([1, 0]), "yellow", "none"), &ctx).unwrap();
        assert!(mixed.kasane.contains_key(&0));
        assert!(!mixed.kasane.contains_key(&1));
        assert!(
            mixed
                .notes
                .iter()
                .any(|n| n.code == "c7_light_under" && n.layer == Some(1))
        );
        for (inner, middle, ja, en) in [
            ("yellow", "none", "裏 yellow", "inner yellow"),
            ("black", "yellow", "中 yellow", "middle yellow"),
        ] {
            let err = painted(&answer(json!([1]), inner, middle), &ctx)
                .err()
                .unwrap();
            assert_eq!(err.code, "c7_light_under");
            assert!(err.ja.contains("層 1") && err.ja.contains(ja));
            assert!(err.en.contains("layer 1") && err.en.contains(en));
        }
        let (_, retry, _) = painted(&answer(json!([1]), "black", "none"), &ctx).unwrap();
        assert_eq!(retry.kasane[&1], [Color::Black]);
    }

    #[test]
    fn an_outer_like_a_broad_neighbor_keeps_the_layers_own_color() {
        // Yellow is all but the white of the ground: not seen, but the drawer's.
        let mut palette = crate::laws::board_test_palette(false);
        for paint in palette.observations.as_mut().unwrap() {
            if paint.abstract_color == Color::Yellow {
                paint.concrete_rgb = [250, 250, 246];
            }
        }
        // (left ink, left width, right ink, right width, the right one's
        // center, colors given by the answer, whether it keeps its own)
        for (left, wide, right, width, x, colors, kept) in [
            ("青", 0.4, "黄", 0.4, 0.7, json!([]), true),
            ("青", 0.4, "赤", 0.4, 0.7, json!([]), true),
            // The neighbor is narrower than a tenth of the canvas.
            ("青", 0.15, "赤", 0.4, 0.575, json!([]), false),
            // So is the layer itself.
            ("青", 0.4, "赤", 0.15, 0.575, json!([]), false),
            // The two were one color before.
            (
                "赤",
                0.4,
                "赤",
                0.4,
                0.7,
                json!([{"layer":0,"color":"blue"}]),
                false,
            ),
            // They do not touch.
            ("青", 0.3, "赤", 0.3, 0.8, json!([]), false),
            // The neighbor takes the outer color in the same answer.
            (
                "緑",
                0.4,
                "赤",
                0.4,
                0.7,
                json!([{"layer":0,"color":"blue"}]),
                true,
            ),
            // The layer gets its own color back when the answer recolored it.
            (
                "青",
                0.4,
                "赤",
                0.4,
                0.7,
                json!([{"layer":1,"color":"green"}]),
                true,
            ),
            // The layer is in the outer color already.
            ("青", 0.4, "青", 0.4, 0.7, json!([]), false),
        ] {
            let text = format!(
                "画面比1:1。\n背景を白で埋める。\n画面の横0.3、縦0.5の位置に、幅{wide}、高さ0.6の{left}の塗りの四角を1個置く。\n画面の横{x}、縦0.5の位置に、幅{width}、高さ0.6の{right}の塗りの四角を1個置く。"
            );
            let ctx = law_tests::described_context(&text, Ja, &palette, "").0;
            assert!(ctx.seen(1, Color::Yellow) < VISIBLE);
            let mut answer = json!({"main_law":"C7","laws":{"C7":{"targets":[1],"omote":"blue","ura":"black","naka":"none","kasane_name":"test","offset":"small"}},"reason":""});
            if colors != json!([]) {
                // C7 reads `colors` only beside a law that takes them.
                answer["laws"]["B19"] = json!({"layers":[0]});
                answer["colors"] = json!({ "layers": colors });
            }
            let (_, out, _) = painted(&answer, &ctx)
                .unwrap_or_else(|err| panic!("{left} {wide} {right} {width} {err:?}"));
            let marks = laws::layers(&out.score);
            let own = ctx.score.instructions[1].color;
            let expected = if kept { own } else { Color::Blue };
            let top = *marks[&1].last().unwrap();
            assert_eq!(
                (out.score.instructions[top].color, out.kasane[&1].as_slice()),
                (expected, &[Color::Black][..]),
                "{left} {wide} {right} {width}"
            );
            assert_eq!(
                out.notes
                    .iter()
                    .any(|n| n.code == "c7_own_outer" && n.layer == Some(1)),
                kept,
                "{left} {wide} {right} {width}"
            );
        }
    }
}
