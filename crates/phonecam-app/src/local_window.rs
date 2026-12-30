//! Windows source switching. Only a deliberate Start opens a capture device.
use gpui::{AsyncApp, WindowHandle};
use phonecam_app::{
    local_camera::{self, Device},
    runtime::{PublishScratch, Runtime},
};
use phonecam_ui::views::{
    studio::{Composition, Inputs},
    AppView, SideEffect,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

fn stalled(elapsed: Duration, got_frame: bool) -> bool {
    elapsed >= Duration::from_secs(if got_frame { 3 } else { 15 })
}

#[test]
fn local_camera_watchdog_allows_startup_then_stops_stale_video() {
    assert!(!stalled(Duration::from_secs(14), false));
    assert!(stalled(Duration::from_secs(15), false));
    assert!(!stalled(Duration::from_millis(2999), true));
    assert!(stalled(Duration::from_secs(3), true));
}

use local_camera::FrameReady;

/// Count capture callbacks and GPUI submissions independently. These are not
/// sensor FPS, unique images or compositor presentation events.
struct Cadence {
    since: Instant,
    initial: u64,
    submitted: u64,
}

impl Cadence {
    fn new(now: Instant, initial: u64) -> Self {
        Self {
            since: now,
            initial,
            submitted: 0,
        }
    }
    fn sample(&mut self, now: Instant, received: u64, delivered: bool) -> Option<(f32, f32)> {
        self.submitted += u64::from(delivered);
        let elapsed = now.saturating_duration_since(self.since);
        if elapsed < Duration::from_secs(2) {
            return None;
        }
        let seconds = elapsed.as_secs_f32();
        let rates = (
            received.saturating_sub(self.initial) as f32 / seconds,
            self.submitted as f32 / seconds,
        );
        *self = Self::new(now, received);
        Some(rates)
    }
}

#[test]
fn webcam_cadence_counts_submissions_without_repeating_stalled_frames() {
    let start = Instant::now();
    let mut rate = Cadence::new(start, 7);
    for n in 1..=59 {
        assert!(rate
            .sample(start + Duration::from_millis(n * 33), 7 + n, n % 2 == 0)
            .is_none());
    }
    assert_eq!(
        rate.sample(start + Duration::from_secs(2), 67, true),
        Some((30., 15.))
    );
    assert_eq!(
        rate.sample(start + Duration::from_secs(4), 67, false),
        Some((0., 0.))
    );
}

fn webcam_alert(rt: &Runtime, message: &str, warning: bool) {
    rt.state.lock().set_toast(message, 4000);
    rt.bump_state_version();
    if let Some(tray) = rt.tray.lock().as_ref() {
        tray.notify_status(message, warning);
    }
}

fn camera_end_status(user_stop: bool, first_frame: bool) -> (&'static str, bool) {
    match (user_stop, first_frame) {
        (true, _) => ("Webcam stopped", false),
        (false, true) => ("Webcam disconnected. Check the source and try again.", true),
        (false, false) => (
            "Webcam unavailable. Check the source and permissions.",
            true,
        ),
    }
}

#[test]
fn webcam_stop_is_not_a_capture_failure() {
    for started in [false, true] {
        assert!(!camera_end_status(true, started).1);
    }
    assert!(camera_end_status(false, true).1);
    assert!(camera_end_status(false, false).1);
    assert_ne!(
        camera_end_status(false, true),
        camera_end_status(false, false)
    );
}

struct Session {
    first_frame: bool,
    user_stop: bool,
    cadence: Cadence,
    received: Arc<std::sync::atomic::AtomicU64>,
    ready: Arc<FrameReady>,
    device: Device,
    name: String,
    mailbox: Arc<local_camera::Mailbox>,
    last_frame: Instant,
    runtime: Arc<Runtime>,
    stop: Arc<AtomicBool>,
    published: Arc<AtomicBool>,
    output_since: Option<Instant>,
    last_vcam_error: Option<String>,
    last_local_toast: Option<String>,
    worker: thread::JoinHandle<anyhow::Result<()>>,
}

impl Session {
    fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.runtime.vcam_enabled.store(false, Ordering::Release);
        self.runtime
            .publish_disconnected_slate("Local camera stopped");
    }
}

