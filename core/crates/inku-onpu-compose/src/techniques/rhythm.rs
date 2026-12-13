//! The rhythm table's pulse positions and accents, put on the loop's grid.

use inku_onpu::Layer;

use crate::rules::{Note, Pattern, RuleContext};
use crate::tables::{RhythmEntry, rhythms_asset};

use super::build::MINIMUM_ONSET_GAP;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Hit {
    pulse: u32,
    weight: f64,
    degree_offset: i32,
}

fn rhythm_events(rhythm: &RhythmEntry) -> Vec<Hit> {
    let hit = |pulse, degree_offset, group_head| Hit {
        pulse,
        weight: if rhythm
            .empty
            .as_ref()
            .is_some_and(|beats| beats.contains(&pulse))
        {
            0.6
        } else if rhythm
            .accent
            .as_ref()
            .map_or(group_head, |beats| beats.contains(&pulse))
        {
            1.0
        } else {
            0.8
        },
        degree_offset,
    };
    let mut hits = if let Some(onsets) = &rhythm.onsets {
        onsets
            .iter()
            .map(|&pulse| hit(pulse, 0, false))
            .collect::<Vec<_>>()
    } else if let Some(groups) = &rhythm.groups {
        groups
            .iter()
            .scan(0, |pulse, &size| {
                let start = *pulse;
                *pulse += size;
                Some(start..*pulse)
            })
            .flat_map(|group| {
                let head = group.start;
                group.map(move |pulse| hit(pulse, 0, pulse == head))
            })
            .collect()
    } else if let Some(strokes) = &rhythm.strokes {
        strokes
            .iter()
            .enumerate()
            .filter_map(|(pulse, stroke)| {
                let (weight, degree_offset) = match stroke.as_str() {
                    "D" => (1.0, 0),
                    "T" => (0.67, 2),
                    _ => return None,
                };
                Some(Hit {
                    pulse: pulse as u32,
                    weight,
                    degree_offset,
                })
            })
            .collect()
    } else if let Some(layers) = &rhythm.layers {
        layers
            .values()
            .enumerate()
            .flat_map(|(part, pulses)| {
                pulses
                    .iter()
                    .map(move |&pulse| hit(pulse, part as i32, false))
            })
            .collect()
    } else if let Some(interlock) = &rhythm.interlock {
        interlock
            .iter()
            .enumerate()
            .flat_map(|(part, pulses)| {
                pulses
                    .iter()
                    .map(move |&pulse| hit(pulse, part as i32, false))
            })
            .collect()
    } else {
        Vec::new()
    };
    hits.sort_by_key(|hit| (hit.pulse, hit.degree_offset));
    hits
}

pub(crate) struct Rhythm {
    pub id: &'static str,
    bars: u64,
    pulses: u64,
    hits: Vec<Hit>,
    weights: Vec<f64>,
}

impl Rhythm {
    pub fn for_tradition(context: &RuleContext, tradition: &str) -> Option<Self> {
        let entry = rhythms_asset()
            .rhythms
            .iter()
            .find(|entry| entry.tradition == tradition)?;
        let pulses = u64::from(entry.pulses);
        let wanted = (pulses * MINIMUM_ONSET_GAP)
            .div_ceil(context.bar_samples())
            .max(1);
        let bars = (wanted..=context.bars)
            .find(|bars| context.bars.is_multiple_of(*bars))
            .unwrap_or(context.bars);
        let hits = rhythm_events(entry);
        let default_weight = if entry.onsets.is_some() || entry.strokes.is_some() {
            0.6
        } else {
            0.8
        };
        let mut weights = vec![None::<f64>; pulses as usize];
        for hit in &hits {
            let pulse = &mut weights[hit.pulse as usize];
            *pulse = Some(pulse.map_or(hit.weight, |weight| weight.max(hit.weight)));
        }
        let mut weights: Vec<_> = weights
            .into_iter()
            .map(|weight| weight.unwrap_or(default_weight))
            .collect();
        if weights[0] == 0.8 && entry.accent.is_none() {
            weights[0] = 1.0;
        }
        Some(Self {
            id: &entry.id,
            bars,
            pulses,
            hits,
            weights,
        })
    }

    pub fn places_onsets(rule: &str) -> bool {
        matches!(rule, "tech.drums" | "tech.clock")
    }

    pub fn place_hits(&self, context: &RuleContext, pattern: &mut Pattern) {
        let rhythm_span = self.bars * context.bar_samples();
        let beat = context.beat_samples as f64;
        let duration = if pattern.rule == "tech.clock" {
            beat / 4.0
        } else {
            beat
        };
        let source = &pattern.notes[0];
        pattern.notes = self
            .hits
            .iter()
            .map(|hit| Note {
                at: (u64::from(hit.pulse) * rhythm_span / self.pulses) as f64,
                dur: duration,
                degree: source.degree + hit.degree_offset,
                velocity_milli: source.velocity_milli * hit.weight,
                detune_cents_x100: 0,
                mark: None,
            })
            .collect();
        pattern.cycles = context.grid_cycles(self.bars);
    }

    /// Weight the finalized ostinato onsets, after phrasing and rubato.
    /// Its timing, gates, pitches and the main melody's lift are already set.
    pub fn accent_ostinato(&self, context: &RuleContext, layer: &mut Layer) {
        let span = self.bars * context.bar_samples();
        for event in &mut layer.events {
            let within = event.at % span;
            // Invert the rounded-down pulse start used by place_hits.
            let pulse = ((within + 1) * self.pulses - 1) / span;
            event.velocity_milli =
                (f64::from(event.velocity_milli) * self.weights[pulse as usize]).round() as u16;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_sound_each_pulse_with_the_written_accents_and_khali() {
        for (id, accents, empty) in [
            ("hindustani.teental", &[0, 4, 12][..], Some(8)),
            ("turkish.aksak9", &[0, 2, 4, 6][..], None),
            ("carnatic.misra_chapu", &[0, 3, 5][..], None),
            ("korean.semachi", &[0, 3, 6][..], None),
        ] {
            let entry = rhythms_asset()
                .rhythms
                .iter()
                .find(|entry| entry.id == id)
                .unwrap();
            let hits = rhythm_events(entry);
            let expected: Vec<_> = (0..entry.pulses)
                .map(|pulse| Hit {
                    pulse,
                    weight: if empty == Some(pulse) {
                        0.6
                    } else if accents.contains(&pulse) {
                        1.0
                    } else {
                        0.8
                    },
                    degree_offset: 0,
                })
                .collect();
            assert_eq!(hits, expected, "{id}");
        }
    }
}
