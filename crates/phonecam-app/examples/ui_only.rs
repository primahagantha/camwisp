//! Render the real desktop UI with simulated inputs and no phone paired, without any transport,
//! discovery, camera, device polling, persisted data or side-effect processing.
use gpui::{px, size, App, AppContext, Application, Bounds, WindowBounds, WindowOptions};
use phonecam_ui::views::AppView;

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(phonecam_ui::bundled_fonts())
            .expect("load app fonts");
        phonecam_ui::bind_keys(cx);
        let compact = std::env::args().any(|s| s == "--compact");
        let bounds = Bounds::centered(
            None,
            if compact {
                size(px(900.), px(640.))
            } else {
                size(px(1080.), px(720.))
            },
            cx,
        );
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("CamWisp".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |_, cx| {
                    cx.new(|cx| {
                        let mut view = AppView::new();
                        if !std::env::args().any(|a| a == "--phone" || a == "--smoke") {
                            view.inputs = Some(phonecam_ui::views::studio::Inputs {
                                names: vec![
                                    "Integrated Camera".into(),
                                    "Camera (NVIDIA Broadcast)".into(),
                                ],
                                ..Default::default()
                            });
                        }
                        if std::env::args().any(|a| a == "--appearance") {
                            view.toggle_appearance();
                        }
                        if std::env::args().any(|s| {
                            s == "--monitor" || s == "--fullscreen" || s == "--webcam-smoke"
                        }) {
                            if let Some(i) = &mut view.inputs {
                                i.selected = i.names.first().cloned();
                                i.published = true;
                            }
                            // Synthetic SMPTE-style bars for sizing only.
                            let mut data = Vec::with_capacity(640 * 360 * 4);
                            for _ in 0..360 {
                                for x in 0..640 {
                                    let k = (7 - x / 80) as u8;
                                    data.extend_from_slice(&[
                                        (k & 1) * 180,
                                        ((k >> 1) & 1) * 180,
                                        ((k >> 2) & 1) * 180,
                                        255,
                                    ]);
                                }
                            }
                            view.set_preview_in(data, 640, 360, None);
                        }
                        if std::env::args().any(|s| s == "--about" || s == "--update") {
                            view.show_updates = true;
                            if std::env::args().any(|s| s == "--update") {
                                view.state.update_status = phonecam_ui::UpdateStatus::Available(
                                    phonecam_ui::ReleaseInfo {
                                        version: "2.0.0".into(),
                                        tag: "v2.0.0".into(),
                                        url: String::new(),
                                        changelog: "Simulated update. No download.".into(),
                                        published_at: None,
                                    },
                                );
                            }
                        }
                        view.set_focus_handle(cx.focus_handle());
                        // Connected denotes the local service, not a paired phone.
                        view.state.status.connected = true;
                        view.state.core =
                            Some(if view.inputs.is_none() && view.preview_image.is_some() {
                                phonecam_protocol::CoreState {
                                    phase: phonecam_protocol::StreamPhase::Streaming,
                                    device: Some(phonecam_protocol::DeviceIdentity {
                                        device_id: "fixture".into(),
                                        name: "Test pattern".into(),
                                        model: "Simulated".into(),
                                        android_version: 33,
                                    }),
                                    ..Default::default()
                                }
                            } else {
                                phonecam_protocol::CoreState::default()
                            });
                        if std::env::args().any(|s| s == "--guide") {
                            view.state.settings.hand_gestures = true;
                            view.gesture_ref_expanded = true;
                        }
                        if std::env::args().any(|s| s == "--pc-mic") {
                            view.state.pc_input = true;
                        }
                        if std::env::args().any(|s| s == "--webcam-smoke") {
                            let i = view.inputs.as_mut().unwrap();
                            i.preview_only = true;
                            i.published = false;
                            i.driver.actual = "Fixture".into();
                            i.driver.modes = vec!["Fixture".into()];
                            i.driver.properties.push((
                                0,
                                phonecam_ui::views::studio::Property {
                                    label: "Focus",
                                    min: 0,
                                    max: 20,
                                    step: 2,
                                    value: 4,
                                    caps: 3,
                                    auto: false,
                                },
                            ));
                            i.expanded = true;
                            view.labs_expanded = true;
                            view.state.settings.preview_eco_mode = false;
                            view.state.settings.show_thirds_grid = false;
                            view.state.settings.show_zebra_clipping = false;
                        }
                        if std::env::args().any(|s| s == "--smoke") {
                            view.labs_expanded = true;
                        }
                        use phonecam_ui::views::Tab;
                        view.set_tab(
                            std::env::args()
                                .find_map(|arg| {
                                    Tab::ALL.into_iter().find(|tab| {
                                        arg == format!("--{}", tab.label().to_lowercase())
                                    })
                                })
                                .unwrap_or(Tab::Capture),
                        );
                        view
                    })
                },
            )
            .expect("open CamWisp UI");
        window
            .update(cx, |app, w, _| {
                if let Some(handle) = app.focus_handle.as_ref() {
                    w.focus(handle);
                }
                #[cfg(windows)]
                if let Some(hwnd) = phonecam_app::tray::hwnd_of(w) {
                    phonecam_app::tray::set_window_icon(hwnd);
                }
            })
            .expect("set CamWisp icon");
        cx.activate(true);
        if std::env::args().any(|s| s == "--webcam-smoke") {
            webcam_smoke(cx, window);
        }
        if std::env::args().any(|s| s == "--smoke") {
            smoke(cx, window);
        }
        if std::env::args().any(|s| s == "--fullscreen") {
            window
                .update(cx, |app, w, cx| {
                    app.fullscreen(w);
                    cx.notify();
                })
                .expect("fullscreen simulation");
        }
    });
}

