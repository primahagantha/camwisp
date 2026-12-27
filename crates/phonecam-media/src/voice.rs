//! Packet-local mono processing. No lookahead, additional queue or audio capture.
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSettings {
    pub noise: u8,
    pub room: u8,
    pub bass: i8,
    pub presence: i8,
    pub gain: i8,
    pub robot: bool,
}

impl VoiceSettings {
    pub const PRESETS: [(&'static str, Self); 5] = [
        ("Bypass", Self::dry()),
        (
            "Clean",
            Self {
                noise: 75,
                ..Self::dry()
            },
        ),
        (
            "Studio",
            Self {
                noise: 50,
                room: 25,
                bass: 3,
                presence: 3,
                gain: 3,
                robot: false,
            },
        ),
        (
            "Radio",
            Self {
                noise: 25,
                room: 50,
                bass: -6,
                presence: 6,
                gain: 3,
                robot: false,
            },
        ),
        (
            "Robot",
            Self {
                robot: true,
                ..Self::dry()
            },
        ),
    ];
    const fn dry() -> Self {
        Self {
            noise: 0,
            room: 0,
            bass: 0,
            presence: 0,
            gain: 0,
            robot: false,
        }
    }
}

// Reproduce with scripts/train_voice.py. Features measured at 16 kHz.
const HIDDEN: [[f32; 12]; 8] = [
    [
        -3.148924, -1.072598, 3.182961, 0.209887, -0.319781, 1.282155, 0.181137, 0.389403,
        1.198626, -1.334333, 1.671149, 0.777405,
    ],
    [
        12.335295, 2.622566, 1.313738, -0.027027, 0.329409, 0.336571, 0.135007, -0.978186,
        0.146926, -1.143558, -16.765_59, -0.004166,
    ],
    [
        0.662104, -0.053002, -5.373048, -0.89313, -0.287904, -0.375204, -0.025826, 0.624856,
        2.744956, 1.203687, 0.10139, 2.318175,
    ],
    [
        1.05285, -2.966099, 1.769427, -0.47192, -0.053748, 3.140758, -2.27283, -1.169699, -2.62961,
        -0.853247, -1.068227, -0.031196,
    ],
    [
        4.316568, -1.71507, -1.029483, -0.187806, 3.438295, -2.652792, -0.877799, -3.063537,
        0.567485, -2.522854, -2.095345, -1.537435,
    ],
    [
        4.107783, 0.39394, 1.868974, 1.089995, 1.14217, 1.283181, 1.771587, -0.159553, 1.354252,
        -0.034469, -7.823528, 0.029721,
    ],
    [
        -1.146436, 2.029096, 0.511883, -1.541613, -1.0178, -0.543296, -0.548205, -1.090405,
        7.30519, -1.157845, -0.671477, 1.729414,
    ],
    [
        -1.398284, -0.533423, 1.794793, -1.191594, 0.26201, 0.845707, 0.808005, -0.025406,
        1.941306, -0.180057, 0.441403, 3.03525,
    ],
];
const OUTPUT: [f32; 8] = [
    -0.078825, 0.09977, 0.434876, 1.229293, 1.645473, 0.558438, 1.547091, 1.222018,
];
fn speech(x: &[f32; 160]) -> f32 {
    let energy = x.iter().map(|a| a * a).sum::<f32>();
    if energy < 1e-7 {
        return 0.;
    }
    let z = x.windows(2).filter(|w| (w[0] < 0.) != (w[1] < 0.)).count() as f32;
    let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    let mut logit = 0.464463 - 8.227047 * z / 160. + 2.544048 * peak / (energy / 160.).sqrt() / 5.;
    for (lag, w) in [
        (1, -0.949331),
        (4, 2.024052),
        (8, -0.232976),
        (16, -1.379431),
        (32, -2.417629),
    ] {
        logit += w * x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f32>() / energy;
    }
    let rms = (energy / 160.).sqrt();
    let corr = |lag: usize| x.iter().zip(&x[lag..]).map(|(a, b)| a * b).sum::<f32>() / energy;
    let features = [
        1.,
        z / 160.,
        peak / rms / 5.,
        corr(1),
        corr(4),
        corr(8),
        corr(16),
        corr(32),
        (24..=100)
            .step_by(4)
            .map(corr)
            .fold(f32::NEG_INFINITY, f32::max),
        x.windows(2).map(|a| (a[1] - a[0]).abs()).sum::<f32>() / (160. * rms),
        x.iter().map(|a| a.abs()).sum::<f32>() / (160. * rms),
        x.chunks_exact(40)
            .map(|b| b.iter().map(|a| a * a).sum::<f32>() / energy)
            .fold(0., f32::max),
    ];
    // Combine the original logistic gate and the 8-unit Speech Commands network.
    let neural = HIDDEN
        .iter()
        .zip(OUTPUT)
        .map(|(row, out)| {
            row.iter()
                .zip(features)
                .map(|(a, b)| a * b)
                .sum::<f32>()
                .tanh()
                * out
        })
        .sum::<f32>();
    let score = 0.5 * (logit + neural) - 0.15;
    1. / (1. + (-score).exp())
}

pub struct Voice {
    rate: u32,
    config: VoiceSettings,
    window: [f32; 160],
    count: usize,
    sum: f32,
    low: f32,
    mid: f32,
    phase: f32,
    envelope: f32,
    attenuation: f32,
    target: f32,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            rate: 0,
            config: VoiceSettings::default(),
            window: [0.; 160],
            count: 0,
            sum: 0.,
            low: 0.,
            mid: 0.,
            phase: 0.,
            envelope: 0.,
            attenuation: 1.,
            target: 1.,
        }
    }
}

