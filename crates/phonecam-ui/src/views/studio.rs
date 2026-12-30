//! Source selection and monitoring. This module never opens a camera.
use super::{
    push_effect,
    widgets::{Button, FocusContext, Slider},
    AppView, SideEffect,
};
use crate::theme::{Accent, Fonts, Text, SHELL};
use gpui::{div, img, prelude::*, px, AnyElement};
use std::sync::{Arc, OnceLock};

pub(super) const MIRROR_HELP: &str =
    "Mirror preview flips only your view. Mirror output flips the video sent to other apps.";
pub(super) const ANGLES: [u32; 4] = [0, 90, 180, 270];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Format(usize),
    Adjust(usize, Option<i32>),
    Refresh,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Composition {
    pub preview: bool,
    pub output: bool,
    pub rotation: u32,
    pub ratio: u8,
    pub zoom: u8,
    pub x: i8,
    pub y: i8,
    pub fill: bool,
}
impl Composition {
    pub fn valid(&self) -> bool {
        matches!(self.rotation, 0 | 90 | 180 | 270)
            && self.ratio <= 4
            && self.zoom <= 4
            && (-4..=4).contains(&self.x)
            && (-4..=4).contains(&self.y)
    }
    pub fn fit(self) -> gpui::ObjectFit {
        if self.fill {
            gpui::ObjectFit::Cover
        } else {
            gpui::ObjectFit::Contain
        }
    }
}
pub struct Property {
    pub label: &'static str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub value: i32,
    pub auto: bool,
    pub caps: i32,
}

#[derive(Default)]
pub struct Driver {
    pub modes: Vec<String>,
    pub requested: Option<usize>,
    pub active: Option<usize>,
    pub actual: String,
    pub properties: Vec<(usize, Property)>,
    pub warning: Option<&'static str>,
}

#[derive(Default)]
pub struct Inputs {
    pub driver: Driver,
    pub cadence: Option<(f32, f32)>,
    pub expanded: bool,
    pub names: Vec<String>,
    pub generation: u64,
    pub scanning: bool,
    pub message: Option<String>,
    pub selected: Option<String>,
    pub stopping: bool,
    pub published: bool,
    pub preview_only: bool,
    pub transform: Composition,
    pub previous_transform: Option<Composition>,
    pub feedback: Option<String>,
}

impl Inputs {
    /// Keep undo meaningful when a user presses the already-selected preset.
    pub fn apply_view(&mut self, next: Composition) -> bool {
        if !next.valid() || next == self.transform {
            return false;
        }
        self.previous_transform = Some(self.transform);
        self.transform = next;
        true
    }
}

#[test]
fn camera_view_undo_survives_repeat_and_invalid_changes() {
    let mut inputs = Inputs::default();
    let original = inputs.transform;
    let mirrored = Composition {
        preview: true,
        ..original
    };
    assert!(inputs.apply_view(mirrored));
    assert!(!inputs.apply_view(mirrored));
    assert!(!inputs.apply_view(Composition {
        rotation: 35,
        ..original
    }));
    assert!(inputs.apply_view(inputs.previous_transform.unwrap()));
    assert_eq!(inputs.transform, original);
    assert_eq!(inputs.previous_transform, Some(mirrored));
}

pub fn mark(size: f32) -> impl IntoElement {
    static LOGO: OnceLock<Arc<gpui::Image>> = OnceLock::new();
    img(LOGO
        .get_or_init(|| {
            Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                include_bytes!("../../../../assets/camwisp.png").to_vec(),
            ))
        })
        .clone())
    .size(px(size))
}

pub fn button(
    b: Button,
    id: &'static str,
    effect: SideEffect,
    focus: &mut FocusContext<'_>,
) -> Button {
    b.id(id)
        .focus_with(Some(focus), id)
        .on_click(move |_, _| push_effect(effect.clone()))
}

