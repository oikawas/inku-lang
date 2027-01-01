//! The paint a description names outright.
//!
//! Some catalogs hold two or three paints in one hue band, and `render_seed`
//! picks one of them for the work (`inku_render::palette`). A description that
//! says 「真っ赤」 or "pure red" means a red that looks red, so for those words,
//! and for vermilion, the paint is chosen here by hand instead. Five bands
//! also use that choice for ordinary red, yellow or specifically deep blue.
//!
//! The choice is written into the work's color map as `recolor:<other paint>`
//! entries, the form a changed color arrangement already uses. A work has one
//! color map, so when a description writes both 「真っ赤」 and a plain 「赤」,
//! both are drawn with the chosen paint.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::description_labels::pipeline_description;

/// A catalog's hue band that holds more than one paint.
struct Band {
    catalog: &'static str,
    color: &'static str,
    /// The paints the seed picks from that may give way to the chosen one.
    paints: &'static [&'static str],
    /// The paint for 「真っ赤」, "pure red" and the like.
    outright: &'static str,
    /// The paint for 「朱」 and "vermilion"; only a red band has one.
    vermilion: Option<&'static str>,
    /// Also use the outright paint for a named red, yellow or deep blue.
    also_when_named: bool,
}

/// Chosen by eye, not by a hue rule: the paint nearest the middle of the band
/// is a pale sea for 「真っ青」, and the reddest hue is not always the clearest.
const BANDS: [Band; 13] = [
    Band {
        catalog: "default",
        color: "red",
        paints: &["#7c2f26", "#a2342a"],
        outright: "#a2342a",
        vermilion: Some("#a2342a"),
        also_when_named: false,
    },
    Band {
        catalog: "ink_season",
        color: "red",
        paints: &["#8c2d1d", "#d3381c"],
        outright: "#d3381c",
        vermilion: Some("#d3381c"),
        also_when_named: false,
    },
    Band {
        catalog: "fresco_study",
        color: "red",
        paints: &["#a0522d", "#c7432f"],
        outright: "#c7432f",
        vermilion: Some("#c7432f"),
        also_when_named: true,
    },
    Band {
        catalog: "open_air_light",
        color: "yellow",
        paints: &["#a3bd5b", "#ffce00"],
        outright: "#ffce00",
        vermilion: None,
        also_when_named: true,
    },
    Band {
        catalog: "ink_porcelain",
        color: "red",
        paints: &["#c91f24", "#ff4d00"],
        outright: "#c91f24",
        vermilion: Some("#ff4d00"),
        also_when_named: false,
    },
    Band {
        catalog: "cool_material",
        color: "blue",
        paints: &["#2c3e50", "#4f8fb8"],
        outright: "#4f8fb8",
        vermilion: None,
        also_when_named: false,
    },
    Band {
        catalog: "dye_earth",
        color: "yellow",
        paints: &["#6b7d3a", "#d6b72a"],
        outright: "#d6b72a",
        vermilion: None,
        also_when_named: true,
    },
    Band {
        catalog: "vivid_material",
        color: "yellow",
        paints: &["#c7a000", "#fff200"],
        outright: "#fff200",
        vermilion: None,
        also_when_named: false,
    },
    Band {
        catalog: "weathered_heritage",
        color: "green",
        paints: &["#004225", "#48684d"],
        outright: "#004225",
        vermilion: None,
        also_when_named: false,
    },
    Band {
        catalog: "sea_stone",
        color: "blue",
        // The night sea (#191970) stays with the seed: this catalog has no
        // purple and lends it that paint, so moving it would turn purple blue.
        paints: &["#005bae", "#89cff0"],
        outright: "#005bae",
        vermilion: None,
        also_when_named: true,
    },
    Band {
        catalog: "moss_bark",
        color: "green",
        paints: &["#3e5a41", "#5da55f"],
        outright: "#5da55f",
        vermilion: None,
        also_when_named: false,
    },
    Band {
        catalog: "neon_plate",
        color: "blue",
        paints: &["#00b7eb", "#2f52d9"],
        outright: "#2f52d9",
        vermilion: None,
        also_when_named: true,
    },
    Band {
        catalog: "lantern_dew",
        color: "purple",
        paints: &["#402445", "#453a6e"],
        outright: "#453a6e",
        vermilion: None,
        also_when_named: false,
    },
];

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("static description paint pattern")
}

