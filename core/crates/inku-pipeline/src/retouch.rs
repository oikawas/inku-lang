//! Another touch written into a work's visible instructions (the author, 2026-10-14).
//!
//! The touches (てざわり) are the drawing tools of the saijiki: silverpoint,
//! pencil, pen and the others. A work's sentences are read back; a sentence whose
//! head is a shape names its tool, or is drawn with the default one. The host asks
//! for a tool per sentence, and the answer is the source with only those words
//! changed: a written tool word is replaced, and a sentence without one gets the
//! new word just before its shape (`チョークの円`, `chalk circles`). The new source
//! is compiled again and read back; an answer is given only when every asked
//! sentence reads the asked tool and every other sentence reads as before.
//!
//! The host draws the saved Score with the new tools and keeps this source as the
//! child's instructions, so the drawing changes only where the tools changed.

use std::collections::BTreeMap;
use std::ops::Range;

use inku_ddl::{
    MacroDefinition, MacroExpansionLimits, ResolvedInstructionLanguage, SaijikiAsset, SemanticHead,
    SemanticInstruction, saijiki_asset, saijiki_v2_asset,
};
use serde::Serialize;

use crate::laws_record::{LawsLayerRecord, applying};
use crate::recompose::canonical;

pub const RETOUCH_SCHEMA_ID: &str = "inku.touch-change.v1";

const TOUCH_CATEGORY: &str = "tezawari";

/// A tool by its Score value with its words in both languages, in the saijiki's order.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Tool {
    pub value: String,
    pub ja: String,
    pub en: String,
}

/// The tools a sentence can be drawn with: the current Saijiki's touches.
#[must_use]
pub fn tools() -> Vec<Tool> {
    asset_tools(saijiki_asset())
}

/// The tools a saved Score can name: the current ones, then the ones Saijiki v3
/// retired (rotring, crayon, the two brushes, burin, drypoint), named as Saijiki v2
/// named them. A saved Score keeps its tools (SPEC §3.3), so a host reads them by
/// these names; a work is never given one of the retired tools again.
#[must_use]
pub fn readable_tools() -> Vec<Tool> {
    let mut readable = tools();
    let retired = asset_tools(saijiki_v2_asset())
        .into_iter()
        .filter(|retired| !readable.iter().any(|tool| tool.value == retired.value))
        .collect::<Vec<_>>();
    readable.extend(retired);
    readable
}

