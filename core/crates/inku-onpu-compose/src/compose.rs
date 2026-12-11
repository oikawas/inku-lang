//! Material → Onpu with the S2a, S2b and S2c rules.

use inku_onpu::{
    DecimalSeed, FormRecord, Layer, LayerRole, MAX_EVENTS, MAX_LAYERS, ONPU_ENGINE_VERSION,
    ONPU_SCHEMA, Onpu, OnpuDiagnostic, Provenance, Space, Tuning,
};

use crate::digest::material_digest;
use crate::form::{
    LoopForm, form_kind, gain_cdb, loop_form, most_at_once, polymeter, swell, technique_weights,
    window,
};
use crate::material::{MaterialInstruction, OnpuMaterial};
use crate::rules::arrange::arrange;
use crate::rules::motif::{motif_cloud, motif_patterns};
use crate::rules::process::{carve, hocket, process_reserved, process_restated, process_scraped};
use crate::rules::texture::{Texture, WET_SEND_MILLI, texture};
use crate::rules::{
    FREE_CYCLES, MotifBase, Pattern, RuleContext, expand, ground_drone, ground_tooth,
    sustain_layer, wrap,
};
use crate::select::{choose, light_pitch_hz, nearest_degree};
use crate::tables::{MappingAsset, ScaleEntry};
use crate::techniques::{self, TECHNIQUES, build, phase_loops, sequenced_scales};
use crate::{
    ComposeError, mapping_asset_sha256_hex, rhythms_asset_sha256_hex, scales_asset_sha256_hex,
    voices_asset_sha256_hex,
};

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

/// The instruction's centre degree: the scale degree nearest its colour's
/// pitch (0 for an achromatic colour), plus its thinness in octaves.
fn center_degree(
    instruction: &MaterialInstruction,
    mapping: &MappingAsset,
    scale: &ScaleEntry,
    tonic_hz: f64,
) -> i32 {
    let degrees = scale.degrees_cents.len() as i32;
    let color = mapping
        .light_wavelength_nm
        .get(&instruction.color)
        .and_then(|wavelengths| wavelengths.first())
        .map_or(0, |&nm| nearest_degree(scale, tonic_hz, light_pitch_hz(nm)));
    let octave = mapping
        .thinness_octave
        .get(instruction.thinness.as_deref().unwrap_or("none"))
        .copied()
        .unwrap_or(0);
    color + octave * degrees
}