pub struct Controller {
    devices: Vec<Device>,
    scan: Option<thread::JoinHandle<anyhow::Result<Vec<Device>>>>,
    session: Option<Session>,
    android_started: bool,
    local: bool,
    generation: u64,
}
impl Drop for Controller {
    fn drop(&mut self) {
        if let Some(s) = &self.session {
            s.stop();
        }
    }
}
impl Controller {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            scan: Some(thread::spawn(local_camera::list)),
            session: None,
            android_started: false,
            local: true,
            generation: 0,
        }
    }
    fn start(
        &mut self,
        device: Device,
        mut settings: phonecam_ui::views::Settings,
        rehearsal: bool,
    ) {
        settings.preview_enabled = true;

        settings.vcam_enabled = false;
        settings.person_focus = false;
        let runtime = Runtime::new(&settings);
        runtime.set_gesture_rehearsal(rehearsal);
        let stop = Arc::new(AtomicBool::new(false));
        let published = Arc::new(AtomicBool::new(false));
        let name = device.name.clone();
        let mailbox = Arc::new(local_camera::Mailbox::default());
        *mailbox.view.lock() = device.load_view();
        let ready = Arc::new(FrameReady::default());
        let received = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let worker = {
            let received = received.clone();
            let ready = ready.clone();
            let device = device.clone();
            let mailbox = mailbox.clone();
            let runtime = runtime.clone();
            let stop = stop.clone();
            let published = published.clone();
            thread::spawn(move || {
                let mut scratch = PublishScratch::default();
                let result = local_camera::capture(&device, &stop, &mailbox, |planes, view| {
                    received.fetch_add(1, Ordering::Relaxed);
                    runtime.orient_webcam(view.preview, view.output, view.rotation);
                    if !stop.load(Ordering::Acquire) {
                        published.store(
                            runtime.publish_local(planes, &mut scratch),
                            Ordering::Release,
                        );
                        if runtime.frames.lock().is_some() {
                            ready.signal();
                        }
                    }
                    Ok(())
                });
                runtime.publish_disconnected_slate("Local camera ended");
                result
            })
        };
        self.session = Some(Session {
            first_frame: false,
            user_stop: false,
            cadence: Cadence::new(Instant::now(), 0),
            received,
            ready,
            device,
            mailbox,
            name,
            last_frame: Instant::now(),
            runtime,
            stop,
            published,
            output_since: None,
            last_vcam_error: None,
            last_local_toast: None,
            worker,
        });
    }

    pub fn handle(
        &mut self,
        e: &SideEffect,
        rt: &Arc<Runtime>,
        window: &WindowHandle<AppView>,
        cx: &mut AsyncApp,
    ) -> bool {
        match e {
            SideEffect::UseAndroid if self.local && self.session.is_none() => {
                rt.pc_mic(false);
                if !self.android_started && !super::start_android(rt) {
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(input) = &mut app.inputs {
                            input.message = Some(
                                "Phone port unavailable. Close any other copy of CamWisp and try again."
                                    .into(),
                            );
                            cx.notify();
                        }
                    });
                    return true;
                }
                self.local = false;
                self.devices.clear();
                let _ = rt.input_slots.compare_exchange(
                    usize::MAX,
                    0,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                let _ = window.update(cx, |app, _, cx| {
                    app.inputs = None;
                    app.sidebar_hidden = false;
                    app.set_tab(phonecam_ui::views::Tab::Setup);
                    cx.notify();
                });
                if self.android_started {
                    if rt.state.lock().settings.auto_connect_usb {
                        rt.refresh_usb();
                    }
                    rt.broadcast_state();
                }
                self.android_started = true;
            }
            SideEffect::ChooseInput if !self.local => {
                if rt
                    .input_slots
                    .compare_exchange(0, usize::MAX, Ordering::AcqRel, Ordering::Acquire)
                    .is_err()
                {
                    rt.state
                        .lock()
                        .set_toast("Disconnect your phone before switching cameras.", 3500);
                    rt.bump_state_version();
                    return true;
                }
                rt.pc_mic(false);
                self.local = true;
                rt.disarm_pairing();
                rt.stop_track_devices();
                rt.publish_disconnected_slate("Switching input");
                *rt.writer.lock() = None;
                if self.scan.is_none() {
                    self.scan = Some(thread::spawn(local_camera::list));
                }
                let _ = window.update(cx, |app, w, cx| {
                    app.clear_preview_in(Some(w));
                    app.inputs = Some(Inputs {
                        scanning: true,
                        ..Default::default()
                    });
                    cx.notify();
                });
            }
            SideEffect::RefreshInputs
                if self.local && self.scan.is_none() && self.session.is_none() =>
            {
                self.devices.clear();
                self.scan = Some(thread::spawn(local_camera::list));
                let _ = window.update(cx, |app, _, cx| {
                    if let Some(i) = &mut app.inputs {
                        i.names.clear();
                        i.scanning = true;
                        i.message = None;
                        cx.notify();
                    }
                });
            }
            SideEffect::StartLocal(index, g)
                if self.local
                    && *g == self.generation
                    && self.scan.is_none()
                    && self.session.is_none() =>
            {
                if let Some(device) = self.devices.get(*index).cloned() {
                    let settings = rt.state.lock().settings.clone();
                    let rehearsal = rt.state.lock().gesture_rehearsal;
                    self.start(device, settings, rehearsal);
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(i) = &mut app.inputs {
                            i.transform = self
                                .session
                                .as_ref()
                                .map(|s| *s.mailbox.view.lock())
                                .unwrap_or_default();
                            i.preview_only = true;
                            i.selected = self.session.as_ref().map(|s| s.name.clone());
                            i.message = None;
                            app.sidebar_hidden = false;
                            cx.notify();
                        }
                    });
                }
            }
            SideEffect::Webcam(request) => {
                if let Some(s) = &self.session {
                    s.mailbox.request(*request);
                }
            }
            SideEffect::SaveWebcam => {
                if let Some(s) = &self.session {
                    let view = *s.mailbox.view.lock();
                    let message = if s.device.save_view(view).is_ok() {
                        "Camera view saved"
                    } else {
                        "Could not save camera view"
                    };
                    rt.state.lock().set_toast(message, 2500);
                    rt.bump_state_version();
                }
            }
            SideEffect::LocalTransform(_) | SideEffect::ResetWebcam => {
                if let Some(s) = &self.session {
                    let next = match e {
                        SideEffect::LocalTransform(t) if t.valid() => *t,
                        SideEffect::ResetWebcam => {
                            s.runtime.reset_auto_framing();
                            Composition::default()
                        }
                        _ => return true,
                    };
                    let previous = std::mem::replace(&mut *s.mailbox.view.lock(), next);
                    let feedback = if matches!(e, SideEffect::ResetWebcam) {
                        Some("Framing reset to the original view")
                    } else if previous.output != next.output
                        && !s.runtime.vcam_enabled.load(Ordering::Acquire)
                    {
                        Some(if next.output {
                            "Output mirror on. Preview unchanged."
                        } else {
                            "Output mirror off. Preview unchanged."
                        })
                    } else {
                        None
                    };
                    if let Some(text) = feedback {
                        rt.state.lock().set_toast(text, 2200);
                        rt.bump_state_version();
                    }
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(i) = &mut app.inputs {
                            if i.apply_view(next) {
                                cx.notify();
                            }
                        }
                    });
                }
            }
            SideEffect::SetFramingPreset(preset) if self.local => {
                if let Some(s) = &self.session {
                    s.runtime.local_preset(*preset);
                }
                return false;
            }
            SideEffect::LocalOutput(enabled) => {
                if let Some(s) = self
                    .session
                    .as_mut()
                    .filter(|s| !s.stop.load(Ordering::Acquire))
                {
                    let prev_err = s.last_vcam_error.take();
                    s.runtime.reset_vcam_retry();
                    s.output_since = (*enabled).then(Instant::now);
                    s.runtime.vcam_enabled.store(*enabled, Ordering::Release);
                    if !enabled {
                        s.runtime.publish_disconnected_slate("Local output paused");
                        s.published.store(false, Ordering::Release);
                    }
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(i) = &mut app.inputs {
                            i.preview_only = !*enabled;
                            i.published = false;
                            if prev_err.is_some() && i.message == prev_err {
                                i.message = None;
                            }
                            cx.notify();
                        }
                    });
                }
            }
            SideEffect::StopLocal => {
                if let Some(s) = &mut self.session {
                    s.user_stop = true;
                    s.stop();
                }
            }
            SideEffect::ResetAutoFraming if self.local => {
                if let Some(s) = &self.session {
                    s.runtime.reset_auto_framing();
                    rt.state.lock().set_toast("Tracking recentered", 2200);
                    rt.bump_state_version();
                }
            }
            SideEffect::StartGestureCalibration(g) if self.local => {
                if let Some(s) = &self.session {
                    s.runtime.start_gesture_calibration(*g);
                }
            }
            SideEffect::CancelGesturePractice if self.local => {
                if let Some(s) = &self.session {
                    s.runtime.cancel_gesture_practice();
                }
            }
            SideEffect::ClearGestureCalibration(g) if self.local => {
                if let Some(s) = &self.session {
                    s.runtime.clear_gesture_calibration(*g);
                }
            }
            SideEffect::RestartVcam if self.local => {
                if let Some(s) = self.session.as_mut() {
                    let prev_err = s.last_vcam_error.take();
                    s.runtime.reset_vcam_retry();
                    s.output_since = s
                        .runtime
                        .vcam_enabled
                        .load(Ordering::Acquire)
                        .then(Instant::now);
                    if prev_err.is_some() {
                        let _ = window.update(cx, |app, _, cx| {
                            if let Some(i) = &mut app.inputs {
                                if i.message == prev_err {
                                    i.message = None;
                                    cx.notify();
                                }
                            }
                        });
                    }
                }
                return false;
            }
            SideEffect::SetTab(_)
            | SideEffect::RestartVcam
            | SideEffect::SelectPcInput(_)
            | SideEffect::RefreshMicInputs
            | SideEffect::SelectMicDevice(_)
            | SideEffect::SetMicEcho(_)
            | SideEffect::StartPcMic(_)
            | SideEffect::SetVoice(_)
            | SideEffect::SetAudioOutputDevice(_) => return false,
            SideEffect::SetPreviewEcoMode(_)
            | SideEffect::SetLutFilter(_)
            | SideEffect::SetLutStrength(_)
            | SideEffect::SetVignette(_)
            | SideEffect::LoadCustomLut
            | SideEffect::ClearCustomLut
            | SideEffect::LoadBackgroundImage
            | SideEffect::ClearBackgroundImage
            | SideEffect::SetSegFailurePolicy(_)
            | SideEffect::SetShowThirdsGrid(_)
            | SideEffect::SetShowZebraClipping(_)
            | SideEffect::SetGroupFraming(_)
            | SideEffect::SetVisionComputeMode(_)
            | SideEffect::SetVisionMaxFps(_)
            | SideEffect::SetGestureRehearsal(_)
            | SideEffect::SetHandGestures(_)
            | SideEffect::SetGestureMode(_)
            | SideEffect::SetAutoFraming(_)
            | SideEffect::SetArOverlayMode(_)
            | SideEffect::SetArOpacity(_)
            | SideEffect::SetPortraitBlur(..)
            | SideEffect::SetBackgroundMode(_)
            | SideEffect::ToggleAbout
            | SideEffect::CheckForUpdates
            | SideEffect::InstallUpdate
            | SideEffect::SetAutoUpdateCheck(_)
            | SideEffect::OpenExternalUrl(_)
            | SideEffect::OpenUpdateUrl(_)
            | SideEffect::ToggleAppearance
            | SideEffect::ToggleFocusPreview
            | SideEffect::ToggleSidebar
            | SideEffect::SaveAppearance(..) => return false,
            _ => return self.local,
        }
        true
    }
    pub fn sync_effects(&self, rt: &Runtime) {
        if let Some(s) = &self.session {
            let rehearsal = rt.state.lock().gesture_rehearsal;
            s.runtime.set_gesture_rehearsal(rehearsal);
            s.runtime.sync_local_effects(rt);
        }
    }
    pub async fn wait_or_frame(&self, tick: impl std::future::Future) {
        FrameReady::wait_or_tick(self.session.as_ref().map(|s| s.ready.as_ref()), tick).await
    }
    pub fn tick(&mut self, window: &WindowHandle<AppView>, cx: &mut AsyncApp, rt: &Runtime) {
        if self.scan.as_ref().is_some_and(|t| t.is_finished()) {
            if let Some(t) = self.scan.take() {
                let result = t.join().ok().and_then(Result::ok);
                if self.local {
                    self.generation = self.generation.wrapping_add(1);
                    let failed = result.is_none();
                    self.devices = result.unwrap_or_default();
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(i) = &mut app.inputs {
                            i.generation = self.generation;
                            i.scanning = false;
                            i.names = self
                                .devices
                                .iter()
                                .enumerate()
                                .map(|(index, d)| {
                                    if self
                                        .devices
                                        .iter()
                                        .filter(|other| other.name == d.name)
                                        .count()
                                        > 1
                                    {
                                        format!("{} ({})", d.name, index + 1)
                                    } else {
                                        d.name.clone()
                                    }
                                })
                                .collect();
                            if failed && i.message.is_none() {
                                i.message =
                                    Some("Check camera permissions in Windows Settings.".into());
                            }
                            cx.notify();
                        }
                    });
                }
            }
        }
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.worker.is_finished())
        {
            if let Some(s) = self.session.take() {
                s.stop();
                let (message, warning) = camera_end_status(s.user_stop, s.first_frame);
                webcam_alert(rt, message, warning);
                let failure = match s.worker.join() {
                    _ if s.user_stop => None,
                    Ok(Ok(())) => Some(message),
                    Ok(Err(e)) if e.downcast_ref::<windows::core::Error>().is_some_and(|e| e.code() == windows::Win32::Foundation::E_ACCESSDENIED) => {
                        Some("Windows denied camera access (0x80070005). Check Camera privacy for desktop apps and close other apps using this source, then try again.")
                    }
                    _ => Some("Camera stopped. Check the connection and refresh the camera list."),
                };
                let _ = window.update(cx, |app, w, cx| {
                    app.clear_preview_in(Some(w));
                    if let Some(i) = &mut app.inputs {
                        i.transform = Default::default();
                        i.previous_transform = None;
                        i.driver = Default::default();
                        i.expanded = false;
                        i.feedback = None;
                        i.selected = None;
                        i.preview_only = false;
                        i.stopping = false;
                        i.cadence = None;
                        i.published = false;
                        if let Some(message) = failure {
                            i.message = Some(message.into());
                        } else if s.last_vcam_error.is_some() && i.message == s.last_vcam_error {
                            i.message = None;
                        }
                        if let Some(root) = &app.focus_handle {
                            w.focus(root, cx);
                        }
                        cx.notify();
                    }
                });
            }
        }
        if let Some(s) = &mut self.session {
            if let Some(driver) = s.mailbox.take() {
                let _ = window.update(cx, |app, _, cx| {
                    if let Some(i) = &mut app.inputs {
                        if i.driver.actual != driver.actual {
                            s.cadence =
                                Cadence::new(Instant::now(), s.received.load(Ordering::Relaxed));
                            i.cadence = None;
                        }
                        i.driver = driver;
                        cx.notify();
                    }
                });
            }
            let frame = s.runtime.frames.lock().take().and_then(|frame| {
                let requested = *s.mailbox.view.lock();
                if frame.rotation == requested.rotation && frame.mirror == requested.preview {
                    Some(frame)
                } else {
                    s.runtime.return_buffer(frame.bgra);
                    None
                }
            });
            let frame = frame.filter(|_| !s.stop.load(Ordering::Acquire));
            if let Some(rates) = s.cadence.sample(
                Instant::now(),
                s.received.load(Ordering::Relaxed),
                frame.is_some(),
            ) {
                let _ = window.update(cx, |app, _, cx| {
                    if let Some(i) = &mut app.inputs {
                        i.cadence = Some(rates);
                        if i.expanded {
                            cx.notify();
                        }
                    }
                });
            }
            // Check output errors independently of preview frame delivery so a failed
            // or rejected framebus write surfaces immediately in toolbar and panel.
            let published = s.published.load(Ordering::Acquire);
            let output_wanted =
                !s.stop.load(Ordering::Acquire) && s.runtime.vcam_enabled.load(Ordering::Acquire);
            if published {
                s.output_since = None;
            } else if output_wanted && s.output_since.is_none() {
                s.output_since = Some(Instant::now());
            }
            let live_vcam_err = if output_wanted && !published {
                s.runtime.vcam_error.lock().clone().or_else(|| {
                    (s.first_frame
                        && s.output_since
                            .is_some_and(|t| t.elapsed() >= Duration::from_millis(750)))
                    .then(|| "Could not write frame to CamWisp Camera.".to_string())
                })
            } else {
                None
            };
            let new_vcam_err = if live_vcam_err != s.last_vcam_error {
                let prev = std::mem::replace(&mut s.last_vcam_error, live_vcam_err.clone());
                if let Some(ref err) = live_vcam_err {
                    webcam_alert(rt, err, true);
                }
                Some((prev, live_vcam_err))
            } else {
                None
            };
            // Expire and forward non-gesture toasts from the local webcam runtime
            // (calibration saved/incomplete/disk errors) into the master toast slot
            // so repeated identical toasts are never suppressed.
            let local_toast_to_forward = {
                let mut state = s.runtime.state.lock();
                state.expire_toast_if_due(phonecam_core::session::now_ms());
                state
                    .toast
                    .as_deref()
                    .filter(|t| Some(*t) != state.gesture_action.as_deref())
                    .map(ToOwned::to_owned)
            };
            if local_toast_to_forward != s.last_local_toast {
                s.last_local_toast = local_toast_to_forward.clone();
                if let Some(ref msg) = local_toast_to_forward {
                    rt.state.lock().set_toast(msg.clone(), 2_500);
                    rt.bump_state_version();
                }
            }
            if let Some((prev, next)) = new_vcam_err {
                let _ = window.update(cx, |app, _, cx| {
                    if let Some(i) = &mut app.inputs {
                        i.published = !i.preview_only && published;
                        if let Some(err) = next {
                            i.message = Some(err);
                        } else if prev.is_some() && i.message == prev {
                            i.message = None;
                        }
                        cx.notify();
                    }
                });
            }
            if let Some(f) = frame {
                if !s.first_frame {
                    s.first_frame = true;
                    webcam_alert(
                        rt,
                        if s.runtime.vcam_enabled.load(Ordering::Acquire) {
                            "Webcam connected"
                        } else {
                            "Webcam connected. Preview only."
                        },
                        false,
                    );
                }
                s.last_frame = Instant::now();
                let _ = window.update(cx, |app, w, cx| {
                    if let Some(buf) = app.set_preview_in(f.bgra, f.width, f.height, Some(w)) {
                        s.runtime.return_buffer(buf);
                    }
                    if let Some(i) = &mut app.inputs {
                        let state = s.runtime.state.lock();
                        app.state.active_gesture = state.active_gesture;
                        app.state
                            .gesture_candidate
                            .clone_from(&state.gesture_candidate);
                        app.state.gesture_hold_progress = state.gesture_hold_progress;
                        app.state.gesture_score = state.gesture_score;
                        app.state.gesture_action.clone_from(&state.gesture_action);
                        app.state.gesture_action_live = state.gesture_action.is_some();
                        app.state.calibrating_gesture = state.calibrating_gesture;
                        app.state.calibration_samples = state.calibration_samples;
                        app.state.prototype_counts = state.prototype_counts;
                        app.state.keypoint_gestures = state.keypoint_gestures;
                        app.state.background_output = state.background_output;
                        app.state
                            .portrait_bokeh_status
                            .clone_from(&state.portrait_bokeh_status);
                        app.state.zebra_report = state.zebra_report;
                        app.state.tracking_locked = state.tracking_locked;
                        app.state.ml_status.clone_from(&state.ml_status);
                        if i.feedback != state.gesture_action {
                            i.feedback = state.gesture_action.clone();
                        }
                        i.published = !i.preview_only && published;
                    }
                    cx.notify();
                });
            } else if s.stop.load(Ordering::Acquire)
                || s.last_frame.elapsed() >= Duration::from_secs(3)
            {
                let _ = window.update(cx, |app, w, cx| {
                    let timeout = !s.stop.load(Ordering::Acquire)
                        && stalled(s.last_frame.elapsed(), app.preview_image.is_some());
                    if timeout {
                        s.stop();
                    }
                    if s.stop.load(Ordering::Acquire)
                        && app.inputs.as_ref().is_some_and(|i| !i.stopping)
                    {
                        app.clear_preview_in(Some(w));
                        if let Some(i) = &mut app.inputs {
                            i.stopping = true;
                            if timeout {
                                i.message = Some("Camera timed out. Try another source.".into());
                            }
                        }
                        cx.notify();
                    }
                });
            }
        }
    }
}