pub(super) fn mic_stage(state: &super::AppState, focus: &mut FocusContext<'_>) -> AnyElement {
    use super::state::MicPhase;
    use phonecam_media::voice::VoiceSettings;
    let live = state.mic_phase == MicPhase::Live;
    let status = match state.mic_phase {
        MicPhase::Live => "Microphone live",
        MicPhase::Starting => "Starting microphone…",
        MicPhase::Stopping => "Stopping microphone…",
        MicPhase::Off if state.mic_error.is_some() => "Microphone unavailable",
        MicPhase::Off => "Microphone off",
    };
    let current = state.settings.voice;
    let preset = VoiceSettings::PRESETS
        .iter()
        .find(|(_, v)| *v == current)
        .map_or("Custom", |(label, _)| *label);
    let mut row = div().flex().flex_wrap().gap(px(8.));
    for (id, (name, v)) in [
        "stage-dry",
        "stage-clean",
        "stage-studio",
        "stage-radio",
        "stage-robot",
    ]
    .into_iter()
    .zip(VoiceSettings::PRESETS)
    {
        row = row.child(button(
            Button::ghost(name).selected(v == current),
            id,
            SideEffect::SetVoice(v),
            focus,
        ));
    }
    let description = if live {
        if state.settings.audio_output_device.is_some() {
            "Sending processed audio to your selected output."
        } else {
            "Meter only. Choose a destination to send audio."
        }
    } else {
        "Choose a voice preset, then start the microphone in Audio."
    };
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .p(px(24.))
        .bg(SHELL.stage)
        .rounded_lg()
        .items_center()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(450.))
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(div().text_color(Accent::main()).child("PC microphone"))
                .child(
                    div()
                        .font(Fonts::display())
                        .text_size(px(28.))
                        .text_color(Text::PRIMARY)
                        .child(status),
                )
                .child(div().text_color(Text::BODY).child(description))
                .child(super::panels_leaf::audio_vu_row(
                    state.pc_level,
                    live,
                    "Processed level",
                ))
                .child(
                    div()
                        .mt(px(10.))
                        .text_color(Text::MUTED)
                        .child(format!("Voice preset · {preset}")),
                )
                .child(row),
        )
        .into_any_element()
}

pub fn stage(view: &AppView, focus: &mut FocusContext<'_>) -> AnyElement {
    let Some(input) = view.inputs.as_ref() else {
        return div().into_any_element();
    };
    let active = input.selected.is_some();
    let mut canvas = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .relative()
        .items_center()
        .justify_center()
        .bg(SHELL.stage)
        .rounded_lg()
        .overflow_hidden();
    if active {
        canvas = match &view.preview_image {
            Some(frame) if !input.stopping => canvas.child(
                img(frame.clone())
                    .object_fit(input.transform.fit())
                    .size_full(),
            ),
            _ => canvas.child(if input.stopping {
                "Stopping camera…"
            } else {
                "Opening camera…"
            }),
        };
        if !input.stopping && view.preview_image.is_some() {
            canvas = canvas.child(super::preview::stage_gesture_feedback(&view.state));
        }
        return canvas.into_any_element();
    }
    let mut choices = div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(px(592.))
        .gap(px(20.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .font(Fonts::display())
                        .text_size(px(30.))
                        .text_color(Text::PRIMARY)
                        .child("Choose a camera"),
                )
                .child(
                    div()
                        .text_color(Text::MUTED)
                        .child("Select a source before sharing video with another app."),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(px(18.))
                .border_y_1()
                .border_color(SHELL.border)
                .child(
                    div()
                        .id("source-android-description")
                        .cursor_pointer()
                        .on_click(|_, _, _| push_effect(SideEffect::UseAndroid))
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(
                            div()
                                .font(Fonts::display())
                                .text_size(px(17.))
                                .child("Android phone"),
                        )
                        .child(
                            div()
                                .text_color(Text::MUTED)
                                .child("Pair over Wi-Fi or connect with a USB cable."),
                        ),
                )
                .child(button(
                    Button::primary("Connect phone"),
                    "source-android",
                    SideEffect::UseAndroid,
                    focus,
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font(Fonts::display())
                        .text_size(px(17.))
                        .child("Webcam list"),
                )
                .child(button(
                    Button::ghost(if input.scanning {
                        "Searching…"
                    } else {
                        "Refresh"
                    })
                    .disabled(input.scanning),
                    "source-refresh",
                    SideEffect::RefreshInputs,
                    focus,
                )),
        );
    if let Some(msg) = &input.message {
        choices = choices.child(div().text_color(Text::BODY).child(msg.clone()));
    }
    if input.names.is_empty() && !input.scanning {
        choices = choices.child(
            div()
                .text_color(Text::MUTED)
                .child("Connect a webcam or start NVIDIA Broadcast, then refresh."),
        );
    }
    for (i, name) in input.names.iter().enumerate() {
        let id = format!("local-source-{i}");
        let generation = input.generation;
        choices = choices.child(
            div()
                .flex()
                .gap(px(16.))
                .items_center()
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .child(
                    Button::new("Start preview")
                        .id(id.clone())
                        .focus_with(Some(focus), &id)
                        .on_click(move |_, _| push_effect(SideEffect::StartLocal(i, generation))),
                ),
        );
    }
    let output = div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .w(px(216.))
        .flex_shrink_0()
        .child(mark(56.))
        .child(
            div()
                .font(Fonts::display())
                .text_size(px(20.))
                .child("CamWisp Camera"),
        )
        .child(div().text_color(Text::MUTED).line_height(px(22.)).child(
            "Start a private preview, then turn output on to share video in Zoom, Teams or OBS.",
        ))
        .child(div().text_color(Accent::main()).child("Video is off"));
    div()
        .id("input-scroll")
        .flex_1()
        .min_h_0()
        .min_w_0()
        .size_full()
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .min_h_full()
                .items_center()
                .justify_center()
                .p(px(32.))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(48.))
                        .w_full()
                        .max_w(px(896.))
                        .child(choices)
                        .child(
                            div()
                                .pl(px(32.))
                                .border_l_1()
                                .border_color(SHELL.border)
                                .child(output),
                        ),
                ),
        )
        .into_any_element()
}

