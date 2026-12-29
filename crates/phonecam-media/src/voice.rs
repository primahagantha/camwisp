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
const HIDDEN: [[f32; 12]; 24] = [
    [
        -2.059619, 1.275211, 0.588891, -1.87695, -0.356852, -1.897057, 2.249952, -0.27193,
        4.523482, -1.033516, 1.137329, 1.328358,
    ],
    [
        -7.414268, 3.215677, 1.973452, -2.368374, 0.932336, 1.707572, 2.68208, 1.519727, 0.295102,
        2.413409, 4.722156, 0.600001,
    ],
    [
        2.842861, -0.324596, 1.933862, 0.117947, 0.369237, 3.222633, -1.689676, -0.065011,
        -0.025327, -0.380427, -4.784361, -2.428008,
    ],
    [
        2.220834, -0.314667, 2.412814, -0.333928, 0.729743, -0.281123, -1.023549, 1.911615,
        2.637756, -0.14181, -5.271398, -1.457379,
    ],
    [
        -8.155037, 0.378733, -3.813677, -1.480854, 2.106821, 2.095031, -2.854532, -0.193416,
        -1.00547, 1.820073, 10.700142, 0.27574,
    ],
    [
        -0.929586, 2.518493, 2.583101, -0.506059, 0.745181, 0.986563, 1.460844, -0.037268,
        4.683792, -1.28204, -2.295112, 2.652892,
    ],
    [
        -6.232798, -1.255165, 0.398912, -0.026963, 1.274103, -0.312028, 1.540709, -1.851463,
        -0.611432, -0.034832, 8.969418, -3.067054,
    ],
    [
        9.027113, -1.620693, 1.723157, 0.248022, 0.801088, 0.027381, -1.919804, 2.070107, 1.44705,
        0.764236, -10.05099, -5.939481,
    ],
    [
        -1.858617, -0.775848, 1.990767, 0.629682, 1.457458, 0.807818, -0.647813, 0.816058,
        -0.862667, 0.399142, 0.766052, -2.586158,
    ],
    [
        -2.64287, 0.470481, -2.70882, -1.486618, 0.039002, -1.901217, 0.205759, -0.881092,
        0.994627, 0.325695, 6.118912, 0.986683,
    ],
    [
        1.24283, -1.805404, 0.286745, -0.143533, 2.65257, -0.114568, -0.810002, -3.640814,
        0.818622, -0.94995, -1.553934, 0.100165,
    ],
    [
        -4.818646, -0.770884, -4.841219, 0.242314, -0.071327, -0.914359, -0.509764, 0.158953,
        -2.223916, 0.769885, 11.939343, -5.509417,
    ],
    [
        -5.619017, 2.862853, -2.926614, -1.301205, -0.58683, -0.578336, -0.679221, -0.064256,
        0.28083, 0.396308, 7.660291, 3.698949,
    ],
    [
        1.280364, 2.083801, -1.617754, -0.79565, 1.246938, 1.352877, 2.164108, 0.637275, -0.97423,
        0.751744, -2.443714, 1.081672,
    ],
    [
        9.233785, -1.324452, -2.221604, -1.545767, -0.422528, 0.312515, -0.035005, 0.46616,
        0.058773, -0.520006, -6.6655, -1.077503,
    ],
    [
        2.268362, -0.306898, -2.080117, 0.338078, 0.129534, 0.99758, -0.651198, -0.263639,
        0.116653, 0.059741, -2.442088, 0.708472,
    ],
    [
        -6.176076, 2.349228, 2.75755, 0.43731, -0.187069, 0.950939, 0.606936, 0.424842, -0.431252,
        -0.570849, 5.142232, -0.316968,
    ],
    [
        0.822887, 0.230104, 0.064054, -0.653998, -0.140559, 0.149108, 0.340829, -0.275302, 1.1249,
        -0.258312, -1.001155, 1.789166,
    ],
    [
        -0.560864, 0.258202, 5.487319, 0.503737, -0.422301, -1.117786, 0.844183, -0.715346,
        1.846611, 0.191087, -5.18324, 1.377531,
    ],
    [
        0.098345, 1.890956, -4.24253, 0.649309, 0.45664, -0.049038, -0.792634, -0.633586, 1.978998,
        0.715112, -0.515468, 1.621077,
    ],
    [
        7.053502, -1.868403, -2.226677, 0.384428, 1.013629, 0.060673, -1.801058, 0.068758,
        -2.108332, -0.320178, -6.812083, 1.078749,
    ],
    [
        4.536159, 1.160999, 2.028041, -0.702676, 1.058099, -1.103549, -1.093285, 1.11387, 0.597192,
        0.518829, -8.920252, 2.023075,
    ],
    [
        -1.612266, -1.215394, 5.733879, -0.002105, 0.466042, 0.677711, -0.203657, 0.739743,
        -1.900013, -0.597719, -1.574999, 0.744544,
    ],
    [
        3.647013, -0.131302, 3.682291, 1.058553, 1.468001, 0.165898, -0.490595, 2.109302,
        -2.232576, 1.256557, -7.55088, -1.999747,
    ],
];
const OUTPUT: [f32; 24] = [
    1.461498, -1.634813, 0.898528, -0.03386, 1.378589, 1.273783, -0.14323, -0.255394, 0.148713,
    -0.330081, 0.943211, 0.005734, -0.205265, -0.437519, 0.783228, -0.012884, -0.165154, 1.008921,
    0.184762, 0.00334, -0.264516, 0.54375, 0.141933, -0.472776,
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
    // Combine the original logistic gate and the 24-unit Speech Commands network.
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
    let score = 0.65 * logit + 0.35 * neural - 0.10;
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
    fn changing_presets_matches_a_fresh_processor_at_both_sample_rates() {
        let mut processor = Voice::default();
        for rate in [16000, 48000] {
            let input: Vec<_> = (0..rate / 4)
                .flat_map(|i| {
                    let signal = if i < rate / 8 { 9000.0 } else { 100.0 };
                    ((signal * (i as f32 * 0.08).sin()) as i16).to_le_bytes()
                })
                .collect();
            for (name, config) in VoiceSettings::PRESETS.into_iter().cycle().take(15) {
                let mut expected = input.clone();
                Voice::default().process(&mut expected, rate, config, true);
                let mut actual = input.clone();
                for packet in actual.chunks_mut(640) {
                    processor.process(packet, rate, config, false);
                }
                assert!(actual == expected, "stale state after switching to {name}");
                assert_eq!(actual == input, name == "Bypass", "{name} at {rate}");
            }
        }
    }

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
        for (period, expected) in [(7, 0.726874), (21, 0.78002), (96, 0.909108)] {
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
