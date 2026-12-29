//! The side-effect queue.
//!
//! The panels are pure descriptions of state; they never hold the socket or the
//! settings file. A click pushes an effect here, and the host drains the queue
//! when signalled and performs the work. That keeps the drawing code testable and
//! keeps the one place that talks to the core in one place.

use std::cell::RefCell;

/// Something the user asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum SideEffect {
    ChooseInput,
    UseAndroid,
    RefreshInputs,
    StartLocal(usize, u64),
    StopLocal,
    LocalOutput(bool),
    Webcam(super::studio::Request),
    LocalTransform(super::studio::Composition),
    ResetWebcam,
    SaveWebcam,
    ToggleSidebar,
    ToggleAppearance,
    SaveAppearance(u16, String),
    ArmPairing,
    DisarmPairing,
    StartStream,
    StopStream,
    SetVcam(bool),
    RestartVcam,
    RefreshUsb,
    ConnectUsb(Option<String>),
    DisconnectUsb,
    RestartAdb,
    ReconnectAdb,
    DisconnectAdbDevice(String),
    PairAndConnectWirelessAdb {
        pair_addr: String,
        pair_code: String,
        connect_addr: String,
    },
    ConnectWirelessAdb(String),
    OpenPlatformToolsUrl,
    ForgetDevice(Option<String>),
    ResolvePair(bool),
    RefreshState,
    SetTab(Tab),
    ToggleFocusPreview,
    SetPreviewEnabled(bool),
    SetPreviewMirror(bool),
    SetMirror(bool),
    SetRotation(u32),
    SetOutputSize(u32, u32),
    SetOutputFollowsStream(bool),
    SetCamera(String),
    SetResolution(String),
    SetVideo {
        fps: Option<u32>,
        bitrate: u64,
    },
    SetQualityMode(bool),
    SetScreenMode(phonecam_protocol::ScreenMode),
    SetTorch(bool),
    SetAntiFlicker(phonecam_protocol::AntiFlickerMode),
    SetZoom(f32),
    SetExposure(i32),
    SetWhiteBalance(Option<u32>),
    SetFocus(Option<f32>),
    SetLutFilter(phonecam_media::LutPreset),
    SetLutStrength(f32),
    SetVignette(bool),
    LoadCustomLut,
    ClearCustomLut,
    SetPortraitBlur(bool, f32),
    SetBackgroundMode(phonecam_media::BackgroundMode),
    SetSegFailurePolicy(phonecam_media::SegFailurePolicy),
    LoadBackgroundImage,
    ClearBackgroundImage,
    SetPersonFocus(bool),
    SetFaceExposure(bool),
    SetAutoFraming(bool),
    ResetAutoFraming,
    SetShowThirdsGrid(bool),
    SetShowZebraClipping(bool),
    SetFramingPreset(phonecam_media::effects::FramingPreset),
    SetHandGestures(bool),
    SetGestureRehearsal(bool),
    SetGestureMode(phonecam_media::GestureMode),
    StartGestureCalibration(phonecam_media::HandGesture),
    CancelGesturePractice,
    ClearGestureCalibration(Option<phonecam_media::HandGesture>),
    SetArOpacity(u8),
    SetArOverlayMode(phonecam_media::ArOverlayMode),
    SetGroupFraming(bool),
    SetVisionComputeMode(phonecam_media::VisionComputeMode),
    SetVisionMaxFps(u32),
    SetPreviewEcoMode(bool),
    SetAutoConnectUsb(bool),
    SetMinimizeToTray(bool),
    SetAudioStream(bool),
    #[cfg(windows)]
    SelectPcInput(bool),
    #[cfg(windows)]
    RefreshMicInputs,
    #[cfg(windows)]
    SelectMicDevice(Option<String>),
    #[cfg(windows)]
    SetMicEcho(bool),
    #[cfg(windows)]
    StartPcMic(bool),
    SetVoice(phonecam_media::voice::VoiceSettings),
    SetAudioOutputDevice(Option<String>),
    SetAutoStartStream(bool),
    SetAutoRotate(bool),
    SetDebugConsole(bool),
    SetLogLevel(phonecam_protocol::LogLevel),
    SetLogFilterLevel(Option<phonecam_protocol::LogLevel>),
    SetLogFilterSource(Option<crate::views::state::LogSource>),
    DismissNotice(u64),
    ExportDiagnostics,
    CopyDiagnosticsReport,
    ClearLogs,
    OpenLogFile,
    InstallPhoneApp,
    ToggleAlwaysOnTop,
    SelectPairingNetwork(usize),
    ToggleInstallQr,
    CopyPairingPayload,
    ToggleAbout,
    SetAutoUpdateCheck(bool),
    InstallUpdate,
    CheckForUpdates,
    RunVcamDiagnostics,
    OpenUpdateUrl(String),
    OpenExternalUrl(String),
}

