//! Material → Onpu with the S2a rules.

use inku_onpu::{
    DecimalSeed, FormRecord, Layer, MAX_EVENTS, MAX_LAYERS, ONPU_ENGINE_VERSION, ONPU_SCHEMA, Onpu,
    OnpuDiagnostic, Provenance, Space, Tuning,
};

use crate::digest::material_digest;
use crate::form::{
    LoopForm, form_kind, gain_cdb, loop_form, most_at_once, polymeter, swell, technique_weights,
    window,
};
use crate::material::{MaterialInstruction, OnpuMaterial};
use crate::rules::{
    FREE_CYCLES, Motif, RuleContext, ground_drone, ground_tooth, motif_points, pitch_motion,
    surface_layer, sustain_layer,
};
use crate::select::{choose, light_pitch_hz, nearest_degree};
use crate::tables::{MappingAsset, ScaleEntry};
use crate::{
    ComposeError, mapping_asset_sha256_hex, rhythms_asset_sha256_hex, scales_asset_sha256_hex,
    voices_asset_sha256_hex,
};

/// Layers besides the ground that `form.min_layers` makes sure of.
pub const MINIMUM_LAYERS: usize = 4;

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

/// PLAN §5 and §6.5 (S2a): the material → an Onpu.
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
    };

    // The layers of the instructions: motif.points, then form.min_layers.
    let drawn: Vec<&MaterialInstruction> = material
        .instructions
        .iter()
        .filter(|instruction| {
            let reserved = instruction.geometry == "reserved";
            if reserved {
                diagnostics.push(OnpuDiagnostic {
                    code: "rule_deferred".into(),
                    layer: None,
                    detail: format!("process.reserved:{}", instruction.index),
                });
            }
            !reserved && !instruction.marks.is_empty()
        })
        .collect();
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
    let motifs: Vec<(&MaterialInstruction, Motif<'_>, String)> = drawn
        .iter()
        .enumerate()
        .map(|(ordinal, instruction)| {
            let motif = Motif {
                voice_id: "",
                center: center_degree(instruction, mapping, scale, choice.tonic_hz),
                intensity_milli: intensity_of(instruction),
                cycles: FREE_CYCLES[ordinal % FREE_CYCLES.len()],
                octave: 0,
                rule: "motif.points",
            };
            (*instruction, motif, voice_of(instruction))
        })
        .collect();
    let mut layers: Vec<Layer> = motifs
        .iter()
        .map(|(instruction, motif, voice)| {
            motif_points(
                &context,
                instruction,
                &Motif {
                    voice_id: voice,
                    ..*motif
                },
            )
        })
        .collect();

    // ① surfaces, ② filled shapes, ③ variations, ④ octave copies.
    for (instruction, motif, _) in &motifs {
        if layers.len() >= MINIMUM_LAYERS {
            break;
        }
        if instruction
            .surface
            .as_ref()
            .is_some_and(|surface| surface.texture != "none")
        {
            layers.push(surface_layer(
                &context,
                instruction,
                motif.center,
                motif.intensity_milli,
            ));
        }
    }
    for (instruction, motif, _) in &motifs {
        if layers.len() >= MINIMUM_LAYERS {
            break;
        }
        if instruction.filled {
            layers.push(sustain_layer(&context, instruction, motif.center));
        }
    }
    for (instruction, motif, voice) in &motifs {
        if layers.len() >= MINIMUM_LAYERS {
            break;
        }
        let Some(variation) = &instruction.variation else {
            continue;
        };
        let depth = mapping
            .variation
            .depth_cents
            .get(&variation.amplitude)
            .copied();
        let cycles = mapping
            .variation
            .cycles_per_loop
            .get(&variation.frequency)
            .copied();
        let shape = mapping
            .variation
            .quality_shape
            .get(&variation.quality)
            .cloned()
            .flatten();
        if let (Some(depth), Some(cycles), Some(shape)) = (depth, cycles, shape)
            && let Some(motion) = pitch_motion(depth, cycles, &shape)
        {
            let mut layer = motif_points(
                &context,
                instruction,
                &Motif {
                    voice_id: voice,
                    rule: "form.min_layers.motion",
                    ..*motif
                },
            );
            layer.motion = Some(motion);
            layers.push(layer);
        }
    }
    let mut round = 1;
    while layers.len() < MINIMUM_LAYERS && !motifs.is_empty() {
        for (instruction, motif, voice) in &motifs {
            if layers.len() >= MINIMUM_LAYERS {
                break;
            }
            layers.push(motif_points(
                &context,
                instruction,
                &Motif {
                    voice_id: voice,
                    cycles: motif.cycles << round,
                    octave: round,
                    rule: "form.min_layers.octave",
                    ..*motif
                },
            ));
        }
        round += 1;
    }

    // Limits: whole trailing layers go (PLAN §5.1).
    let mut events = 0;
    let mut kept = Vec::new();
    for layer in layers {
        if kept.len() + 2 >= MAX_LAYERS || events + layer.events.len() > MAX_EVENTS {
            diagnostics.push(OnpuDiagnostic {
                code: "layer_dropped_for_limit".into(),
                layer: None,
                detail: format!(
                    "{}:{}",
                    layer.origin.rule,
                    layer.origin.instruction_index.unwrap_or(0)
                ),
            });
            continue;
        }
        events += layer.events.len();
        kept.push(layer);
    }
    let mut layers = kept;

    // form.window and form.swell.
    let kind = form_kind(weights, material);
    let count = layers.len();
    let fade = u32::try_from(u64::from(cycle.beat_samples) * 2).unwrap_or(u32::MAX);
    for (index, layer) in layers.iter_mut().enumerate() {
        layer.window = window(kind, index, count, weights[0], &cycle);
        layer.window_fade_samples = fade;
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

    // form.gain_pan.
    let windows: Vec<[u64; 2]> = all.iter().map(|layer| layer.window).collect();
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
        tonic_shifts: Vec::new(),
        space: Space {
            ground: material.ground.clone(),
            absorb_milli: absorb,
            tooth_milli: material.tooth_milli,
            reverb_lowpass_milli: (ground.lowpass_base_milli
                + ground.lowpass_per_absorb_milli * absorb / 1000)
                .clamp(ground.lowpass_base_milli, ground.lowpass_max_milli)
                as u16,
            reverb_send_milli: (ground.send_base_milli
                + ground.send_per_absorb_milli * absorb / 1000)
                .min(1000) as u16,
            tooth_noise_cdb,
            delay: None,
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
