//! The loudness bound of an Onpu, read from the score itself.
//!
//! Every sounding note adds at most `voice peak × velocity × layer gain ×
//! largest swell × pan` to a channel of the dry mix (the envelope, the window
//! fade, the gain motion and a stolen voice's fade never exceed 1). The bound
//! is the largest sum over the loop of the notes sounding together: each note
//! sounds from its start for its length and its release (a tied note only
//! until its successor, plus the steal fade), mapped onto the circle of the
//! loop, so the tails that cross the seam are counted at the loop's head. At
//! most `slots` notes sound at once, so at each position only the largest
//! `slots` bounds are summed. Procedural layers sound everywhere.
//!
//! The master gain is `DRY_CEILING / bound`, at most `MASTER_GAIN_MAX`: a
//! loud Onpu is turned down and a quiet one up, so the dry mix can reach but
//! never pass half of full scale and the reverb has the rest; a normal Onpu
//! never reaches the soft limiter.

/// The dry mix stays at or below this (−6 dBFS) after the master gain.
pub const DRY_CEILING: f64 = 0.5;
/// The largest master gain (+18 dB). The twelve S3a works need at most 4.34
/// (+12.8 dB); the cap keeps an almost empty Onpu (a tiny bound) from being
/// raised without end.
pub const MASTER_GAIN_MAX: f64 = 8.0;

/// One note's span on the loop and its bound in each channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteSpan {
    pub start: u64,
    pub length: u64,
    pub bound: [f64; 2],
}

/// The largest sum over the loop, per channel, then the larger channel.
#[must_use]
pub fn peak_bound(loop_length: u64, spans: &[NoteSpan], everywhere: [f64; 2], slots: usize) -> f64 {
    if loop_length == 0 {
        return 0.0;
    }
    // Segments inside [0, L): a span longer than the loop covers it whole
    // `length / L` times, then its remainder.
    let mut segments: Vec<(u64, u64, [f64; 2])> = Vec::new();
    for span in spans {
        if span.length == 0 {
            continue;
        }
        for _ in 0..span.length / loop_length {
            segments.push((0, loop_length, span.bound));
        }
        let rest = span.length % loop_length;
        if rest == 0 {
            continue;
        }
        let start = span.start % loop_length;
        let end = start + rest;
        if end <= loop_length {
            segments.push((start, end, span.bound));
        } else {
            segments.push((start, loop_length, span.bound));
            segments.push((0, end - loop_length, span.bound));
        }
    }
    // Sweep: at equal positions, ends before starts (half-open segments).
    let mut points: Vec<(u64, bool, usize)> = Vec::with_capacity(segments.len() * 2);
    for (index, (start, end, _)) in segments.iter().enumerate() {
        points.push((*start, true, index));
        points.push((*end, false, index));
    }
    points.sort_unstable_by_key(|&(position, starts, index)| (position, starts, index));
    let mut active: Vec<usize> = Vec::new();
    let mut best = [everywhere[0], everywhere[1]];
    let mut i = 0;
    let mut scratch: Vec<f64> = Vec::new();
    while i < points.len() {
        let position = points[i].0;
        while i < points.len() && points[i].0 == position {
            let (_, starts, index) = points[i];
            if starts {
                active.push(index);
            } else if let Some(found) = active.iter().position(|&item| item == index) {
                active.swap_remove(found);
            }
            i += 1;
        }
        if position >= loop_length || active.is_empty() {
            continue;
        }
        for channel in 0..2 {
            scratch.clear();
            scratch.extend(active.iter().map(|&index| segments[index].2[channel]));
            if scratch.len() > slots {
                scratch.sort_unstable_by(|a, b| b.total_cmp(a));
                scratch.truncate(slots);
            }
            let sum = everywhere[channel] + scratch.iter().sum::<f64>();
            if sum > best[channel] {
                best[channel] = sum;
            }
        }
    }
    best[0].max(best[1])
}

/// The master gain for a bound.
#[must_use]
pub fn master_gain(bound: f64) -> f64 {
    if bound * MASTER_GAIN_MAX <= DRY_CEILING {
        MASTER_GAIN_MAX
    } else {
        DRY_CEILING / bound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_crossing_the_seam_count_at_the_head() {
        let span = |start, length, bound| NoteSpan {
            start,
            length,
            bound: [bound, bound],
        };
        // Two notes overlapping in [90, 100), one wrapping to [0, 20).
        let spans = [span(50, 50, 0.25), span(90, 30, 0.5), span(10, 5, 0.125)];
        assert_eq!(peak_bound(100, &spans, [0.0, 0.0], 64), 0.75);
        // [10, 15) has the wrapped tail and the third note: 0.625 < 0.75.
        assert_eq!(peak_bound(100, &spans[1..], [0.0, 0.0], 64), 0.625);
        // Only the largest slot counts with one slot.
        assert_eq!(peak_bound(100, &spans, [0.0, 0.0], 1), 0.5);
        // A note longer than the loop covers it twice.
        assert_eq!(peak_bound(100, &[span(0, 150, 0.25)], [0.1, 0.0], 64), 0.6);
        assert_eq!(master_gain(0.25), 2.0);
        assert_eq!(master_gain(2.0), 0.25);
        assert_eq!(master_gain(0.01), MASTER_GAIN_MAX);
        assert_eq!(master_gain(0.0), MASTER_GAIN_MAX);
    }
}