/// Japanese words that say a color outright, by color.
static JA_OUTRIGHT: LazyLock<[(&str, Regex); 5]> = LazyLock::new(|| {
    [
        ("red", regex("(?:真っ?|まっ)赤|まっか[なに]")),
        ("blue", regex("(?:真っ?|まっ)青|まっさお")),
        ("yellow", regex("(?:真っ?|まっ)黄|まっきいろ")),
        ("green", regex("(?:真っ?|まっ)緑")),
        ("purple", regex("(?:真っ?|まっ)紫")),
    ]
});

/// 朱 as a color. Names and other words written with it (朱鷺, 朱雀, 朱子学)
/// go on with another kanji and do not match.
static JA_VERMILION: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"朱(?:色|塗|漆|肉|墨|赤|[いくのにをでがとはもへやだ、。，．\s」）)]|$)")
});

/// English words that say a color outright. "True blue" is an idiom.
static EN_OUTRIGHT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"\b(?:pure[ -](red|blue|yellow|green|purple)|true[ -](red|yellow|green|purple)|fire[ -]engine[ -](red))\b",
    )
});

static EN_VERMILION: LazyLock<Regex> = LazyLock::new(|| regex(r"\bvermill?ion\b"));

/// Whether the Japanese word ending where `after` starts is denied, or is not
/// about a color at all.
fn ja_denied(color: &str, before: &str, after: &str) -> bool {
    static LIE: LazyLock<Regex> =
        LazyLock::new(|| regex("^な?(?:大?嘘|大?うそ|大?ウソ|偽|贋|にせ|ニセ)"));
    static PALE_AFTER: LazyLock<Regex> = LazyLock::new(|| regex("^[なの]?(?:顔|表情)"));
    static PALE_BEFORE: LazyLock<Regex> = LazyLock::new(|| regex("(?:顔|顔色|表情)[がはもを]$"));
    static DENIED: LazyLock<Regex> = LazyLock::new(|| {
        regex(concat!(
            r"^(?:以外|[^、。，．,.!?！？\n]{0,12}?(?:",
            "では?な[いくか]|でもな[いく]|じゃな[いく]|にはし?な[いく]|にしな[いく]|にならな|",
            "には?せず|とまでは|というより|を避け|は避け|を使わ|は使わ))",
        ))
    });
    DENIED.is_match(after)
        || match color {
            "red" => LIE.is_match(after),
            // A pale face, not a blue one.
            "blue" => PALE_AFTER.is_match(after) || PALE_BEFORE.is_match(before),
            _ => false,
        }
}

/// Whether the English words just before a color deny it.
fn en_denied(before: &str) -> bool {
    static DENIED: LazyLock<Regex> = LazyLock::new(|| {
        regex(concat!(
            r"(?:\b(?:not|no|never|nor|neither|without|avoid|avoiding|hardly|cannot)|n['’]t|",
            r"\binstead of|\brather than|\banything but)(?:\s+[\w'’-]+){0,3}\s*$",
        ))
    });
    // What a comma, a stop or "but" separates belongs to another statement.
    static CLAUSE: LazyLock<Regex> = LazyLock::new(|| regex(r"[,.;:!?\n]"));
    let clause = CLAUSE.split(before).last().unwrap_or(before);
    let Some(denied) = DENIED.find(clause) else {
        return false;
    };
    // "not blue but pure red" says pure red; "anything but" keeps its own "but".
    denied.as_str().starts_with("anything") || !denied.as_str().contains(" but ")
}

