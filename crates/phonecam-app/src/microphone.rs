//! Session-only Windows communications microphone. Capture starts only on an explicit action.
use crate::{audio_out::WaveOutPlayer, runtime::Runtime};
use phonecam_ui::views::state::MicPhase;
use std::{
    ffi::c_void,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

extern "C" {
    fn cw_mic_open(echo: i32, handle: *mut *mut c_void) -> i32;
    fn cw_mic_read(handle: *mut c_void, dst: *mut u8, capacity: u32, count: *mut u32) -> i32;
    fn cw_mic_close(handle: *mut c_void);
}
struct Capture(*mut c_void);
impl Drop for Capture {
    fn drop(&mut self) {
        // SAFETY: the handle is owned solely by this thread and never leaves the capture loop.
        unsafe { cw_mic_close(self.0) }
    }
}
impl Capture {
    fn open(echo: bool) -> Result<Self, String> {
        let mut ptr = std::ptr::null_mut();
        // SAFETY: the out pointer is writable, and the bridge only transfers ownership on success.
        let hr = unsafe { cw_mic_open(echo.into(), &mut ptr) };
        if hr < 0 || ptr.is_null() {
            return Err(format!("Cannot start the Windows microphone ({hr:#x}). Check microphone access and the default communications devices."));
        }
        Ok(Self(ptr))
    }
    fn read(&mut self, buf: &mut [u8; 8192]) -> Result<usize, String> {
        let mut count = 0;
        // SAFETY: synchronous copy into exclusive bounded storage, with no retained pointers.
        let hr = unsafe { cw_mic_read(self.0, buf.as_mut_ptr(), buf.len() as u32, &mut count) };
        if hr < 0 || count > 8192 || count % 2 != 0 {
            return Err(format!(
                "Microphone disconnected ({hr:#x}). Check Windows Sound settings and start again."
            ));
        }
        Ok(count as usize)
    }
}

impl Runtime {
    pub fn pc_mic(self: &Arc<Self>, start: bool) {
        let echo = {
            let mut s = self.state.lock();
            if !start {
                if matches!(s.mic_phase, MicPhase::Starting | MicPhase::Live) {
                    s.mic_phase = MicPhase::Stopping;
                }
                drop(s);
                self.bump_state_version();
                return;
            }
            if s.mic_phase != MicPhase::Off || s.settings.stream_audio || !s.pc_input {
                return;
            }
            s.mic_phase = MicPhase::Starting;
            s.mic_error = None;
            s.mic_echo
        };
        self.bump_state_version();
        let rt = self.clone();
        if std::thread::Builder::new()
            .name("communications-mic".into())
            .spawn(move || {
                let result = rt.capture_voice(echo);
                rt.finish_mic(result.err());
            })
            .is_err()
        {
            self.finish_mic(Some("Unable to start the microphone worker.".into()));
        }
    }
    fn finish_mic(&self, error: Option<String>) {
        let mut s = self.state.lock();
        if s.mic_phase != MicPhase::Stopping {
            s.mic_error = error;
        }
        s.mic_phase = MicPhase::Off;
        s.pc_level = 0.;
        drop(s);
        self.bump_state_version();
    }
    fn capture_voice(&self, echo: bool) -> Result<(), String> {
        if self.state.lock().mic_phase != MicPhase::Starting {
            return Ok(());
        }
        let mut mic = Capture::open(echo)?;
        self.capture_blocks(|buf| mic.read(buf))
    }

    fn capture_blocks(
        &self,
        mut read: impl FnMut(&mut [u8; 8192]) -> Result<usize, String>,
    ) -> Result<(), String> {
        let mut dsp = phonecam_media::voice::Voice::default();
        let mut buf = [0; 8192];
        let mut player = None;
        let mut route = None;
        let mut report = None::<Instant>;
        let mut last = Instant::now();
        while self.running.load(Ordering::Acquire) {
            if self.state.lock().mic_phase == MicPhase::Stopping {
                break;
            }
            let n = read(&mut buf)?;
            if n == 0 {
                if last.elapsed() > Duration::from_secs(3) {
                    return Err(
                        "No microphone samples. Check Windows Sound settings and retry.".into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            last = Instant::now();
            let (voice, change) = {
                let s = self.state.lock();
                if s.mic_phase == MicPhase::Stopping {
                    break;
                }
                let next = &s.settings.audio_output_device;
                (
                    s.settings.voice,
                    if next != &route {
                        Some(next.clone())
                    } else {
                        None
                    },
                )
            };
            if let Some(next) = change {
                player = None;
                route = next;
                if let Some(device) = &route {
                    player = Some(WaveOutPlayer::open(device, 16000).map_err(|_| {
                        "Audio output unavailable. Choose Meter only or another output."
                    })?);
                }
            }
            let pcm = &mut buf[..n];
            dsp.process(pcm, 16000, voice, false);
            if self.state.lock().mic_phase == MicPhase::Stopping {
                break;
            }
            if let Some(p) = player.as_mut() {
                p.write_pcm(pcm)
                    .map_err(|_| "Audio output stopped. Select another destination and retry.")?;
            }
            if report.is_none_or(|t| t.elapsed() >= Duration::from_millis(40)) {
                let level = rms(pcm);
                let mut s = self.state.lock();
                if s.mic_phase == MicPhase::Stopping {
                    break;
                }
                s.mic_phase = MicPhase::Live;
                s.pc_level = level.max(s.pc_level * 0.8);
                drop(s);
                self.bump_state_version();
                report = Some(Instant::now());
            }
        }
        Ok(())
    }
}
fn rms(pcm: &[u8]) -> f32 {
    let frames = pcm.as_chunks::<2>().0;
    (frames
        .iter()
        .map(|b| (i16::from_le_bytes(*b) as f32 / 32768.).powi(2))
        .sum::<f32>()
        / frames.len().max(1) as f32)
        .sqrt()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pc_mic_synthetic_blocks_reach_the_processed_meter_and_stop() {
        let rt = Runtime::new(&Default::default());
        rt.select_pc_input(true);
        {
            let mut s = rt.state.lock();
            assert_eq!(s.mic_phase, MicPhase::Off);
            s.mic_phase = MicPhase::Starting;
            s.settings.voice.gain = -6;
        }
        let mut count = 0;
        rt.capture_blocks(|buf| {
            count += 1;
            if count == 2 {
                let level = rt.state.lock().pc_level;
                assert!((level - 0.2506).abs() < 0.001);
                rt.pc_mic(false);
            }
            for x in buf.as_chunks_mut::<2>().0 {
                *x = 16384i16.to_le_bytes();
            }
            Ok(buf.len())
        })
        .unwrap();
        assert_eq!(count, 2);
        rt.finish_mic(None);
        assert_eq!(rt.state.lock().pc_level, 0.);
    }
    #[test]
    fn pc_mic_refuses_overlap_and_reports_input_failure() {
        let rt = Runtime::new(&Default::default());
        rt.select_pc_input(true);
        rt.set_audio_stream(true);
        assert!(!rt.state.lock().settings.stream_audio);
        rt.state.lock().mic_phase = MicPhase::Starting;
        rt.select_pc_input(false);
        assert!(rt.state.lock().pc_input);
        let err = rt.capture_blocks(|_| Err("No samples".into())).unwrap_err();
        rt.finish_mic(Some(err));
        assert_eq!(rt.state.lock().mic_error.as_deref(), Some("No samples"));
        rt.select_pc_input(false);
        assert!(!rt.state.lock().pc_input);
    }
    #[test]
    fn pc_mic_meter_handles_silence_extremes_and_tail() {
        assert_eq!(rms(&[]), 0.);
        assert_eq!(rms(&[0; 1024]), 0.);
        assert_eq!(rms(&[0, 128, 0, 128, 1]), 1.);
        assert_eq!(rms(&[0, 64]), 0.5);
    }
    #[test]
    fn pc_mic_stopped_worker_cannot_restore_live_state() {
        let rt = Runtime::new(&Default::default());
        rt.state.lock().mic_phase = MicPhase::Starting;
        rt.pc_mic(false);
        assert_eq!(rt.state.lock().mic_phase, MicPhase::Stopping);
        rt.finish_mic(Some("late error".into()));
        let s = rt.state.lock();
        assert_eq!(s.mic_phase, MicPhase::Off);
        assert!(s.mic_error.is_none());
    }
}
