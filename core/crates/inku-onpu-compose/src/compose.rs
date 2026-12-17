//! Material → Onpu with the S2a, S2b, S2c and S2d rules.

use inku_onpu::{
    DecimalSeed, Event, FormRecord, Layer, LayerRole, MAX_EVENTS, MAX_LAYERS, Notch,
    ONPU_ENGINE_VERSION, ONPU_SCHEMA, Onpu, OnpuDiagnostic, Provenance, Space, Tuning,
};

use crate::digest::{material_digest, pick};
use crate::focus::{self, MAIN_LIFT_CDB, MAIN_SEND_MILLI, OTHER_CUT_CDB};
use crate::form::{
    LoopForm, form_kind, gain_cdb, loop_form, most_at_once, polymeter, seam_bars, swell,
    technique_weights, window,
};
use crate::harmony;
use crate::material::{MaterialInstruction, OnpuMaterial};
use crate::relations::{self, PATTERN_RELATIONS, Voice};
use crate::rules::arrange::arrange;
use crate::rules::dynamics::{main_arc, rubato, shape, texture_motion};
use crate::rules::motif::{
    CLOUD_MAX_EVENTS, gate_closed, motif_cloud, motif_patterns, place_cloud,
};
use crate::rules::process::{MAX_NOTCHES, carve, hocket, process_reserved, process_restated};
use crate::rules::texture::{Texture, WET_SEND_MILLI, texture};
use crate::rules::{
    FREE_CYCLES, MotifBase, Pattern, RuleContext, expand, expand_with_colors, ground_drone,
    ground_nature, ground_tooth, layer_place, sustain_layer, wrap,
};
use crate::select::{choose, light_pitch_hz, nearest_degree};
use crate::tables::{MappingAsset, ScaleEntry};
use crate::techniques::phase_loops::quick_voices;
use crate::techniques::rhythm::Rhythm;
use crate::techniques::{self, TECHNIQUES, build, phase_loops, sequenced_scales};
use crate::{
    ComposeError, mapping_asset_sha256_hex, rhythms_asset_sha256_hex, scales_asset_sha256_hex,
    voices_asset_sha256_hex,
};

/// The choir a vowel layer sings in when the work has no presence (S6b).
pub const CHOIR_VOICE: &str = "formant.choir";

/// Layers besides the ground that `form.min_layers` makes sure of.
pub const MINIMUM_LAYERS: usize = 4;
/// The closest two onsets of an octave copy may come when it plays its
/// figure faster (0.25 s); closer, the copy keeps the figure's period.
pub const MINIMUM_COPY_GAP: f64 = 12_000.0;

/// `form.min_layers` ④, round `round` (from 1): the figure one octave lower
/// on odd rounds and two on even ones, at 2^round times its rate when the
/// beat grid allows it and its onsets stay [`MINIMUM_COPY_GAP`] apart.
/// Otherwise it keeps the figure's rate and follows it as a canon,
/// `round/4` of a period later (on a beat for a beat-grid figure), so no two
/// copies are the same.
/// How [`enter_window`] changed a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entered {
    /// No note started inside the window: its note sounding at the head
    /// (else the last to start before it) now enters at the head alone.
    Silent,
    /// Its first onset was more than a bar after the head: the notes
    /// sounding across the head now also start at the head (S6b).
    Late,
}

/// `form.window` (S3b, the parent's ruling 3): a layer none of whose notes
/// starts inside its window would never sound (the synthesizer starts only
/// the notes inside the window; w08's held pad had notes at 0 and L/2 and a
/// window between them). Its note sounding at the window's head (else the
/// last to start before it) enters at the head instead, as long as it had
/// left to sound and at most the window's length; the notes outside go.
///
/// S6b (S6a's parent's ruling 1): a layer whose first onset in its window
/// is more than `bar` after the head keeps its notes and gains, at the head,
/// each note sounding across it (from a turn before too) for what it has
/// left, so its part does not wait in silence (014adbe3 began 12 s in).
///
/// Either way the layer is then the same only one loop later
/// (`cycles_per_loop` 1), which keeps T-LOOP-1's period check true.
pub fn enter_window(layer: &mut Layer, length: u64, bar: u64) -> Option<Entered> {
    let [enter, leave] = layer.window;
    let span = (leave + length - enter) % length;
    if span == 0
        || layer.events.is_empty()
        || layer.procedural.is_some()
        || layer.role == LayerRole::Rest
    {
        return None;
    }
    // How long before the head each note starts (0 < before ≤ L), and how
    // far into the window it starts.
    let before = |at: u64| (enter + length - at) % length;
    let first = layer
        .events
        .iter()
        .map(|event| (event.at + length - enter) % length)
        .filter(|&into| into < span)
        .min();
    if let Some(first) = first {
        if first <= bar {
            return None;
        }
        let mut crossing: Vec<Event> = layer
            .events
            .iter()
            .filter(|event| {
                let before = before(event.at);
                before > 0 && before < event.dur
            })
            .map(|event| Event {
                at: enter,
                dur: (event.dur - before(event.at)).min(span).max(1),
                ..event.clone()
            })
            .collect();
        if crossing.is_empty() {
            return None;
        }
        crossing.sort_by_key(|event| (event.degree, event.dur));
        crossing.dedup();
        let place = layer.events.partition_point(|event| event.at < enter);
        layer.events.splice(place..place, crossing);
        layer.cycles_per_loop = 1;
        return Some(Entered::Late);
    }
    let note = layer
        .events
        .iter()
        .min_by_key(|event| (before(event.at), event.at))
        .cloned()?;
    let left = note.dur.saturating_sub(before(note.at));
    let dur = if left > 0 { left } else { note.dur }.min(span);
    layer.events = vec![Event {
        at: enter,
        dur: dur.max(1),
        ..note
    }];
    layer.cycles_per_loop = 1;
    Some(Entered::Silent)
}

/// S6d: layers in a strings voice play at this share of their strength.
pub const STRINGS_PREFIX: &str = "strings.";
pub const STRINGS_STRENGTH_MILLI: u32 = 750;

/// The voice of a plucked string with a buzzing bridge (S6b–S6f; kept in
/// the voices table for the Onpus made then).
pub const SAWARI_VOICE: &str = "pluck.sawari";
/// The scale traditions whose plucked strings buzz on their bridges (the
/// biwa and the shamisen, the sitar and the tanpura).
pub const SAWARI_TRADITIONS: [&str; 2] = ["japanese", "hindustani"];

/// S6g (the author: the sawari sounds with the main melody, as the bridge
/// makes it): in a work whose scale comes from a tradition of buzzing
/// bridges ([`SAWARI_TRADITIONS`]), a main melody of plucked strings plays
/// them with a sawari (`pluck.soft` → `pluck.soft.sawari`); no other layer
/// buzzes. Returns whether it does. (S6b–S6f split some notes of other
/// plucked strings into a layer of their own.)
pub fn sawari_main(layers: &mut [Layer], tradition: &str) -> bool {
    if !SAWARI_TRADITIONS.contains(&tradition) {
        return false;
    }
    let Some(main) = layers
        .iter_mut()
        .find(|layer| layer.send_milli == MAIN_SEND_MILLI)
    else {
        return false;
    };
    if !SAWARI_STRINGS.contains(&main.voice_id.as_str()) || main.events.is_empty() {
        return false;
    }
    main.voice_id = format!("{}{SAWARI_SUFFIX}", main.voice_id);
    main.gain_cdb = main.gain_cdb.saturating_add(SAWARI_LIFT_CDB);
    true
}

