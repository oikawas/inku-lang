//! T-DET-4: the samples do not depend on how many frames `render` is asked
//! for at a time.

mod common;

use common::{SEAMS, render, synth};

#[test]
fn t_det_4_call_lengths_give_the_same_bytes() {
    for name in SEAMS {
        let frames = 10 * 48_000;
        let reference = render(&mut synth(name), frames, 4800);
        for chunk in [1, 128, 333, 24_000] {
            let pcm = render(&mut synth(name), frames, chunk);
            assert!(
                pcm.iter()
                    .zip(&reference)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{name}: {chunk} frames at a time"
            );
        }
    }
}