/// Stable keyboard and scroll indices for the six destinations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Setup,
    Capture,
    Publish,
    Diagnostics,
    Audio,
    Studio,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Setup,
        Tab::Capture,
        Tab::Publish,
        Tab::Diagnostics,
        Tab::Audio,
        Tab::Studio,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Setup => "Setup",
            Self::Capture => "Camera",
            Self::Publish => "Output",
            Self::Diagnostics => "System",
            Self::Audio => "Audio",
            Self::Studio => "Studio",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Setup => "Connect via Wi-Fi or USB (Ctrl+1)",
            Self::Capture => "Camera lens, framing, exposure (Ctrl+2)",
            Self::Publish => "Virtual camera output & resolution (Ctrl+3)",
            Self::Audio => "Mic, voice effects and routing (Ctrl+5)",
            Self::Studio => "Color, framing and backgrounds (Ctrl+6)",
            Self::Diagnostics => "Telemetry, updates & service logs (Ctrl+4)",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Setup => 0,
            Self::Capture => 1,
            Self::Publish => 2,
            Self::Diagnostics => 3,
            Self::Audio => 4,
            Self::Studio => 5,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

thread_local! {
    static PUMP: RefCell<Option<std::task::Waker>> = const { RefCell::new(None) };
    static QUEUE: RefCell<Vec<SideEffect>> = const { RefCell::new(Vec::new()) };
}

/// Records an effect for the host to perform.
pub fn push_effect(effect: SideEffect) {
    QUEUE.with(|queue| queue.borrow_mut().push(effect));
    let wake = PUMP.with(|slot| slot.borrow_mut().take());
    if let Some(wake) = wake {
        wake.wake();
    }
}

/// The UI thread owns one consumer. Wake on the first queued command while
/// preserving the periodic tick used by local capture and device discovery.
pub async fn wait_for_effect_or_tick(tick: impl std::future::Future) {
    use std::task::Poll;
    let mut tick = std::pin::pin!(tick);
    std::future::poll_fn(|cx| {
        if QUEUE.with(|queue| !queue.borrow().is_empty()) || tick.as_mut().poll(cx).is_ready() {
            PUMP.with(|slot| slot.borrow_mut().take());
            Poll::Ready(())
        } else {
            PUMP.with(|slot| *slot.borrow_mut() = Some(cx.waker().clone()));
            Poll::Pending
        }
    })
    .await;
}

/// Takes everything queued since the last drain.
pub fn drain_effects() -> Vec<SideEffect> {
    QUEUE.with(|queue| std::mem::take(&mut *queue.borrow_mut()))
}