pub fn toolbar(view: &AppView, focus: &mut FocusContext<'_>) -> AnyElement {
    let active = view.inputs.as_ref().is_some_and(|i| i.selected.is_some());
    let mut bar = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(22.))
        .flex_wrap()
        .min_h(px(64.))
        .py(px(8.))
        .flex_shrink_0()
        .bg(SHELL.panel)
        .border_b_1()
        .border_color(SHELL.border)
        .child(mark(28.))
        .child(
            div()
                .font(Fonts::display())
                .text_size(px(18.))
                .child("CamWisp"),
        );
    if let Some(input) = &view.inputs {
        let mut source = div().flex_1().min_w_0();
        if let Some(name) = &input.selected {
            let vcam_ok = view.state.vcam_registered();
            let status = if input.stopping {
                "Stopping…"
            } else if input.published && vcam_ok {
                "Output on"
            } else if !input.preview_only && input.message.is_some() {
                "Output error"
            } else if !input.preview_only && !vcam_ok {
                "Driver missing"
            } else if view.preview_image.is_some() {
                "Preview only"
            } else {
                "Starting…"
            };
            let status_color = if !input.preview_only && (!vcam_ok || input.message.is_some()) {
                crate::theme::Status::WARN_TEXT
            } else {
                Text::PRIMARY
            };
            source = source
                .min_w(px(148.))
                .ml(px(12.))
                .flex()
                .flex_col()
                .child(div().text_color(status_color).child(status))
                .child(div().truncate().text_color(Text::BODY).child(name.clone()));
        }
        bar = bar.child(source);
        if active {
            let preview = input.transform.preview;
            let studio = view.tab == super::Tab::Studio;
            bar = bar
                .child(button(
                    Button::ghost(if studio { "Video" } else { "Studio" }),
                    "webcam-studio-tab",
                    SideEffect::SetTab(if studio {
                        super::Tab::Publish
                    } else {
                        super::Tab::Studio
                    }),
                    focus,
                ))
                .child(button(
                    Button::ghost(if preview { "Mirrored" } else { "Mirror" }).selected(preview),
                    "webcam-mirror",
                    SideEffect::LocalTransform(Composition {
                        preview: !preview,
                        ..input.transform
                    }),
                    focus,
                ))
                .child(button(
                    Button::ghost("Reset framing"),
                    "webcam-reset",
                    SideEffect::ResetWebcam,
                    focus,
                ))
                .child(button(
                    Button::danger("Stop camera").disabled(input.stopping),
                    "stop-local",
                    SideEffect::StopLocal,
                    focus,
                ));
        }
    } else {
        #[cfg(windows)]
        {
            bar = bar.child(button(
                Button::new("Switch input"),
                "switch-input",
                SideEffect::ChooseInput,
                focus,
            ));
        }
        bar = bar.child(div().flex_1());
    }
    #[cfg(windows)]
    if view.state.mic_phase != super::state::MicPhase::Off {
        bar = bar.child(button(
            Button::danger("Stop mic"),
            "stop-pc-mic",
            SideEffect::StartPcMic(false),
            focus,
        ));
    }
    #[cfg(windows)]
    if view.inputs.is_some() {
        let audio = view.tab == super::Tab::Audio;
        bar = bar.child(button(
            Button::ghost(if audio { "Video" } else { "Audio" }),
            "local-audio-tab",
            SideEffect::SetTab(if audio {
                super::Tab::Publish
            } else {
                super::Tab::Audio
            }),
            focus,
        ));
    }
    bar = bar.child(button(
        Button::ghost("Appearance").selected(view.appearance_open),
        "appearance",
        SideEffect::ToggleAppearance,
        focus,
    ));
    if view.inputs.is_some() {
        bar = bar.child(button(
            Button::ghost(
                if matches!(view.state.update_status, super::UpdateStatus::Available(_)) {
                    "Update available"
                } else {
                    "About"
                },
            ),
            "about",
            SideEffect::ToggleAbout,
            focus,
        ));
    }
    if active || view.inputs.is_none() {
        bar = bar.child(button(
            Button::ghost(if view.sidebar_hidden {
                "Show panel"
            } else {
                "Hide panel"
            }),
            "toggle-panel",
            SideEffect::ToggleSidebar,
            focus,
        ));
        let in_camera_panel = view.inputs.is_none()
            && view.tab == super::Tab::Capture
            && !view.sidebar_hidden
            && view.state.has_camera_picture()
            && view.state.settings.preview_enabled;
        if view.preview_image.is_some() && !in_camera_panel {
            bar = bar.child(button(
                Button::new("Full screen"),
                "fullscreen",
                SideEffect::ToggleFocusPreview,
                focus,
            ));
        }
    }
    bar.into_any_element()
}

