//! The color stage on a composed read-and-draw work (2026-10-26): the work's
//! DDL read as the color stage reads a printed plan, the stage's request with
//! the thing each layer draws, and the chosen colors written back into the
//! DDL.
//!
//! The prototype is arm B of read-draw-laws-20261026 (the colors chosen after
//! the review, on the drawing the review left; the author found it better than
//! the drawing without them in 8 of 10 works with each model). Each instruction is
//! one layer, read without its numbers and given them as the color stage
//! prints them. A sentence whose color alone changes has its color word
//! rewritten where the parser read it, so the drawer's words stay; a shared line only accepts color edits. A single layer
//! otherwise changed (a cycle, a shift, a fade, a kasane, a size) is printed
//! again with its numbers; a chosen ground prints the background sentence. A
//! sentence the colors keep is not touched, nor is a sentence the compile left
//! out (it draws nothing and takes no colors; the layers are those drawn).

use inku_ddl::work_plan::{
    NumericPlace, NumericSize, NumericWriting, WorkPlan, WorkPlanLayer, WorkPlanSlot,
    print_work_plan_with_numbers,
};
use inku_ddl::{
    MacroDefinition, NormalizedDdlDocument, ParameterSchema, ResolvedInstructionLanguage,
    SemanticExplicitGeometry, SemanticGeometryValue, SemanticHead, SemanticInstruction,
    SemanticMacroParameterValue, compile_typed_ddl,
};
use std::collections::{BTreeMap, BTreeSet};

use inku_score::{Color, Score, ScoreSourceOwner};
use serde::{Deserialize, Serialize};

use crate::colors::{ColorsChosen, PrintedPlan};
use crate::description_laws::{LIMITS, fraction, layer_without_numbers, locked_document};
use crate::image_ddl::color_word;
use crate::prompts::{LlmPrompt, PromptError, PromptLimits};

/// A composed work's DDL as the color stage reads it: one plan layer for
/// each instruction, in the order the source writes them.
#[derive(Clone, Debug, PartialEq)]
pub struct DescribedPlan {
    pub printed: PrintedPlan,
    /// The line of the source each layer's sentence is written on.
    pub lines: Vec<usize>,
    /// A single color word can be edited even when the plan cannot express
    /// the sentence. Sequences do not have a single color slot to rewrite.
    rewritable: Vec<bool>,
    // Count before filtering out omitted instructions. A surviving member
    // still shares its source line and must never be printed on its own.
    pub(crate) shared: Vec<bool>,
    /// Whether a layer's sentence, printed again as it stands, reads the same:
    /// one that does not is only recolored in place.
    printable: Vec<bool>,
}

impl DescribedPlan {
    /// The layers whose colors only change by their color word.
    pub(crate) fn word_only(&self) -> Vec<bool> {
        self.shared
            .iter()
            .zip(&self.printable)
            .map(|(shared, printable)| *shared || !printable)
            .collect()
    }

    /// The plan of the sentences the compile drew (`drawn`, the source
    /// instructions its Score draws), in their order. A sentence the compile
    /// left out keeps its words and takes no colors. `None` when the compile
    /// drew none, or drew an instruction the plan does not read.
    #[must_use]
    pub fn drawn(self, drawn: &BTreeSet<usize>) -> Option<Self> {
        if drawn.is_empty() || drawn.iter().any(|index| *index >= self.lines.len()) {
            return None;
        }
        let printed = self.printed;
        Some(Self {
            printed: PrintedPlan {
                plan: WorkPlan {
                    layers: kept(printed.plan.layers, drawn),
                    ..printed.plan
                },
                ranges: kept(printed.ranges, drawn),
                joints: kept(printed.joints, drawn),
                numeric: kept(printed.numeric, drawn),
            },
            shared: kept(self.shared, drawn),
            printable: kept(self.printable, drawn),
            lines: kept(self.lines, drawn),
            rewritable: kept(self.rewritable, drawn),
        })
    }
}

fn kept<T>(items: Vec<T>, drawn: &BTreeSet<usize>) -> Vec<T> {
    items
        .into_iter()
        .enumerate()
        .filter(|(at, _)| drawn.contains(at))
        .map(|(_, item)| item)
        .collect()
}

/// The source instructions a Score draws, and the Score with their layers
/// numbered in order (0, 1, …) as the color stage numbers a printed plan's
/// layers. The renumbered Score serves the colors' estimate and checks only;
/// the work is drawn from its own compile, so a sentence left out moves
/// nothing.
#[must_use]
pub fn drawn_layers(score: &Score) -> (Score, BTreeSet<usize>) {
    let index_of = |owner: &ScoreSourceOwner| match owner {
        ScoreSourceOwner::SourceInstruction { instruction_index } => Some(*instruction_index),
        ScoreSourceOwner::MacroEmit {
            source_instruction_index,
            ..
        } => Some(*source_instruction_index),
        ScoreSourceOwner::OrdinaryGroup { .. } => None,
    };
    let drawn: BTreeSet<usize> = score
        .instructions
        .iter()
        .filter_map(|instruction| instruction.arrangement.as_ref()?.resolved.as_ref())
        .filter_map(|resolved| index_of(&resolved.owner))
        .collect();
    let rank: BTreeMap<usize, usize> = drawn
        .iter()
        .enumerate()
        .map(|(rank, index)| (*index, rank))
        .collect();
    let mut renumbered = score.clone();
    let instructions = renumbered
        .instructions
        .iter_mut()
        .filter_map(|i| Some(&mut i.arrangement.as_mut()?.resolved.as_mut()?.owner));
    let members = renumbered
        .placement_groups
        .iter_mut()
        .flat_map(|g| &mut g.members)
        .chain(
            renumbered
                .repetition_groups
                .iter_mut()
                .map(|g| &mut g.member),
        )
        .filter_map(|m| Some(&mut m.symbolic.as_mut()?.owner));
    for owner in instructions.chain(members) {
        let indices = match owner {
            ScoreSourceOwner::SourceInstruction { instruction_index } => {
                std::slice::from_mut(instruction_index)
            }
            ScoreSourceOwner::MacroEmit {
                source_instruction_index,
                ..
            } => std::slice::from_mut(source_instruction_index),
            ScoreSourceOwner::OrdinaryGroup {
                source_instruction_indices,
            } => source_instruction_indices.as_mut_slice(),
        };
        for index in indices {
            if let Some(&new) = rank.get(index) {
                *index = new;
            }
        }
    }
    (renumbered, drawn)
}