/// Runs `f` with the queue, for tests that need to observe clicks.
pub fn with_queue<R>(f: impl FnOnce(&mut Vec<SideEffect>) -> R) -> R {
    QUEUE.with(|queue| f(&mut queue.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_commands_wake_the_pump_without_waiting_for_a_timer() {
        use std::{
            future::Future,
            sync::{
                atomic::{AtomicUsize, Ordering},
                Arc,
            },
            task::{Context, Wake, Waker},
        };
        #[derive(Default)]
        struct Counter(AtomicUsize);
        impl Wake for Counter {
            fn wake(self: Arc<Self>) {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }
        drain_effects();
        let count = Arc::new(Counter::default());
        let waker = Waker::from(count.clone());
        let mut cx = Context::from_waker(&waker);
        let mut wait = std::pin::pin!(wait_for_effect_or_tick(std::future::pending::<()>()));
        assert!(wait.as_mut().poll(&mut cx).is_pending());
        push_effect(SideEffect::SetCamera("front".into()));
        push_effect(SideEffect::SetMirror(true));
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
        assert!(wait.as_mut().poll(&mut cx).is_ready());
        assert_eq!(drain_effects().len(), 2);
        let mut tick = std::pin::pin!(wait_for_effect_or_tick(std::future::ready(())));
        assert!(tick.as_mut().poll(&mut cx).is_ready());
        push_effect(SideEffect::StartStream);
        assert_eq!(count.0.load(Ordering::Relaxed), 1);
        let mut queued = std::pin::pin!(wait_for_effect_or_tick(std::future::pending::<()>()));
        assert!(queued.as_mut().poll(&mut cx).is_ready());
        drain_effects();
    }

    #[test]
    fn effects_accumulate_then_drain() {
        // The queue is thread-local, so this test owns its own.
        drain_effects();
        push_effect(SideEffect::StartStream);
        push_effect(SideEffect::StopStream);
        let drained = drain_effects();
        assert_eq!(
            drained,
            vec![SideEffect::StartStream, SideEffect::StopStream]
        );
        assert!(drain_effects().is_empty(), "a drain empties the queue");
    }

    #[test]
    fn tabs_map_to_ctrl_1_to_4() {
        for (index, tab) in Tab::ALL.iter().enumerate() {
            assert_eq!(tab.index(), index);
            assert_eq!(Tab::from_index(index), Some(*tab));
        }
        assert_eq!(Tab::from_index(6), None);
    }

    #[test]
    fn tab_labels_match_studio_inspector_sections() {
        assert_eq!(Tab::Setup.label(), "Setup");
        assert_eq!(Tab::Capture.label(), "Camera");
        assert_eq!(Tab::Publish.label(), "Output");
        assert_eq!(Tab::Diagnostics.label(), "System");
    }

    #[test]
    fn update_checker_effects_queue_and_drain() {
        drain_effects();
        push_effect(SideEffect::CheckForUpdates);
        push_effect(SideEffect::OpenUpdateUrl(
            "https://github.com/primahagantha/camwisp/releases/tag/v1.5.0".into(),
        ));
        assert_eq!(
            drain_effects(),
            vec![
                SideEffect::CheckForUpdates,
                SideEffect::OpenUpdateUrl(
                    "https://github.com/primahagantha/camwisp/releases/tag/v1.5.0".into()
                ),
            ]
        );
    }

    #[test]
    fn vcam_diagnostic_effect_queues_and_drains() {
        drain_effects();
        push_effect(SideEffect::RunVcamDiagnostics);
        assert_eq!(drain_effects(), vec![SideEffect::RunVcamDiagnostics]);
    }

    #[test]
    fn parity_effects_queue_and_drain() {
        drain_effects();
        push_effect(SideEffect::SetOutputFollowsStream(false));
        push_effect(SideEffect::CopyPairingPayload);
        assert_eq!(
            drain_effects(),
            vec![
                SideEffect::SetOutputFollowsStream(false),
                SideEffect::CopyPairingPayload,
            ]
        );
    }

    #[test]
    fn new_preference_and_framing_effects_queue_and_drain() {
        drain_effects();
        push_effect(SideEffect::SetAutoStartStream(true));
        push_effect(SideEffect::SetAutoRotate(true));
        push_effect(SideEffect::SetAudioOutputDevice(Some("default".into())));
        push_effect(SideEffect::SetLutStrength(0.75));
        push_effect(SideEffect::LoadCustomLut);
        push_effect(SideEffect::ClearCustomLut);
        push_effect(SideEffect::ResetAutoFraming);
        assert_eq!(
            drain_effects(),
            vec![
                SideEffect::SetAutoStartStream(true),
                SideEffect::SetAutoRotate(true),
                SideEffect::SetAudioOutputDevice(Some("default".into())),
                SideEffect::SetLutStrength(0.75),
                SideEffect::LoadCustomLut,
                SideEffect::ClearCustomLut,
                SideEffect::ResetAutoFraming,
            ]
        );
    }

    #[test]
    fn debug_console_external_url_and_wireless_adb_effects_queue_and_drain() {
        drain_effects();
        push_effect(SideEffect::SetDebugConsole(true));
        push_effect(SideEffect::OpenExternalUrl(
            "https://example.com/docs".into(),
        ));
        push_effect(SideEffect::ReconnectAdb);
        push_effect(SideEffect::DisconnectAdbDevice("192.168.1.50:41451".into()));
        push_effect(SideEffect::ConnectWirelessAdb("192.168.1.50:5555".into()));
        push_effect(SideEffect::PairAndConnectWirelessAdb {
            pair_addr: "192.168.1.50:37123".into(),
            pair_code: "123456".into(),
            connect_addr: "192.168.1.50:41451".into(),
        });
        assert_eq!(
            drain_effects(),
            vec![
                SideEffect::SetDebugConsole(true),
                SideEffect::OpenExternalUrl("https://example.com/docs".into()),
                SideEffect::ReconnectAdb,
                SideEffect::DisconnectAdbDevice("192.168.1.50:41451".into()),
                SideEffect::ConnectWirelessAdb("192.168.1.50:5555".into()),
                SideEffect::PairAndConnectWirelessAdb {
                    pair_addr: "192.168.1.50:37123".into(),
                    pair_code: "123456".into(),
                    connect_addr: "192.168.1.50:41451".into(),
                },
            ]
        );
    }

    #[test]
    fn gate4_ar_vignette_and_calibration_effects_queue_and_drain() {
        drain_effects();
        push_effect(SideEffect::SetVignette(true));
        push_effect(SideEffect::SetArOverlayMode(
            phonecam_media::ArOverlayMode::StudioGlasses,
        ));
        push_effect(SideEffect::StartGestureCalibration(
            phonecam_media::HandGesture::OpenPalm,
        ));
        push_effect(SideEffect::ClearGestureCalibration(None));
        assert_eq!(
            drain_effects(),
            vec![
                SideEffect::SetVignette(true),
                SideEffect::SetArOverlayMode(phonecam_media::ArOverlayMode::StudioGlasses),
                SideEffect::StartGestureCalibration(phonecam_media::HandGesture::OpenPalm),
                SideEffect::ClearGestureCalibration(None),
            ]
        );
    }
}
