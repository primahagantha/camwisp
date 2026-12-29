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

/// A single readiness bit follows the latest-frame mailbox. A camera callback
/// never queues images on GPUI, even while a modal or resize stalls rendering.
#[derive(Default)]
struct FrameReady(parking_lot::Mutex<(bool, Option<std::task::Waker>)>);

impl FrameReady {
    fn signal(&self) {
        let wake = {
            let mut pending = self.0.lock();
            pending.0 = true;
            pending.1.take()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn poll(&self, cx: &std::task::Context<'_>) -> std::task::Poll<()> {
        let mut pending = self.0.lock();
        if std::mem::take(&mut pending.0) {
            std::task::Poll::Ready(())
        } else {
            pending.1 = Some(cx.waker().clone());
            std::task::Poll::Pending
        }
    }
}

#[test]
fn webcam_readiness_coalesces_bursts_without_losing_early_frames() {
    use std::sync::atomic::AtomicUsize;
    struct Count(AtomicUsize);
    impl std::task::Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let waker = std::task::Waker::from(count.clone());
    let cx = std::task::Context::from_waker(&waker);
    let ready = FrameReady::default();
    ready.signal();
    assert!(ready.poll(&cx).is_ready());
    assert!(ready.poll(&cx).is_pending());
    for _ in 0..10_000 {
        ready.signal();
    }
    assert_eq!(count.0.load(Ordering::Relaxed), 1);
    assert!(ready.poll(&cx).is_ready());
    assert!(ready.poll(&cx).is_pending());
}

struct Session {
    ready: Arc<FrameReady>,
    device: Device,
    name: String,
    mailbox: Arc<local_camera::Mailbox>,
    last_frame: Instant,
    runtime: Arc<Runtime>,
    stop: Arc<AtomicBool>,
    published: Arc<AtomicBool>,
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
        let worker = {
            let ready = ready.clone();
            let device = device.clone();
            let mailbox = mailbox.clone();
            let runtime = runtime.clone();
            let stop = stop.clone();
            let published = published.clone();
            thread::spawn(move || {
                let mut scratch = PublishScratch::default();
                let result = local_camera::capture(&device, &stop, &mailbox, |planes, view| {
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
            ready,
            device,
            mailbox,
            name,
            last_frame: Instant::now(),
            runtime,
            stop,
            published,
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
                if !self.android_started {
                    super::start_android(rt);
                    self.android_started = true;
                } else {
                    if rt.state.lock().settings.auto_connect_usb {
                        rt.refresh_usb();
                    }
                    rt.broadcast_state();
                }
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
                    *s.mailbox.view.lock() = next;
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(i) = &mut app.inputs {
                            i.previous_transform = Some(i.transform);
                            i.transform = next;
                            cx.notify();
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
                    .as_ref()
                    .filter(|s| !s.stop.load(Ordering::Acquire))
                {
                    s.runtime.vcam_enabled.store(*enabled, Ordering::Release);
                    if !enabled {
                        s.runtime.publish_disconnected_slate("Local output paused");
                        s.published.store(false, Ordering::Release);
                    }
                    let _ = window.update(cx, |app, _, cx| {
                        if let Some(i) = &mut app.inputs {
                            i.preview_only = !*enabled;
                            i.published = false;
                            cx.notify();
                        }
                    });
                }
            }
            SideEffect::StopLocal => {
                if let Some(s) = &self.session {
                    s.stop();
                }
            }
            SideEffect::ResetAutoFraming if self.local => {
                if let Some(s) = &self.session {
                    s.runtime.reset_auto_framing();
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
            SideEffect::SetTab(_)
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
        let mut tick = std::pin::pin!(tick);
        std::future::poll_fn(|cx| {
            if self
                .session
                .as_ref()
                .is_some_and(|s| s.ready.poll(cx).is_ready())
                || tick.as_mut().poll(cx).is_ready()
            {
                std::task::Poll::Ready(())
            } else {
                std::task::Poll::Pending
            }
        })
        .await;
    }
    pub fn tick(&mut self, window: &WindowHandle<AppView>, cx: &mut AsyncApp) {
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
                            i.message = failed
                                .then(|| "Check camera permissions in Windows Settings.".into());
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
                let failure = match s.worker.join() {
                    Ok(Ok(())) => None,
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
                        i.published = false;
                        if let Some(message) = failure {
                            i.message = Some(message.into());
                        }
                        if let Some(root) = &app.focus_handle {
                            w.focus(root);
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
            if let Some(f) = frame.filter(|_| !s.stop.load(Ordering::Acquire)) {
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
                        app.state.calibrating_gesture = state.calibrating_gesture;
                        app.state.calibration_samples = state.calibration_samples;
                        app.state.prototype_counts = state.prototype_counts;
                        app.state.keypoint_gestures = state.keypoint_gestures;
                        app.state.background_output = state.background_output;
                        app.state.zebra_report = state.zebra_report;
                        app.state.tracking_locked = state.tracking_locked;
                        app.state.ml_status.clone_from(&state.ml_status);
                        if i.feedback != state.gesture_action {
                            i.feedback = state.gesture_action.clone();
                        }
                        i.published = !i.preview_only && s.published.load(Ordering::Acquire);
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
