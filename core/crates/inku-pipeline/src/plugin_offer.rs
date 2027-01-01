//! Selection of the installed plugin words relevant to a particular request.

use inku_ddl::{
    MacroDefinition, ParameterSchema, ResolvedInstructionLanguage, bracketed_plugin_at,
    plugin_names::{normalize_plugin_name, v1_plugin_names},
};
use serde::{Deserialize, Serialize};

use crate::prompts::MacroPromptEntry;
use crate::prompts::{LlmPrompt, PromptError, PromptLimits, hash_prompt, project_macro_catalog};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferReason {
    Brace,
    Ddl,
    Name,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct OfferItem {
    pub qualified_name: String,
    pub reason: OfferReason,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub written_ja: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub written_en: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct PluginOffer {
    pub offered: Vec<OfferItem>,
    pub omitted: Vec<OfferItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfferRecord {
    pub stage: crate::prompts::LlmStage,
    pub offer: PluginOffer,
}

pub const PLUGIN_RULE_JA: &str = "\n\n# プラグインの語\nplugins の語だけを使う。記述の物そのものなら使い、合成語の前の語が景を言う時も含む（川舟の川）。情景の語は画面いっぱいに描く。器・玉・窓・額の中だけの景には使わず、形の語で描く。「川向こう」のように場所を言うだけの名は、描く物ではない。色名・たとえ・時など別の意味なら使わない。物の語は形の語（円・四角など）の代わりに書き、その語の行に挙がった語だけを添える。情景の語は色・置き場・大きさが決まった絵で、添えるのは記述にある数だけ（例：｛若葉｝。）。記述が行に無い色や、ほかの物に触れる場所、ほかの物と比べた大きさを言う物には使わず、形の語で描く。記述が括弧で書いた語は必ず使う。描く物を他の形で重ねない。";
pub const PLUGIN_RULE_EN: &str = "\n\n# Plugin words\nUse only the words in plugins. Use a word when the description means its thing itself, including a compound's first word when it names the scene (river in river-boat); do not use it for another meaning (a color, simile, or time). A scene word fills the whole canvas. Do not use it for a scene that exists only inside a vessel, a glass ball, a window, or a frame; draw that with shape words. A name that only says where something is (\"across the river\") is not a thing to draw. An object word replaces a shape word (circle, square, ...) and takes only the words its line lists. A scene word is a picture with fixed colors, place, and size; it takes only a count, and only when stated (e.g. {young leaves}.). If the description gives the thing a color not in the word's line, a place touching another thing, or a size compared with another thing, draw it with shape words instead. Always use a word the description writes in braces. Do not draw its subject again with other shapes.";

pub fn rule(language: ResolvedInstructionLanguage) -> &'static str {
    match language {
        ResolvedInstructionLanguage::Ja => PLUGIN_RULE_JA,
        ResolvedInstructionLanguage::En => PLUGIN_RULE_EN,
    }
}

pub fn primary_name(definition: &MacroDefinition, language: ResolvedInstructionLanguage) -> String {
    let (ja, en) = visible_names(definition);
    match language {
        ResolvedInstructionLanguage::Ja => {
            format!("｛{}｝", ja.first().unwrap_or(&definition.heading))
        }
        ResolvedInstructionLanguage::En => {
            format!("{{{}}}", en.first().unwrap_or(&definition.heading))
        }
    }
}

fn scene_color_note(definition: &MacroDefinition, language: ResolvedInstructionLanguage) -> String {
    let (mut ids, automatic) = definition.scene_colors();
    // Name the chromatic colors before the neutrals, in both languages.
    ids.sort_by_key(|id| matches!(id.as_str(), "gray" | "black" | "white"));
    let ja = language == ResolvedInstructionLanguage::Ja;
    let mut names = Vec::new();
    for id in ids {
        let word = inku_ddl::saijiki_asset()
            .categories
            .iter()
            .filter(|c| c.key == "iro")
            .flat_map(|c| &c.words)
            .find(|w| w.id.as_ref() == Some(&id));
        if let Some(word) = word {
            names.push(if ja {
                word.surface_ja.as_str()
            } else {
                word.surface_en.as_deref().unwrap_or(&word.surface_ja)
            });
        }
    }
    let mut list = names.join(if ja { "・" } else { ", " });
    if automatic {
        if !list.is_empty() {
            list.push_str(if ja { "と、" } else { " and " });
        }
        list.push_str(if ja { "黒か白" } else { "black or white" });
    }
    if list.is_empty() {
        list
    } else if ja {
        format!("色は{list}、")
    } else {
        format!("colors: {list}; ")
    }
}

/// A short presentation, derived from the definition and the first sentence
/// of the host's localized summary, without exposing the definition body.
pub fn offer_line(entry: &MacroPromptEntry<'_>, language: ResolvedInstructionLanguage) -> String {
    line_with_budget(entry, language, "")
}

fn sentence_cost(
    definition: &MacroDefinition,
    language: ResolvedInstructionLanguage,
) -> Option<String> {
    if definition
        .plugin_v2
        .as_ref()
        .is_some_and(|v| v.kind == "object")
    {
        return None;
    }
    let omitted = definition.scene_instruction_bound(None)?;
    if omitted < 10 {
        return None;
    }
    let ja = language == ResolvedInstructionLanguage::Ja;
    let Some(count) = definition
        .parameters
        .iter()
        .find_map(|(_, p)| p.count_parameter())
    else {
        return Some(if ja {
            format!("、文 {omitted} つ分")
        } else {
            format!("; {omitted} sentences")
        });
    };
    let base = definition.scene_instruction_bound(Some(0))?;
    let per = definition
        .scene_instruction_bound(Some(1))?
        .checked_sub(base)?;
    let maximum = definition.scene_instruction_bound(Some(count.maximum.try_into().ok()?))?;
    if maximum == base {
        return Some(if ja {
            format!("、文 {base} つ分")
        } else {
            format!("; {base} sentences")
        });
    }
    // A count nested in another repeat of the same count need not be linear.
    if per.checked_mul(count.maximum as u64)?.checked_add(base)? != maximum {
        return Some(if ja {
            format!("、最大で文 {maximum} つ分、数を書かなければ最大 {omitted}")
        } else {
            format!("; up to {maximum} sentences, up to {omitted} without a count")
        });
    }
    Some(if ja {
        let fixed = if base == 0 {
            String::new()
        } else {
            format!("文 {base} つ分に加え、")
        };
        format!(
            "、{fixed}1{}で文 {per} つ分、数を書かなければ最大 {omitted}",
            count.counter.japanese()
        )
    } else {
        let fixed = if base == 0 {
            String::new()
        } else {
            format!("{base} fixed plus ")
        };
        format!("; {fixed}{per} sentences per item, up to {omitted} without a count")
    })
}

fn line_with_budget(
    entry: &MacroPromptEntry<'_>,
    language: ResolvedInstructionLanguage,
    budget: &str,
) -> String {
    let definition = entry.definition;
    let summary = entry.localized_summary.trim();
    let end = match language {
        ResolvedInstructionLanguage::Ja => summary.find('。').map(|i| i + '。'.len_utf8()),
        ResolvedInstructionLanguage::En => summary.find(". ").map(|i| i + 1),
    }
    .unwrap_or(summary.len());
    let sentence = &summary[..end];
    let summary = if let Some((cut, next)) = sentence.char_indices().nth(99)
        && sentence.chars().count() > 100
    {
        let prefix = &sentence[..cut];
        let prefix = match language {
            ResolvedInstructionLanguage::Ja => prefix,
            ResolvedInstructionLanguage::En if next.is_whitespace() => prefix.trim_end(),
            ResolvedInstructionLanguage::En => prefix
                .rfind(char::is_whitespace)
                .map_or("", |boundary| prefix[..boundary].trim_end()),
        };
        format!("{prefix}…")
    } else {
        sentence.to_owned()
    };
    let object = definition
        .plugin_v2
        .as_ref()
        .is_some_and(|v2| v2.kind == "object");
    let count = definition
        .parameters
        .iter()
        .find_map(|(_, schema)| schema.count_parameter());
    let counter = definition
        .plugin_v2
        .as_ref()
        .and_then(|v2| v2.counter.as_deref())
        .unwrap_or("general");
    let counter = match counter {
        "flat" => "枚",
        "long" => "本",
        _ => "個",
    };
    let colorable = object && (definition.primary_literal_color().is_some() || definition.parameters.iter().any(|(_, schema)| matches!(schema, ParameterSchema::SemanticRef { category, .. } if category == "color")));
    let colors = if object {
        String::new()
    } else {
        scene_color_note(definition, language)
    };
    let category = match (language, object, count) {
        (ResolvedInstructionLanguage::Ja, true, _) => format!(
            "物の語（{}数は「{counter}」・位置・動き・大きさ・傾き。数の寸法は一辺、または幅と高さ）",
            if colorable { "色・" } else { "" }
        ),
        (ResolvedInstructionLanguage::En, true, _) => format!(
            "object word ({}count, place, action, size, angle; numeric dimensions: side or width and height)",
            if colorable { "color, " } else { "" }
        ),
        (ResolvedInstructionLanguage::Ja, false, Some(count)) => format!(
            "情景の語（{colors}数は「{}」で {}〜{}{budget}）",
            count.counter.japanese(),
            count.minimum,
            count.maximum
        ),
        (ResolvedInstructionLanguage::En, false, Some(count)) => {
            format!(
                "scene word ({colors}count {}–{}{budget})",
                count.minimum, count.maximum
            )
        }
        (ResolvedInstructionLanguage::Ja, false, None) => {
            format!("情景の語（{colors}数を書くと区画に並べる{budget}）")
        }
        (ResolvedInstructionLanguage::En, false, None) => {
            format!("scene word ({colors}a count lays copies in cells{budget})")
        }
    };
    let appearance: Vec<_> = definition
        .parameters
        .iter()
        .filter_map(|(_, schema)| match schema {
            ParameterSchema::SemanticRef { category, .. }
                if matches!(
                    category.as_str(),
                    "color"
                        | "touch"
                        | "surface"
                        | "continuity"
                        | "handling"
                        | "fineness"
                        | "variation"
                ) =>
            {
                Some(category.as_str())
            }
            _ => None,
        })
        .collect();
    let extra = if appearance.is_empty() {
        String::new()
    } else {
        format!(" [{}]", appearance.join(", "))
    };
    let separator = match language {
        ResolvedInstructionLanguage::Ja => "",
        ResolvedInstructionLanguage::En => " ",
    };
    format!(
        "{} {}{}{}{}",
        primary_name(definition, language),
        summary,
        separator,
        category,
        extra
    )
}

/// Both language lists are used for selection, independent of output language.
pub fn visible_names(definition: &MacroDefinition) -> (Vec<String>, Vec<String>) {
    definition.plugin_v2.as_ref().map_or_else(
        || v1_plugin_names(&definition.heading, &definition.aliases),
        |v2| (v2.names.ja.clone(), v2.names.en.clone()),
    )
}

fn cjk(ch: char) -> bool {
    matches!(ch as u32, 0x3040..=0x30ff | 0x3400..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0x20000..=0x3134f)
}

fn occurrence(text: &str, name: &str) -> Option<usize> {
    let name = normalize_plugin_name(name);
    if name.is_empty() {
        return None;
    }
    if name.chars().any(cjk) {
        return text
            .match_indices(&name)
            .find_map(|(at, _)| (!follows_namespace_dot(text, at)).then_some(at));
    }
    let words = |value: &str| {
        let mut result = Vec::new();
        let mut start = None;
        for (at, ch) in value.char_indices() {
            if ch.is_alphanumeric() {
                start.get_or_insert(at);
            } else if let Some(begin) = start.take() {
                result.push((begin, value[begin..at].to_owned()));
            }
        }
        if let Some(begin) = start {
            result.push((begin, value[begin..].to_owned()));
        }
        result
    };
    let wanted: Vec<_> = words(&name).into_iter().map(|(_, word)| word).collect();
    if wanted.is_empty() {
        return None;
    }
    let actual = words(text);
    actual.windows(wanted.len()).find_map(|window| {
        (window.iter().map(|(_, word)| word).eq(wanted.iter())
            && !follows_namespace_dot(text, window[0].0))
        .then_some(window[0].0)
    })
}

fn follows_namespace_dot(text: &str, at: usize) -> bool {
    let Some(before) = text[..at].strip_suffix('.') else {
        return false;
    };
    let namespace = before
        .rsplit(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_' && ch != '-')
        .next()
        .unwrap_or("");
    namespace
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic())
}

fn braced(text: &str, names: &[String]) -> Option<usize> {
    text.char_indices().find_map(|(at, ch)| {
        if !matches!(ch, '{' | '｛') {
            return None;
        }
        let (_, written) = bracketed_plugin_at(text, at)?;
        let inner = normalize_plugin_name(written);
        names
            .iter()
            .any(|name| normalize_plugin_name(name) == inner)
            .then_some(at)
    })
}

/// Prioritize explicit braces, then names already in the DDL, then ordinary
/// mentions. Preserve occurrence order within each category and catalog order
/// for ties; count omissions separately for the run record.
pub fn offer_plugins(
    description: &str,
    current_ddl: Option<&str>,
    catalog: &[MacroPromptEntry<'_>],
    limit: usize,
) -> PluginOffer {
    let text = normalize_plugin_name(description);
    let ddl = current_ddl.map(normalize_plugin_name);
    let mut matches = Vec::new();
    for (index, entry) in catalog.iter().enumerate() {
        let definition = entry.definition;
        let Some(qualified_name) = definition.qualified_name() else {
            continue;
        };
        let (ja, en) = visible_names(definition);
        let names: Vec<_> = ja.into_iter().chain(en).collect();
        let brace = braced(&text, &names);
        let ddl_at = ddl.as_deref().and_then(|ddl| braced(ddl, &names));
        let named = names
            .iter()
            .filter_map(|name| occurrence(&text, name))
            .min();
        let selected = brace
            .map(|at| (0, at, OfferReason::Brace))
            .or_else(|| ddl_at.map(|at| (1, at, OfferReason::Ddl)))
            .or_else(|| named.map(|at| (2, at, OfferReason::Name)));
        if let Some((priority, at, reason)) = selected {
            matches.push((
                priority,
                at,
                index,
                OfferItem {
                    qualified_name,
                    reason,
                    written_ja: primary_name(definition, ResolvedInstructionLanguage::Ja),
                    written_en: primary_name(definition, ResolvedInstructionLanguage::En),
                },
            ));
        }
    }
    matches.sort_by_key(|(priority, at, index, _)| (*priority, *at, *index));
    let mut all: Vec<_> = matches.into_iter().map(|(_, _, _, item)| item).collect();
    let omitted = all.split_off(limit.min(all.len()));
    PluginOffer {
        offered: all,
        omitted,
    }
}

/// Add an offer after the complete writing/review system, so the shared prefix
/// remains cacheable. An empty offer leaves the request exactly as it was.
pub fn with_plugin_offer(
    mut prompt: LlmPrompt,
    description: &str,
    current_ddl: Option<&str>,
    catalog: &[MacroPromptEntry<'_>],
    limits: PromptLimits,
) -> Result<(LlmPrompt, PluginOffer), PromptError> {
    let offer = offer_plugins(
        description,
        current_ddl,
        catalog,
        limits.max_offered_plugins,
    );
    if offer.offered.is_empty() {
        return Ok((prompt, offer));
    }
    let entries: Vec<_> = offer
        .offered
        .iter()
        .filter_map(|item| {
            catalog
                .iter()
                .find(|entry| {
                    entry.definition.qualified_name().as_deref()
                        == Some(item.qualified_name.as_str())
                })
                .copied()
        })
        .collect();
    let mut message: serde_json::Value =
        serde_json::from_str(&prompt.message).map_err(|_| PromptError::Serialization)?;
    let language = prompt.instruction_language;
    let writing = matches!(
        prompt.stage,
        crate::prompts::LlmStage::WriteDescriptionDdl
            | crate::prompts::LlmStage::ReviewDescriptionDdl
    );
    let mut has_cost = false;
    let mut lines = Vec::with_capacity(entries.len());
    for entry in &entries {
        if writing && let Some(cost) = sentence_cost(entry.definition, language) {
            has_cost = true;
            lines.push(line_with_budget(entry, language, &cost));
        } else {
            lines.push(offer_line(entry, language));
        }
    }
    message["plugins"] = serde_json::json!(lines);
    prompt.message = serde_json::to_string(&message).map_err(|_| PromptError::Serialization)?;
    prompt.system.push_str(rule(prompt.instruction_language));
    if has_cost {
        prompt.system.push_str(match language {
            ResolvedInstructionLanguage::Ja => {
                "行の「文 n つ分」は、max_sentences にその数で数える。"
            }
            ResolvedInstructionLanguage::En => {
                " Count a line's \"n sentences\" toward max_sentences."
            }
        });
    }
    prompt.macro_catalog_digest = Some(project_macro_catalog(&entries, limits)?.1);
    let schema =
        serde_json::to_string(&prompt.response_schema).map_err(|_| PromptError::Serialization)?;
    Ok((hash_prompt(prompt, &schema), offer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn scene_offers_describe_the_colors_of_bundled_and_example_words() {
        use ResolvedInstructionLanguage::{En, Ja};
        let mut seen = 0;
        for text in [
            include_str!("../../inku-ddl/assets/nature-leaves-v2/package.json"),
            include_str!("../../../../docs/plugins/water-nihonga/package.json"),
            include_str!("../../../../docs/plugins/sky-nihonga/package.json"),
            include_str!("../../../../docs/plugins/akikusa-nihonga/package.json"),
        ] {
            let package: Value = serde_json::from_str(text).unwrap();
            for word in package["words"].as_array().unwrap() {
                let definition =
                    MacroDefinition::from_json(&word["definition"].to_string()).unwrap();
                let identity = definition.identity();
                let line = |language, key: &str| {
                    offer_line(
                        &MacroPromptEntry {
                            definition: &definition,
                            identity: &identity,
                            localized_summary: word[key].as_str().unwrap(),
                        },
                        language,
                    )
                };
                let ja = line(Ja, "note_ja");
                let en = line(En, "note_en");
                eprintln!("OFFER {ja}\nOFFER {en}");
                if primary_name(&definition, Ja) == "｛葦｝" {
                    assert!(ja.contains("物の語（数"));
                    assert!(en.contains("object word (count"));
                    seen += 1;
                    continue;
                }
                let (j, e) = match primary_name(&definition, Ja).as_str() {
                    "｛落葉｝" => ("赤・灰", "red, gray"),
                    "｛枯葉｝" => ("黄・灰", "yellow, gray"),
                    "｛海｝" => ("青と、黒か白", "blue and black or white"),
                    "｛すすき｝" => ("黒か白", "black or white"),
                    _ => ("", ""),
                };
                assert!(ja.contains(&format!("色は{j}")), "{ja}");
                assert!(en.contains(&format!("colors: {e}")), "{en}");
                seen += 1;
            }
        }
        assert_eq!(seen, 19);
    }

    #[test]
    fn no_fixed_colors_for_empty_color_parameter_or_object_words() {
        let asset: Value = serde_json::from_str(include_str!(
            "../../inku-ddl/assets/nature-leaves-v2/package.json"
        ))
        .unwrap();
        let mut d =
            MacroDefinition::from_json(&asset["words"][0]["definition"].to_string()).unwrap();
        let line = |definition: &MacroDefinition| {
            offer_line(
                &MacroPromptEntry {
                    definition,
                    identity: &definition.identity(),
                    localized_summary: "Leaf.",
                },
                ResolvedInstructionLanguage::En,
            )
        };
        d.plugin_v2.as_mut().unwrap().kind = "object".into();
        assert!(line(&d).contains("object word (color, count"));
        assert!(!line(&d).contains("colors:"));
        d.plugin_v2.as_mut().unwrap().kind = "scene".into();
        d.parameters =
            serde_json::from_str(r#"{"paint":{"type":"semantic_ref","category":"color"}}"#)
                .unwrap();
        assert!(line(&d).ends_with("[color]"));
        assert!(!line(&d).contains("colors:"));
        d.parameters = serde_json::from_str("{}").unwrap();
        d.body.clear();
        assert!(!line(&d).contains("colors:"));
    }

    #[test]
    fn plugin_rules_include_compound_scene_words_in_both_languages() {
        assert_eq!(
            PLUGIN_RULE_JA,
            "\n\n# プラグインの語\nplugins の語だけを使う。記述の物そのものなら使い、合成語の前の語が景を言う時も含む（川舟の川）。情景の語は画面いっぱいに描く。器・玉・窓・額の中だけの景には使わず、形の語で描く。「川向こう」のように場所を言うだけの名は、描く物ではない。色名・たとえ・時など別の意味なら使わない。物の語は形の語（円・四角など）の代わりに書き、その語の行に挙がった語だけを添える。情景の語は色・置き場・大きさが決まった絵で、添えるのは記述にある数だけ（例：｛若葉｝。）。記述が行に無い色や、ほかの物に触れる場所、ほかの物と比べた大きさを言う物には使わず、形の語で描く。記述が括弧で書いた語は必ず使う。描く物を他の形で重ねない。"
        );
        assert_eq!(
            PLUGIN_RULE_EN,
            "\n\n# Plugin words\nUse only the words in plugins. Use a word when the description means its thing itself, including a compound's first word when it names the scene (river in river-boat); do not use it for another meaning (a color, simile, or time). A scene word fills the whole canvas. Do not use it for a scene that exists only inside a vessel, a glass ball, a window, or a frame; draw that with shape words. A name that only says where something is (\"across the river\") is not a thing to draw. An object word replaces a shape word (circle, square, ...) and takes only the words its line lists. A scene word is a picture with fixed colors, place, and size; it takes only a count, and only when stated (e.g. {young leaves}.). If the description gives the thing a color not in the word's line, a place touching another thing, or a size compared with another thing, draw it with shape words instead. Always use a word the description writes in braces. Do not draw its subject again with other shapes."
        );
    }

    #[test]
    fn braced_offer_uses_the_parser_boundaries() {
        let names = vec!["young leaves".to_owned()];
        assert_eq!(braced("｛young leaves｝", &names), Some(0));
        assert_eq!(braced("{young leaves.}", &names), None);
        assert_eq!(braced("{\"young leaves\":1}", &names), None);
        assert_eq!(braced("{young leaves", &names), None);
    }

    #[test]
    fn summary_lines_separate_english_and_mark_truncated_sentences() {
        let asset: Value = serde_json::from_str(include_str!(
            "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
        ))
        .unwrap();
        let definition =
            MacroDefinition::from_json(&asset["entries"][0]["definition"].to_string()).unwrap();
        let summary = "Scatter fallen leaves widely and unevenly to both sides of a drift from upper left to lower right, gently gathering near the edge.";
        let entry = MacroPromptEntry {
            definition: &definition,
            identity: &definition.identity(),
            localized_summary: summary,
        };
        let line = offer_line(&entry, ResolvedInstructionLanguage::En);
        let text = line
            .strip_prefix("{young leaves} ")
            .unwrap()
            .split_once(" scene word")
            .unwrap()
            .0;
        assert!(text.ends_with('…'));
        let complete = text.strip_suffix('…').unwrap();
        assert!(summary.starts_with(complete));
        assert!(summary[complete.len()..].starts_with(char::is_whitespace));
        assert!(text.chars().count() <= 100);

        let japanese = "若".repeat(101);
        let entry = MacroPromptEntry {
            definition: &definition,
            identity: &definition.identity(),
            localized_summary: &japanese,
        };
        let line = offer_line(&entry, ResolvedInstructionLanguage::Ja);
        let text = line
            .strip_prefix("｛若葉｝ ")
            .unwrap()
            .split_once("情景の語")
            .unwrap()
            .0;
        assert!(text.ends_with('…'));
        assert_eq!(text.chars().count(), 100);

        let entry = MacroPromptEntry {
            definition: &definition,
            identity: &definition.identity(),
            localized_summary: "A short sentence. Another sentence.",
        };
        let line = offer_line(&entry, ResolvedInstructionLanguage::En);
        assert!(line.contains("A short sentence. scene word"));
        assert!(!line.contains("Another sentence"));
    }

    #[test]
    fn selection_prioritizes_braces_then_ddl_then_mentions_and_respects_word_boundaries() {
        let asset: Value = serde_json::from_str(include_str!(
            "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
        ))
        .unwrap();
        let leaves =
            MacroDefinition::from_json(&asset["entries"][0]["definition"].to_string()).unwrap();
        let mut rain = leaves.clone();
        rain.heading = "Rain".into();
        rain.aliases = vec!["雨".into()];
        let mut moon = leaves.clone();
        moon.heading = "FullMoon".into();
        moon.aliases = vec!["満月".into()];
        let definitions = [&leaves, &rain, &moon];
        let identities = definitions.map(|definition| definition.identity());
        let catalog: [_; 3] = std::array::from_fn(|index| MacroPromptEntry {
            definition: definitions[index],
            identity: &identities[index],
            localized_summary: "",
        });
        let result = offer_plugins(
            "terrain に若葉、｛満月｝と雨",
            Some("｛若葉｝。"),
            &catalog,
            2,
        );
        assert_eq!(
            result
                .offered
                .iter()
                .map(|item| item.reason)
                .collect::<Vec<_>>(),
            [OfferReason::Brace, OfferReason::Ddl]
        );
        assert_eq!(result.offered[0].qualified_name, "Nature.FullMoon");
        assert_eq!(
            result.offered[1].qualified_name,
            leaves.qualified_name().unwrap()
        );
        assert_eq!(result.omitted[0].qualified_name, "Nature.Rain");
        assert!(
            offer_plugins("terrain", None, &catalog, 8)
                .offered
                .is_empty()
        );
        let english = offer_plugins("FULL MOON and rain", None, &catalog, 8);
        assert_eq!(
            english
                .offered
                .iter()
                .map(|item| item.qualified_name.as_str())
                .collect::<Vec<_>>(),
            ["Nature.FullMoon", "Nature.Rain"]
        );
        let braced = offer_plugins("｛ＹＯＵＮＧ　ＬＥＡＶＥＳ｝", None, &catalog, 8);
        assert_eq!(braced.offered[0].reason, OfferReason::Brace);
        assert!(
            offer_plugins("景色", Some("Nature.若葉。"), &catalog, 8)
                .offered
                .is_empty()
        );
        assert!(
            offer_plugins("Nature.若葉", None, &catalog, 8)
                .offered
                .is_empty()
        );
        assert_eq!(
            offer_plugins("Nature.若葉と若葉", None, &catalog, 8).offered[0].reason,
            OfferReason::Name
        );
    }

    #[test]
    fn no_offer_keeps_the_prompt_bytes_and_review_offers_the_locked_word() {
        let asset: Value = serde_json::from_str(include_str!(
            "../../inku-ddl/tests/fixtures/nature-leaves-2.1-v1.json"
        ))
        .unwrap();
        let definition =
            MacroDefinition::from_json(&asset["entries"][0]["definition"].to_string()).unwrap();
        let catalog = [MacroPromptEntry {
            definition: &definition,
            identity: &definition.identity(),
            localized_summary: "若葉を描く。二文目。",
        }];
        let limits = crate::focused_flow::config().prompt_limits;
        let base =
            crate::prompts::build_sketch_prompt("海", ResolvedInstructionLanguage::Ja, limits)
                .unwrap();
        let (empty, record) =
            with_plugin_offer(base.clone(), "海", None, &catalog, limits).unwrap();
        assert!(record.offered.is_empty());
        assert_eq!(
            serde_json::to_vec(&base).unwrap(),
            serde_json::to_vec(&empty).unwrap()
        );
        let (prompt, record) =
            with_plugin_offer(base, "海", Some("｛若葉｝。"), &catalog, limits).unwrap();
        assert_eq!(record.offered[0].reason, OfferReason::Ddl);
        assert!(prompt.system.ends_with(PLUGIN_RULE_JA));
        let message: Value = serde_json::from_str(&prompt.message).unwrap();
        assert!(
            message["plugins"][0]
                .as_str()
                .unwrap()
                .contains("若葉を描く。")
        );
        assert!(!message["plugins"][0].as_str().unwrap().contains("二文目"));
        assert!(prompt.macro_catalog_digest.is_some());
    }
}