impl Voice {
    pub fn process(&mut self, pcm: &mut [u8], rate: u32, c: VoiceSettings, gap: bool) {
        if gap || self.rate != rate || self.config != c {
            *self = Self {
                rate,
                config: c,
                ..Self::default()
            };
        }
        if c == VoiceSettings::default() || !matches!(rate, 16000 | 48000) {
            return;
        }
        let step = (rate / 16000) as usize;
        let hz = rate as f32;
        let db = |v: i8| 10f32.powf(v.clamp(-12, 12) as f32 / 20.);
        let (bass, treble, gain) = (db(c.bass) - 1., db(c.presence) - 1., db(c.gain));
        let pole = |f: f32| 1. - (-std::f32::consts::TAU * f / hz).exp();
        let (lp, hp) = (pole(220.), pole(2600.));
        for bytes in pcm.as_chunks_mut::<2>().0 {
            let x = i16::from_le_bytes(*bytes) as f32 / 32768.;
            self.sum += x;
            self.count += 1;
            if self.count.is_multiple_of(step) {
                self.window[self.count / step - 1] = self.sum / step as f32;
                self.sum = 0.;
                if self.count == 160 * step {
                    self.count = 0;
                    let rms = (self.window.iter().map(|a| a * a).sum::<f32>() / 160.).sqrt();
                    self.envelope = (self.envelope * 0.94).max(rms);
                    // Only reduce a decaying tail. This cannot cancel speaker playback.
                    let tail = (1. - 2. * rms / self.envelope.max(1e-6)).max(0.);
                    let silence = if c.noise == 0 {
                        0.
                    } else {
                        1. - speech(&self.window)
                    };
                    self.target = (1. - 0.009 * c.noise.min(100) as f32 * silence)
                        * (1. - 0.008 * c.room.min(100) as f32 * tail);
                }
            }
            self.attenuation += (self.target - self.attenuation)
                * if self.target > self.attenuation {
                    500. / hz
                } else {
                    30. / hz
                };
            self.low += lp * (x - self.low);
            self.mid += hp * (x - self.mid);
            let mut y = (x + bass * self.low + treble * (x - self.mid)) * gain * self.attenuation;
            if c.robot {
                y *= (self.phase * std::f32::consts::TAU).sin();
                self.phase = (self.phase + 65. / hz).fract();
            }
            if y.abs() > 0.85 {
                y = y.signum() * (0.85 + 0.15 * ((y.abs() - 0.85) / 0.15).tanh());
            }
            *bytes = ((y * 32768.) as i16).to_le_bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packet_boundaries_and_discontinuities() {
        for rate in [16000, 48000] {
            for (_, c) in VoiceSettings::PRESETS {
                let raw: Vec<u8> = (0..8192).map(|i| (i * 71) as u8).collect();
                let mut whole = raw.clone();
                let mut split = raw.clone();
                Voice::default().process(&mut whole, rate, c, false);
                let mut v = Voice::default();
                for packet in split.chunks_mut(206) {
                    v.process(packet, rate, c, false);
                }
                assert_eq!(split, whole);
                assert_eq!(raw == whole, c == VoiceSettings::default());
                let mut fresh = raw.clone();
                v.process(&mut fresh, rate, c, true);
                assert_eq!(fresh, whole);
            }
        }
    }
    #[test]
    fn room_tail_fades_after_loud_sound_and_bypass_restores_signal() {
        let mut v = Voice::default();
        let mut pcm: Vec<_> = (0..1600)
            .flat_map(|i| if i < 160 { 12000i16 } else { 300i16 }.to_le_bytes())
            .collect();
        let original = pcm.clone();
        v.process(
            &mut pcm,
            16000,
            VoiceSettings {
                room: 100,
                ..Default::default()
            },
            false,
        );
        assert_eq!(&pcm[..300], &original[..300]);
        assert!(i16::from_le_bytes([pcm[3198], pcm[3199]]) < 150);
        let mut bypass = original.clone();
        v.process(&mut bypass, 16000, VoiceSettings::default(), false);
        assert_eq!(bypass, original);
    }
    #[test]
    fn gate_matches_python_reference_for_periodic_inputs() {
        assert_eq!(speech(&[0.; 160]), 0.);
        for (period, expected) in [(7, 0.331346), (21, 0.773926), (96, 0.90341)] {
            let x = std::array::from_fn(|i| (i % period) as f32 - (period / 2) as f32);
            assert!((speech(&x) - expected).abs() < 0.00001);
        }
    }
    #[test]
    fn noise_strength_reduces_stationary_hiss() {
        let rms = |noise| {
            let mut seed = 7u32;
            let mut data: Vec<_> = (0..8000)
                .flat_map(|_| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    ((seed as i32 >> 19) as i16).to_le_bytes()
                })
                .collect();
            Voice::default().process(
                &mut data,
                16000,
                VoiceSettings {
                    noise,
                    ..Default::default()
                },
                false,
            );
            data[8000..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| i64::from(i16::from_le_bytes(*p)).pow(2))
                .sum::<i64>()
        };
        assert!(rms(100) < rms(50) && rms(50) < rms(0));
    }
}