fn driver_panel(input: &Inputs, focus: &mut FocusContext<'_>) -> AnyElement {
    let driver = &input.driver;
    let mut panel = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .text_color(Text::BODY)
        .child(format!(
            "Requested · {}",
            driver
                .requested
                .and_then(|i| driver.modes.get(i))
                .map_or("Auto", String::as_str)
        ))
        .child(format!("Negotiated · {}", driver.actual))
        .child(div().font(super::widgets::numeric_font(Fonts::MONO)).child(
            input.cadence.map_or_else(|| "Measuring frame rate...".to_owned(), |(source,preview)| {
                format!("Input {source:.1} / Preview {preview:.1} fps")
            })
        ))
        .child("Last 2 seconds. Input counts camera samples. Preview counts frames sent to the window.")
        .children(
            driver
                .warning
                .map(|text| div().text_color(Accent::main()).child(text)),
        )
        .child(button(
            Button::ghost("Read current values"),
            "read-driver",
            SideEffect::Webcam(Request::Refresh),
            focus,
        ));
    if driver.properties.is_empty() {
        panel = panel.child("No adjustable controls reported by this driver.");
    }
    for (index, p) in &driver.properties {
        let mut row = div().flex().flex_wrap().gap(px(6.));
        for (label, value, show) in [
            ("−", Some(p.value.saturating_sub(p.step)), p.caps & 2 != 0),
            ("+", Some(p.value.saturating_add(p.step)), p.caps & 2 != 0),
            ("Auto", None, p.caps & 1 != 0),
            ("Manual", Some(p.value), p.auto && p.caps & 2 != 0),
        ] {
            if !show {
                continue;
            }
            let id = format!("driver-{index}-{label}");
            let action = Request::Adjust(*index, value);
            row =
                row.child(
                    Button::new(label)
                        .selected(value.is_none() && p.auto)
                        .disabled(value.is_some_and(|v| {
                            v < p.min || v > p.max || (p.auto && label != "Manual")
                        }))
                        .id(id.clone())
                        .focus_with(Some(focus), &id)
                        .on_click(move |_, _| push_effect(SideEffect::Webcam(action))),
                );
        }
        panel = panel
            .child(format!(
                "{} · {}  ({} to {}, step {})",
                p.label, p.value, p.min, p.max, p.step
            ))
            .child(row);
    }
    if !driver.modes.is_empty() {
        panel = panel.child("Capture formats");
        for (index, label) in driver.modes.iter().enumerate() {
            let id = format!("driver-format-{index}");
            panel = panel.child(
                Button::new(label.clone())
                    .selected(driver.active == Some(index))
                    .id(id.clone())
                    .focus_with(Some(focus), &id)
                    .on_click(move |_, _| push_effect(SideEffect::Webcam(Request::Format(index)))),
            );
        }
    }
    panel.into_any_element()
}

