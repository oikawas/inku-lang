mod common;

use inku_onpu::wav::steady_cycle_wav;
use sha2::{Digest, Sha256};

#[test]
fn steady_wav_has_pcm_and_loop_headers() {
    for (name, expected) in [
        (
            "w01",
            "6a8c752d969a707e097b44cd7d4593dc1ce7d2e4f6633080e8f7d45d2eb4d7d8",
        ),
        (
            "w02",
            "067f7f77bb8f8f880ff4268e9dc8d130be09a1113fc62d5c8ae84e2794a51f8b",
        ),
    ] {
        let onpu = common::onpu(name);
        let wav = steady_cycle_wav(&onpu).unwrap();
        let frames = onpu.cycle.length_samples as usize;
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(
            u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize,
            wav.len() - 8
        );
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(&wav[36..40], b"smpl");
        assert_eq!(
            u32::from_le_bytes(wav[92..96].try_into().unwrap()) as usize,
            frames - 1
        );
        assert_eq!(&wav[104..108], b"data");
        assert_eq!(
            u32::from_le_bytes(wav[108..112].try_into().unwrap()) as usize,
            frames * 6
        );
        let hash: String = Sha256::digest(&wav)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(hash, expected);
        eprintln!("{name} {hash}");
        for channel in 0..2 {
            let sample = |frame: usize| {
                let offset = 112 + frame * 6 + channel * 3;
                let b = &wav[offset..offset + 3];
                (i32::from_le_bytes([b[0], b[1], b[2], if b[2] & 128 != 0 { 255 } else { 0 }]))
                    as i64
            };
            let jump = (sample(0) - sample(frames - 1)).abs();
            let step = (1..frames)
                .map(|i| (sample(i) - sample(i - 1)).abs())
                .max()
                .unwrap();
            assert!(jump <= step + 1, "{name}: seam {jump}, maximum step {step}");
        }
    }
}
