//! T-SEAM-1 and T-SEAM-2: the loop's second turn is its third, and it loops
//! back onto itself without a jump.

mod common;

use common::{SEAMS, WORKS, render, synth};

/// The largest difference of two turns, and the seam's jump against the
/// largest step between neighbouring samples inside the turn (per channel).
fn check_turns(name: &str, second: &[f32], third: &[f32]) {
    let difference = second
        .iter()
        .zip(third)
        .fold(0.0_f32, |largest, (a, b)| largest.max((a - b).abs()));
    assert!(difference <= 1e-6, "{name}: turns differ by {difference}");
    let frames = second.len() / 2;
    for channel in 0..2 {
        let at = |frame: usize| second[2 * frame + channel];
        let step = (1..frames).fold(0.0_f32, |largest, frame| {
            largest.max((at(frame) - at(frame - 1)).abs())
        });
        let jump = (at(0) - at(frames - 1)).abs();
        eprintln!(
            "{name}: channel {channel}: turns differ by {difference:e}, seam jump {jump:e}, largest step {step:e}"
        );
        assert!(
            jump < step,
            "{name}: channel {channel} jumps {jump} at the seam, steps at most {step}"
        );
    }
}

/// T-SEAM-1: the 12-second fixtures (notes held over the seam; hits, ticks
/// in a window over the seam and a key change), three turns.
#[test]
fn t_seam_1_the_second_turn_is_the_third_and_loops_onto_itself() {
    for name in SEAMS {
        let mut synth = synth(name);
        let frames = synth.cycle_length() as usize;
        let pcm = render(&mut synth, 3 * frames, 4800);
        check_turns(
            name,
            &pcm[2 * frames..4 * frames],
            &pcm[4 * frames..6 * frames],
        );
    }
}

/// T-SEAM-2 (release, by hand: `cargo test --release -p inku-onpu --test
/// synth_seam -- --ignored`): the twelve works, three turns of about three
/// minutes each.
#[test]
#[ignore = "renders 108 minutes of audio; run with --release"]
fn t_seam_2_the_works_loop_over_three_turns() {
    std::thread::scope(|scope| {
        for name in WORKS {
            scope.spawn(move || {
                let mut synth = synth(name);
                let frames = synth.cycle_length() as usize;
                let pcm = render(&mut synth, 3 * frames, 24_000);
                check_turns(
                    name,
                    &pcm[2 * frames..4 * frames],
                    &pcm[4 * frames..6 * frames],
                );
            });
        }
    });
}