// Send inputs only to this example's GPUI window. Never forward effects to the runtime.
fn smoke(cx: &mut App, window: gpui::WindowHandle<AppView>) {
    use gpui::{AnyWindowHandle, Keystroke};
    use phonecam_ui::{SideEffect, Tab};
    use std::time::Duration;
    let handle = AnyWindowHandle::from(window);
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(1000))
            .await;
        let mut tested = 0;
        for tab in Tab::ALL {
            let index = tab.index();
            let key = format!("ctrl-{}", index + 1);
            handle
                .update(cx, |_, w, cx| {
                    w.dispatch_keystroke(Keystroke::parse(&key).unwrap(), cx);
                })
                .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            let actual = window.read_with(cx, |v, _| v.tab).unwrap();
            assert_eq!(actual, tab, "shortcut {key}");
            let target = Tab::ALL[(index + 1) % Tab::ALL.len()];
            #[cfg(all(windows,feature = "pointer-test"))]
            let mut clicks = Vec::new();
            let mut check = |id: &str, expected: SideEffect| {
                #[cfg(all(windows,feature = "pointer-test"))]
                clicks.push((id.to_string(), expected.clone()));
                for key in ["enter", "space"] {
                    window
                        .update(cx, |v, w, _| {
                            assert!(v.focus_control(id, w), "missing {id}")
                        })
                        .unwrap();
                    handle
                        .update(cx, |_, w, cx| {
                            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                            let actions = phonecam_ui::drain_effects();
                            assert_eq!(actions.as_slice(), std::slice::from_ref(&expected), "{id} via {key}");
                        })
                        .unwrap();
                    tested += 1;
                }
            };
            check(
                &format!("tab-{}", target.index()),
                SideEffect::SetTab(target),
            );
            if tab == Tab::Audio {
                use phonecam_media::voice::VoiceSettings;
                for (label, config) in VoiceSettings::PRESETS {
                    check(&format!("voice-{label}"), SideEffect::SetVoice(config));
                }
                for i in 0..5 {
                    for value in if i < 2 {
                        [0, 25, 50, 75, 100]
                    } else {
                        [-6, -3, 0, 3, 6]
                    } {
                        let mut cfg = VoiceSettings::default();
                        match i {
                            0 => cfg.noise = value as u8,
                            1 => cfg.room = value as u8,
                            2 => cfg.bass = value,
                            3 => cfg.presence = value,
                            _ => cfg.gain = value,
                        }
                        check(&format!("voice-{i}-{value}"), SideEffect::SetVoice(cfg));
                    }
                }
                check(
                    "voice-modulation",
                    SideEffect::SetVoice(VoiceSettings {
                        robot: true,
                        ..Default::default()
                    }),
                );
                check(
                    "audio-out-default",
                    SideEffect::SetAudioOutputDevice(Some("default".into())),
                );
                check(
                    "audio-out-monitor-only",
                    SideEffect::SetAudioOutputDevice(None),
                );
                #[cfg(windows)]
                {
                    check("mic-phone", SideEffect::SelectPcInput(false));
                    check("mic-pc", SideEffect::SelectPcInput(true));
                    if std::env::args().any(|s| s == "--pc-mic") {
                        for (id, (_, v)) in [
                            "stage-dry",
                            "stage-clean",
                            "stage-studio",
                            "stage-radio",
                            "stage-robot",
                        ]
                        .into_iter()
                        .zip(VoiceSettings::PRESETS)
                        {
                            if !std::env::args().any(|s| s == "--monitor") {
                                check(id, SideEffect::SetVoice(v));
                            }
                        }
                        check("mic-echo", SideEffect::SetMicEcho(false));
                        check("mic-start", SideEffect::StartPcMic(true));
                    } else {
                        check("labs-audio-monitor", SideEffect::SetAudioStream(true));
                    }
                }
                #[cfg(not(windows))]
                check("labs-audio-monitor", SideEffect::SetAudioStream(true));
            } else if tab == Tab::Studio {
                for &preset in phonecam_media::LutPreset::all() {
                    check(
                        &format!("lut-{}", preset.display_name()),
                        SideEffect::SetLutFilter(preset),
                    );
                }
                check("lut-studio-vignette", SideEffect::SetVignette(true));
                check("labs-auto-framing", SideEffect::SetAutoFraming(true));
                check("labs-hand-gestures", SideEffect::SetHandGestures(true));
                for fps in [15, 30] {
                    check(
                        &format!("vision-fps-{fps}"),
                        SideEffect::SetVisionMaxFps(fps),
                    );
                }
            } else if tab == Tab::Capture {
                check("quick-preview-mirror", SideEffect::SetPreviewMirror(true));
                check("quick-mirror", SideEffect::SetMirror(true));
                for angle in [0, 90, 180, 270] {
                    check(&format!("quick-rot-{angle}"), SideEffect::SetRotation(angle));
                }
                for res in ["auto", "1920x1080", "1280x720", "854x480", "640x360"] {
                    check(&format!("res-{res}"), SideEffect::SetResolution(res.into()));
                }
                for rate in [2, 4, 8, 16] {
                    check(
                        &format!("bitrate-{rate}M"),
                        SideEffect::SetVideo {
                            fps: Some(30),
                            bitrate: rate * 1_000_000,
                        },
                    );
                }
                for fps in [None, Some(15), Some(24), Some(30)] {
                    let label = fps.map_or_else(|| "auto".to_string(), |v| v.to_string());
                    check(
                        &format!("fps-{label}"),
                        SideEffect::SetVideo {
                            fps,
                            bitrate: phonecam_ui::views::state::Settings::default().bitrate,
                        },
                    );
                }
            } else if tab == Tab::Publish {
                check("publish-vcam-toggle", SideEffect::SetVcam(true));
                check("publish-restart-vcam", SideEffect::RestartVcam);
            } else if tab == Tab::Diagnostics {
                check("diag-refresh", SideEffect::RefreshState);
                check("diag-copy-report", SideEffect::CopyDiagnosticsReport);
                check("diag-export", SideEffect::ExportDiagnostics);
                check("diag-open-log", SideEffect::OpenLogFile);
                check("diag-vcam-test", SideEffect::RunVcamDiagnostics);
            } else if tab == Tab::Setup {
                check("appearance", SideEffect::ToggleAppearance);
                check("toggle-panel", SideEffect::ToggleSidebar);
            }
            #[cfg(all(windows,feature = "pointer-test"))]
            clicks.sort_by_key(|(_, effect)| matches!(effect, SideEffect::SetTab(_)));
            #[cfg(all(windows,feature = "pointer-test"))]
            for (id, expected) in clicks {
                mouse_click(cx, window, &id).await;
                let events = phonecam_ui::drain_effects();
                assert_eq!(events, [expected], "mouse {id}");
                if let [action @ SideEffect::SetTab(_)] = events.as_slice() {
                    window.update(cx, |v, w, cx| {
                        assert!(v.apply_navigation(action, w));
                        cx.notify();
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(160)).await;
                    let control = match target {
                        Tab::Setup => "setup-auto-connect-usb",
                        Tab::Capture => "quick-preview-mirror",
                        Tab::Publish => "publish-vcam-toggle",
                        Tab::Diagnostics => "diag-refresh",
                        Tab::Audio => "voice-modulation",
                        Tab::Studio => "lut-studio-vignette",
                    };
                    window.read_with(cx, |v, _| {
                        assert_eq!(v.tab, target, "mouse {id}");
                        assert!(v.pointer_bounds(control).is_some(), "missing panel control {control}");
                    }).unwrap();
                }
                println!("mouse {id}");
            }
            println!("{key} -> {actual:?}, activation -> {target:?}");
        }
        println!(
            "PASS: {tested} Enter/Space actions, tab shortcuts, keyboard activation, audio routing, voice, LUTs and toolbar"
        );
        cx.update(|cx| cx.quit()).unwrap();
    })
    .detach();
}