/// The buzz takes energy from the string (the barrier stops its swing):
/// the main melody with a sawari stands this much higher (1/100 dB) so it
/// keeps its place (6f80d218's main sank 1.6 dB under the rest).
pub const SAWARI_LIFT_CDB: i16 = 150;

/// The plucked strings that take a sawari, and the suffix of their
/// buzzing voices.
pub const SAWARI_STRINGS: [&str; 3] = ["pluck.soft", "pluck.bright", "pluck.harp"];
pub const SAWARI_SUFFIX: &str = ".sawari";
/// S6h: the paper grain's gain under the waves (the floor: silent).
pub const GRAIN_SILENT_CDB: i16 = -12_000;

/// `form.min_layers` ④, round `round` (from 1): the figure one octave lower
/// on odd rounds and two on even ones, at 2^round times its rate when the
/// beat grid allows it and its onsets stay [`MINIMUM_COPY_GAP`] apart.
/// Otherwise it keeps the figure's rate and follows it as a canon,
/// `round/4` of a period later (on a beat for a beat-grid figure), so no two
/// copies are the same.
#[must_use]
pub fn octave_copy(context: &RuleContext, pattern: &Pattern, round: u32) -> Pattern {
    let mut copy = pattern.clone();
    copy.rule = "form.min_layers.octave".into();
    let factor = 1_u32 << round.min(8);
    let faster = copy.cycles.saturating_mul(factor);
    let period = context.length as f64 / f64::from(faster);
    let mut onsets: Vec<f64> = copy
        .notes
        .iter()
        .map(|note| note.at / f64::from(factor))
        .collect();
    onsets.sort_by(f64::total_cmp);
    onsets.dedup();
    let closest = onsets
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .chain(
            onsets
                .first()
                .zip(onsets.last())
                .map(|(first, last)| first + period - last),
        )
        .fold(f64::INFINITY, f64::min);
    let fits_grid = !copy.grid || context.bars.is_multiple_of(u64::from(faster));
    if fits_grid && closest >= MINIMUM_COPY_GAP {
        copy.cycles = faster;
        for note in &mut copy.notes {
            note.at /= f64::from(factor);
            note.dur /= f64::from(factor);
        }
    } else {
        let period = copy.period(context);
        let mut delay = period * f64::from(round % 4) / 4.0;
        if copy.grid {
            let beat = context.beat_samples as f64;
            delay = (delay / beat).round() * beat;
        }
        for note in &mut copy.notes {
            note.at = wrap(note.at + delay, period);
        }
    }
    let octaves = if round % 2 == 1 { 1 } else { 2 };
    for note in &mut copy.notes {
        note.degree -= octaves * context.degrees;
    }
    copy
}