fn asset_tools(asset: &SaijikiAsset) -> Vec<Tool> {
    asset
        .categories
        .iter()
        .find(|category| category.key == TOUCH_CATEGORY)
        .map(|category| {
            category
                .words
                .iter()
                .filter_map(|word| {
                    Some(Tool {
                        value: word.score_value.clone()?,
                        ja: word.surface_ja.clone(),
                        en: word.surface_en.clone()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One sentence whose tool can change: its instruction index (the Score's
/// `owner.instruction_index`) and the tool it names, if it names one.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TouchSentence {
    pub index: usize,
    pub tool: Option<String>,
}

/// The answer: the sentences read back, and the rewritten source when tools were asked.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Retouch {
    Read {
        sentences: Vec<TouchSentence>,
    },
    Retouched {
        sentences: Vec<TouchSentence>,
        source: String,
    },
    Unchanged {
        reason: &'static str,
    },
}

/// A sentence a tool can be written into: a shape drawn by itself, whose tool is
/// not set by a sequence of its own.
fn changeable(instruction: &SemanticInstruction) -> bool {
    matches!(instruction.entity.head, SemanticHead::Primitive(_))
        && (instruction.entity.touch.is_some() || instruction.sequence.is_none())
}

pub(super) fn technical_pen_incompatible(instruction: &SemanticInstruction) -> bool {
    let surface = &instruction.entity.surface;
    instruction.entity.fluctuation.spread.is_some()
        || surface
            .intensity
            .as_ref()
            .is_some_and(|term| term.identity.id == "dense")
        || surface.quality.as_ref().is_some_and(|term| {
            matches!(
                term.identity.id.as_str(),
                "sweep" | "brushmarks" | "grain" | "stipple" | "aquatint" | "bleed"
            )
        })
        || surface.fineness.is_some()
        || surface.density.is_some()
        || surface.underlayer.is_some()
        || surface
            .process
            .as_ref()
            .is_some_and(|term| matches!(term.identity.id.as_str(), "scraped" | "restated"))
}

fn read(instructions: &[SemanticInstruction]) -> Vec<TouchSentence> {
    instructions
        .iter()
        .enumerate()
        .filter(|(_, instruction)| changeable(instruction))
        .map(|(index, instruction)| TouchSentence {
            index,
            tool: instruction
                .entity
                .touch
                .as_ref()
                .map(|term| term.identity.id.clone()),
        })
        .collect()
}

fn touches(instructions: &[SemanticInstruction]) -> Vec<(String, Option<String>)> {
    instructions
        .iter()
        .map(|instruction| {
            (
                instruction.entity.head.source().surface.clone(),
                instruction
                    .entity
                    .touch
                    .as_ref()
                    .map(|term| term.identity.id.clone()),
            )
        })
        .collect()
}

/// Read a work's sentences back and, when `asked` names a tool for some of them,
/// write those tools into the source.
#[must_use]
pub fn retouch(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    asked: &BTreeMap<usize, String>,
) -> Retouch {
    retouch_with_edits(source, language, definitions, limits, asked).0
}

/// [`retouch`], with the record of the layers a work's laws placed written for
/// the retouched source (2026-10-20). The record names its layers by their
/// sentences, so a tool word changed in a recorded sentence is changed in the
/// record too; otherwise the child's record no longer meets its own source, and
/// "change the layout" moves the laws' layers or refuses. A layer the source
/// does not hold, and every layer when nothing was retouched, stays as it was.
#[must_use]
pub fn retouch_with_record(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    asked: &BTreeMap<usize, String>,
    record: &LawsLayerRecord,
) -> (Retouch, LawsLayerRecord) {
    let (answer, edits) = retouch_with_edits(source, language, definitions, limits, asked);
    let record = match &answer {
        Retouch::Retouched {
            source: changed, ..
        } => rewritten(record, source, changed, &edits),
        _ => record.clone(),
    };
    (answer, record)
}

/// One rewrite of the source: the bytes `start..end` replaced by the text.
type Edit = (usize, usize, String);

/// Each recorded sentence the source holds, read again where the edits moved it.
fn rewritten(
    record: &LawsLayerRecord,
    before: &str,
    after: &str,
    edits: &[Edit],
) -> LawsLayerRecord {
    let mut layers = record.layers.clone();
    for (index, ranges) in applying(record, before) {
        let sentences: Option<Vec<String>> = ranges
            .iter()
            .map(|range| {
                moved(range, edits)
                    .and_then(|range| after.get(range))
                    .map(str::to_owned)
            })
            .collect();
        if let Some(sentences) = sentences {
            layers[index].sentences = sentences;
        }
    }
    LawsLayerRecord { layers }
}

/// Where a sentence's bytes are after the edits: an edit before it shifts it,
/// and one inside it (a tool word, or one written before its shape) changes its
/// length. An edit across its edge has no answer.
fn moved(range: &Range<usize>, edits: &[Edit]) -> Option<Range<usize>> {
    let (mut shift, mut grow) = (0_isize, 0_isize);
    for (start, end, text) in edits {
        let delta = isize::try_from(text.len()).ok()? - isize::try_from(end - start).ok()?;
        if *end <= range.start && *start < range.start {
            shift += delta;
        } else if *start >= range.start && *start < range.end && *end <= range.end {
            grow += delta;
        } else if *start < range.end {
            return None;
        }
    }
    let start = range.start.checked_add_signed(shift)?;
    let end = range.end.checked_add_signed(shift + grow)?;
    Some(start..end)
}

/// The canonical compilation of `source` that [`retouch_over`] reads first,
/// for a caller that retouches one source several times.
pub(crate) fn canonical_before(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
) -> Option<inku_ddl::TypedDdlCompilation> {
    canonical(source, language, definitions, limits)
}

/// [`retouch`] over the compilation [`canonical_before`] made of the same
/// `source`, language, definitions and limits.
pub(crate) fn retouch_over(
    before: &Option<inku_ddl::TypedDdlCompilation>,
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    asked: &BTreeMap<usize, String>,
) -> Retouch {
    retouch_with_edits_over(before, source, language, definitions, limits, asked).0
}

fn retouch_with_edits(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    asked: &BTreeMap<usize, String>,
) -> (Retouch, Vec<Edit>) {
    let before = canonical(source, language, definitions, limits);
    retouch_with_edits_over(&before, source, language, definitions, limits, asked)
}

fn retouch_with_edits_over(
    before: &Option<inku_ddl::TypedDdlCompilation>,
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    limits: MacroExpansionLimits,
    asked: &BTreeMap<usize, String>,
) -> (Retouch, Vec<Edit>) {
    let unchanged = |reason| (Retouch::Unchanged { reason }, Vec::new());
    let Some(compilation) = before.as_ref() else {
        return unchanged("not_canonical");
    };
    let Some(semantic) = compilation.semantic_document.as_ref() else {
        return unchanged("not_canonical");
    };
    let instructions = &semantic.ast.instructions;
    let sentences = read(instructions);
    if asked.is_empty() {
        return (Retouch::Read { sentences }, Vec::new());
    }
    let tools = tools();
    let mut edits = Vec::new();
    for (&index, value) in asked {
        let Some(tool) = tools.iter().find(|tool| tool.value == *value) else {
            return unchanged("unknown_tool");
        };
        let Some(instruction) = instructions
            .get(index)
            .filter(|instruction| changeable(instruction))
        else {
            return unchanged("unchangeable_sentence");
        };
        if value == "technical_pen" && technical_pen_incompatible(instruction) {
            return unchanged("unsupported_technical_pen_appearance");
        }
        let word = match language {
            ResolvedInstructionLanguage::Ja => tool.ja.as_str(),
            ResolvedInstructionLanguage::En => tool.en.as_str(),
        };
        edits.push(match &instruction.entity.touch {
            Some(term) => {
                let span = term.provenance.source.span;
                (span.start_byte, span.end_byte, word.to_owned())
            }
            None => {
                let start = instruction.entity.head.source().span.start_byte;
                let written = match language {
                    ResolvedInstructionLanguage::Ja => format!("{word}の"),
                    ResolvedInstructionLanguage::En => format!("{word} "),
                };
                (start, start, written)
            }
        });
    }
    edits.sort_by_key(|(start, _, _)| std::cmp::Reverse(*start));
    let mut changed = source.to_owned();
    for (start, end, text) in &edits {
        if !changed.is_char_boundary(*start) || !changed.is_char_boundary(*end) {
            return unchanged("unverified");
        }
        changed.replace_range(*start..*end, text);
    }
    // Read the new source back: each asked sentence names its tool, and every
    // other sentence keeps its shape and its tool.
    let Some(after) = canonical(&changed, language, definitions, limits) else {
        return unchanged("unverified");
    };
    let Some(after) = after.semantic_document.as_ref() else {
        return unchanged("unverified");
    };
    let before = touches(instructions);
    let now = touches(&after.ast.instructions);
    let expected: Vec<_> = before
        .iter()
        .enumerate()
        .map(|(index, (head, tool))| {
            (
                head.clone(),
                asked.get(&index).cloned().or_else(|| tool.clone()),
            )
        })
        .collect();
    if now != expected {
        return unchanged("unverified");
    }
    (
        Retouch::Retouched {
            sentences,
            source: changed,
        },
        edits,
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{RETOUCH_SCHEMA_ID, retouch, tools};

    fn answer(source: &str, language: &str, asked: Value) -> Value {
        let mut config = crate::focused_flow::config();
        config.language = serde_json::from_value(json!(language)).expect("a language");
        let asked = asked
            .as_object()
            .expect("an object")
            .iter()
            .map(|(index, tool)| {
                (
                    index.parse().expect("an index"),
                    tool.as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let result = retouch(
            source,
            config.language,
            &config.definitions,
            config.compiler.macro_limits().expect("limits"),
            &asked,
        );
        let mut answer = serde_json::to_value(&result).expect("JSON");
        answer["schema"] = json!(RETOUCH_SCHEMA_ID);
        answer["tools"] = serde_json::to_value(tools()).expect("JSON");
        answer
    }

    #[test]
    fn the_saijiki_names_twelve_tools() {
        let read = answer("背景を白で埋める。", "ja", json!({}));
        assert_eq!(read["schema"], RETOUCH_SCHEMA_ID);
        let tools = read["tools"].as_array().expect("tools");
        // Saijiki v3 (2026-10-31): the six retired tools are not offered.
        assert_eq!(tools.len(), 12);
        assert_eq!(
            tools[0],
            json!({"value": "silverpoint", "ja": "銀筆", "en": "silverpoint"})
        );
    }

    #[test]
    fn technical_pen_retouch_refuses_a_word_it_would_have_to_drop() {
        for source in [
            "赤のにじみのペンの円を1個置く。",
            "赤のペンの濃い円を1個置く。",
            "赤のペンの点描の円を1個置く。",
            "赤のペンの削り跡の円を1個置く。",
        ] {
            let result = answer(source, "ja", json!({"0":"technical_pen"}));
            assert_eq!(result["outcome"], "unchanged", "{source}: {result}");
            assert_eq!(
                result["reason"], "unsupported_technical_pen_appearance",
                "{source}: {result}"
            );
        }
        let result = answer(
            "赤のペンの薄い円を1個置く。",
            "ja",
            json!({"0":"technical_pen"}),
        );
        assert_eq!(result["outcome"], "retouched", "{result}");
    }

    #[test]
    fn a_written_tool_is_replaced_and_a_missing_one_is_written_before_the_shape() {
        let source = "背景を白で埋める。\n青のガッシュの線を3個引く。\n赤の直径0.36の円を1個置く。";
        let read = answer(source, "ja", json!({}));
        assert_eq!(read["outcome"], "read", "{read}");
        assert_eq!(
            read["sentences"],
            json!([{"index": 0, "tool": "gouache"}, {"index": 1, "tool": null}])
        );
        let changed = answer(source, "ja", json!({"0": "chalk", "1": "chalk"}));
        assert_eq!(changed["outcome"], "retouched", "{changed}");
        assert_eq!(
            changed["source"],
            "背景を白で埋める。\n青のチョークの線を3個引く。\n赤の直径0.36のチョークの円を1個置く。"
        );
        let one = answer(source, "ja", json!({"1": "oil_paint"}));
        assert_eq!(
            one["source"],
            "背景を白で埋める。\n青のガッシュの線を3個引く。\n赤の直径0.36の油彩の円を1個置く。"
        );
    }

    #[test]
    fn english_sentences_take_the_english_words() {
        let source = "Fill the background with black.\nScatter 9 green thin gouache lines length 0.12.\nPlace one gray cloudform width 0.36 height 0.24.";
        let changed = answer(source, "en", json!({"0": "etching", "1": "painting_knife"}));
        assert_eq!(changed["outcome"], "retouched", "{changed}");
        assert_eq!(
            changed["source"],
            "Fill the background with black.\nScatter 9 green thin etching lines length 0.12.\nPlace one gray painting knife cloudform width 0.36 height 0.24."
        );
    }

    #[test]
    fn a_request_outside_the_sentences_or_the_tools_is_not_written() {
        let source = "青の線を1個引く。";
        assert_eq!(
            answer(source, "ja", json!({"5": "chalk"}))["reason"],
            "unchangeable_sentence"
        );
        assert_eq!(
            answer(source, "ja", json!({"0": "crayons"}))["reason"],
            "unknown_tool"
        );
    }
}
