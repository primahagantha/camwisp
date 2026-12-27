//! Offline benchmark for a 180-frame 1080p60 Annex-B fixture with AUDs.
//! Optional trailing arguments are 16 kHz mono s16le files. See docs/performance-1.8.md.
use phonecam_media::{
    voice::{Voice, VoiceSettings},
    DecodeError, H264Decoder,
};
use std::{fs, time::Instant};
fn rms(x: &[u8]) -> f64 {
    (x.as_chunks::<2>()
        .0
        .iter()
        .map(|s| f64::from(i16::from_le_bytes(*s)).powi(2))
        .sum::<f64>()
        / (x.len() / 2) as f64)
        .sqrt()
}
fn main() {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().expect("expected the Annex-B fixture path");
    for (number, name) in args.enumerate() {
        let data = fs::read(name).unwrap();
        assert!(data.len().is_multiple_of(2) && rms(&data) > 0.);
        for noise in [0, 25, 50, 75, 100] {
            let mut a = data.clone();
            let mut dsp = Voice::default();
            for p in a.chunks_mut(2048) {
                dsp.process(
                    p,
                    16000,
                    VoiceSettings {
                        noise,
                        ..Default::default()
                    },
                    false,
                )
            }
            println!(
                "clip {number} {noise}% RMS {:.2} dB",
                20. * (rms(&a) / rms(&data)).log10()
            );
        }
    }
    let data = fs::read(path).unwrap();
    let mut starts: Vec<_> = data
        .windows(5)
        .enumerate()
        .filter_map(|(i, b)| if b == [0, 0, 0, 1, 9] { Some(i) } else { None })
        .collect();
    assert_eq!(starts.len(), 180, "expected 180 access unit delimiters");
    starts.push(data.len());
    for gpu in [false, true, false, true, false, true] {
        let mut decoder = H264Decoder::new().unwrap();
        decoder.prefer_hardware(gpu);
        let mut times = Vec::with_capacity(180);
        let mut sample_sum = 0u64;
        let mut last = 0;
        for (i, off) in starts.windows(2).enumerate() {
            let t = Instant::now();
            let result = decoder.decode_and_process(
                &data[off[0]..off[1]],
                (i as u64 + 1) * 16667,
                |p, ts| {
                    assert_eq!((p.width, p.height), (1920, 1080));
                    assert!(ts > last);
                    last = ts;
                    sample_sum += (0..1920 * 1080)
                        .step_by(1024)
                        .map(|k| p.y[k / 1920 * p.y_stride + k % 1920] as u64)
                        .sum::<u64>();
                },
            );
            match result {
                Ok(()) => times.push(t.elapsed().as_micros()),
                Err(DecodeError::NoPicture) => (),
                Err(e) => panic!("decode failed on frame {i} {e:?}"),
            }
        }
        assert_eq!(
            times.len(),
            180,
            "fixture expects immediate output without B frames"
        );
        let first = times[0];
        let n = times.len();
        let times = &mut times[5..];
        times.sort_unstable();
        println!(
            "{:?} frames {n} first {first}us median {}us p95 {}us sampled_y {sample_sum}",
            decoder.backend(),
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
    }
}