// Dispatch against a rendered synthetic window. Drain and compare commands without executing them.
fn webcam_smoke(cx: &mut App, window: gpui::WindowHandle<AppView>) {
    use gpui::{AnyWindowHandle, Keystroke};
    use phonecam_media::{ArOverlayMode, BackgroundMode, LutPreset};
    use phonecam_ui::{
        views::studio::{Composition, Request},
        SideEffect as E, Tab,
    };
    let handle = AnyWindowHandle::from(window);
    cx.spawn(async move |cx| {
        let mut tested = 0;
        for (tab, enabled) in [
            (Tab::Publish, false),
            (Tab::Studio, false),
            (Tab::Publish, true),
            (Tab::Studio, true),
        ] {
            window
                .update(cx, |v, _, cx| {
                    v.state.settings.auto_framing = enabled;
                    v.state.settings.hand_gestures = enabled;
                    v.state.settings.gesture_mode = phonecam_media::GestureMode::StudioTen;
                    if enabled {
                        let i = v.inputs.as_mut().unwrap();
                        i.previous_transform = Some(Composition::default());
                        i.transform.zoom = 2;
                    }
                    v.set_tab(tab);
                    cx.notify();
                })
                .unwrap();
            cx.background_executor()
                .timer(std::time::Duration::from_millis(500))
                .await;
            #[cfg(all(windows, feature = "pointer-test"))]
            let mut clicks = Vec::new();
            let mut check = |id: &str, expected: E| {
                #[cfg(all(windows, feature = "pointer-test"))]
                clicks.push((id.to_string(), expected.clone()));
                for key in ["enter", "space"] {
                    window
                        .update(cx, |v, w, _| {
                            assert!(v.focus_control(id, w), "missing {id}")
                        })
                        .unwrap();
                    handle
                        .update(cx, |_, w, cx| {
                            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                            assert_eq!(
                                phonecam_ui::drain_effects().as_slice(),
                                std::slice::from_ref(&expected),
                                "{id} via {key}"
                            );
                        })
                        .unwrap();
                    tested += 1;
                }
            };
            if enabled {
                use phonecam_media::GestureMode;
                if tab == Tab::Publish {
                    check("local-tracking", E::SetAutoFraming(false));
                    check("local-gestures", E::SetHandGestures(false));
                    check(
                        "local-studio-mode",
                        E::SetGestureMode(GestureMode::StudioSixteen),
                    );
                    check("undo-local", E::LocalTransform(Composition::default()));
                    for (id, zoom, x, y) in [
                        ("Zoom out", 1, 0, 0),
                        ("Left", 2, -1, 0),
                        ("Right", 2, 1, 0),
                        ("Up", 2, 0, -1),
                        ("Down", 2, 0, 1),
                    ] {
                        check(
                            id,
                            E::LocalTransform(Composition {
                                zoom,
                                x,
                                y,
                                ..Default::default()
                            }),
                        );
                    }
                } else {
                    check("labs-group-framing", E::SetGroupFraming(true));
                    check("labs-reset-auto-framing", E::ResetAutoFraming);
                    check("gesture-rehearsal", E::SetGestureRehearsal(true));
                    for (id, mode) in [
                        ("gesture-mode-core3", GestureMode::CoreThree),
                        ("gesture-mode-all6", GestureMode::AllSix),
                        ("gesture-studio", GestureMode::StudioTen),
                        ("gesture-sixteen", GestureMode::StudioSixteen),
                    ] {
                        check(id, E::SetGestureMode(mode));
                    }
                }
                #[cfg(all(windows, feature = "pointer-test"))]
                for (id, expected) in clicks {
                    mouse_click(cx, window, &id).await;
                    assert_eq!(phonecam_ui::drain_effects(), [expected], "mouse {id}");
                    println!("mouse {id}");
                }
                continue;
            }
            if tab == Tab::Publish {
                let t = Composition::default();
                check("toggle-local-output", E::LocalOutput(true));
                check("read-driver", E::Webcam(Request::Refresh));
                check("driver-format-0", E::Webcam(Request::Format(0)));
                for (label, value) in [("−", Some(2)), ("+", Some(6)), ("Auto", None)] {
                    check(
                        &format!("driver-0-{label}"),
                        E::Webcam(Request::Adjust(0, value)),
                    );
                }
                for (id, next) in [
                    ("webcam-mirror", Composition { preview: true, ..t }),
                    ("mirror-private", Composition { preview: true, ..t }),
                    ("mirror-public", Composition { output: true, ..t }),
                    ("local-0", t),
                    ("rotate-local", Composition { rotation: 90, ..t }),
                    ("local-180", Composition { rotation: 180, ..t }),
                    ("local-270", Composition { rotation: 270, ..t }),
                    ("webcam-fit", Composition { fill: true, ..t }),
                    ("Zoom in", Composition { zoom: 1, ..t }),
                ] {
                    check(id, E::LocalTransform(next));
                }
                for (ratio, id) in ["Native", "16:9", "4:3", "1:1", "9:16"]
                    .into_iter()
                    .enumerate()
                {
                    check(
                        id,
                        E::LocalTransform(Composition {
                            ratio: ratio as u8,
                            ..t
                        }),
                    );
                }
                check("webcam-eco", E::SetPreviewEcoMode(true));
                check("webcam-reset", E::ResetWebcam);
                check("save-webcam", E::SaveWebcam);
                check("local-tracking", E::SetAutoFraming(true));
                check("local-gestures", E::SetHandGestures(true));
                check("local-wide", E::ResetAutoFraming);
                check("Blur", E::SetBackgroundMode(BackgroundMode::Blur));
                check(
                    "Studio",
                    E::SetBackgroundMode(BackgroundMode::Solid(0x163547)),
                );
                check(
                    "Green",
                    E::SetBackgroundMode(BackgroundMode::ChromaKey(0x00B140)),
                );
                check("webcam-studio-tab", E::SetTab(Tab::Studio));
                check("fullscreen", E::ToggleFocusPreview);
                check("stop-local", E::StopLocal);
            } else {
                use phonecam_media::VisionComputeMode;
                for (id, backend) in [
                    ("compute-pure-rust", VisionComputeMode::PureRustOnly),
                    ("compute-cpu", VisionComputeMode::CpuOnly),
                    ("compute-dml", VisionComputeMode::AutoDirectMl),
                ] {
                    check(id, E::SetVisionComputeMode(backend));
                }
                check(
                    "bg-mode-solid",
                    E::SetBackgroundMode(BackgroundMode::Solid(0x1E293B)),
                );
                check(
                    "bg-mode-chroma",
                    E::SetBackgroundMode(BackgroundMode::ChromaKey(0x00B140)),
                );
                check("webcam-studio-tab", E::SetTab(Tab::Publish));
                check("labs-load-cube-lut", E::LoadCustomLut);
                check("lut-studio-vignette", E::SetVignette(true));
                for &preset in LutPreset::all() {
                    check(
                        &format!("lut-{}", preset.display_name()),
                        E::SetLutFilter(preset),
                    );
                }
                check("bg-mode-blur", E::SetBackgroundMode(BackgroundMode::Blur));
                check("bg-mode-image", E::LoadBackgroundImage);
                check("labs-auto-framing", E::SetAutoFraming(true));
                check("labs-hand-gestures", E::SetHandGestures(true));
                check("labs-thirds-grid", E::SetShowThirdsGrid(true));
                check("labs-zebra-clipping", E::SetShowZebraClipping(true));
                check("labs-preview-eco", E::SetPreviewEcoMode(true));
                for fps in [15, 30] {
                    check(&format!("vision-fps-{fps}"), E::SetVisionMaxFps(fps));
                }
            }
            for &mode in ArOverlayMode::all() {
                let prefix = if tab == Tab::Studio {
                    "ar-overlay"
                } else {
                    "local-ar"
                };
                check(
                    &format!("{prefix}-{}", mode.display_name()),
                    E::SetArOverlayMode(mode),
                );
            }
            #[cfg(all(windows, feature = "pointer-test"))]
            for (id, expected) in clicks {
                mouse_click(cx, window, &id).await;
                assert_eq!(phonecam_ui::drain_effects(), [expected], "mouse {id}");
                println!("mouse {id}");
            }
        }
        // Follow real navigation transitions instead of only checking queued commands.
        window
            .update(cx, |v, _, cx| {
                v.set_tab(Tab::Publish);
                let i = v.inputs.as_mut().unwrap();
                i.transform = Composition::default();
                i.previous_transform = None;
                i.expanded = false;
                cx.notify();
            })
            .unwrap();
        #[cfg(all(windows, feature = "pointer-test"))]
        {
            // Wait for the Publish controls to replace Studio in the hit-test tree.
            for _ in 0..40 {
                if window
                    .read_with(cx, |v, _| v.pointer_bounds("camera-options").is_some())
                    .unwrap()
                {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(50))
                    .await;
            }
            assert!(window
                .read_with(cx, |v, _| v.pointer_bounds("camera-options").is_some())
                .unwrap());
        }
        for (id, expected) in [
            ("webcam-studio-tab", Some(E::SetTab(Tab::Studio))),
            ("webcam-studio-tab", Some(E::SetTab(Tab::Publish))),
            ("local-audio-tab", Some(E::SetTab(Tab::Audio))),
            ("local-audio-tab", Some(E::SetTab(Tab::Publish))),
            ("appearance", Some(E::ToggleAppearance)),
            ("appearance-cancel", Some(E::ToggleAppearance)),
            ("about", Some(E::ToggleAbout)),
            ("updates-modal-close", None),
            ("toggle-panel", Some(E::ToggleSidebar)),
            ("toggle-panel", Some(E::ToggleSidebar)),
            ("camera-options", None),
            ("camera-options", None),
            (
                "webcam-mirror",
                Some(E::LocalTransform(Composition {
                    preview: true,
                    ..Default::default()
                })),
            ),
            (
                "rotate-local",
                Some(E::LocalTransform(Composition {
                    preview: true,
                    rotation: 90,
                    ..Default::default()
                })),
            ),
            ("webcam-reset", Some(E::ResetWebcam)),
            ("fullscreen", Some(E::ToggleFocusPreview)),
            ("exit-full", Some(E::ToggleFocusPreview)),
        ] {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(250))
                .await;
            let (tab, hidden, expanded) = window
                .update(cx, |v, w, _| {
                    assert!(v.focus_control(id, w), "unreachable {id}");
                    (v.tab, v.sidebar_hidden, v.inputs.as_ref().unwrap().expanded)
                })
                .unwrap();
            #[cfg(all(windows, feature = "pointer-test"))]
            mouse_click(cx, window, id).await;
            #[cfg(not(all(windows, feature = "pointer-test")))]
            handle
                .update(cx, |_, w, cx| {
                    w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx)
                })
                .unwrap();
            let actual = phonecam_ui::drain_effects();
            assert_eq!(actual.as_slice(), expected.as_slice(), "{id}");
            window
                .update(cx, |v, w, cx| {
                    if let Some(action) = actual.first() {
                        match action {
                            E::LocalTransform(next) => {
                                assert!(v.inputs.as_mut().unwrap().apply_view(*next))
                            }
                            E::ResetWebcam => assert!(v
                                .inputs
                                .as_mut()
                                .unwrap()
                                .apply_view(Composition::default())),
                            _ => assert!(v.apply_navigation(action, w)),
                        }
                        cx.notify();
                    }
                    let input = v.inputs.as_ref().unwrap();
                    match id {
                        "webcam-studio-tab" | "local-audio-tab" => assert_ne!(v.tab, tab),
                        "appearance" => assert!(v.appearance_open),
                        "appearance-cancel" => assert!(!v.appearance_open),
                        "about" => assert!(v.show_updates),
                        "updates-modal-close" => assert!(!v.show_updates),
                        "toggle-panel" => assert_ne!(v.sidebar_hidden, hidden),
                        "camera-options" => assert_ne!(input.expanded, expanded),
                        "webcam-mirror" => assert!(input.transform.preview),
                        "rotate-local" => assert_eq!(input.transform.rotation, 90),
                        "webcam-reset" => assert_eq!(input.transform, Composition::default()),
                        "fullscreen" => assert!(v.focus_preview),
                        "exit-full" => assert!(!v.focus_preview),
                        _ => unreachable!(),
                    }
                    assert!(input.preview_only && !input.published);
                })
                .unwrap();
            #[cfg(all(windows, feature = "pointer-test"))]
            println!("mouse {id}");
            tested += 1;
        }
        println!("Verified {tested} isolated webcam and Studio actions");
        cx.update(|cx| cx.quit()).unwrap();
    })
    .detach();
}

