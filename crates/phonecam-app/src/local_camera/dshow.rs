//! Compatibility path for legacy DroidCam Video drivers that reject MF activation.
use super::*;
use phonecam_ui::views::studio::{Driver, Request};
use std::{
    ffi::c_void,
    ptr::NonNull,
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Mode {
    w: i32,
    h: i32,
    interval: i32,
}
impl Mode {
    fn label(&self) -> String {
        format!(
            "{} × {} · {:.2} fps · YUY2",
            self.w,
            self.h,
            10_000_000. / self.interval as f64
        )
    }
}
unsafe extern "C" {
    #[cfg(test)]
    fn cw_video_same_device(left: *const u16, right: *const u16) -> i32;
    fn cw_video_open(
        link: *const u16,
        wanted: *const Mode,
        modes: *mut Mode,
        count: *mut i32,
        actual: *mut Mode,
        handle: *mut *mut c_void,
    ) -> i32;
    fn cw_video_input(handle: *mut c_void) -> *mut c_void;
    fn cw_video_read(handle: *mut c_void, dst: *mut u8, len: usize) -> i32;
    fn cw_video_close(handle: *mut c_void);
}

struct Session {
    properties: controls::Properties,
    handle: NonNull<c_void>,
    modes: Vec<Mode>,
    actual: Mode,
}
impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: Unique graph owner, destroyed on its original MTA after reads return.
        unsafe { cw_video_close(self.handle.as_ptr()) }
    }
}
impl Session {
    fn open(link: &[u16], wanted: Option<&Mode>) -> Result<Self> {
        ensure!(
            link.last() == Some(&0) && !link[..link.len() - 1].contains(&0),
            "Invalid webcam link"
        );
        let mut modes = [Mode::default(); 64];
        let mut actual = Mode::default();
        let mut count = 0;
        let mut handle = std::ptr::null_mut();
        // SAFETY: The NUL-terminated link and optional mode live through this call.
        // Native code writes up to 64 modes, retaining none of these pointers.
        let status = unsafe {
            cw_video_open(
                link.as_ptr(),
                wanted.map_or(std::ptr::null(), std::ptr::from_ref),
                modes.as_mut_ptr(),
                &mut count,
                &mut actual,
                &mut handle,
            )
        };
        windows::core::HRESULT(status)
            .ok()
            .context("Open DirectShow input")?;
        let handle = NonNull::new(handle).context("Missing video graph")?;
        // SAFETY: Every opened graph retains its input. The bridge transfers
        // an owned COM reference to this thread, dropped after probing.
        let input = unsafe { windows::core::IUnknown::from_raw(cw_video_input(handle.as_ptr())) };
        let session = Self {
            properties: controls::Properties::probe(&input),
            handle,
            modes: modes[..count.clamp(0, 64) as usize].to_vec(),
            actual,
        };
        pixels(actual.w as u32, actual.h as u32)?;
        ensure!(
            wanted.is_none_or(|mode| *mode == actual),
            "DirectShow negotiated a different capture mode"
        );
        Ok(session)
    }
    fn report(
        &self,
        mailbox: &Mailbox,
        requested: Option<usize>,
        active: Option<usize>,
        warning: Option<&'static str>,
    ) {
        let state = Driver {
            modes: self.modes.iter().map(Mode::label).collect(),
            requested,
            active,
            actual: format!("DirectShow · {}", self.actual.label()),
            warning,
            properties: self.properties.values(),
        };
        *mailbox.state.lock() = Some(state);
    }
}

// A successful graph negotiation alone cannot confirm a usable camera.
fn first_sample_timeout(interval: i32) -> Duration {
    // Allow two sample periods for slow modes and leave time for rollback
    // before the desktop's three-second stale-frame watchdog.
    Duration::from_millis((interval.max(0) as u64 / 5_000).clamp(1200, 2000))
}

#[test]
fn format_trial_leaves_room_for_recovery() {
    assert_eq!(first_sample_timeout(333_333), Duration::from_millis(1200));
    assert_eq!(first_sample_timeout(10_000_000), Duration::from_secs(2));
}

