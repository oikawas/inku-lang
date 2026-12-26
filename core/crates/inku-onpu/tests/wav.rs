mod common;

use inku_onpu::wav::steady_cycle_wav;
use sha2::{Digest, Sha256};

#[test]
fn steady_wav_has_pcm_and_loop_headers() {
    for (name, expected) in [
        (
            "layers_w01",
            "59a6f1497517dc3d41771bb2c0e0ad6d30478c332f0f40a64454ffafff143a3e",
        ),
        (
            "layers_w02",
            "cdbbcb2e6cd99d689ad96555bca493eec89f50f256b90a6f5e560673e8307af3",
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