/// Dispatch to the GPUI hit-test tree in the synthetic window only.
/// Scroll the actual viewport instead of activating off-screen handlers.
#[cfg(all(windows, feature = "pointer-test"))]
async fn mouse_click(cx: &mut gpui::AsyncApp, window: gpui::WindowHandle<AppView>, id: &str) {
    use gpui::point;
    use windows::Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::ClientToScreen,
        UI::WindowsAndMessaging::{
            PostMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
        },
    };
    let handle = gpui::AnyWindowHandle::from(window);
    for _ in 0..65 {
        let (rect, mask) = window
            .read_with(cx, |v, _| v.pointer_bounds(id))
            .unwrap()
            .unwrap_or_else(|| panic!("Missing hit target {id}"));
        let position = rect.center();
        let clicked = handle
            .update(cx, |_, w, _| {
                let clip = mask.intersect(&Bounds::new(point(px(0.), px(0.)), w.viewport_size()));
                let visible = clip.contains(&position);
                let position = if visible {
                    position
                } else {
                    point(
                        position
                            .x
                            .clamp(clip.left() + px(2.), clip.right() - px(2.)),
                        clip.center().y,
                    )
                };
                let hwnd = HWND(phonecam_app::tray::hwnd_of(w).unwrap() as _);
                let scale = w.scale_factor();
                let mut pt = POINT {
                    x: (f32::from(position.x) * scale).round() as i32,
                    y: (f32::from(position.y) * scale).round() as i32,
                };
                let send = |msg, flags, pt: POINT| {
                    let coords = LPARAM(((pt.x & 65535) | (pt.y << 16)) as isize);
                    // SAFETY: the current synthetic test window owns this live handle.
                    // Only value-only mouse messages are posted, with no pointers.
                    unsafe { PostMessageW(Some(hwnd), msg, WPARAM(flags), coords).unwrap() }
                };
                send(WM_MOUSEMOVE, 0, pt);
                if visible {
                    send(WM_LBUTTONDOWN, 1, pt);
                    send(WM_LBUTTONUP, 0, pt);
                } else {
                    // SAFETY: pt is writable stack storage and hwnd is live during update.
                    assert!(unsafe { ClientToScreen(hwnd, &mut pt) }.as_bool());
                    let delta = if rect.center().y < clip.center().y {
                        120i16
                    } else {
                        -120
                    };
                    send(WM_MOUSEWHEEL, (delta as u16 as usize) << 16, pt);
                }
                visible
            })
            .unwrap();
        cx.background_executor()
            .timer(std::time::Duration::from_millis(80))
            .await;
        if clicked {
            return;
        }
    }
    panic!("Cannot scroll to {id}");
}