pub(crate) fn quick_background_modes() -> [(&'static str, Option<phonecam_media::BackgroundMode>); 4]
{
    [
        ("Off", None),
        ("Blur", Some(phonecam_media::BackgroundMode::Blur)),
        (
            "Studio",
            Some(phonecam_media::BackgroundMode::Solid(
                super::panels::STUDIO_DARK_BG,
            )),
        ),
        (
            "Green",
            Some(phonecam_media::BackgroundMode::ChromaKey(
                super::panels::CHROMA_KEY_GREEN_BG,
            )),
        ),
    ]
}

pub fn output_panel(
    view: &AppView,
    focus: &mut FocusContext<'_>,
    entity: gpui::Entity<AppView>,
) -> AnyElement {
    let Some(input) = view.inputs.as_ref() else {
        return div().into_any_element();
    };
    let t = input.transform;
    let Composition {
        preview,
        output,
        rotation,
        ..
    } = t;
    let preview_only = input.preview_only;
    let settings = &view.state.settings;
    let vcam_registered = view.state.vcam_registered();
    let live = view
        .inputs
        .as_ref()
        .is_some_and(|s| s.published && !s.stopping && vcam_registered);
    let writing_unregistered = view
        .inputs
        .as_ref()
        .is_some_and(|s| !s.preview_only && s.published && !s.stopping && !vcam_registered);
    div()
        .id("local-output-panel")
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(18.))
        .p(px(24.))
        .w(px(300.))
        .flex_shrink_0()
        .bg(SHELL.panel)
        .rounded_lg()
        .child(
            div()
                .font(Fonts::display())
                .text_size(px(19.))
                .child("Video output"),
        )
        .child(
            div()
                .text_color(if live {
                    Accent::main()
                } else if !preview_only && (!vcam_registered || input.message.is_some()) {
                    crate::theme::Status::WARN_TEXT
                } else {
                    Accent::main()
                })
                .child(if live {
                    "CamWisp Camera"
                } else if writing_unregistered || (!preview_only && !vcam_registered) {
                    "Virtual camera not registered"
                } else {
                    "Preview"
                }),
        )
        .child(
            div()
                .line_height(px(22.))
                .text_color(Text::BODY)
                .child(if live {
                    "Choose CamWisp Camera in your video app. Manage your microphone in Audio."
                } else if preview_only {
                    "Only you can see the preview. Turn output on to send video to CamWisp Camera."
                } else if !vcam_registered {
                    "Frames are ready, but CamWisp Camera is not registered in Windows yet."
                } else {
                    "Waiting for video. If output stays unavailable, close other copies of CamWisp."
                }),
        )
        .when(!live && !preview_only, |el| {
            el.children(input.message.as_ref().map(|msg| {
                div()
                    .line_height(px(18.))
                    .text_size(px(crate::theme::Type::XS))
                    .text_color(crate::theme::Status::WARN_TEXT)
                    .child(msg.clone())
            }))
        })
        .when(!vcam_registered, |el| {
            el.child(button(
                Button::primary("Register Virtual Camera"),
                "local-repair-vcam",
                SideEffect::RestartVcam,
                focus,
            ))
        })
        .child(
            div()
                .mt(px(8.))
                .pt(px(16.))
                .border_t_1()
                .border_color(SHELL.border)
                .child("Open Studio to adjust effects. Stop the camera to switch inputs."),
        )
        .child(button(
            Button::new(if preview_only {
                "Turn output on"
            } else {
                "Pause output"
            })
            .disabled(view.inputs.as_ref().is_some_and(|s| s.stopping)),
            "toggle-local-output",
            SideEffect::LocalOutput(preview_only),
            focus,
        ))
        .when(!input.driver.actual.is_empty(), |el| {
            let handle = entity.clone();
            el.child(input.driver.actual.clone())
                .child(
                    Button::ghost(if input.expanded {
                        "Hide camera settings"
                    } else {
                        "Camera settings"
                    })
                    .id("camera-options")
                    .focus_with(Some(focus), "camera-options")
                    .on_click(move |_, cx| {
                        handle.update(cx, |v, cx| {
                            if let Some(input) = &mut v.inputs {
                                input.expanded = !input.expanded;
                                cx.notify();
                            }
                        })
                    }),
                )
                .when(input.expanded, |el| el.child(driver_panel(input, focus)))
        })
        .child(div().h(px(1.)).bg(SHELL.border))
        .child(
            div()
                .text_size(px(17.))
                .font(Fonts::display())
                .child("Framing"),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(Text::MUTED)
                .child(MIRROR_HELP),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(button(
                    Button::new("Mirror preview").selected(preview),
                    "mirror-private",
                    SideEffect::LocalTransform(Composition {
                        preview: !preview,
                        ..t
                    }),
                    focus,
                ))
                .child(button(
                    Button::new("Mirror output").selected(output),
                    "mirror-public",
                    SideEffect::LocalTransform(Composition {
                        output: !output,
                        ..t
                    }),
                    focus,
                ))
                .children(
                    ANGLES
                        .into_iter()
                        .zip(["local-0", "rotate-local", "local-180", "local-270"])
                        .map(|(angle, id)| {
                            button(
                                Button::new(format!("{angle}°")).selected(rotation == angle),
                                id,
                                SideEffect::LocalTransform(Composition {
                                    rotation: angle,
                                    ..t
                                }),
                                focus,
                            )
                        }),
                )
                .children(input.previous_transform.map(|old| {
                    button(
                        Button::ghost("Undo view"),
                        "undo-local",
                        SideEffect::LocalTransform(old),
                        focus,
                    )
                })),
        )
        .child(
            div().flex().flex_wrap().gap(px(6.)).children(
                ["Native", "16:9", "4:3", "1:1", "9:16"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, label)| {
                        button(
                            Button::new(label).selected(t.ratio == i as u8),
                            label,
                            SideEffect::LocalTransform(Composition {
                                ratio: i as u8,
                                ..t
                            }),
                            focus,
                        )
                    }),
            ),
        )
        .child(button(
            Button::ghost(if t.fill {
                "Fit preview"
            } else {
                "Fill preview"
            }),
            "webcam-fit",
            SideEffect::LocalTransform(Composition { fill: !t.fill, ..t }),
            focus,
        ))
        .child(format!("Digital crop · {:.2}×", 1.0 + t.zoom as f32 * 0.25))
        .child(
            div().flex().flex_wrap().gap(px(6.)).children(
                [
                    (
                        "Zoom out",
                        Composition {
                            zoom: t.zoom.saturating_sub(1),
                            ..t
                        },
                    ),
                    (
                        "Zoom in",
                        Composition {
                            zoom: t.zoom + 1,
                            ..t
                        },
                    ),
                    ("Left", Composition { x: t.x - 1, ..t }),
                    ("Right", Composition { x: t.x + 1, ..t }),
                    ("Up", Composition { y: t.y - 1, ..t }),
                    ("Down", Composition { y: t.y + 1, ..t }),
                ]
                .into_iter()
                .map(|(label, next)| {
                    button(
                        Button::ghost(label).disabled(
                            !next.valid()
                                || next == t
                                || (t.zoom == 0 && t.ratio == 0 && next.zoom == 0),
                        ),
                        label,
                        SideEffect::LocalTransform(next),
                        focus,
                    )
                }),
            ),
        )
        .child(button(
            Button::ghost("Save view for this camera"),
            "save-webcam",
            SideEffect::SaveWebcam,
            focus,
        ))
        .child(button(
            Button::new("Eco preview").selected(settings.preview_eco_mode),
            "webcam-eco",
            SideEffect::SetPreviewEcoMode(!settings.preview_eco_mode),
            focus,
        ))
        .child(button(
            Button::new(if settings.auto_framing {
                "Stop face tracking"
            } else {
                "Track face"
            }),
            "local-tracking",
            SideEffect::SetAutoFraming(!settings.auto_framing),
            focus,
        ))
        .child(button(
            Button::new(if settings.hand_gestures {
                "Disable hand gestures"
            } else {
                "Enable hand gestures"
            }),
            "local-gestures",
            SideEffect::SetHandGestures(!settings.hand_gestures),
            focus,
        ))
        .when(settings.hand_gestures, |el| {
            let sixteen = settings.gesture_mode == phonecam_media::GestureMode::StudioSixteen;
            el.child(button(
                Button::new(if sixteen {
                    "Switch to Studio 10"
                } else {
                    "Try Studio 16"
                }),
                "local-studio-mode",
                SideEffect::SetGestureMode(if sixteen {
                    phonecam_media::GestureMode::StudioTen
                } else {
                    phonecam_media::GestureMode::StudioSixteen
                }),
                focus,
            ))
            .child(
                div()
                    .text_color(Text::BODY)
                    .child("Hold V for zoom, shaka to reset. Focus stays with your webcam."),
            )
            .child(
                Button::ghost(if view.gesture_ref_expanded {
                    "Hide gesture guide"
                } else {
                    "Show gesture guide"
                })
                .id("local-guide")
                .focus_with(Some(focus), "local-guide")
                .on_click(move |_, app| {
                    entity.update(app, |v, cx| {
                        v.gesture_ref_expanded = !v.gesture_ref_expanded;
                        cx.notify();
                    })
                }),
            )
            .when(view.gesture_ref_expanded, |el| {
                el.child(super::panels::local_guide(settings.gesture_mode))
            })
            .children(
                view.inputs
                    .as_ref()
                    .and_then(|i| i.feedback.as_deref())
                    .map(super::preview::clean_gesture_text)
                    .filter(|t| !t.is_empty())
                    .map(|t| {
                        let color = if super::preview::is_guidance_gesture_label(&t) {
                            crate::theme::Tone::Warn.overlay_fg()
                        } else {
                            crate::theme::Tone::Ok.overlay_fg()
                        };
                        div().text_color(color).child(t)
                    }),
            )
        })
        .child(button(
            Button::ghost("Reset framing"),
            "local-wide",
            SideEffect::ResetAutoFraming,
            focus,
        ))
        .child(
            div()
                .text_size(px(17.))
                .font(Fonts::display())
                .child("Background"),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .children(quick_background_modes().into_iter().map(|(label, mode)| {
                    button(
                        Button::new(label).selected(if settings.portrait_blur {
                            mode == Some(settings.background_mode)
                        } else {
                            mode.is_none()
                        }),
                        label,
                        mode.map(SideEffect::SetBackgroundMode).unwrap_or(
                            SideEffect::SetPortraitBlur(false, settings.portrait_blur_intensity),
                        ),
                        focus,
                    )
                }))
                .child(button(
                    Button::new(
                        settings
                            .background_image_name
                            .clone()
                            .unwrap_or_else(|| "Image...".to_string()),
                    )
                    .selected(
                        settings.portrait_blur
                            && settings.background_mode == phonecam_media::BackgroundMode::Image,
                    ),
                    "bg-mode-image",
                    SideEffect::LoadBackgroundImage,
                    focus,
                ))
                .children(settings.background_image_name.as_ref().map(|_| {
                    button(
                        Button::ghost("Clear"),
                        "clear-bg-image",
                        SideEffect::ClearBackgroundImage,
                        focus,
                    )
                })),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(super::panels::bg_status_card(&view.state))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(Text::MUTED)
                        .child("Processed locally on preview and virtual camera."),
                ),
        )
        .child(
            div()
                .text_size(px(17.))
                .font(Fonts::display())
                .child("Accessories"),
        )
        .child(div().flex().flex_wrap().gap(px(8.)).children(
            phonecam_media::ArOverlayMode::all().iter().map(|&mode| {
                let id = format!("local-ar-{}", mode.display_name());
                Button::new(mode.display_name())
                    .selected(mode == settings.ar_overlay_mode)
                    .id(id.clone())
                    .focus_with(Some(focus), &id)
                    .on_click(move |_, _| push_effect(SideEffect::SetArOverlayMode(mode)))
            }),
        ))
        .child(div().flex_shrink_0().h(px(20.)))
        .into_any_element()
}