/// A single map covers the whole work. Keep the seed's choice when the
/// description also needs a pink or a light blue in the same band.
fn named_colors(text: &str) -> BTreeSet<&'static str> {
    static OTHER_RED: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            "^(?:人|ちゃ|ん坊|裸|面|恥|の他人|道|外線|紫|茶|褐|銅|煉瓦|レンガ|土|錆|さび|ワイン|玉ねぎ|玉葱|カブ|かぶ)",
        )
    });
    // An outright phrase has already been checked for denial as a whole.
    static OUTRIGHT_PREFIX: LazyLock<Regex> = LazyLock::new(|| regex(r"\b(?:pure|true)[ -]$"));
    static RED_BEFORE: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"(?:\b(?:brick|wine|dark|deep|rust|rose|coral|copper|earth|fire[ -]engine)|berry)[ -]$",
        )
    });
    static RED_AFTER: LazyLock<Regex> =
        LazyLock::new(|| regex(r"^[ -](?:brown|violet|purple|onion|cabbage|wine|clay|earth)\b"));
    static YELLOW_AFTER: LazyLock<Regex> = LazyLock::new(|| regex(r"^[ -](?:green|brown)\b"));
    static PINK: LazyLock<Regex> = LazyLock::new(|| {
        regex(r"桜|桃|ピンク|薄紅|薄赤|\b(?:pink|rosy|blush|cherry[ -]blossom|pale[ -]red)\b")
    });
    static LIGHT_BLUE: LazyLock<Regex> = LazyLock::new(|| {
        regex(
            r"水色|空色|(?:淡い|薄い|明るい)青|\b(?:pale|light|bright|brilliant|ice|sky|powder|baby)[ -]blue\b",
        )
    });
    static JA: LazyLock<Regex> =
        LazyLock::new(|| regex("赤|黄|(?:深い|深く|濃い|濃く|暗い)の?青|群青"));
    static EN: LazyLock<Regex> = LazyLock::new(|| {
        regex(r"\b(?:red|scarlet|yellow|(?:deep|dark)(?:er|est)?[ -]blue|cobalt|ultramarine)\b")
    });

    let mut colors = BTreeSet::new();
    for word in JA.find_iter(text) {
        let after = &text[word.end()..];
        let color = match word.as_str() {
            "赤" if OTHER_RED.is_match(after) => continue,
            "赤" => "red",
            "黄" if after.starts_with(['昏', '泉', '砂', '土', '金', '河', '緑', '葉']) => {
                continue;
            }
            "黄" => "yellow",
            _ => "blue",
        };
        if !ja_denied(color, &text[..word.start()], after) {
            colors.insert(color);
        }
    }
    let mut scarlet = false;
    for word in EN.find_iter(text) {
        let before = &text[..word.start()];
        let after = &text[word.end()..];
        if en_denied(before) {
            continue;
        }
        let color = match word.as_str() {
            "scarlet" => {
                scarlet = true;
                continue;
            }
            "red" | "yellow" if OUTRIGHT_PREFIX.is_match(before) => continue,
            "red" if RED_BEFORE.is_match(before) || RED_AFTER.is_match(after) => continue,
            "red" => "red",
            "yellow" if YELLOW_AFTER.is_match(after) => continue,
            "yellow" => "yellow",
            _ => "blue",
        };
        colors.insert(color);
    }
    if scarlet {
        colors.insert("red");
    } else if PINK.is_match(text) {
        colors.remove("red");
    }
    if LIGHT_BLUE.is_match(text) {
        colors.remove("blue");
    }
    colors
}

/// What a description says about paints.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct NamedPaints {
    additional: BTreeSet<&'static str>,
    outright: BTreeSet<&'static str>,
    vermilion: bool,
}