pub(super) fn capture(
    device: &Device,
    stop: &AtomicBool,
    mailbox: &Mailbox,
    mut publish: impl FnMut(YuvPlanes<'_>, Composition) -> Result<()>,
) -> Result<()> {
    let link = device.link.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut session = Session::open(&link, None)?;
    let mut requested = None;
    let mut active = None;
    let mut saved_manual: Vec<(&'static str, i32)> = Vec::new();
    session.report(mailbox, None, None, None);
    let mut packed = Vec::new();
    let mut nv12 = Vec::new();
    let mut chroma = Vec::new();
    let mut last = Instant::now();
    let mut trial = None;
    while !stop.load(Ordering::Acquire) {
        // Keep the last working format until the candidate delivers pixels.
        let request = if trial.is_none() {
            mailbox.pending.lock().pop_front()
        } else {
            None
        };
        if let Some(request) = request {
            let mut warning = None;
            if let Request::Adjust(index, value) = request {
                warning = session.properties.adjust(index, value);
            }
            if let Request::Format(index) = request {
                if let Some(mode) = session.modes.get(index).copied() {
                    let prev_active = active;
                    requested = Some(index);
                    let previous = session.actual;
                    saved_manual = session.properties.snapshot_manual();
                    drop(session);
                    session = match Session::open(&link, Some(&mode)) {
                        Ok(s) => {
                            s.properties.restore_manual(&saved_manual);
                            trial = Some((previous, prev_active));
                            s
                        }
                        Err(_) => {
                            warning = Some("Format rejected. Restored previous format.");
                            requested = prev_active;
                            let restored = Session::open(&link, Some(&previous))?;
                            restored.properties.restore_manual(&saved_manual);
                            restored
                        }
                    };
                    last = Instant::now();
                }
            }
            if trial.is_none() {
                session.report(mailbox, requested, active, warning);
            }
        }
        let (w, h) = (session.actual.w as u32, session.actual.h as u32);
        let n = pixels(w, h)?;
        packed.resize(n * 2, 0u8);
        // SAFETY: Unique caller, exact buffer size checked again by the native bridge.
        let sample =
            unsafe { cw_video_read(session.handle.as_ptr(), packed.as_mut_ptr(), packed.len()) };
        if stop.load(Ordering::Acquire) {
            break;
        }
        if let Some((previous, prev_active)) = trial {
            if sample == 1 {
                active = requested;
                trial = None;
                session.report(mailbox, requested, active, None);
            } else if sample < 0 || last.elapsed() >= first_sample_timeout(session.actual.interval)
            {
                drop(session);
                session = Session::open(&link, Some(&previous))?;
                session.properties.restore_manual(&saved_manual);
                active = prev_active;
                requested = prev_active;
                trial = None;
                last = Instant::now();
                session.report(
                    mailbox,
                    requested,
                    active,
                    Some("No video in this format. Restored previous format."),
                );
                continue;
            }
        }
        match sample {
            0 => {
                ensure!(
                    last.elapsed() < Duration::from_secs(5),
                    "Camera stopped delivering frames"
                );
                continue;
            }
            1 => last = Instant::now(),
            _ => anyhow::bail!("Camera frame read failed"),
        }
        if stop.load(Ordering::Acquire) {
            break;
        }
        nv12.resize(n + n / 2, 0);
        chroma.resize(n / 2, 0);
        unpack_yuy2(&packed, &mut nv12, w, h)?;
        let view = *mailbox.view.lock();
        let (cw, ch) = crop(&mut nv12, w, h, view);
        let size = (cw * ch) as usize;
        publish(
            planes(&nv12[..size + size / 2], &mut chroma[..size / 2], cw, ch)?,
            view,
        )?;
    }
    Ok(())
}

#[test]
fn device_aliases_require_same_instance_and_pin() {
    let a = r"camera#usb#unit1#{11111111-0000-0000-0000-000000000000}\global";
    let b = r"camera#usb#unit1#{22222222-0000-0000-0000-000000000000}\global";
    let same = |left: &str, right: &str| {
        let l = left.encode_utf16().chain([0]).collect::<Vec<_>>();
        let r = right.encode_utf16().chain([0]).collect::<Vec<_>>();
        // SAFETY: Both buffers are terminated and remain valid throughout the comparison.
        unsafe { cw_video_same_device(l.as_ptr(), r.as_ptr()) != 0 }
    };
    assert!(same(a, a));
    assert!(same(a, &b.to_uppercase()));
    assert!(!same(a, &b.replace("unit1", "unit2")));
    assert!(!same(a, &b.replace("global", "other")));
    assert!(!same(a, &b.replace("2222", "zzzz")));
    assert!(!same(a, "camera#usb#unit1#{"));
}
