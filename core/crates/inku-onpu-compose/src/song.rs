//! A work's song: the melody written from its shapes
//! (`inku_onpu::chamber::melody`) with the nature of its performance placed in
//! the openings the song leaves.
use inku_onpu::Onpu;
use inku_onpu::chamber::melody::{Shape, compose};
use inku_onpu::nature::{self, Nature, place, thinness};

/// The song of `shapes` in the place of `performance`, whose seed, tuning,
/// tempo, ground and provenance it keeps. `None` when no song can be written.
#[must_use]
pub fn song(performance: &Onpu, shapes: &[Shape]) -> Option<Onpu> {
    let (mut song, peaks) = compose(performance.clone(), shapes)?;
    // What the material could not be read for stays known; the performance's
    // own rules say nothing of the song.
    song.diagnostics = (performance.diagnostics.iter())
        .filter(|diagnostic| diagnostic.code == "material")
        .cloned()
        .collect();
    let nature = (performance.layers.iter())
        .filter(|layer| layer.origin.rule == nature::RULE)
        .find_map(|layer| match layer.voice_id.as_str() {
            "noise.wind" => Some(Nature::Wind),
            "noise.surf" => Some(Nature::Waves),
            "noise.stream" => Some(Nature::Stream),
            "noise.river" => Some(Nature::River),
            _ => None,
        });
    if let Some(nature) = nature {
        let (length, thin) = (song.cycle.length_samples, thinness(&song));
        song.layers
            .extend(place(nature, song.seed.0, length, &peaks, thin));
    }
    Some(song)
}