impl NamedPaints {
    /// Both languages are read, whichever one the work is drawn in.
    pub(crate) fn read(description: &str) -> Self {
        let text = pipeline_description(description);
        let mut named = Self::default();
        for (color, words) in JA_OUTRIGHT.iter() {
            if words.find_iter(&text).any(|word| {
                let before = &text[..word.start()];
                // 「写真赤く」 is a photograph; 「決まっかな」 is a verb.
                let another_word = match before.chars().next_back() {
                    Some('写') => true,
                    Some(c) => word.as_str().starts_with("まっか") && is_kanji(c),
                    None => false,
                };
                !another_word && !ja_denied(color, before, &text[word.end()..])
            }) {
                named.outright.insert(color);
            }
        }
        named.vermilion = JA_VERMILION.find_iter(&text).any(|word| {
            // A name (「陳朱」) or a proverb and an idiom of proofreading.
            let before = &text[..word.start()];
            let rest = &text[word.start() + '朱'.len_utf8()..];
            !before
                .chars()
                .next_back()
                .is_some_and(|c| is_kanji(c) && !"淡薄濃明深古".contains(c))
                && !["に交わ", "を入れ", "が入"]
                    .iter()
                    .any(|idiom| rest.starts_with(idiom))
                && !ja_denied("vermilion", before, rest)
        });
        let lower = text.to_ascii_lowercase();
        named.additional = named_colors(&lower);
        for found in EN_OUTRIGHT.captures_iter(&lower) {
            let word = found.get(0).expect("the whole match");
            let color = found
                .iter()
                .skip(1)
                .flatten()
                .next()
                .expect("one color matched");
            if !en_denied(&lower[..word.start()]) {
                let color = BANDS
                    .iter()
                    .map(|band| band.color)
                    .find(|name| *name == color.as_str());
                named.outright.extend(color);
            }
        }
        named.vermilion |= EN_VERMILION.find_iter(&lower).any(|word| {
            static PLACE: LazyLock<Regex> =
                LazyLock::new(|| regex(r"^ (?:cliffs|lake|river|bay|county|parish)\b"));
            !en_denied(&lower[..word.start()]) && !PLACE.is_match(&lower[word.end()..])
        });
        named
    }

    /// The `recolor:` entries these words add to a catalog's color map.
    pub(crate) fn recolors(&self, catalog: &str) -> BTreeMap<String, String> {
        let mut entries = BTreeMap::new();
        for band in BANDS.iter().filter(|band| band.catalog == catalog) {
            // 「真っ赤」 beside 「朱」 decides: it is the word that must not be
            // drawn as the other, and 朱 is a red too.
            let chosen = if self.outright.contains(band.color) {
                band.outright
            } else if let (true, Some(paint)) = (self.vermilion, band.vermilion) {
                paint
            } else if band.also_when_named && self.additional.contains(band.color) {
                band.outright
            } else {
                continue;
            };
            entries.extend(
                band.paints
                    .iter()
                    .filter(|paint| **paint != chosen)
                    .map(|paint| (format!("recolor:{paint}"), chosen.to_owned())),
            );
        }
        entries
    }
}