/// What one layer of a composed work draws: the thing its sentence draws (0
/// for a sentence of no thing) and the thing's name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayerThing {
    pub thing: u64,
    pub what: String,
}

/// How the colors wrote a line of the DDL.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorsChangeHow {
    /// The color word rewritten where the parser read it.
    ColorWord,
    /// The layer printed again with its numbers, a kasane's lower colors first.
    Printed,
    /// The background sentence printed with the chosen ground.
    Ground,
    /// A background sentence added after the ratio sentence.
    GroundAdded,
}

/// A line the colors wrote: the line of the DDL before them (none for an
/// added background), how, and the text before and after.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorsChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub how: ColorsChangeHow,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    pub after: Vec<String>,
}

fn instructions_of_with_definitions(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Vec<SemanticInstruction> {
    read_document(source, language, definitions)
        .map(|ast| ast.instructions)
        .unwrap_or_default()
}

fn read_document(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<inku_ddl::SemanticDocumentAst> {
    let document = locked_document(source, language, definitions)?;
    Some(
        compile_typed_ddl(document, definitions, None, LIMITS)
            .semantic_document?
            .ast,
    )
}

/// The line the background sentence is written on.
fn background_line_of(source: &str, language: ResolvedInstructionLanguage) -> Option<usize> {
    let document = NormalizedDdlDocument::new(source, language, Vec::new()).ok()?;
    let compilation = compile_typed_ddl(document, &[], None, LIMITS);
    let background = compilation.semantic_document?.ast.background?;
    Some(line_at(source, background.head.span.start_byte))
}

/// The line the byte `at` of the source is on.
fn line_at(source: &str, at: usize) -> usize {
    source.as_bytes()[..at.min(source.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
}

/// A sentence's numbers as the color stage prints them: its place (a point,
/// a range or two points), its first size, its turn and its fade.
fn numeric_of(instruction: &SemanticInstruction) -> NumericWriting {
    let entity = &instruction.entity;
    let mut numeric = NumericWriting {
        stroke_width: entity.stroke_width.map(|w| w.map(fraction)),
        follow_path: entity.follow_path,
        ..Default::default()
    };
    if let Some(segment) = &entity.numeric_segment {
        // Preserve the word-only fallback for legacy polyline rows.
        if entity.follow_path
            || entity.stroke_width.is_some()
            || !instruction
                .action
                .as_ref()
                .is_some_and(|a| a.identity.id == "line_up")
        {
            numeric.via = segment.via.iter().map(|p| p.map(fraction)).collect();
        }
        let ends = segment.ends.map(fraction);
        numeric.place = Some(NumericPlace::Segment {
            from: [ends[0], ends[1]],
            to: [ends[2], ends[3]],
        });
    } else if let Some(range) = &entity.numeric_range {
        numeric.place = Some(NumericPlace::Range {
            bounds: range.bounds.map(fraction),
        });
    } else if let Some(position) = &entity.numeric_position
        && let (Ok(x), Ok(y)) = (
            position.x.decimal.value.to_f64(),
            position.y.decimal.value.to_f64(),
        )
    {
        numeric.place = Some(NumericPlace::Point { at: [x, y] });
    }
    let value = |value: &SemanticGeometryValue| value.decimal.value.to_f64().ok();
    if let Some(geometry) = entity
        .explicit_geometry
        .iter()
        .chain(&entity.additional_explicit_geometries)
        .next()
    {
        numeric.size = match geometry {
            SemanticExplicitGeometry::CrescentWidth(width) => {
                value(width).map(|width| NumericSize::Width { width })
            }
            SemanticExplicitGeometry::Radius(radius) => {
                value(radius).map(|radius| NumericSize::Radius { radius })
            }
            SemanticExplicitGeometry::Diameter(diameter) => {
                value(diameter).map(|diameter| NumericSize::Radius {
                    radius: diameter / 2.0,
                })
            }
            SemanticExplicitGeometry::Length(length) => {
                value(length).map(|length| NumericSize::Length { length })
            }
            SemanticExplicitGeometry::Side(side) => {
                value(side).map(|side| NumericSize::Side { side })
            }
            SemanticExplicitGeometry::WidthHeight { width, height } => {
                match (value(width), value(height)) {
                    (Some(width), Some(height)) => Some(NumericSize::WidthHeight { width, height }),
                    _ => None,
                }
            }
            SemanticExplicitGeometry::ChordSagitta { chord, sagitta } => {
                match (value(chord), value(sagitta)) {
                    (Some(chord), Some(sagitta)) => {
                        Some(NumericSize::ChordSagitta { chord, sagitta })
                    }
                    _ => None,
                }
            }
        };
    }
    numeric.turn = entity
        .numeric_angle
        .as_ref()
        .map(|angle| fraction(angle.degrees));
    numeric.fade = entity.fade.as_ref().map(|fade| fade.direction);
    numeric.sides = entity
        .shape_constraint
        .as_ref()
        .and_then(|shape| shape.value.sides)
        .and_then(|sides| u8::try_from(sides).ok());
    if let Some(sequence) = &instruction.sequence
        && sequence.kind == inku_ddl::SemanticSequenceKind::Color
    {
        let colors: Option<Vec<Color>> = sequence
            .items
            .iter()
            .map(|item| {
                Color::ALL
                    .iter()
                    .copied()
                    .find(|color| color.as_str() == item.identity.id)
            })
            .collect();
        numeric.shift = colors.is_some()
            && sequence.progression == inku_ddl::SemanticSequenceProgression::Shift;
        numeric.cycle = colors;
    }
    numeric
}

/// What a sentence says beside its layer and its numbers: printed again, a
/// sentence that loses any of it reads as another drawing.
fn beside(instruction: &SemanticInstruction, placed: bool) -> serde_json::Value {
    let entity = &instruction.entity;
    serde_json::json!([
        entity
            .shape_constraint
            .as_ref()
            .is_some_and(|shape| shape.value.regular),
        entity
            .numeric_segment
            .as_ref()
            .filter(|_| !placed)
            .map_or(0, |segment| segment.via.len()),
        instruction
            .sequence
            .as_ref()
            .is_some_and(|sequence| sequence.kind != inku_ddl::SemanticSequenceKind::Color),
        instruction.relation.is_some(),
        instruction.fill_target.is_some(),
        entity
            .surface
            .process
            .as_ref()
            .map(|term| &term.identity.id),
        entity.additional_explicit_geometries.len(),
        entity.additional_width_extents.len(),
    ])
}

/// Two readings of the same words: numbers may differ by their rounding.
fn alike(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value::{Array, Number, Object};
    match (a, b) {
        (Number(a), Number(b)) => match (a.as_f64(), b.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-4,
            _ => a == b,
        },
        (Array(a), Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| alike(a, b)),
        (Object(a), Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| alike(a, b)))
        }
        _ => a == b,
    }
}

/// A sentence read as a plan layer without its numbers: the laws' reading
/// (`layer_without_numbers`) without its range and its fade too, which the
/// color stage prints from the numbers.
fn layer_of(instruction: &SemanticInstruction) -> Option<WorkPlanLayer> {
    let mut cleared = instruction.clone();
    cleared.entity.numeric_range = None;
    cleared.entity.fade = None;
    let mut layer = layer_without_numbers(&cleared)?;
    // A color argument belongs to the invocation, not to the outer entity.
    if let SemanticHead::MacroInvocation(head) = &instruction.entity.head
        && head.object_aspect.is_some()
        && let Some(color) = head.parameters.iter().find_map(|p| match &p.value {
            SemanticMacroParameterValue::SemanticRef(id) if id.category == "color" => Some(&id.id),
            _ => None,
        })
    {
        layer.attributes.insert(WorkPlanSlot::Color, color.clone());
    }
    Some(layer)
}

/// The DDL read as the color stage reads a printed plan: one layer for each
/// instruction, with its numbers. A layer that does not read takes another's
/// words (the colors print only the layers they change). `None` when no
/// sentence reads as a layer, or an instruction is not on a line.
#[must_use]
pub fn plan_of(source: &str, language: ResolvedInstructionLanguage) -> Option<DescribedPlan> {
    plan_of_with_definitions(source, language, &[])
}

pub fn plan_of_with_definitions(
    source: &str,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<DescribedPlan> {
    let instructions = instructions_of_with_definitions(source, language, definitions);
    let mut lines = Vec::new();
    let mut layers = Vec::new();
    let mut numeric = Vec::new();
    let mut rewritable = Vec::new();
    for instruction in &instructions {
        let at = instruction.entity.head.source().span.start_byte;
        if at > source.len() {
            return None;
        }
        lines.push(line_at(source, at));
        let layer = layer_of(instruction);
        rewritable.push(instruction.sequence.is_none());
        layers.push(layer);
        numeric.push(Some(numeric_of(instruction)));
    }
    let any = layers.iter().flatten().next()?.clone();
    let plugins = crate::prompts::work_plan_plugins(definitions.iter());
    let rows: Vec<&str> = source.lines().collect();
    let printable: Vec<bool> = (0..layers.len())
        .map(|k| {
            let Some(layer) = &layers[k] else {
                return false;
            };
            let text = print_work_plan_with_numbers(
                &WorkPlan {
                    ground: None,
                    background: None,
                    plugins: Vec::new(),
                    layers: vec![layer.clone()],
                },
                language,
                &plugins,
                &[None],
                &[None],
                &[numeric[k].clone()],
            );
            let placed = rows.get(lines[k]).is_some_and(|line| {
                inku_ddl::numeric_range::placement_phrase::phrases(line, language)
                    .next()
                    .is_some()
            });
            let again = instructions_of_with_definitions(text.trim(), language, definitions);
            let [again] = again.as_slice() else {
                return false;
            };
            layer_of(again).as_ref() == Some(layer)
                && alike(
                    &serde_json::to_value(numeric_of(again)).unwrap_or_default(),
                    &serde_json::to_value(&numeric[k]).unwrap_or_default(),
                )
                && beside(again, placed) == beside(&instructions[k], placed)
        })
        .collect();
    let layers: Vec<WorkPlanLayer> = layers
        .into_iter()
        .map(|layer| layer.unwrap_or_else(|| any.clone()))
        .collect();
    let count = layers.len();
    Some(DescribedPlan {
        printed: PrintedPlan {
            plan: WorkPlan {
                ground: None,
                background: None,
                plugins: Vec::new(),
                layers,
            },
            ranges: vec![None; count],
            joints: vec![None; count],
            numeric,
        },
        shared: lines
            .iter()
            .enumerate()
            .map(|(i, line)| (i > 0 && lines[i - 1] == *line) || lines.get(i + 1) == Some(line))
            .collect(),
        lines,
        rewritable,
        printable,
    })
}

/// The color request with the thing each layer draws after its message: one
/// thing may be drawn in several layers. Each thing is one line with its
/// layers, in the order of its first layer (2026-12-08, BII; before, a line a
/// layer repeated the thing's words for each of its layers).
pub fn with_layer_things(
    mut prompt: LlmPrompt,
    things: &[LayerThing],
    limits: PromptLimits,
) -> Result<LlmPrompt, PromptError> {
    let language = prompt.instruction_language;
    prompt.message.push_str(match language {
        ResolvedInstructionLanguage::Ja => {
            "\n\n## 層の物（読んで描くの構図と法則）\n物ごとに、それを描く層（層の表の番号）を並べる。一つの物が何層にも分かれることがある。\n"
        }
        ResolvedInstructionLanguage::En => {
            "\n\n## The things of the layers (read and draw's composition and laws)\nEach thing with the layers of the layer table that draw it. One thing may be drawn in several layers.\n"
        }
    });
    let mut grouped: Vec<(&LayerThing, Vec<usize>)> = Vec::new();
    for (layer, item) in things.iter().enumerate() {
        match grouped.iter_mut().find(|(thing, _)| *thing == item) {
            Some((_, layers)) => layers.push(layer),
            None => grouped.push((item, vec![layer])),
        }
    }
    for (item, layers) in grouped {
        let layers = layers
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        prompt.message.push_str(&match language {
            ResolvedInstructionLanguage::Ja => {
                format!("- 物 {}（{}）: layer {layers}\n", item.thing, item.what)
            }
            ResolvedInstructionLanguage::En => {
                format!("- thing {} ({}): layer {layers}\n", item.thing, item.what)
            }
        });
    }
    crate::prompts::require_within(
        "message",
        prompt.message.len(),
        limits.max_source_bytes.saturating_mul(4),
    )?;
    prompt.prompt_digest = String::new();
    crate::prompts::finish_prompt(prompt)
}

/// The line with its color word rewritten to `color` where the parser read
/// it, when the line then reads that color; `None` otherwise. A Japanese
/// adjective (赤い, 黄色い) becomes the noun with の; an English word keeps
/// its capital.
#[cfg(test)]
fn recolored_line(
    line: &str,
    color: Color,
    language: ResolvedInstructionLanguage,
) -> Option<String> {
    recolored_line_with_definitions(line, color, language, &[])
}

fn recolored_line_with_definitions(
    line: &str,
    color: Color,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<String> {
    recolor_members(line, &[Some(color)], language, definitions)
}

fn is_color_parameter(p: &inku_ddl::SemanticMacroParameterBinding) -> bool {
    matches!(&p.schema, ParameterSchema::SemanticRef { category, .. } if category == "color")
}

fn color_edit(
    line: &str,
    instruction: &SemanticInstruction,
    color: Color,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    group: bool,
) -> Option<(std::ops::Range<usize>, String)> {
    let span = match &instruction.entity.head {
        SemanticHead::MacroInvocation(head) if head.object_aspect.is_some() => {
            let parameter = head.parameters.iter().find(|p| is_color_parameter(p));
            if let Some(parameter) = parameter {
                Some(parameter.provenance.span)
            } else {
                let definition = definitions.iter().find(|definition| {
                    definition.qualified_name().as_deref() == Some(&head.qualified_name)
                })?;
                definition.primary_literal_color()?;
                instruction
                    .entity
                    .color
                    .as_ref()
                    .map(|term| term.provenance.source.span)
            }
        }
        _ if group => instruction
            .entity
            .color
            .as_ref()
            .map(|term| term.provenance.source.span),
        _ => Some(instruction.entity.color.as_ref()?.provenance.source.span),
    };
    let word = span
        .and_then(|span| line.get(span.start_byte..span.end_byte))
        .unwrap_or("");
    let mut replacement = color_word(color, language);
    match language {
        ResolvedInstructionLanguage::Ja => {
            if word.ends_with('い') {
                replacement.push('の');
            }
        }
        ResolvedInstructionLanguage::En => {
            if word.chars().next().is_some_and(char::is_uppercase) {
                let mut chars = replacement.chars();
                replacement = chars
                    .next()
                    .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                    .unwrap_or_default();
            }
        }
    }
    let mut range = if let Some(span) = span {
        span.start_byte..span.end_byte
    } else {
        let at = instruction.entity.head.source().span.start_byte;
        replacement.push(if language == ResolvedInstructionLanguage::Ja {
            'の'
        } else {
            ' '
        });
        at..at
    };
    if language == ResolvedInstructionLanguage::En {
        // Only an immediately preceding article belongs to this word.
        let prefix = line.get(..range.start)?;
        let trimmed = prefix.trim_end();
        let article = trimmed.rsplit(|c: char| !c.is_alphanumeric()).next()?;
        if trimmed.len() < prefix.len() && matches!(article, "a" | "an" | "A" | "An") {
            let vowel = replacement
                .to_ascii_lowercase()
                .starts_with(['a', 'e', 'i', 'o', 'u']);
            let first = if article.starts_with('A') { "A" } else { "a" };
            range.start = trimmed.len() - article.len();
            replacement = format!(
                "{first}{}{}{replacement}",
                if vowel { "n" } else { "" },
                &prefix[trimmed.len()..]
            );
        }
    }
    Some((range, replacement))
}

/// Replace spans from right to left, then check the complete group's meaning
/// with only the requested color slots substituted in the original AST.
fn recolor_members(
    line: &str,
    wanted: &[Option<Color>],
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<String> {
    let mut before = read_document(line, language, definitions)?;
    let group = wanted.len() > 1;
    if before.instructions.len() != wanted.len() {
        return None;
    }
    let mut edits = Vec::new();
    for (instruction, color) in before.instructions.iter().zip(wanted) {
        if let Some(color) = color {
            edits.push(color_edit(
                line,
                instruction,
                *color,
                language,
                definitions,
                group,
            )?);
        }
    }
    if edits.is_empty() {
        return None;
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut text = line.to_owned();
    let mut end = line.len();
    for (range, word) in edits.into_iter().rev() {
        if range.end > end {
            return None;
        }
        line.get(range.clone())?;
        end = range.start;
        text.replace_range(range, &word);
    }
    if group && text == line {
        return None;
    }
    let after = read_document(&text, language, definitions)?;
    if after.instructions.len() != wanted.len() {
        return None;
    }
    for ((old, new), color) in before
        .instructions
        .iter_mut()
        .zip(&after.instructions)
        .zip(wanted)
    {
        let Some(color) = color else { continue };
        if let (SemanticHead::MacroInvocation(a), SemanticHead::MacroInvocation(b)) =
            (&mut old.entity.head, &new.entity.head)
            && a.object_aspect.is_some()
            && let Some((i, param)) = a
                .parameters
                .iter_mut()
                .enumerate()
                .find(|(_, p)| is_color_parameter(p))
        {
            let value = &b.parameters.get(i)?.value;
            if !matches!(value, SemanticMacroParameterValue::SemanticRef(id) if id.category == "color" && id.id == color.as_str())
            {
                return None;
            }
            param.value = value.clone();
        } else {
            let term = new.entity.color.as_ref()?;
            if term.provenance.canonical_surface_ja
                != color_word(*color, ResolvedInstructionLanguage::Ja)
            {
                return None;
            }
            old.entity.color = Some(term.clone());
        }
    }
    (!group || before.same_canonical_meaning(&after)).then_some(text)
}

fn changed_color(
    plan: &DescribedPlan,
    print: &crate::colors::ColorsPrint,
    layer: usize,
    at: usize,
) -> Option<Color> {
    if print.under.contains(&at)
        || plan.printed.numeric[layer] != print.printed.numeric[at]
        || plan.printed.ranges[layer] != print.printed.ranges[at]
        || plan.printed.joints[layer] != print.printed.joints[at]
    {
        return None;
    }
    let mut before = plan.printed.plan.layers[layer].clone();
    let mut after = print.printed.plan.layers[at].clone();
    before.attributes.remove(&WorkPlanSlot::Color);
    let name = after.attributes.remove(&WorkPlanSlot::Color)?;
    if before != after {
        return None;
    }
    Color::ALL.iter().copied().find(|c| c.as_str() == name)
}

fn recolored_group(
    line: &str,
    number: usize,
    plan: &DescribedPlan,
    print: &crate::colors::ColorsPrint,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<String> {
    let mut wanted = Vec::new();
    for (layer, _) in plan.lines.iter().enumerate().filter(|(_, n)| **n == number) {
        let mut positions = print
            .from
            .iter()
            .enumerate()
            .filter(|(_, from)| **from == layer);
        let (at, _) = positions.next()?;
        if positions.next().is_some() {
            return None;
        }
        wanted.push(if print.changed.contains(&at) {
            Some(changed_color(plan, print, layer, at)?)
        } else {
            None
        });
    }
    if wanted.len() < 2 {
        return None;
    }
    recolor_members(line, &wanted, language, definitions)
}

/// One printed layer as its own sentence.
fn printed_line(
    printed: &PrintedPlan,
    at: usize,
    language: ResolvedInstructionLanguage,
    plugins: &[inku_ddl::work_plan::WorkPlanPlugin],
) -> String {
    print_work_plan_with_numbers(
        &WorkPlan {
            ground: None,
            background: None,
            plugins: Vec::new(),
            layers: vec![printed.plan.layers[at].clone()],
        },
        language,
        plugins,
        &[printed.ranges[at].clone()],
        &[printed.joints[at].as_deref()],
        &[printed.numeric[at].clone()],
    )
    .trim()
    .to_owned()
}

pub(crate) fn with_ground(
    source: &str,
    language: ResolvedInstructionLanguage,
    ground: Color,
) -> String {
    let mut lines: Vec<_> = source.lines().collect();
    let sentence = background_sentence(ground, language);
    if let Some(index) = background_line_of(source, language) {
        lines[index] = &sentence;
    } else {
        lines.insert(1.min(lines.len()), &sentence);
    }
    lines.join("\n")
}

fn background_sentence(color: Color, language: ResolvedInstructionLanguage) -> String {
    print_work_plan_with_numbers(
        &WorkPlan {
            ground: None,
            background: Some(color.as_str().to_owned()),
            plugins: Vec::new(),
            layers: Vec::new(),
        },
        language,
        &[],
        &[],
        &[],
        &[],
    )
    .trim()
    .to_owned()
}

/// Write the chosen colors into the DDL the plan was read from: each changed
/// layer's color word, or the layer printed again, and the ground's
/// background sentence. The other lines stay as they are.
#[must_use]
pub fn apply_colors(
    source: &str,
    plan: &DescribedPlan,
    chosen: &ColorsChosen,
    language: ResolvedInstructionLanguage,
) -> (String, Vec<ColorsChange>) {
    apply_colors_with_definitions(source, plan, chosen, language, &[])
}

/// A reprinted position may round a fraction. Reuse its entire quoted
/// spelling only at the same position in the main layer, never on copies.
fn keep_placement(
    line: &str,
    printed: &mut String,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> Option<()> {
    use inku_ddl::numeric_range::placement_phrase::phrases;
    let position = phrases(line, language).find(|p| !p.angle);
    let angle = phrases(line, language).find(|p| p.angle);
    let mut candidate = printed.clone();
    if let Some(p) = angle {
        let doc = crate::description_laws::locked_document(printed, language, definitions)?;
        let stream = inku_ddl::parse_clause_stream(&doc).ok()?;
        let mut spans = stream
            .clauses
            .iter()
            .flat_map(|c| &c.atoms)
            .filter_map(|a| match a {
                inku_ddl::ClauseAtom::FunctionWord {
                    geometry_keyword: Some(inku_ddl::GeometryKeyword::NumericAngle),
                    span,
                    ..
                } => Some(*span),
                _ => None,
            });
        let span = spans.next()?;
        if spans.next().is_some() {
            return None;
        }
        candidate.replace_range(
            span.start_byte..span.end_byte,
            &line[p.span.start_byte..p.span.end_byte],
        );
    }
    if let Some(phrase) = position {
        restore_position(line, &mut candidate, language, definitions, phrase)?;
    }
    let doc = crate::description_laws::locked_document(&candidate, language, definitions)?;
    let restored = phrases(doc.source(), language).collect::<Vec<_>>();
    for p in phrases(line, language) {
        let text = &line[p.span.start_byte..p.span.end_byte];
        if !restored
            .iter()
            .any(|q| candidate.get(q.span.start_byte..q.span.end_byte) == Some(text))
        {
            return None;
        }
    }
    *printed = candidate;
    Some(())
}

fn restore_position(
    line: &str,
    printed: &mut String,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
    phrase: inku_ddl::numeric_range::placement_phrase::Phrase,
) -> Option<()> {
    use crate::description_laws::{PlaceKind, locks_of, parse_with_locks};
    let read =
        |s: &str| parse_with_locks(s, language, definitions, locks_of(definitions).as_deref());
    let original = read(line)?;
    let numbers = read(printed)?;
    if original.kind != numbers.kind
        || original
            .values
            .iter()
            .zip(&numbers.values)
            .any(|(x, y)| (x - y).abs() > 0.000001)
    {
        return None;
    }
    let (prefix, suffix) = match (language, numbers.kind) {
        (ResolvedInstructionLanguage::Ja, PlaceKind::Point) => ("画面の横", "の位置"),
        (ResolvedInstructionLanguage::Ja, PlaceKind::Range) => ("画面の横", "の範囲"),
        (ResolvedInstructionLanguage::Ja, PlaceKind::Segment) => ("画面の横", "まで"),
        (ResolvedInstructionLanguage::En, PlaceKind::Segment) => ("from horizontal ", ""),
        (ResolvedInstructionLanguage::En, _) => ("horizontal ", ""),
    };
    let start = numbers.spans.first()?.0.checked_sub(prefix.len())?;
    let end = numbers.spans.last()?.1 + suffix.len();
    let region = printed.get(start..end)?;
    if !region.starts_with(prefix) || !region.ends_with(suffix) {
        return None;
    }
    let mut candidate = printed.clone();
    let text = &line[phrase.span.start_byte..phrase.span.end_byte];
    let replacement = match (language, numbers.kind) {
        (ResolvedInstructionLanguage::Ja, PlaceKind::Segment)
            if !printed[end..].starts_with('に') =>
        {
            format!("{text}に")
        }
        (ResolvedInstructionLanguage::En, PlaceKind::Segment) => format!("on {text}"),
        _ => text.to_owned(),
    };
    let start = if language == ResolvedInstructionLanguage::En
        && printed[..start].ends_with("in the range ")
    {
        start - "the range ".len()
    } else {
        start
    };
    candidate.replace_range(start..end, &replacement);
    let parsed = read(&candidate)?;
    if parsed.kind != original.kind || parsed.values != original.values {
        return None;
    }
    *printed = candidate;
    Some(())
}

pub fn apply_colors_with_definitions(
    source: &str,
    plan: &DescribedPlan,
    chosen: &ColorsChosen,
    language: ResolvedInstructionLanguage,
    definitions: &[MacroDefinition],
) -> (String, Vec<ColorsChange>) {
    let plugins = crate::prompts::work_plan_plugins(definitions.iter());
    let print = &chosen.print;
    let background = background_line_of(source, language);
    let mut out = Vec::new();
    let mut changes = Vec::new();
    for (number, line) in source.lines().enumerate() {
        if let Some(ground) = chosen.ground
            && background == Some(number)
        {
            let after = background_sentence(ground, language);
            changes.push(ColorsChange {
                line: Some(number),
                how: ColorsChangeHow::Ground,
                before: line.to_owned(),
                after: vec![after.clone()],
            });
            out.push(after);
            continue;
        }
        let Some(layer) = plan.lines.iter().position(|at| *at == number) else {
            out.push(line.to_owned());
            continue;
        };
        if plan.shared[layer] {
            if let Some(after) = recolored_group(line, number, plan, print, language, definitions) {
                changes.push(ColorsChange {
                    line: Some(number),
                    how: ColorsChangeHow::ColorWord,
                    before: line.to_owned(),
                    after: vec![after.clone()],
                });
                out.push(after);
            } else {
                out.push(line.to_owned());
            }
            continue;
        }
        let at: Vec<usize> = (0..print.from.len())
            .filter(|at| print.from[*at] == layer)
            .collect();
        let Some(&main) = at
            .last()
            .filter(|_| at.iter().any(|at| print.changed.contains(at)))
        else {
            out.push(line.to_owned());
            continue;
        };
        let recolored = changed_color(plan, print, layer, main)
            .filter(|_| plan.rewritable[layer] && !at.iter().any(|at| print.under.contains(at)))
            .and_then(|color| recolored_line_with_definitions(line, color, language, definitions));
        let (how, mut lines) = match recolored {
            Some(text) => (ColorsChangeHow::ColorWord, vec![text]),
            None => (
                ColorsChangeHow::Printed,
                at.iter()
                    .map(|at| printed_line(&print.printed, *at, language, &plugins))
                    .collect(),
            ),
        };
        if matches!(how, ColorsChangeHow::Printed)
            && inku_ddl::numeric_range::placement_phrase::phrases(line, language)
                .next()
                .is_some()
            && lines
                .last_mut()
                .and_then(|s| keep_placement(line, s, language, definitions))
                .is_none()
        {
            out.push(line.to_owned());
            continue;
        }
        // A printed layer can reorder the position or split it into several layers.
        // Keep the source line if the original phrase cannot be carried over exactly.
        if inku_ddl::numeric_range::placement_phrase::phrases(line, language).any(|p| {
            let text = &line[p.span.start_byte..p.span.end_byte];
            lines
                .iter()
                .map(|s| {
                    inku_ddl::numeric_range::placement_phrase::phrases(s, language)
                        .filter(|q| &s[q.span.start_byte..q.span.end_byte] == text)
                        .count()
                })
                .sum::<usize>()
                != 1
        }) {
            out.push(line.to_owned());
            continue;
        }
        changes.push(ColorsChange {
            line: Some(number),
            how,
            before: line.to_owned(),
            after: lines.clone(),
        });
        out.extend(lines);
    }
    if let Some(ground) = chosen.ground
        && background.is_none()
    {
        // The ratio sentence stays first.
        let after = background_sentence(ground, language);
        changes.push(ColorsChange {
            line: None,
            how: ColorsChangeHow::GroundAdded,
            before: String::new(),
            after: vec![after.clone()],
        });
        out.insert(1.min(out.len()), after);
    }
    (out.join("\n"), changes)
}

#[cfg(test)]
mod tests {
    use inku_ddl::MacroDefinition;
    use inku_ddl::ResolvedInstructionLanguage::{En, Ja};
    use inku_ddl::work_plan::{NumericPlace, NumericSize};
    use inku_score::Color;

    use super::{
        background_line_of, background_sentence, plan_of, plan_of_with_definitions, recolored_line,
        recolored_line_with_definitions,
    };

    #[test]
    fn a_numeric_object_is_a_described_color_layer() {
        let definition = MacroDefinition::from_json(
            &serde_json::json!({
                "schema":"inku.macro-definition.v2", "namespace":"TestObject", "id":"Boat",
                "names":{"ja":["舟"],"en":["boat"]}, "kind":"object", "aspect":"2:1",
                "counter":"general", "version":"1.0.0", "parameters":{}, "components":{},
                "body":[{"op":"emit","binding":"hull","fields":{
                    "shape":{"expr":"semantic_ref","category":"shape","id":"arc"},
                    "movement":{"expr":"semantic_ref","category":"movement","id":"place"},
                    "color":{"expr":"semantic_ref","category":"color","id":"green"},
                    "position_x":{"expr":"exact_decimal","value":"0.5"},
                    "position_y":{"expr":"exact_decimal","value":"0.5"},
                    "chord":{"expr":"exact_decimal","value":"0.6"},
                    "sagitta":{"expr":"exact_decimal","value":"0.2"}
                }}]
            })
            .to_string(),
        )
        .unwrap();
        let source = "画面の横0.3、縦0.7の位置に、一辺0.2の｛舟｝を置く。";
        let plugins = crate::prompts::work_plan_plugins([&definition]);
        assert!(
            plugins[0]
                .appearance_slots
                .contains(&inku_ddl::work_plan::WorkPlanSlot::Color)
        );
        assert_eq!(plugins[0].primary_color.as_deref(), Some("green"));
        let entry = crate::prompts::MacroPromptEntry {
            definition: &definition,
            identity: &definition.identity(),
            localized_summary: "舟。",
        };
        assert!(
            crate::plugin_offer::offer_line(&entry, Ja)
                .contains("物の語（色・数は「個」・位置・動き・大きさ・傾き。")
        );
        assert!(
            crate::plugin_offer::offer_line(&entry, inku_ddl::ResolvedInstructionLanguage::En)
                .contains("object word (color, count, place, action, size, angle;")
        );
        let plan = plan_of_with_definitions(source, Ja, std::slice::from_ref(&definition))
            .expect("object color plan");
        assert_eq!(plan.printed.plan.layers[0].shape, "TestObject.Boat");
        assert_eq!(plan.lines, [0]);
        assert_eq!(
            recolored_line_with_definitions(
                source,
                Color::Blue,
                Ja,
                std::slice::from_ref(&definition)
            )
            .as_deref(),
            Some("画面の横0.3、縦0.7の位置に、一辺0.2の青の｛舟｝を置く。")
        );
        assert_eq!(
            recolored_line_with_definitions(
                "赤い｛舟｝を置く。",
                Color::Blue,
                Ja,
                std::slice::from_ref(&definition)
            )
            .as_deref(),
            Some("青の｛舟｝を置く。")
        );
        assert_eq!(
            recolored_line_with_definitions(
                "place one {boat} at center.",
                Color::Blue,
                inku_ddl::ResolvedInstructionLanguage::En,
                std::slice::from_ref(&definition)
            )
            .as_deref(),
            Some("place one blue {boat} at center.")
        );
        let mut raw = serde_json::to_value(definition).unwrap();
        raw["parameters"]["hue"] = serde_json::json!({"type":"semantic_ref","category":"color"});
        raw["body"][0]["fields"]["color"] = serde_json::json!({"expr":"parameter","name":"hue"});
        let colored = MacroDefinition::from_json(&raw.to_string()).unwrap();
        assert!(
            colored.validate().is_valid(),
            "{:?}",
            colored.validate().diagnostics()
        );
        let parsed = super::instructions_of_with_definitions(
            "赤い｛舟｝を置く。",
            Ja,
            std::slice::from_ref(&colored),
        );
        assert_eq!(parsed.len(), 1);
        assert!(matches!(
            parsed[0].entity.head,
            inku_ddl::SemanticHead::MacroInvocation(_)
        ));
        assert_eq!(
            recolored_line_with_definitions("赤い｛舟｝を置く。", Color::Blue, Ja, &[colored])
                .as_deref(),
            Some("青の｛舟｝を置く。")
        );
    }

    const CYCLE: &str = "画面の横0.06、縦0.58から横0.94、縦0.58まで、青と緑を交互にして、幅0.05、高さ0.3の回転0度の塗りの四角を18個並べる。";

    #[test]
    fn each_sentence_is_a_layer_on_its_line_with_its_numbers() {
        let source = format!(
            "画面比1:1。\n背景を白で埋める。\n画面の横0.5、縦0.4の位置に、直径0.3の赤い円を1個置く。\n{CYCLE}"
        );
        let plan = plan_of(&source, Ja).unwrap();
        assert_eq!(plan.lines, [2, 3]);
        let numeric = plan.printed.numeric[0].as_ref().unwrap();
        assert_eq!(numeric.place, Some(NumericPlace::Point { at: [0.5, 0.4] }));
        assert_eq!(numeric.size, Some(NumericSize::Radius { radius: 0.15 }));
        // A sentence of a color cycle is printed again, never rewritten.
        assert_eq!(plan.rewritable, [true, false]);
        assert_eq!(background_line_of(&source, Ja), Some(1));
    }

    #[test]
    fn a_color_word_is_rewritten_where_the_parser_read_it() {
        assert_eq!(
            recolored_line(
                "画面の横0.5、縦0.4の位置に、直径0.3の赤い円を1個置く。",
                Color::Blue,
                Ja
            )
            .as_deref(),
            Some("画面の横0.5、縦0.4の位置に、直径0.3の青の円を1個置く。")
        );
        assert_eq!(
            recolored_line(
                "place one red flat circle diameter 0.3 at horizontal 0.5, vertical 0.4.",
                Color::Gray,
                En
            )
            .as_deref(),
            Some("place one gray flat circle diameter 0.3 at horizontal 0.5, vertical 0.4.")
        );
        assert_eq!(recolored_line("背景を白で埋める。", Color::Blue, Ja), None);
    }

    #[test]
    fn a_ground_prints_the_background_sentence() {
        assert_eq!(background_sentence(Color::Black, Ja), "背景を黒で埋める。");
        assert_eq!(
            background_sentence(Color::Black, En),
            "Fill the background with black."
        );
    }

    #[test]
    fn placement_survives_printing_a_new_color() {
        let original = "「月」（横1/2、縦０．４）に、直径0.3の赤い円を1個置く。";
        let mut printed = "画面の横0.5、縦0.4の位置に、直径0.3の青の円を1個置く。".to_string();
        super::keep_placement(original, &mut printed, Ja, &[]).unwrap();
        assert_eq!(printed, original.replace("赤い", "青の"));
    }

    #[test]
    fn placement_segments_keep_their_connectors() {
        for (lang, line, printed) in [
            (
                Ja,
                "「斜め」（横0.1、縦0.1から横0.9、縦0.9まで）に、半径0.03の赤の円を5個並べる。",
                "画面の横0.1、縦0.1から横0.9、縦0.9まで、半径0.03の青の円を5個並べる。",
            ),
            (
                En,
                r#"arrange five red circles with radius 0.03 on "diagonal" (from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9)."#,
                "arrange five blue circles with radius 0.03 from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9.",
            ),
        ] {
            let mut result = printed.to_owned();
            assert!(
                super::keep_placement(line, &mut result, lang, &[]).is_some(),
                "{line}"
            );
            assert_eq!(result, line.replace("赤", "青").replace("red", "blue"));
        }
    }

    #[test]
    fn placement_print_recompiles_the_phrase_or_keeps_just_that_line() {
        for (lang, line) in [
            (
                Ja,
                "「左」（横0.3、縦0.3）に、一辺0.1の回転22.5度の赤い四角を1個置く。",
            ),
            (
                En,
                r#"Place one red square side length 0.1 rotated 30 degrees at "left" (horizontal 0.3, vertical 0.3)."#,
            ),
            (
                Ja,
                "「左」（横0.3、縦0.3）に、一辺0.1の回転30度の赤い四角を1個置く。",
            ),
            (
                Ja,
                "「斜め」（横0.1、縦0.1から横0.9、縦0.9まで）に、半径0.03の赤の円を5個並べる。",
            ),
            (
                En,
                r#"arrange five red circles with radius 0.03 on "diagonal" (from horizontal 0.1, vertical 0.1 to horizontal 0.9, vertical 0.9)."#,
            ),
            (
                Ja,
                "「影」（横0.1〜0.3、縦0.1〜0.3）に、直径0.02の紫の点を20個散らす。",
            ),
            (
                En,
                r#"scatter ten orange circles diameter 0.12 in "shade" (horizontal 0.2 to 0.8, vertical 0.2 to 0.8)."#,
            ),
        ] {
            let src = format!("{line}\n{line}");
            let mut plan = plan_of(&src, lang).unwrap_or_else(|| panic!("{line}"));
            plan.rewritable.fill(false);
            let mut printed = plan.printed.clone();
            for layer in &mut printed.plan.layers {
                layer
                    .attributes
                    .insert(super::WorkPlanSlot::Color, "blue".into());
            }
            let mut chosen = super::ColorsChosen::for_print_test(crate::colors::ColorsPrint {
                printed,
                from: vec![0, 1],
                under: Default::default(),
                changed: [0, 1].into(),
            });
            let (result, changes) = super::apply_colors(&src, &plan, &chosen, lang);
            let p = inku_ddl::numeric_range::placement_phrase::phrases(line, lang)
                .next()
                .unwrap();
            let text = &line[p.span.start_byte..p.span.end_byte];
            assert_eq!(changes.len(), 2, "{result}");
            assert_eq!(result.matches(text).count(), 2);
            let doc = crate::description_laws::locked_document(&result, lang, &[]).unwrap();
            let phrases = inku_ddl::numeric_range::placement_phrase::phrases(line, lang);
            assert_eq!(
                inku_ddl::placement_record::written(&doc).len(),
                2 * phrases.filter(|p| !p.angle).count()
            );
            for phrase in inku_ddl::numeric_range::placement_phrase::phrases(line, lang) {
                assert_eq!(
                    result
                        .matches(&line[phrase.span.start_byte..phrase.span.end_byte])
                        .count(),
                    2
                );
            }
            chosen.print.printed.numeric[0] = None;
            let (mixed, changes) = super::apply_colors(&src, &plan, &chosen, lang);
            assert_eq!(changes.len(), 1, "{mixed}");
            assert_eq!(mixed.lines().next(), Some(line));
        }
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;
    use ResolvedInstructionLanguage::{En, Ja};

    fn rewrite(
        line: &str,
        lang: ResolvedInstructionLanguage,
        edits: &[(usize, Color)],
        defs: &[MacroDefinition],
    ) -> String {
        let tail = if lang == Ja {
            "黒い円を置く。"
        } else {
            "Place a black circle."
        };
        let source = format!("{line}\n{tail}");
        let plan =
            plan_of_with_definitions(&source, lang, defs).unwrap_or_else(|| panic!("{line}"));
        let mut printed = plan.printed.clone();
        for &(layer, color) in edits {
            printed.plan.layers[layer]
                .attributes
                .insert(WorkPlanSlot::Color, color.as_str().into());
        }
        let chosen = ColorsChosen::for_print_test(crate::colors::ColorsPrint {
            printed,
            from: (0..plan.lines.len()).collect(),
            under: Default::default(),
            changed: edits.iter().map(|e| e.0).collect(),
        });
        apply_colors_with_definitions(&source, &plan, &chosen, lang, defs)
            .0
            .lines()
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn unreadable_plan_layer_keeps_its_own_words() {
        // A bare shape has no action. An inline fill has two instructions:
        // the target comes first and the colored marks come second.
        for (line, layer, expected) in [
            ("赤い線。", 0, "緑の線。"),
            ("円を赤い点で埋める。", 1, "円を緑の点で埋める。"),
        ] {
            let plan = plan_of(&format!("{line}\n黒い円を置く。"), Ja).unwrap();
            assert!(!plan.printable[layer]);
            assert!(plan.word_only()[layer]);
            assert_eq!(
                &plan.printed.plan.layers[layer],
                plan.printed.plan.layers.last().unwrap()
            );
            assert_eq!(rewrite(line, Ja, &[(layer, Color::Green)], &[]), expected);
        }
    }

    #[test]
    fn alternating_and_counted_members_keep_their_sentence() {
        for (lang, prefix, body) in [
            (
                Ja,
                ["", "「帯」（横0.1〜0.9、縦0.4〜0.6）に、"],
                "直径0.08の黒い塗りの円と一辺0.08の緑の塗りの四角の組を8個散らす。",
            ),
            (
                En,
                [
                    "",
                    r#"On "band" (horizontal 0.1 to 0.9, vertical 0.4 to 0.6), "#,
                ],
                "scatter 8 groups of a diameter 0.08 black flat circle and a side length 0.08 green flat square.",
            ),
            (
                Ja,
                [
                    "画面の横0.1、縦0.5から横0.9、縦0.5まで、",
                    "「帯」（横0.1、縦0.5から横0.9、縦0.5まで）に、",
                ],
                "直径0.08の黒い塗りの円と一辺0.08の緑の塗りの四角を交互に8個並べる。",
            ),
            (
                En,
                [
                    "From horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, ",
                    r#"On "band" (from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5), "#,
                ],
                "line up 8, alternating a diameter 0.08 black flat circle with a side length 0.08 green flat square.",
            ),
        ] {
            for start in prefix {
                let line = format!("{start}{body}");
                for mask in 1..=3 {
                    let mut edits = vec![];
                    let mut expected = line.clone();
                    if mask & 1 != 0 {
                        edits.push((0, Color::Blue));
                        expected = expected.replace("黒い", "青の").replace("black", "blue");
                    }
                    if mask & 2 != 0 {
                        edits.push((1, Color::Orange));
                        expected = expected.replace('緑', "橙").replace("green", "orange");
                    }
                    let actual = rewrite(&line, lang, &edits, &[]);
                    assert_eq!(actual, expected, "{lang:?} {mask}");
                }
            }
        }
    }
    #[test]
    fn article_matches_the_new_color() {
        for (a, b, color) in [
            ("a red", "an orange", Color::Orange),
            ("an orange", "a red", Color::Red),
        ] {
            let line = format!("Place {a} circle at the center.");
            assert_eq!(recolored_line(&line, color, En), Some(line.replace(a, b)));
        }
    }

    #[test]
    fn three_members_articles_and_missing_words() {
        for (lang, line, expected) in [
            (
                Ja,
                "画面の横0.3、縦0.3の位置に、直径0.1の黒い塗りの円と一辺0.08の緑の塗りの四角と直径0.05の橙の塗りの円の組を1個置く。",
                "画面の横0.3、縦0.3の位置に、直径0.1の黒い塗りの円と一辺0.08の橙の塗りの四角と直径0.05の青の塗りの円の組を1個置く。",
            ),
            (
                Ja,
                "画面の横0.1、縦0.5から横0.9、縦0.5まで、直径0.08の黒の塗りの円と一辺0.08の緑の塗りの四角と直径0.05の赤の塗りの円の順に繰り返して9個並べる。",
                "画面の横0.1、縦0.5から横0.9、縦0.5まで、直径0.08の黒の塗りの円と一辺0.08の橙の塗りの四角と直径0.05の青の塗りの円の順に繰り返して9個並べる。",
            ),
            (
                En,
                "Line up three from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, repeating a width 0.5 height 0.5 black flat square, a square, and an orange flat square in order.",
                "Line up three from horizontal 0.1, vertical 0.5 to horizontal 0.9, vertical 0.5, repeating a width 0.5 height 0.5 black flat square, an orange square, and a blue flat square in order.",
            ),
        ] {
            assert_eq!(
                rewrite(line, lang, &[(1, Color::Orange), (2, Color::Blue)], &[]),
                expected
            );
        }
    }
}