/// An instruction's own part before it is written out: a rest or a cloud
/// layer, or the patterns of its figure, which the relations may change.
enum Entry<'m> {
    Part(&'m MaterialInstruction, Vec<Layer>),
    Figure(&'m MaterialInstruction, MotifBase, Vec<Pattern>),
}

/// The figure of instruction `index`: its centre degree and patterns.
fn figure(entries: &[Entry], index: u32) -> Option<(u32, i32, Vec<Pattern>)> {
    entries.iter().find_map(|entry| match entry {
        Entry::Figure(instruction, base, patterns) if instruction.index == index => {
            Some((index, base.center, patterns.clone()))
        }
        _ => None,
    })
}

fn color_degree(
    color: &str,
    mapping: &MappingAsset,
    scale: &ScaleEntry,
    tonic_hz: f64,
) -> Option<i32> {
    let wavelengths = mapping.light_wavelength_nm.get(color)?;
    let wavelength = *wavelengths.first()?;
    Some(nearest_degree(scale, tonic_hz, light_pitch_hz(wavelength)))
}

/// The instruction's centre degree: the scale degree nearest its colour's
/// pitch (0 for an achromatic colour), plus its thinness in octaves.
fn center_degree(
    instruction: &MaterialInstruction,
    mapping: &MappingAsset,
    scale: &ScaleEntry,
    tonic_hz: f64,
) -> i32 {
    let degrees = scale.degrees_cents.len() as i32;
    let color = color_degree(&instruction.color, mapping, scale, tonic_hz).unwrap_or(0);
    let octave = mapping
        .thinness_octave
        .get(instruction.thinness.as_deref().unwrap_or("none"))
        .copied()
        .unwrap_or(0);
    color + octave * degrees
}

/// PLAN §5 and §6.5 (S2a, S2b, S2c, S2d): the material → an Onpu.
pub fn onpu_from_material(
    material: &OnpuMaterial,
    mapping: &MappingAsset,
    scales: &[ScaleEntry],
) -> Result<Onpu, ComposeError> {
    if scales.is_empty() {
        return Err(ComposeError::internal("the scales table is empty"));
    }
    let seed = material.seed.0;
    let mut diagnostics: Vec<OnpuDiagnostic> = material
        .diagnostics
        .iter()
        .map(|detail| OnpuDiagnostic {
            code: "material".into(),
            layer: None,
            detail: detail.clone(),
        })
        .collect();

    let weights = technique_weights(material, mapping);
    let LoopForm {
        cycle,
        bpm,
        polymeter,
        polymeter_dropped,
    } = loop_form(weights, polymeter(material));
    if polymeter_dropped {
        diagnostics.push(OnpuDiagnostic {
            code: "polymeter_dropped".into(),
            layer: None,
            detail: format!("{:?}", material.canvas_ratio),
        });
    }
    let length = cycle.length_samples;

    // S6c: the strength toward harmony puts the work on the harmony side
    // or leaves it with its modes.
    let strength = harmony::strength(material, &mapping.harmony);
    let side = harmony::scope(strength.milli, &mapping.harmony)
        .filter(|_| scales.iter().any(|scale| scale.chords.is_some()));
    let choice = choose(material, mapping, scales, side.is_some());
    let scale = &scales[choice.scale];
    let degrees = scale.degrees_cents.len() as i32;
    let context = RuleContext {
        seed,
        length,
        degrees,
        beat_samples: u64::from(cycle.beat_samples),
        beats_per_bar: u64::from(cycle.beats_per_bar),
        bars: u64::from(cycle.bars),
        scale_cents_x100: scale
            .degrees_cents
            .iter()
            .map(|cents| (cents * 100.0).round() as i32)
            .collect(),
        question_class: scale
            .stable_degrees
            .iter()
            .copied()
            .find(|&degree| degree != 0)
            .unwrap_or(scale.cadence_degree)
            .into(),
        color_degrees: scale.color_degrees.clone(),
        cadence_degree: scale.cadence_degree,
    };
    let progression = side.and_then(|_| harmony::progression(&context, scale, &mapping.harmony));

    let voice_of = |instruction: &MaterialInstruction| {
        mapping
            .weight_voice
            .get(&instruction.weight)
            .cloned()
            .unwrap_or_else(|| "pluck.soft".into())
    };
    let intensity_of = |instruction: &MaterialInstruction| {
        mapping
            .intensity_milli
            .get(&instruction.intensity)
            .copied()
            .unwrap_or(800)
    };

    // The parts: each part's layers share one window. First the figures of
    // the instructions in order (a figure's echoes with it, a reserve's
    // rest), then the surfaces, then what form.min_layers adds. The figures
    // are kept as patterns until the relations (S2d) have changed them.
    let mut entries: Vec<Entry> = Vec::new();
    let mut surfaces: Vec<Vec<Layer>> = Vec::new();
    let mut bases: Vec<(&MaterialInstruction, MotifBase)> = Vec::new();
    let mut extra_send: u16 = 0;
    let mut applied: Vec<String> = Vec::new();
    let mut scraped: Vec<u32> = Vec::new();
    let mut notches: Vec<Notch> = Vec::new();
    let mut ordinal = 0;
    for instruction in &material.instructions {
        let voice = voice_of(instruction);
        if instruction.geometry == "reserved" || instruction.process.as_deref() == Some("reserved")
        {
            entries.push(Entry::Part(
                instruction,
                vec![process_reserved(&context, instruction, &voice)],
            ));
            continue;
        }
        if instruction.marks.is_empty() {
            continue;
        }
        let base = MotifBase {
            voice_id: voice,
            center: center_degree(instruction, mapping, scale, choice.tonic_hz),
            intensity_milli: intensity_of(instruction),
            free_cycles: FREE_CYCLES[ordinal % FREE_CYCLES.len()],
            subdivision: mapping
                .density_subdivision
                .get(instruction.density.as_deref().unwrap_or("none"))
                .copied()
                .unwrap_or(16),
        };
        ordinal += 1;
        bases.push((instruction, base.clone()));
        if instruction.primitive == "cloudform" {
            entries.push(Entry::Part(
                instruction,
                vec![motif_cloud(&context, instruction, &base)],
            ));
        } else {
            let mut patterns = Vec::new();
            for mut pattern in motif_patterns(&context, instruction, &base, &mut diagnostics) {
                for id in arrange(&context, instruction, mapping, &mut pattern) {
                    applied.push(format!("{id}:{}", instruction.index));
                }
                patterns.push(pattern);
            }
            entries.push(Entry::Figure(instruction, base.clone(), patterns));
        }
        if instruction.process.as_deref() == Some("scraped") {
            scraped.push(instruction.index);
            applied.push(format!("process.scraped:{}", instruction.index));
        }
        if let Some(depth) = &instruction.carve {
            let cdb = mapping.carve_depth_cdb.get(depth).copied().unwrap_or(-600);
            notches.push(carve(&base, cdb));
            applied.push(format!("carve.{depth}:{}", instruction.index));
        }
        if let Some(rule) = instruction
            .surface
            .as_ref()
            .and_then(|surface| mapping.texture_rule.get(&surface.texture))
            .cloned()
            .flatten()
        {
            if rule == "texture.pad_wet" {
                extra_send = WET_SEND_MILLI;
            }
            match texture(&context, instruction, &base, &rule) {
                Some(Texture::Pattern(pattern)) => {
                    surfaces.push(vec![expand(&context, Some(instruction), &pattern)]);
                }
                Some(Texture::Layer(layer)) => surfaces.push(vec![layer]),
                None => {}
            }
        }
    }

    // The relations and the mirror that change a figure (PLAN §6.5 S2d), in
    // the order of the instructions, each reading its target's figure as it
    // stands then.
    let mut related: Vec<String> = Vec::new();
    let skipped = |kind: &str, index: u32, diagnostics: &mut Vec<OnpuDiagnostic>| {
        diagnostics.push(OnpuDiagnostic {
            code: "relation_skipped".into(),
            layer: None,
            detail: format!("{kind}:{index}"),
        });
    };
    for position in 0..entries.len() {
        let Entry::Figure(instruction, _, _) = &entries[position] else {
            continue;
        };
        let instruction = *instruction;
        let Some(relation) = &instruction.relation else {
            continue;
        };
        let kind = relation.kind.as_str();
        if !PATTERN_RELATIONS.contains(&kind) {
            continue;
        }
        let target = relation
            .target
            .filter(|&target| target != instruction.index)
            .and_then(|target| figure(&entries, target));
        let Some((b_index, b_center, b_patterns)) = target else {
            skipped(kind, instruction.index, &mut diagnostics);
            continue;
        };
        // rel.between's second voice: the nearest figure before a, not b.
        let other = (0..position)
            .rev()
            .find_map(|earlier| match &entries[earlier] {
                Entry::Figure(other, base, patterns) if other.index != b_index => {
                    Some((other.index, base.center, patterns.clone()))
                }
                _ => None,
            });
        let b = Voice {
            index: b_index,
            center: b_center,
            patterns: &b_patterns,
        };
        let other = other.as_ref().map(|(index, center, patterns)| Voice {
            index: *index,
            center: *center,
            patterns,
        });
        let Entry::Figure(_, _, patterns) = &mut entries[position] else {
            continue;
        };
        if relations::relate(
            &context,
            kind,
            instruction.index,
            patterns,
            &b,
            other.as_ref(),
        ) {
            related.push(format!("rel.{kind}:{}", instruction.index));
        } else {
            skipped(kind, instruction.index, &mut diagnostics);
        }
    }
    for &[target, follower] in &material.mirrors {
        let Some(position) = entries.iter().position(
            |entry| matches!(entry, Entry::Figure(instruction, _, _) if instruction.index == follower),
        ) else {
            skipped("mirror", follower, &mut diagnostics);
            continue;
        };
        let Some((index, center, patterns)) =
            figure(&entries, target).filter(|_| target != follower)
        else {
            skipped("mirror", follower, &mut diagnostics);
            continue;
        };
        let target = Voice {
            index,
            center,
            patterns: &patterns,
        };
        let Entry::Figure(_, _, follower_patterns) = &mut entries[position] else {
            continue;
        };
        if relations::mirror(&context, follower, follower_patterns, &target) {
            related.push(format!("rel.mirror:{follower}"));
        } else {
            skipped("mirror", follower, &mut diagnostics);
        }
    }

    // The figures written out: each instruction's own part.
    let mut parts: Vec<Vec<Layer>> = Vec::new();
    let mut own_parts: Vec<(usize, u32)> = Vec::new();
    let mut figures: Vec<(&MaterialInstruction, MotifBase, Pattern)> = Vec::new();
    for entry in entries {
        match entry {
            Entry::Part(instruction, part) => {
                own_parts.push((parts.len(), instruction.index));
                parts.push(part);
            }
            Entry::Figure(instruction, base, patterns) => {
                let mut part = Vec::new();
                let mut echoes = Vec::new();
                let colors: Vec<_> = if instruction.color_cycle.is_empty() {
                    Vec::new()
                } else {
                    let original_color =
                        color_degree(&instruction.color, mapping, scale, choice.tonic_hz)
                            .unwrap_or(0);
                    instruction
                        .color_cycle
                        .iter()
                        .filter_map(|color| color_degree(color, mapping, scale, choice.tonic_hz))
                        .map(|degree| degree - original_color)
                        .collect()
                };
                for pattern in &patterns {
                    if instruction.process.as_deref() == Some("restated") {
                        echoes.extend(process_restated(&context, pattern));
                    }
                    let colored = matches!(
                        pattern.rule.as_str(),
                        "motif.ostinato.closed" | "motif.walk"
                    ) && colors
                        .iter()
                        .take(pattern.cycles as usize)
                        .any(|&step| step != 0);
                    if colored {
                        part.push(expand_with_colors(
                            &context,
                            Some(instruction),
                            pattern,
                            &colors,
                        ));
                        applied.push(format!(
                            "color_cycle:{}:{}",
                            instruction.index, pattern.rule
                        ));
                    } else {
                        part.push(expand(&context, Some(instruction), pattern));
                    }
                }
                part.extend(
                    echoes
                        .iter()
                        .map(|echo| expand(&context, Some(instruction), echo)),
                );
                if let Some(first) = patterns.into_iter().next() {
                    figures.push((instruction, base, first));
                }
                own_parts.push((parts.len(), instruction.index));
                parts.push(part);
            }
        }
    }
    parts.append(&mut surfaces);

    // The three techniques (PLAN §7, §6.5 S2c): each rule's layers are one
    // part, after the surfaces and before form.min_layers.
    let plan = techniques::plan(material, weights, mapping.technique_weights.dominant_milli);
    let rhythm = Rhythm::for_tradition(&context, &scale.tradition);
    let tonic_millihz = (choice.tonic_hz * 1000.0).round() as u32;
    // The instruction a rule reads: the first whose material strengthens
    // it, else the first that sounds.
    let source = |rule: &str| {
        bases
            .iter()
            .find(|(instruction, _)| techniques::strengthens(instruction, rule))
            .or_else(|| bases.first())
    };
    let mut delay = None;
    for &rule in &plan.rules {
        let Some((instruction, base)) = source(rule) else {
            continue;
        };
        let instruction = *instruction;
        let pattern_part = |mut patterns: Vec<Pattern>| -> Vec<Layer> {
            if let Some(rhythm) = &rhythm
                && Rhythm::places_onsets(rule)
            {
                for pattern in &mut patterns {
                    rhythm.place_hits(&context, pattern);
                }
            }
            patterns
                .iter()
                .map(|pattern| expand(&context, Some(instruction), pattern))
                .collect()
        };
        match rule {
            "tech.phase_loops" => {
                let used: Vec<u32> = parts
                    .iter()
                    .flatten()
                    .map(|layer| layer.cycles_per_loop)
                    .collect();
                let loops = if plan.main == 0 { 2 } else { 1 };
                for pattern in
                    phase_loops::phase_loops(&context, base, instruction.count, loops, &used)
                {
                    parts.push(pattern_part(vec![pattern]));
                }
            }
            "tech.tape_delay" => delay = Some(phase_loops::tape_delay(&context)),
            "tech.ostinato_build" => {
                let stack = if plan.main == 1 {
                    build::MAXIMUM_STACK
                } else {
                    1
                };
                parts.push(pattern_part(build::ostinato_build(&context, base, stack)));
            }
            "tech.pedal_chords" => parts.push(pattern_part(build::pedal_chords(
                &context,
                base,
                &scale.harmony,
            ))),
            // S6f: the glide, quiet, under the shō's falling chords.
            "tech.shepard" => {
                let mut part = vec![build::shepard(
                    instruction,
                    tonic_millihz,
                    &mapping.shepard_voices,
                    seed,
                )];
                part.extend(pattern_part(vec![build::sho(
                    &context,
                    base,
                    tonic_millihz,
                )]));
                parts.push(part);
            }
            "tech.braam" => parts.push(vec![build::braam(instruction)]),
            "tech.clock" => parts.push(pattern_part(vec![build::clock(&context, base)])),
            "tech.drums" => parts.push(pattern_part(vec![build::drums(&context, base)])),
            "tech.sequenced_scales" => {
                let voice = if material
                    .instructions
                    .iter()
                    .any(|instruction| instruction.weight == "computer")
                {
                    "seq.square"
                } else {
                    "fm.metallophone"
                };
                parts.push(pattern_part(vec![sequenced_scales::sequenced_scales(
                    &context,
                    instruction,
                    base,
                    voice,
                )]));
            }
            "tech.layered_vocal" => {
                // The presence's voice (a figure: one voice; a group: a
                // choir); with no presence (a cloud or a bleed strengthens
                // the rule, S6b) a choir. The layer takes one
                // voice of that voice's family by the seed and its number.
                let voice = material
                    .presence
                    .as_ref()
                    .and_then(|presence| mapping.presence_voice.get(&presence.kind))
                    .cloned()
                    .flatten()
                    .filter(|voice| voice.starts_with("formant."))
                    .unwrap_or_else(|| CHOIR_VOICE.into());
                let family: Vec<&String> = std::iter::once(&voice)
                    .chain(mapping.vocal_alternates.get(&voice).into_iter().flatten())
                    .collect();
                let chosen = family[pick(
                    i64::from(instruction.index),
                    seed,
                    "onpu:vocal.voice",
                    family.len(),
                )]
                .clone();
                parts.push(pattern_part(sequenced_scales::layered_vocal(
                    &context, base, &chosen,
                )));
            }
            // tech.slow_envelopes and tech.step_modulation work on the
            // layers and the form below.
            _ => {}
        }
    }
    diagnostics.push(OnpuDiagnostic {
        code: "techniques".into(),
        layer: None,
        detail: format!(
            "main={};dominant={};rules={}",
            TECHNIQUES[plan.main],
            plan.dominant,
            plan.rules.join(",")
        ),
    });
    if !applied.is_empty() {
        diagnostics.push(OnpuDiagnostic {
            code: "rules_applied".into(),
            layer: None,
            detail: applied.join(","),
        });
    }

    // form.min_layers: ② filled shapes held, ④ the figures again an octave
    // lower (one and two octaves in turn: lower rather than higher, to spare
    // the ear), twice as often where the grid allows and the notes stay at
    // least [`MINIMUM_COPY_GAP`] apart.
    let sounding = |parts: &[Vec<Layer>]| {
        parts
            .iter()
            .flatten()
            .filter(|layer| layer.role != LayerRole::Rest)
            .count()
    };
    for (instruction, base, _) in &figures {
        if sounding(&parts) >= MINIMUM_LAYERS {
            break;
        }
        if instruction.filled {
            parts.push(vec![sustain_layer(&context, instruction, base.center)]);
        }
    }
    let mut round = 1;
    while sounding(&parts) < MINIMUM_LAYERS && !figures.is_empty() {
        for (instruction, _, pattern) in &figures {
            if sounding(&parts) >= MINIMUM_LAYERS {
                break;
            }
            parts.push(vec![expand(
                &context,
                Some(instruction),
                &octave_copy(&context, pattern, round),
            )]);
        }
        round += 1;
    }

    // Limits: whole trailing parts go (PLAN §5.1).
    let mut events = 0;
    let mut layer_count = 0;
    let mut kept: Vec<Vec<Layer>> = Vec::new();
    let mut kept_from: Vec<usize> = Vec::new();
    for (from, part) in parts.into_iter().enumerate() {
        // S6e: a cloud becomes notes once it has its window.
        let part_events: usize = part
            .iter()
            .map(|layer| {
                if layer.origin.rule == "motif.cloud" {
                    CLOUD_MAX_EVENTS
                } else {
                    layer.events.len()
                }
            })
            .sum();
        if layer_count + part.len() + 2 > MAX_LAYERS - 1 || events + part_events > MAX_EVENTS {
            for layer in &part {
                diagnostics.push(OnpuDiagnostic {
                    code: "layer_dropped_for_limit".into(),
                    layer: None,
                    detail: format!(
                        "{}:{}",
                        layer.origin.rule,
                        layer.origin.instruction_index.unwrap_or(0)
                    ),
                });
            }
            continue;
        }
        events += part_events;
        layer_count += part.len();
        kept.push(part);
        kept_from.push(from);
    }

    // form.window, form.chunks and form.swell: the parts of one chunk share
    // the chunk's window; without chunks each part has its own (R11).
    let kind = form_kind(weights, material);
    let chunked = material.chunk_source == "ddl";
    let mut slots: Vec<(bool, usize)> = Vec::new();
    let slot_of: Vec<usize> = kept
        .iter()
        .enumerate()
        .map(|(index, part)| {
            let key = match part
                .first()
                .and_then(|layer| layer.origin.chunk)
                .filter(|_| chunked)
            {
                Some(chunk) => (true, usize::from(chunk)),
                None => (false, index),
            };
            slots
                .iter()
                .position(|known| *known == key)
                .unwrap_or_else(|| {
                    slots.push(key);
                    slots.len() - 1
                })
        })
        .collect();
    let mut windows: Vec<[u64; 2]> = slot_of
        .iter()
        .map(|&slot| window(kind, slot, slots.len(), weights[0], &cycle))
        .collect();
    let chunk_count = slots.iter().filter(|(chunk, _)| *chunk).count();
    if chunk_count > 0 {
        diagnostics.push(OnpuDiagnostic {
            code: "form.chunks".into(),
            layer: None,
            detail: chunk_count.to_string(),
        });
    }
    let own_of = |kept_index: usize| {
        own_parts
            .iter()
            .find(|(part, _)| *part == kept_from[kept_index])
            .map(|(_, instruction)| *instruction)
    };
    let kept_part_of = |instruction: u32| (0..kept.len()).find(|&k| own_of(k) == Some(instruction));
    let bar_samples = context.bar_samples();
    let last_bar = seam_bars(u64::from(cycle.bars)).1 * bar_samples;
    let explicit_rel_instrs: std::collections::BTreeSet<u32> = material
        .instructions
        .iter()
        .filter(|i| i.relation.is_some())
        .map(|i| i.index)
        .collect();
    let circle_instrs: std::collections::BTreeSet<u32> = material
        .instructions
        .iter()
        .filter(|i| i.primitive == "circle")
        .map(|i| i.index)
        .collect();
    if let Some(gaze) = &material.gaze_structure {
        let kept_owners: Vec<Option<u32>> = (0..kept.len()).map(&own_of).collect();
        let kept_melodic_counts: Vec<usize> = kept
            .iter()
            .map(|part| {
                part.iter()
                    .filter(|l| {
                        matches!(
                            l.role,
                            LayerRole::Melody
                                | LayerRole::Ostinato
                                | LayerRole::Pulse
                                | LayerRole::Vocal
                        )
                    })
                    .count()
            })
            .collect();
        let kept_pluck_ost_counts: Vec<usize> = kept
            .iter()
            .map(|part| {
                part.iter()
                    .filter(|l| {
                        l.voice_id.starts_with("pluck.")
                            && (l.origin.rule == "motif.ostinato.closed"
                                || (l.origin.rule == "form.min_layers.octave"
                                    && l.origin
                                        .instruction_index
                                        .is_some_and(|ii| circle_instrs.contains(&ii))))
                    })
                    .count()
            })
            .collect();
        let (sc, plen) = crate::gaze::apply_gaze_windows(
            gaze,
            &cycle,
            bar_samples,
            &slot_of,
            &kept_owners,
            &kept_melodic_counts,
            &kept_pluck_ost_counts,
            &explicit_rel_instrs,
            &mut windows,
        );
        diagnostics.push(OnpuDiagnostic {
            code: "gaze.slots".into(),
            layer: None,
            detail: format!("slots={sc};path={plen}"),
        });
    }
    // rel.connected: a's window starts where b's ends. Two parts of one
    // chunk share its window, which already joins them; they are left so.
    let relation_to = |kind: &str| {
        material
            .instructions
            .iter()
            .filter(|instruction| {
                instruction
                    .relation
                    .as_ref()
                    .is_some_and(|relation| relation.kind == kind)
            })
            .map(|instruction| {
                (
                    instruction.index,
                    instruction
                        .relation
                        .as_ref()
                        .and_then(|relation| relation.target),
                )
            })
            .collect::<Vec<_>>()
    };
    for (a, target) in relation_to("connected") {
        let parts =
            kept_part_of(a).zip(target.filter(|&target| target != a).and_then(kept_part_of));
        if parts.is_some_and(|(own, theirs)| slot_of[own] == slot_of[theirs]) {
            continue;
        }
        match parts.and_then(|(own, theirs)| {
            relations::connect(windows[own], windows[theirs], bar_samples, last_bar)
                .map(|window| (own, window))
        }) {
            Some((own, window)) => {
                windows[own] = window;
                related.push(format!("rel.connected:{a}"));
            }
            None => skipped("connected", a, &mut diagnostics),
        }
    }
    let own_windows: Vec<(u32, [u64; 2])> = material
        .instructions
        .iter()
        .filter_map(|instruction| {
            kept_part_of(instruction.index).map(|own| (instruction.index, windows[own]))
        })
        .collect();
    let fade = u32::try_from(u64::from(cycle.beat_samples) * 2).unwrap_or(u32::MAX);
    let mut layers: Vec<Layer> = Vec::new();
    let mut owners: Vec<Option<u32>> = Vec::new();
    let mut entered: Vec<String> = Vec::new();
    let mut headed: Vec<String> = Vec::new();
    for (index, part) in kept.into_iter().enumerate() {
        let window = windows[index];
        let owner = own_of(index);
        let mut stacked = 0;
        for mut layer in part {
            layer.window = window;
            // S6d: the Shepard glide sounds with its instruction's own part,
            // never alone (217025de's rose alone for 43 s).
            if layer.origin.rule == "tech.shepard"
                && let Some((_, own)) = own_windows
                    .iter()
                    .find(|(index, _)| Some(*index) == layer.origin.instruction_index)
            {
                layer.window = *own;
            }
            layer.window_fade_samples = fade;
            // tech.ostinato_build: the stacked layers enter one by one,
            // four bars apart, while at least two bars of the window remain.
            if layer.origin.rule == "tech.ostinato_build" {
                let enter = window[0] + stacked * build::STACK_ENTRY_BARS * bar_samples;
                if enter + 2 * bar_samples <= window[1] {
                    layer.window[0] = enter;
                }
                stacked += 1;
            }
            if layer.origin.rule == "tech.braam"
                && let Some((_, base)) = layer
                    .origin
                    .instruction_index
                    .and_then(|index| bases.iter().find(|(i, _)| i.index == index))
            {
                build::place_braam(&context, base, &mut layer);
            }
            // S6e: the cloud's grains become notes on the chords' tones
            // (else the tonic's and the scale's stable degrees).
            if layer.origin.rule == "motif.cloud" {
                let stable: Vec<i32> = std::iter::once(0)
                    .chain(scale.stable_degrees.iter().map(|&degree| i32::from(degree)))
                    .collect();
                let tones = |at: u64| match &progression {
                    Some(progression) => progression.chord_at(&context, at).tones.clone(),
                    None => stable.clone(),
                };
                place_cloud(&context, &mut layer, &tones);
            }
            match enter_window(&mut layer, length, bar_samples) {
                Some(Entered::Silent) => entered.push(format!(
                    "{}:{}",
                    layer.origin.rule,
                    layer.origin.instruction_index.unwrap_or(0)
                )),
                Some(Entered::Late) => headed.push(format!(
                    "{}:{}",
                    layer.origin.rule,
                    layer.origin.instruction_index.unwrap_or(0)
                )),
                None => {}
            }
            layers.push(layer);
            owners.push(owner);
        }
    }
    if !entered.is_empty() {
        diagnostics.push(OnpuDiagnostic {
            code: "form.window_entered".into(),
            layer: None,
            detail: entered.join(","),
        });
    }
    if !headed.is_empty() {
        diagnostics.push(OnpuDiagnostic {
            code: "form.window_head".into(),
            layer: None,
            detail: headed.join(","),
        });
    }
    // rel.cutting: b's notes end at a's onsets where a sounds.
    for (a, target) in relation_to("cutting") {
        let Some(target) = target.filter(|&target| target != a) else {
            skipped("cutting", a, &mut diagnostics);
            continue;
        };
        let mut onsets: Vec<u64> = layers
            .iter()
            .zip(&owners)
            .filter(|(_, owner)| **owner == Some(a))
            .flat_map(|(layer, _)| {
                let [enter, leave] = layer.window;
                layer
                    .events
                    .iter()
                    .map(|event| event.at)
                    .filter(move |&at| enter <= at && at < leave)
            })
            .collect();
        onsets.sort_unstable();
        onsets.dedup();
        let theirs = owners.contains(&Some(target));
        if onsets.is_empty() || !theirs {
            skipped("cutting", a, &mut diagnostics);
            continue;
        }
        for (layer, owner) in layers.iter_mut().zip(&owners) {
            if *owner == Some(target) {
                relations::cut(&mut layer.events, &onsets, length);
            }
        }
        related.push(format!("rel.cutting:{a}"));
    }
    if plan.has("tech.slow_envelopes") {
        phase_loops::slow_envelopes(&mut layers);
    }
    quick_voices(&mut layers, &mapping.quick_voice);
    // S6e: the main melody, and no more layers at once than the caps.
    let main = focus::main_melody(&context, &layers);
    let (ost_softened, main_is_pluck_ost, mut ost_softened_flags) =
        crate::gaze::apply_ostinato_relief(&context, &material.instructions, &mut layers, main);
    if main_is_pluck_ost {
        diagnostics.push(OnpuDiagnostic {
            code: "ostinato.main_pluck".into(),
            layer: None,
            detail: "true".into(),
        });
    }
    if ost_softened > 0 {
        diagnostics.push(OnpuDiagnostic {
            code: "ostinato.softened".into(),
            layer: None,
            detail: ost_softened.to_string(),
        });
    }
    let capped = focus::cap(&context, &mut layers, main);
    let taken_out = capped.out;
    if !taken_out.is_empty() || !capped.ended.is_empty() || !capped.back.is_empty() {
        diagnostics.push(OnpuDiagnostic {
            code: "melodic_cap".into(),
            layer: None,
            detail: taken_out
                .iter()
                .chain(&capped.ended)
                .map(|&index| {
                    format!(
                        "{}:{}",
                        layers[index].origin.rule,
                        layers[index].origin.instruction_index.unwrap_or(0)
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
                + &format!(
                    ";out={};ended={};back={}",
                    taken_out.len(),
                    capped.ended.len(),
                    capped.back.len()
                ),
        });
    }
    diagnostics.push(OnpuDiagnostic {
        code: "main_melody".into(),
        layer: None,
        detail: main.map_or_else(
            || "none".into(),
            |index| {
                let layer = &layers[index];
                format!(
                    "{}:{}:{}",
                    layer.origin.rule,
                    layer.origin.instruction_index.unwrap_or(0),
                    layer.voice_id
                )
            },
        ),
    });
    // The cap still refers to the original layer indices here.
    for (index, layer) in layers.iter_mut().enumerate() {
        if Some(index) == main {
            layer.send_milli = MAIN_SEND_MILLI;
        } else if !capped.back.contains(&index) && layer.send_milli == 1000 {
            layer.send_milli = 900;
        }
    }
    let mut kept_index = 0;
    layers.retain(|_| {
        kept_index += 1;
        !taken_out.contains(&(kept_index - 1))
    });
    let mut kept_index = 0;
    owners.retain(|_| {
        kept_index += 1;
        !taken_out.contains(&(kept_index - 1))
    });
    let mut kept_index = 0;
    ost_softened_flags.retain(|_| {
        kept_index += 1;
        !taken_out.contains(&(kept_index - 1))
    });
    // process.scraped: every layer of the instruction's own part swells
    // to each note's end (a reversed attack).
    for (layer, owner) in layers.iter_mut().zip(&owners) {
        if owner.is_some_and(|owner| scraped.contains(&owner)) {
            layer.reverse_attack = true;
        }
    }

    // On the harmony side the key switches at a turn of the progression
    // instead of gliding (S6c).
    let switch = progression
        .as_ref()
        .map(|progression| (progression, mapping.harmony.switch_ramp_samples));
    let tonic_shifts = if plan.has("tech.step_modulation") {
        sequenced_scales::step_modulation(&context, &cycle, kind, switch).unwrap_or_default()
    } else {
        Vec::new()
    };
    let taken = hocket(&mut layers);
    if taken > 0 {
        diagnostics.push(OnpuDiagnostic {
            code: "hocket".into(),
            layer: None,
            detail: taken.to_string(),
        });
    }
    let harmony_detail = match (side, &progression) {
        (Some(scope), Some(progression)) => {
            let done = harmony::harmonize(
                &context,
                &mut layers,
                progression,
                scope,
                &mapping.harmony,
                scale.harmony == "stacked",
            );
            let roots = |chords: &[harmony::Chord]| {
                chords
                    .iter()
                    .map(|chord| chord.root.to_string())
                    .collect::<Vec<_>>()
                    .join("-")
            };
            let colors = |chords: &[harmony::Chord]| {
                chords
                    .iter()
                    .map(|chord| chord.color.as_str())
                    .collect::<Vec<_>>()
                    .join("-")
            };
            format!(
                "strength={};side=chords;scope={};progression={};chord_bars={};colors={};progression_b={};colors_b={};section_b={}-{};rotated_b={};snapped={};divided={};tuned={};unisons={}",
                strength.milli,
                if scope == harmony::Scope::Full {
                    "full"
                } else {
                    "strong"
                },
                roots(progression.a()),
                progression.chord_bars,
                colors(progression.a()),
                roots(progression.b()),
                colors(progression.b()),
                progression.section_b[0],
                progression.section_b[1],
                progression.rotated_b,
                done.snapped,
                done.divided,
                done.tuned,
                done.unisons,
            )
        }
        _ => {
            if strength.milli < mapping.harmony.side_milli {
                harmony::color_modes(&context, &mut layers, scale);
            }
            format!("strength={};side=modes", strength.milli)
        }
    };
    diagnostics.push(OnpuDiagnostic {
        code: "harmony".into(),
        layer: None,
        detail: harmony_detail,
    });
    let (sym_pan_overrides, responses) = if let Some(gaze) = &material.gaze_structure {
        let (changed, pans_map, responses) = crate::gaze::apply_canon_and_symmetry(
            gaze,
            &context,
            scale,
            progression.as_ref(),
            &mut layers,
            MAIN_SEND_MILLI,
            &material.mirrors,
            &explicit_rel_instrs,
        );
        if changed > 0 {
            diagnostics.push(OnpuDiagnostic {
                code: "gaze.changed_notes".into(),
                layer: None,
                detail: changed.to_string(),
            });
        }
        (pans_map, responses)
    } else {
        Default::default()
    };
    // S6d: the strings sit lower (the author found 74c5804d's strings a
    // little loud); a struck melody takes its phrases' strengths and its
    // notes off the beat come a little late.
    let mut shaped = 0;
    for (idx, layer) in layers.iter_mut().enumerate() {
        if ost_softened_flags.get(idx).copied().unwrap_or(false) {
            crate::rules::motif::gate_closed_with_ratio(layer, length, 92, true);
        } else {
            gate_closed(layer, length);
        }
        if layer.voice_id.starts_with(STRINGS_PREFIX) {
            for event in &mut layer.events {
                event.velocity_milli = ((u32::from(event.velocity_milli) * STRINGS_STRENGTH_MILLI
                    + 500)
                    / 1000) as u16;
            }
        }
        let shaped_velocity = shape(&context, layer);
        // Leave the table's pulse positions intact even for a struck voice.
        let shaped_timing = (rhythm.is_none() || !Rhythm::places_onsets(&layer.origin.rule))
            && rubato(&context, layer);
        if shaped_velocity || shaped_timing {
            shaped += 1;
        }
    }
    if let Some(rhythm) = &rhythm
        && layers.iter().any(|layer| {
            Rhythm::places_onsets(&layer.origin.rule) || layer.origin.rule == "tech.ostinato_build"
        })
    {
        diagnostics.push(OnpuDiagnostic {
            code: "rhythm_table".into(),
            layer: None,
            detail: rhythm.id.into(),
        });
    }
    // S6e: a quiet main melody is raised (after its phrases' strengths).
    if let Some(main) = layers
        .iter()
        .position(|layer| layer.send_milli == MAIN_SEND_MILLI)
    {
        let factor = focus::lift_main(&context, &mut layers, main);
        if factor > 1.0 {
            diagnostics.push(OnpuDiagnostic {
                code: "main_melody.lift".into(),
                layer: None,
                detail: format!("{factor:.2}"),
            });
        }
        let layer = &mut layers[main];
        let vertical = layer
            .origin
            .instruction_index
            .and_then(|index| material.instructions.get(index as usize))
            .is_some_and(|instruction| instruction.layout.as_deref() == Some("vertical"));
        main_arc(&context, layer, vertical);
    }
    for layer in &mut layers {
        if let Some(rhythm) = &rhythm
            && layer.origin.rule == "tech.ostinato_build"
        {
            rhythm.accent_ostinato(&context, layer);
        }
        texture_motion(&context, layer);
        sequenced_scales::vocal_motion(layer);
    }
    // Keep the original period and event indices through phrasing and
    // rubato. Window-local rests and opening responses repeat only at L.
    for (idx, layer) in layers.iter_mut().enumerate() {
        if ost_softened_flags[idx] || responses.contains(&idx) {
            layer.cycles_per_loop = 1;
        }
        // enter_window may resume a phase-loop note just after its
        // original onset. Only the copy inside the window can sound.
        let enter = layer.window[0];
        if layer.origin.rule == "tech.phase_loops" && layer.events.iter().any(|e| e.at == enter) {
            layer
                .events
                .retain(|e| e.at >= enter || enter - e.at >= 12_000);
        }
    }
    if shaped > 0 {
        diagnostics.push(OnpuDiagnostic {
            code: "dynamics".into(),
            layer: None,
            detail: shaped.to_string(),
        });
    }
    if !related.is_empty() {
        diagnostics.push(OnpuDiagnostic {
            code: "relations".into(),
            layer: None,
            detail: related.join(","),
        });
    }
    let peak = material
        .presence
        .as_ref()
        .and_then(|presence| mapping.presence_peak_milli.get(&presence.intensity))
        .map_or(900, |peak| *peak as u16);

    // The ground: drone and paper grain.
    // The background's family of drones; the work takes one by its seed (S6b).
    let drone_voice = mapping
        .background_drone
        .get(&material.background)
        .or_else(|| mapping.background_drone.get("chromatic"))
        .map(|drone| {
            let family: Vec<&String> = std::iter::once(&drone.voice_id)
                .chain(&drone.alternates)
                .collect();
            family[pick(0, seed, "onpu:drone.voice", family.len())].clone()
        })
        .ok_or_else(|| ComposeError::internal("no ground drone in the mapping"))?;
    let ground = &mapping.ground;
    let absorb = material.absorb_milli;
    let tooth_noise_cdb = (i64::from(ground.tooth_noise_base_cdb)
        + i64::from(material.tooth_milli) * i64::from(ground.tooth_noise_mdb_per_milli) / 10)
        .min(i64::from(ground.tooth_noise_max_cdb)) as i16;
    let mut drone = ground_drone(&context, &drone_voice);
    // carve.*: the carved instructions' pitches cut out of the ground drone.
    notches.truncate(MAX_NOTCHES);
    drone.notches = notches;
    let mut all = vec![drone, ground_tooth(&context, tooth_noise_cdb)];
    all.append(&mut layers);

    // form.gain_pan (a rest layer sounds nothing and is not counted).
    let windows: Vec<[u64; 2]> = all
        .iter()
        .filter(|layer| layer.role != LayerRole::Rest)
        .map(|layer| layer.window)
        .collect();
    let gain = gain_cdb(most_at_once(&windows, length));
    // S6d: a nature sound under the ground (not counted among the layers
    // sounding at once).
    let nature = ground_nature(&context, material, &mapping.nature);
    // S6h: under the waves the paper grain is silent (its layer stays, so
    // the layers' ids and the count sounding at once do not move).
    let hushed = mapping.nature.kinds.values().any(|kind| {
        kind.waves.as_ref().is_some_and(|waves| {
            waves.silences_grain
                && nature
                    .iter()
                    .any(|layer| layer.voice_id == waves.foam_voice_id)
        })
    });
    if hushed && all.len() + nature.len() <= MAX_LAYERS {
        for layer in &mut all {
            if layer.origin.rule == "ground.tooth" {
                layer.gain_cdb = GRAIN_SILENT_CDB;
            }
        }
    }
    if all.len() + nature.len() <= MAX_LAYERS {
        for mut layer in nature {
            layer.gain_cdb = (i32::from(gain) + i32::from(layer.gain_cdb)).clamp(-12_000, 0) as i16;
            all.push(layer);
        }
    }
    for layer in &mut all {
        if layer.voice_id == build::LOW_STRINGS_VOICE {
            layer.gain_cdb = layer.gain_cdb.saturating_add(build::LOW_STRINGS_LIFT_CDB);
        }
    }
    if sawari_main(&mut all, &scale.tradition) {
        diagnostics.push(OnpuDiagnostic {
            code: "pluck.sawari".into(),
            layer: None,
            detail: "main".into(),
        });
    }
    // S6e: the main melody stands 5 dB above the rest (the ground drone
    // too), in the middle; the others spread by their marks' places.
    let is_main: Vec<bool> = all
        .iter()
        .map(|layer| layer.send_milli == MAIN_SEND_MILLI)
        .collect();
    let places: Vec<Option<f64>> = all
        .iter()
        .map(|layer| layer_place(layer, material))
        .collect();
    let mut pans = focus::pans(&places, &is_main);
    if let Some(presence) = &material.presence {
        focus::symmetrize_pans(&mut pans, &places, &is_main, &presence.symmetry);
    }
    let long_fade = (4 * bar_samples).min(8 * u64::from(inku_onpu::SAMPLE_RATE));
    for (id, layer) in all.iter_mut().enumerate() {
        layer.id = id as u16;
        let [enter, leave] = layer.window;
        let voice = layer.voice_id.as_str();
        let span = leave.saturating_sub(enter);
        // Resolve the final voice and window after the cap and voice swaps.
        if enter > 0
            && (voice == "sho"
                || ["pad.", "strings.", "formant.choir", "shepard."]
                    .iter()
                    .any(|prefix| voice.starts_with(prefix)))
        {
            layer.window_fade_samples = long_fade as u32;
        }
        layer.window_fade_samples = u64::from(layer.window_fade_samples).min(span / 5) as u32;
        if layer.origin.rule != "ground.tooth" && layer.origin.rule != "ground.nature" {
            let shift = if is_main[id] {
                MAIN_LIFT_CDB
            } else {
                OTHER_CUT_CDB
            };
            // S6f: a layer the cap set back keeps its cut.
            layer.gain_cdb =
                (i32::from(gain) + shift + i32::from(layer.gain_cdb)).clamp(-12_000, 0) as i16;
        }
        let presence_sym_active = material
            .presence
            .as_ref()
            .is_some_and(|p| matches!(p.symmetry.as_str(), "bilateral" | "radial"));
        let mut pan = pans[id];
        if !is_main[id]
            && !presence_sym_active
            && let Some(ii) = layer.origin.instruction_index
            && let Some(&sym_pan) = sym_pan_overrides.get(&ii)
        {
            pan = sym_pan;
        }
        layer.pan_milli = pan;
    }
    // An optional call uses the finished arrangement. It cannot move a window,
    // displace another voice or contribute to the existing layers' gains.
    if all.len() < MAX_LAYERS
        && let Some(presence) = &material.presence
        && presence.kind == "creature_like"
        && let Some(Some(voice)) = mapping.presence_voice.get(&presence.kind)
        && let Some((instruction, base)) = bases.first()
        && let Some((_, window)) = own_windows
            .iter()
            .find(|(index, _)| *index == instruction.index)
        && let Some(pan) = focus::ornament_pan(&all, *window, length)
    {
        let pattern = build::creature(&context, instruction, base, voice);
        let mut layer = expand(&context, Some(instruction), &pattern);
        let [enter, leave] = *window;
        layer
            .events
            .retain(|event| enter <= event.at && event.at < leave);
        if !layer.events.is_empty()
            && all.iter().map(|layer| layer.events.len()).sum::<usize>() + layer.events.len()
                <= MAX_EVENTS
        {
            layer.id = all.len() as u16;
            layer.window = *window;
            layer.window_fade_samples = u64::from(fade).min((leave - enter) / 5) as u32;
            layer.gain_cdb = (i32::from(gain) + OTHER_CUT_CDB).clamp(-12_000, 0) as i16;
            layer.pan_milli = pan;
            layer.send_milli = 900;
            all.push(layer);
        }
    }
    let material_digest =
        material_digest(material).map_err(|error| ComposeError::internal(error.to_string()))?;
    Ok(Onpu {
        schema: ONPU_SCHEMA.into(),
        engine_version: ONPU_ENGINE_VERSION,
        seed: DecimalSeed(seed),
        cycle,
        tuning: Tuning {
            scale_id: scale.id.clone(),
            tradition: scale.tradition.clone(),
            tonic_millihz: (choice.tonic_hz * 1000.0).round() as u32,
            degrees_cents_x100: scale
                .degrees_cents
                .iter()
                .map(|cents| (cents * 100.0).round() as i32)
                .collect(),
            pair_beat_millihz: scale
                .pair_beat_hz
                .map_or(0, |hz| (hz * 1000.0).round() as u32),
        },
        tonic_shifts,
        space: Space {
            ground: material.ground.clone(),
            absorb_milli: absorb,
            tooth_milli: material.tooth_milli,
            reverb_lowpass_milli: (ground.lowpass_base_milli
                + ground.lowpass_per_absorb_milli * absorb / 1000)
                .clamp(ground.lowpass_base_milli, ground.lowpass_max_milli)
                as u16,
            reverb_send_milli: (ground.send_base_milli
                + ground.send_per_absorb_milli * absorb / 1000
                + u32::from(extra_send))
            .min(1000) as u16,
            tooth_noise_cdb,
            delay,
        },
        layers: all,
        swell: swell(kind, peak, weights[0]),
        form: FormRecord {
            kind: kind.into(),
            bpm_x100: bpm * 100,
            polymeter,
            technique_weights_milli: weights.map(|weight| (weight * 1000.0).round() as u16),
        },
        provenance: Provenance {
            material_digest,
            score_digest: material.score_digest.clone(),
            render_engine_version: material.render_engine_version.clone(),
            mapping_asset_sha256: mapping_asset_sha256_hex().into(),
            scales_asset_sha256: scales_asset_sha256_hex().into(),
            rhythms_asset_sha256: rhythms_asset_sha256_hex().into(),
            voices_asset_sha256: voices_asset_sha256_hex().into(),
        },
        diagnostics,
    })
}