pub fn appearance(
    view: &AppView,
    focus: &mut FocusContext<'_>,
    entity: gpui::Entity<AppView>,
) -> AnyElement {
    let hue = view.draft_hue;
    let family = view.draft_font.clone();
    let slider_entity = entity.clone();
    let mut palette = div().flex().items_center().gap(px(10.));
    for (name, color) in [
        ("Mint", 174),
        ("Sky", 213),
        ("Iris", 263),
        ("Rose", 338),
        ("Amber", 36),
    ] {
        let target = entity.clone();
        palette = palette.child(
            Button::new(name)
                .id(name)
                .selected(hue == color)
                .focus_with(Some(focus), name)
                .on_click(move |_, app| {
                    target.update(app, |v, cx| {
                        v.draft_hue = color;
                        cx.notify();
                    })
                }),
        );
    }
    let mut fonts = div().id("font-picker").flex().flex_wrap().gap(px(6.));
    for (i, font) in view.fonts.iter().enumerate() {
        let target = entity.clone();
        let font = font.clone();
        let id = format!("font-{i}");
        fonts = fonts.child(
            Button::new(font.clone())
                .id(id.clone())
                .selected(font == family)
                .focus_with(Some(focus), &id)
                .on_click(move |_, app| {
                    target.update(app, |v, cx| {
                        v.draft_font = font.clone();
                        cx.notify();
                    })
                }),
        );
    }
    let reset = entity.clone();
    div()
        .absolute()
        .inset_0()
        .bg(gpui::black().alpha(0.62))
        .flex()
        .items_center()
        .justify_center()
        .occlude()
        .child(
            div()
                .flex()
                .flex_col()
                .w(px(500.))
                .max_h_full()
                .gap(px(16.))
                .p(px(24.))
                .rounded_xl()
                .bg(SHELL.panel)
                .child(
                    div()
                        .font(Fonts::display())
                        .text_size(px(21.))
                        .child("Appearance"),
                )
                .child(
                    div()
                        .text_color(Accent::main())
                        .child(format!("Accent color   {hue}°")),
                )
                .child(palette)
                .child(
                    Slider::new("accent-hue", hue as f32, 0., 359.)
                        .step(1.)
                        .focus_with(Some(focus), "accent-hue")
                        .on_change(move |x, _, app| {
                            slider_entity.update(app, |v, cx| {
                                v.draft_hue = x.round() as u16;
                                cx.notify();
                            })
                        }),
                )
                .child(div().truncate().child(format!("Interface font   {family}")))
                .child(fonts)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            Button::ghost("Reset")
                                .id("appearance-reset")
                                .focus_with(Some(focus), "appearance-reset")
                                .on_click(move |_, app| {
                                    reset.update(app, |v, cx| {
                                        v.draft_hue = 174;
                                        v.draft_font = "Inter".into();
                                        cx.notify();
                                    })
                                }),
                        )
                        .child(div().flex_1())
                        .child(button(
                            Button::new("Cancel"),
                            "appearance-cancel",
                            SideEffect::ToggleAppearance,
                            focus,
                        ))
                        .child(button(
                            Button::primary("Save"),
                            "appearance-save",
                            SideEffect::SaveAppearance(hue, family),
                            focus,
                        )),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_background_modes_match_studio_panel_constants() {
        let modes = quick_background_modes();
        assert_eq!(modes[0], ("Off", None));
        assert_eq!(
            modes[1],
            ("Blur", Some(phonecam_media::BackgroundMode::Blur))
        );
        assert_eq!(
            modes[2],
            (
                "Studio",
                Some(phonecam_media::BackgroundMode::Solid(
                    super::super::panels::STUDIO_DARK_BG
                ))
            )
        );
        assert_eq!(
            modes[3],
            (
                "Green",
                Some(phonecam_media::BackgroundMode::ChromaKey(
                    super::super::panels::CHROMA_KEY_GREEN_BG
                ))
            )
        );
        assert_eq!(super::super::panels::STUDIO_DARK_BG, 0x001E293B);
        assert_eq!(super::super::panels::CHROMA_KEY_GREEN_BG, 0x0000B140);
    }
}
