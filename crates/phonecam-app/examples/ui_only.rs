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
                        if std::env::args().any(|s| s == "--monitor" || s == "--fullscreen") {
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
            let mut check = |id: &str, expected: SideEffect| {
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
            println!("{key} -> {actual:?}, activation -> {target:?}");
        }
        println!(
            "PASS: {tested} Enter/Space actions, tab shortcuts, keyboard activation, audio routing, voice, LUTs and toolbar"
        );
        cx.update(|cx| cx.quit()).unwrap();
    })
    .detach();
}