fn is_kanji(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '々')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Vec<&'static str>, bool) {
        let named = NamedPaints::read(text);
        (named.outright.into_iter().collect(), named.vermilion)
    }

    #[test]
    fn additional_words_respect_compounds_denials_and_other_paints() {
        fn check(catalog: &str, key: &str, paint: &str, yes: &[&str], no: &[&str]) {
            for text in yes {
                let map = NamedPaints::read(text).recolors(catalog);
                assert_eq!(map.get(key).map(String::as_str), Some(paint), "{text}");
            }
            for text in no {
                assert!(
                    NamedPaints::read(text).recolors(catalog).is_empty(),
                    "{text}"
                );
            }
        }

        check(
            "fresco_study",
            "recolor:#a0522d",
            "#c7432f",
            &[
                "赤",
                "赤い",
                "赤の",
                "赤く",
                "RED",
                "bright red",
                "scarlet",
                "pink and scarlet",
                "赤紫と赤い花",
                "not blue but red",
                "桜と真っ赤",
            ],
            &[
                "赤人",
                "赤ちゃん",
                "赤ん坊",
                "赤裸",
                "赤面",
                "赤恥",
                "赤の他人",
                "赤道",
                "赤外線",
                "赤紫",
                "赤茶",
                "赤褐色",
                "赤銅",
                "赤煉瓦",
                "赤レンガ",
                "赤土",
                "赤錆",
                "赤さび",
                "赤ワイン",
                "赤玉ねぎ",
                "赤玉葱",
                "赤カブ",
                "赤かぶ",
                "brick-red",
                "wine red",
                "dark red",
                "deep red",
                "rust red",
                "rose red",
                "coral red",
                "copper red",
                "raspberry red",
                "earth red",
                "red-brown",
                "red violet",
                "red purple",
                "red onion",
                "red cabbage",
                "red wine",
                "red clay",
                "red earth",
                "赤ではなく",
                "赤以外",
                "not red",
                "not scarlet",
                "not a very bright pure red",
                "桜と赤",
                "赤と桃",
                "ピンクと赤",
                "薄紅と赤",
                "薄赤",
                "rosy and red",
                "blush red",
                "cherry blossom and red",
                "pale red",
                "[赤い花]",
            ],
        );
        check(
            "open_air_light",
            "recolor:#a3bd5b",
            "#ffce00",
            &[
                "黄",
                "黄色",
                "黄色い",
                "黄の",
                "yellow",
                "YELLOW",
                "黄葉と黄色い桶",
            ],
            &[
                "黄昏",
                "黄泉",
                "黄砂",
                "黄土",
                "黄金",
                "黄河",
                "黄緑",
                "黄葉",
                "yellow-green",
                "yellow brown",
                "not yellow",
                "黄色を使わない",
            ],
        );
        check(
            "neon_plate",
            "recolor:#00b7eb",
            "#2f52d9",
            &[
                "深い青",
                "深く青",
                "濃い青",
                "濃く青",
                "暗い青",
                "深いの青",
                "群青",
                "deep blue",
                "deeper-blue",
                "deepest blue",
                "dark blue",
                "darker blue",
                "darkest-blue",
                "cobalt",
                "ultramarine",
                "真っ青と水色",
            ],
            &[
                "青",
                "blue",
                "群青と水色",
                "空色と深い青",
                "淡い青と濃い青",
                "薄い青と群青",
                "明るい青と暗い青",
                "pale blue and cobalt",
                "light-blue and deep blue",
                "bright blue and cobalt",
                "brilliant blue and cobalt",
                "ice blue and cobalt",
                "sky blue and cobalt",
                "powder blue and cobalt",
                "baby-blue and ultramarine",
                "not deep blue",
                "群青ではなく",
            ],
        );
    }

    #[test]
    fn words_that_say_a_color_outright_are_read() {
        for (text, colors) in [
            ("真っ赤な紙の上に、白い折り鶴がいる。", vec!["red"]),
            ("空がまっかに燃える", vec!["red"]),
            (
                "真っ青な夏空に、西瓜の真っ赤な半円をかざす。",
                vec!["blue", "red"],
            ),
            ("まっさおな海", vec!["blue"]),
            ("真っ黄色な菜の花", vec!["yellow"]),
            ("真緑の苔と真っ紫の花", vec!["green", "purple"]),
            ("A pure red circle on white", vec!["red"]),
            (
                "a fire-engine red door, a true yellow sun",
                vec!["red", "yellow"],
            ),
            ("Not blue but pure red", vec!["red"]),
            ("青ではなく真っ赤な丸", vec!["red"]),
            // One sentence denies the word, another says it.
            ("真っ赤ではない丸。真っ赤な四角。", vec!["red"]),
        ] {
            assert_eq!(read(text), (colors, false), "{text}");
        }
        for text in [
            "朱の鳥居",
            "朱色の橋",
            "鳥居は鮮やかな朱",
            "淡朱の紙",
            "朱に近い赤の丸",
            "a vermilion gate",
            "Vermillion lacquer",
        ] {
            assert_eq!(read(text), (vec![], true), "{text}");
        }
    }

    #[test]
    fn plain_colors_denials_and_other_meanings_are_not_outright() {
        for text in [
            "",
            "赤い丸と青い線",
            "鮮やかな赤、深い青",
            "a bright red circle, deep blue sky, vivid green",
            "真っ赤な嘘をつく人",
            "真っ赤なウソ",
            "真っ赤ではない丸",
            "真っ赤な丸ではなく、灰色の丸",
            "真っ赤というより茶色",
            "真っ赤は使わない",
            "顔が真っ青になる",
            "真っ青な顔の人",
            "写真赤く焼けた",
            "もう決まっかな",
            "朱鷺が飛ぶ",
            "朱雀と朱子学",
            "朱に交われば赤くなる",
            "原稿に朱を入れる",
            "朱ではない丸",
            "not a pure red circle",
            "it isn't pure red",
            "orange rather than pure red",
            "anything but pure red",
            "a circle without any vermilion",
            "a true-blue friend",
            "the Vermilion Cliffs at noon",
            // The author's label is not drawn, so it is not read.
            "赤い丸 [真っ赤にした版]",
        ] {
            assert_eq!(read(text), (vec![], false), "{text}");
        }
    }
}