/// PLAN §5 and §6.5 (S2a, S2b, S2c): the material → an Onpu.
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

    let choice = choose(material, mapping, scales);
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
    };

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
    // rest), then the surfaces, then what form.min_layers adds.
    let mut parts: Vec<Vec<Layer>> = Vec::new();
    let mut surfaces: Vec<Vec<Layer>> = Vec::new();
    let mut figures: Vec<(&MaterialInstruction, MotifBase, Pattern)> = Vec::new();
    let mut bases: Vec<(&MaterialInstruction, MotifBase)> = Vec::new();
    let mut extra_send: u16 = 0;
    let mut applied: Vec<String> = Vec::new();
    let mut ordinal = 0;
    for instruction in &material.instructions {
        let voice = voice_of(instruction);
        if instruction.geometry == "reserved" || instruction.process.as_deref() == Some("reserved")
        {
            parts.push(vec![process_reserved(&context, instruction, &voice)]);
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
        let mut part = Vec::new();
        if instruction.primitive == "cloudform" {
            part.push(motif_cloud(&context, instruction, &base));
        } else {
            let mut echoes = Vec::new();
            for mut pattern in motif_patterns(&context, instruction, &base, &mut diagnostics) {
                for id in arrange(&context, instruction, mapping, &mut pattern) {
                    applied.push(format!("{id}:{}", instruction.index));
                }
                if instruction.process.as_deref() == Some("restated") {
                    echoes.extend(process_restated(&context, &pattern));
                }
                part.push(expand(&context, Some(instruction), &pattern));
                if figures
                    .iter()
                    .all(|(known, _, _)| known.index != instruction.index)
                {
                    figures.push((instruction, base.clone(), pattern));
                }
            }
            part.extend(
                echoes
                    .iter()
                    .map(|echo| expand(&context, Some(instruction), echo)),
            );
        }
        parts.push(part);
        if instruction.process.as_deref() == Some("scraped") {
            diagnostics.push(process_scraped(instruction));
        }
        if let Some(depth) = &instruction.carve {
            let cdb = mapping.carve_depth_cdb.get(depth).copied().unwrap_or(-600);
            diagnostics.push(carve(instruction, depth, cdb));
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
    parts.append(&mut surfaces);

    // The three techniques (PLAN §7, §6.5 S2c): each rule's layers are one
    // part, after the surfaces and before form.min_layers.
    let plan = techniques::plan(material, weights, mapping.technique_weights.dominant_milli);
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
        let pattern_part = |patterns: Vec<Pattern>| -> Vec<Layer> {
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
            "tech.pedal_chords" => parts.push(pattern_part(vec![build::pedal_chords(
                &context,
                base,
                &scale.harmony,
            )])),
            "tech.shepard" => parts.push(vec![build::shepard(instruction, tonic_millihz)]),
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
                if let Some(voice) = material
                    .presence
                    .as_ref()
                    .and_then(|presence| mapping.presence_voice.get(&presence.kind))
                    .cloned()
                    .flatten()
                {
                    parts.push(pattern_part(vec![sequenced_scales::layered_vocal(
                        &context, base, &voice,
                    )]));
                }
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
    for part in parts {
        let part_events: usize = part.iter().map(|layer| layer.events.len()).sum();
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
    }

    // form.window and form.swell.
    let kind = form_kind(weights, material);
    let count = kept.len();
    let fade = u32::try_from(u64::from(cycle.beat_samples) * 2).unwrap_or(u32::MAX);
    let mut layers: Vec<Layer> = Vec::new();
    let bar_samples = context.bar_samples();
    for (index, part) in kept.into_iter().enumerate() {
        let window = window(kind, index, count, weights[0], &cycle);
        let mut stacked = 0;
        for mut layer in part {
            layer.window = window;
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
            layers.push(layer);
        }
    }
    if plan.has("tech.slow_envelopes") {
        phase_loops::slow_envelopes(&mut layers);
    }
    let tonic_shifts = if plan.has("tech.step_modulation") {
        sequenced_scales::step_modulation(&context, &cycle, kind).unwrap_or_default()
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
    let peak = material
        .presence
        .as_ref()
        .and_then(|presence| mapping.presence_peak_milli.get(&presence.intensity))
        .map_or(900, |peak| *peak as u16);

    // The ground: drone and paper grain.
    let drone_voice = mapping
        .background_drone
        .get(&material.background)
        .or_else(|| mapping.background_drone.get("chromatic"))
        .map(|drone| drone.voice_id.clone())
        .ok_or_else(|| ComposeError::internal("no ground drone in the mapping"))?;
    let ground = &mapping.ground;
    let absorb = material.absorb_milli;
    let tooth_noise_cdb = (i64::from(ground.tooth_noise_base_cdb)
        + i64::from(material.tooth_milli) * i64::from(ground.tooth_noise_mdb_per_milli) / 10)
        .min(i64::from(ground.tooth_noise_max_cdb)) as i16;
    let mut all = vec![
        ground_drone(&context, &drone_voice),
        ground_tooth(&context, tooth_noise_cdb),
    ];
    all.append(&mut layers);

    // form.gain_pan (a rest layer sounds nothing and is not counted).
    let windows: Vec<[u64; 2]> = all
        .iter()
        .filter(|layer| layer.role != LayerRole::Rest)
        .map(|layer| layer.window)
        .collect();
    let gain = gain_cdb(most_at_once(&windows, length));
    for (id, layer) in all.iter_mut().enumerate() {
        layer.id = id as u16;
        if layer.origin.rule != "ground.tooth" {
            layer.gain_cdb = gain;
        }
        if let Some(index) = layer.origin.instruction_index
            && let Some(instruction) = material.instructions.get(index as usize)
            && !instruction.marks.is_empty()
        {
            let mean = instruction
                .marks
                .iter()
                .map(|mark| f64::from(mark.x_q) / 1024.0)
                .sum::<f64>()
                / instruction.marks.len() as f64;
            layer.pan_milli = ((mean - 0.5) * 1600.0).round().clamp(-1000.0, 1000.0) as i16;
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
