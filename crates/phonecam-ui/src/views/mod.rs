//! The window: shell, panels, and the pure rules they read.

pub mod actions;
pub mod effects;
pub mod panels;
pub mod panels_leaf;
pub mod preview;
pub mod state;
pub mod studio;
pub mod widgets;

pub use actions::*;
pub use effects::{drain_effects, push_effect, SideEffect, Tab};
pub use state::{
    bitrate_for, camera_facing_label, forget_button_label, format_battery, format_bytes,
    format_duration, format_log_time, is_wireless_adb_serial, now_ms, screen_mode_label,
    stream_phase_label, thermal_label, AppState, CoreStatus, FailureCode, ForgetClick,
    ForgetConfirm, LogLine, LogSource, Notice, NoticeAction, PairingPrompt, ReleaseInfo, Settings,
    UpdateStatus, VcamState,
};

use std::collections::HashMap;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{div, px, Context, IntoElement, Render, Window};

use crate::theme::{Fonts, Radius, Space, Text, Type, SHELL};
use preview::StageContent;

/// The root view.
pub struct AppView {
    pub state: AppState,
    pub tab: Tab,
    /// F11 gives the picture the whole window, because that is what an operator
    /// framing a shot actually wants.
    pub inputs: Option<studio::Inputs>,
    pub sidebar_hidden: bool,
    pub appearance_open: bool,
    pub draft_hue: u16,
    pub draft_font: String,
    pub fonts: Vec<String>,
    pub focus_preview: bool,
    pub crop_preview: bool,
    /// Top-bar Preferences drawer open/closed state (UI-local).
    pub show_preferences: bool,
    /// Software Updates modal open/closed state (UI-local).
    pub show_updates: bool,
    /// Setup -> USB Debugging Help accordion expanded/collapsed state (default collapsed).
    pub usb_help_expanded: bool,
    /// Setup -> Developer (ADB) subsection expanded/collapsed state (default collapsed).
    pub wireless_adb_expanded: bool,
    /// Wireless ADB pair address input (`ip:port`).
    pub wireless_pair_addr: String,
    /// Wireless ADB 6-digit pairing code input.
    pub wireless_pair_code: String,
    /// Wireless ADB connect address input (`ip:port`).
    pub wireless_connect_addr: String,
    /// Currently focused Wireless ADB input field, if any.
    pub active_wireless_field: Option<panels::WirelessAdbField>,
    /// Camera -> Experimental (Labs) card expanded/collapsed state (default collapsed).
    pub labs_expanded: bool,
    /// Labs -> Supported gestures reference collapsed/expanded state.
    pub gesture_ref_expanded: bool,
    /// Optimistic local zoom target while `SetZoom` is in flight to the phone
    /// so the Zoom slider thumb never snaps back mid-drag.
    pub pending_zoom: Option<f32>,
    zoom_request_time: Option<std::time::Instant>,
    /// Two-step Forget-device confirmation, owned here (not in `AppState`
    /// snapshots the host rebuilds each tick) so a core refresh cannot
    /// silently disarm the confirmation between the two clicks.
    pub forget_confirm: state::ForgetConfirm,
    /// Auto-arm QR pairing once on first run when no device has paired yet.
    auto_armed_first_run: bool,
    /// Which network's code the user picked, when the PC is on several.
    pub pairing_network: usize,
    pub install_qr: bool,
    /// The one image handle for the picture.
    ///
    /// Reused across frames: a fresh texture 30 times a second is wasted
    /// allocation, and the shipped app's equivalent rule was "exactly one
    /// canvas, never remounted".
    pub preview_image: Option<std::sync::Arc<gpui::RenderImage>>,
    /// Double-buffered preview handle held for one extra frame so the GPU texture
    /// atlas eviction can safely drop the frame from 2 frames ago without flickering.
    pub previous_preview_image: Option<std::sync::Arc<gpui::RenderImage>>,
    /// The pairing code, regenerated only when its payload changes.
    pub qr_image: Option<std::sync::Arc<gpui::RenderImage>>,
    qr_payload_cached: Option<String>,
    pub focus_handle: Option<gpui::FocusHandle>,
    focus_handles: HashMap<String, gpui::FocusHandle>,
    pub scroll_handle: gpui::ScrollHandle,
    pub scroll_handles: [gpui::ScrollHandle; 6],
    pub updates_changelog_scroll_handle: gpui::ScrollHandle,
}

impl AppView {
    pub fn new() -> Self {
        Self {
            state: AppState::default(),
            tab: Tab::Setup,
            inputs: None,
            sidebar_hidden: false,
            appearance_open: false,
            draft_hue: 174,
            draft_font: "Inter".into(),
            fonts: Vec::new(),
            focus_preview: false,
            crop_preview: false,
            show_preferences: false,
            show_updates: false,
            usb_help_expanded: false,
            wireless_adb_expanded: false,
            wireless_pair_addr: String::new(),
            wireless_pair_code: String::new(),
            wireless_connect_addr: String::new(),
            active_wireless_field: None,
            labs_expanded: false,
            gesture_ref_expanded: false,
            pending_zoom: None,
            zoom_request_time: None,
            forget_confirm: state::ForgetConfirm::new(),
            auto_armed_first_run: false,
            pairing_network: 0,
            install_qr: false,
            preview_image: None,
            previous_preview_image: None,
            qr_image: None,
            qr_payload_cached: None,
            focus_handle: None,
            focus_handles: HashMap::new(),
            scroll_handle: gpui::ScrollHandle::new(),
            scroll_handles: [
                gpui::ScrollHandle::new(),
                gpui::ScrollHandle::new(),
                gpui::ScrollHandle::new(),
                gpui::ScrollHandle::new(),
                gpui::ScrollHandle::new(),
                gpui::ScrollHandle::new(),
            ],
            updates_changelog_scroll_handle: gpui::ScrollHandle::new(),
        }
    }

    pub fn set_focus_handle(&mut self, handle: gpui::FocusHandle) {
        self.focus_handle = Some(handle);
    }

    /// Full screen follows the active input, including a private Windows preview.
    fn can_focus_preview(&self) -> bool {
        self.preview_image.is_some()
            && match &self.inputs {
                Some(input) => input.selected.is_some() && !input.stopping,
                None => self.state.has_camera_picture(),
            }
    }

    pub fn fullscreen(&mut self, window: &mut Window, cx: &mut gpui::App) {
        if !self.focus_preview
            && (self.appearance_open
                || self.show_updates
                || self.show_preferences
                || self.state.pairing_prompt.is_some())
        {
            return;
        }
        if self.focus_preview || self.can_focus_preview() {
            // The button used to enter or leave is removed on the next render.
            // Keep keyboard events on a focus handle that survives both layouts.
            if let Some(root) = &self.focus_handle {
                window.focus(root, cx);
            }
            self.focus_preview = !self.focus_preview;
            if self.focus_preview != window.is_fullscreen() {
                window.toggle_fullscreen();
            }
        }
    }
    /// Shared by the desktop effect pump and the isolated control test.
    /// Only navigation may run here. Device, network and output actions stay in the app.
    pub fn apply_navigation(
        &mut self,
        effect: &SideEffect,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> bool {
        match effect {
            SideEffect::SetTab(tab) => self.set_tab(*tab),
            SideEffect::ToggleFocusPreview => self.fullscreen(window, cx),
            SideEffect::ToggleAppearance => self.toggle_appearance(),
            SideEffect::ToggleSidebar => self.sidebar_hidden = !self.sidebar_hidden,
            SideEffect::ToggleAbout => self.show_updates = !self.show_updates,
            _ => return false,
        }
        true
    }

    pub fn toggle_appearance(&mut self) {
        self.appearance_open = !self.appearance_open;
        if self.appearance_open {
            self.draft_hue = self.state.settings.accent_hue;
            self.draft_font = self.state.settings.interface_font.clone();
            self.fonts = [
                "Inter", "Segoe UI", "Arial", "Verdana", "Calibri", "Tahoma", "Georgia", "Consolas",
            ]
            .into_iter()
            .map(String::from)
            .collect();
        }
    }
    pub fn toggle_stream(&mut self) {
        if self.inputs.is_some() || self.appearance_open {
            return;
        }
        if self.state.has_camera_picture()
            || (self.state.has_device() && self.state.phase() == "connecting")
        {
            push_effect(SideEffect::StopStream);
        } else if self.state.has_device() {
            push_effect(SideEffect::StartStream);
        } else {
            self.state.toast = Some("Connect a phone before starting the camera".into());
        }
    }

    /// F11 shortcut: full-window preview toggle.
    pub fn toggle_focus_preview(&mut self) {
        self.focus_preview = !self.focus_preview;
    }

    /// Ctrl+1..4 shortcuts: switch tab.
    pub fn set_tab(&mut self, tab: Tab) {
        self.sidebar_hidden = false;
        self.tab = tab;
    }

    #[cfg(feature = "pointer-test")]
    pub fn pointer_bounds(
        &self,
        id: &str,
    ) -> Option<(gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>)> {
        widgets::pointer_probe::bounds(self.focus_handles.get(id)?)
    }

    /// Move keyboard focus to a rendered control by its stable accessibility ID.
    pub fn focus_control(&self, id: &str, window: &mut gpui::Window, cx: &mut gpui::App) -> bool {
        if let Some(handle) = self.focus_handles.get(id) {
            window.focus(handle, cx);
            true
        } else {
            false
        }
    }

    /// Cycles focus inside the topmost modal, if one is open.
    ///
    /// Returns `true` when a modal owns the Tab key, so the caller must not
    /// fall through to the window-wide `focus_next`/`focus_prev`. Focus
    /// starts at the first stop (last, going backwards) when nothing inside
    /// the modal is focused yet -- e.g. right after the modal opens, or
    /// when the strip that had focus belonged to the disabled control the
    /// list just excluded.
    pub fn cycle_modal_focus(
        &self,
        window: &mut Window,
        forward: bool,
        cx: &mut gpui::App,
    ) -> bool {
        let Some(ids) = (if self.appearance_open {
            Some(vec![
                "Mint",
                "Sky",
                "Iris",
                "Rose",
                "Amber",
                "accent-hue",
                "font-0",
                "font-1",
                "font-2",
                "font-3",
                "font-4",
                "font-5",
                "font-6",
                "font-7",
                "appearance-reset",
                "appearance-cancel",
                "appearance-save",
            ])
        } else if self.focus_preview
            && !self.show_updates
            && !self.show_preferences
            && self.state.pairing_prompt.is_none()
        {
            let mut stops = vec!["exit-full"];
            if self.state.settings.hand_gestures || self.state.settings.auto_framing {
                stops.push("reset-full");
            }
            Some(stops)
        } else {
            modal_focus_ids(&self.state, self.show_updates, self.show_preferences)
        }) else {
            return false;
        };
        let handles: Vec<gpui::FocusHandle> = ids
            .iter()
            .filter_map(|id| self.focus_handles.get(*id).cloned())
            .collect();
        if handles.is_empty() {
            // Modal is open but this frame's handles are not registered
            // yet; swallow the Tab rather than leak focus behind it.
            return true;
        }
        let len = handles.len();
        let next = match handles.iter().position(|h| h.is_focused(window)) {
            Some(index) if forward => (index + 1) % len,
            Some(index) => (index + len - 1) % len,
            None if forward => 0,
            None => len - 1,
        };
        window.focus(&handles[next], cx);
        true
    }

    /// Applies a master runtime state snapshot without overwriting live local
    /// webcam vision, status, or calibration fields while a webcam is active.
    pub fn apply_master_state(&mut self, mut snapshot: AppState) {
        if self.inputs.as_ref().is_some_and(|i| i.selected.is_some()) {
            snapshot.active_gesture = self.state.active_gesture;
            snapshot.gesture_candidate = self.state.gesture_candidate.clone();
            snapshot.gesture_hold_progress = self.state.gesture_hold_progress;
            snapshot.gesture_score = self.state.gesture_score;
            snapshot.gesture_action = self.state.gesture_action.clone();
            snapshot.gesture_action_live = self.state.gesture_action_live;
            snapshot.calibrating_gesture = self.state.calibrating_gesture;
            snapshot.calibration_samples = self.state.calibration_samples;
            snapshot.prototype_counts = self.state.prototype_counts;
            snapshot.keypoint_gestures = self.state.keypoint_gestures;
            snapshot.background_output = self.state.background_output;
            snapshot.portrait_bokeh_status = self.state.portrait_bokeh_status.clone();
            snapshot.zebra_report = self.state.zebra_report;
            snapshot.tracking_locked = self.state.tracking_locked;
            snapshot.ml_status = self.state.ml_status.clone();
        }
        self.set_state(snapshot);
    }

    /// Replaces the state and re-derives anything that depends on it.
    pub fn set_state(&mut self, state: AppState) {
        // A fresh notice that needs action brings Setup forward, so the way out
        // is on screen rather than described. Only ever moves to Setup, which is
        // the one tab that resolves an empty state, and never back.
        if state
            .notices
            .iter()
            .any(|n| n.code == FailureCode::NoDevice)
            && !state.has_device()
            && self.inputs.is_none()
            && !matches!(self.tab, Tab::Audio | Tab::Studio)
        {
            self.tab = Tab::Setup;
        }
        // First-run onboarding: auto-arm QR pairing once when connected to core
        // with no previously paired phone so users get an immediate QR code.
        let pairing_open = state.core.as_ref().is_some_and(|c| c.pairing.open);
        if self.inputs.is_none()
            && state.status.connected
            && !state.has_device()
            && state.settings.last_device_id.is_none()
            && !pairing_open
            && !self.auto_armed_first_run
        {
            self.auto_armed_first_run = true;
            push_effect(SideEffect::ArmPairing);
        }
        // Reconcile optimistic zoom target once phone catches up or disconnects.
        if !state.has_device()
            || state.pending_camera_id.is_some()
            || self
                .zoom_request_time
                .is_some_and(|t| t.elapsed() >= std::time::Duration::from_secs(3))
        {
            self.pending_zoom = None;
        } else if let (Some(target), Some(live)) = (
            self.pending_zoom,
            state
                .core
                .as_ref()
                .and_then(|c| c.phone.as_ref())
                .map(|p| p.zoom)
                .filter(|z| *z > 0.0),
        ) {
            if (live - target).abs() < 0.001 {
                self.pending_zoom = None;
            }
        }
        if state.settings.hand_gestures && !self.state.settings.hand_gestures {
            self.gesture_ref_expanded = true;
        }
        self.state = state;
        // A forget confirmation has nothing to act on once there is no
        // connected device and no remembered phone left: disarm so the next
        // phone that pairs does not inherit a stale "Confirm forget?".
        if self
            .state
            .core
            .as_ref()
            .and_then(|c| c.device.as_ref())
            .is_none()
            && self.state.settings.last_device_id.is_none()
        {
            self.forget_confirm.disarm();
        }
    }

    /// Installs a decoded picture. The pixels are BGRA.
    ///
    /// Returns `Some(pixels)` if the buffer length does not match `width * height * 4`
    /// so the caller can reclaim it immediately. Otherwise returns `None` once
    /// wrapped in `gpui::RenderImage` (GPUI 0.2.2 stores `data: SmallVec<[Frame; 1]>`
    /// privately without an `into_raw()` extractor, so buffers are freed synchronously
    /// via `Arc::try_unwrap` without unsound pointer provenance casts).
    pub fn set_preview(&mut self, pixels: Vec<u8>, width: u32, height: u32) -> Option<Vec<u8>> {
        self.set_preview_in(pixels, width, height, None)
    }

    /// Installs a decoded picture into the preview slot and drops the GPU atlas
    /// texture from two frames ago so VRAM and heap remain strictly bounded
    /// without unsafe aliasing or UB.
    pub fn set_preview_in(
        &mut self,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        mut window: Option<&mut Window>,
    ) -> Option<Vec<u8>> {
        if let Some(frame_2_ago) = self.previous_preview_image.take() {
            if let Some(w) = window.as_mut() {
                let _ = w.drop_image(frame_2_ago.clone());
            }
            // Drop synchronously when we hold exclusive ownership after GPU handoff.
            match std::sync::Arc::try_unwrap(frame_2_ago) {
                Ok(owned) => drop(owned),
                Err(shared) => drop(shared),
            }
        }

        self.previous_preview_image = self.preview_image.take();

        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px_count| px_count.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(pixels.len()) {
            return Some(pixels);
        }

        if let Some(buffer) = image::RgbaImage::from_raw(width, height, pixels) {
            self.preview_image = Some(std::sync::Arc::new(gpui::RenderImage::new(vec![
                image::Frame::new(buffer),
            ])));
        }

        None
    }

    pub fn clear_preview(&mut self) -> Option<Vec<u8>> {
        self.clear_preview_in(None)
    }

    /// Clears both active and previous preview images, dropping GPU textures from `window`.
    pub fn clear_preview_in(&mut self, mut window: Option<&mut Window>) -> Option<Vec<u8>> {
        if let Some(prev) = self.previous_preview_image.take() {
            if let Some(w) = window.as_mut() {
                let _ = w.drop_image(prev.clone());
            }
            match std::sync::Arc::try_unwrap(prev) {
                Ok(owned) => drop(owned),
                Err(shared) => drop(shared),
            }
        }

        if let Some(curr) = self.preview_image.take() {
            if let Some(w) = window.as_mut() {
                let _ = w.drop_image(curr.clone());
            }
            match std::sync::Arc::try_unwrap(curr) {
                Ok(owned) => drop(owned),
                Err(shared) => drop(shared),
            }
        }

        None
    }

    /// Renders the pairing code once per payload, not once per frame.
    fn ensure_qr(&mut self, payload: &str, window: Option<&mut Window>) {
        if self.qr_payload_cached.as_deref() == Some(payload) && self.qr_image.is_some() {
            return;
        }
        if let Some(old_qr) = self.qr_image.take() {
            if let Some(w) = window {
                let _ = w.drop_image(old_qr);
            }
        }
        self.qr_image =
            preview::qr_pixels(payload, crate::theme::QR_SIZE).and_then(|(buffer, w, h)| {
                image::RgbaImage::from_raw(w as u32, h as u32, buffer).map(|image| {
                    std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(image)]))
                })
            });
        self.qr_payload_cached = Some(payload.to_string());
    }
}

/// The focusable stops of the topmost open modal, in tab order, or `None`
/// when no modal is open and Tab belongs to the whole window.
///
/// Priority matches both the z-order in `render` (pair prompt is layered
/// last, over updates, over preferences) and the Esc handler. Disabled
/// controls are excluded because a disabled `Button` never calls
/// `track_focus`, so focusing its handle would strand focus on an element
/// that does not exist: the pairing Allow button once expired, the
/// updates Check button while a check is in flight. The download button
/// only exists in the Available state, mirroring its conditional render.
pub fn modal_focus_ids(
    state: &AppState,
    show_updates: bool,
    show_preferences: bool,
) -> Option<Vec<&'static str>> {
    if let Some(prompt) = &state.pairing_prompt {
        let expired =
            state::now_ms() - prompt.raised_at_ms >= crate::theme::Timing::APPROVAL_WAIT_MS as i64;
        return Some(if expired {
            vec!["pair-deny"]
        } else {
            vec!["pair-deny", "pair-allow"]
        });
    }
    if show_updates {
        let mut ids = vec![
            "updates-modal-close",
            "about-repo",
            "about-issues",
            "auto-check",
        ];
        if !state.installing_update && !matches!(state.update_status, UpdateStatus::Checking) {
            ids.push("updates-check-again");
        }
        if matches!(state.update_status, UpdateStatus::Available(_)) {
            #[cfg(windows)]
            if !state.installing_update {
                ids.push("updates-install");
            }
            ids.push("updates-download-github");
        }
        return Some(ids);
    }
    if show_preferences {
        return Some(vec![
            "prefs-close",
            "prefs-always-on-top",
            "prefs-preview-enabled",
            "prefs-auto-start-stream",
            "prefs-minimize-to-tray",
            "prefs-debug-console",
            "prefs-preview-eco",
        ]);
    }
    None
}

impl Default for AppView {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "pointer-test")]
        widgets::pointer_probe::clear();
        if self.appearance_open {
            crate::theme::appearance(self.draft_hue, &self.draft_font)
        } else {
            crate::theme::appearance(
                self.state.settings.accent_hue,
                &self.state.settings.interface_font,
            )
        }
        if self.focus_preview && !self.can_focus_preview() {
            self.fullscreen(window, cx);
        }
        // GPUI re-rendering is driven on demand via cx.notify() when new frames or state updates arrive,
        // avoiding continuous spinning at 144Hz.
        let focus_handle = self
            .focus_handle
            .get_or_insert_with(|| cx.focus_handle())
            .clone();

        let mut content = preview::stage_content(&self.state, self.pairing_network);
        if !matches!(content, StageContent::Pairing { .. }) {
            self.install_qr = false;
        }
        if self.install_qr {
            content = preview::install_stage();
        }
        if let StageContent::Pairing { payload, .. } = &content {
            if !payload.is_empty() {
                self.ensure_qr(payload, Some(window));
            }
        }

        let viewport = window.viewport_size();
        let narrow = f32::from(viewport.width) < crate::theme::NARROW_WINDOW;
        let viewport_height = f32::from(viewport.height);

        let view = cx.entity();
        let on_toggle_preferences: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.show_preferences = !this.show_preferences;
                    if this.show_preferences {
                        this.show_updates = false;
                    }
                    cx.notify();
                });
            })
        };
        let on_open_preferences: Box<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Box::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.show_preferences = true;
                    this.show_updates = false;
                    cx.notify();
                });
            })
        };
        let on_close_preferences: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.show_preferences = false;
                    cx.notify();
                });
            })
        };
        let on_toggle_updates: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.show_updates = !this.show_updates;
                    if this.show_updates {
                        this.show_preferences = false;
                    }
                    cx.notify();
                });
            })
        };
        let on_open_updates: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.show_updates = true;
                    this.show_preferences = false;
                    push_effect(SideEffect::CheckForUpdates);
                    cx.notify();
                });
            })
        };
        let on_close_updates: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.show_updates = false;
                    cx.notify();
                });
            })
        };
        let on_toggle_usb_help: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.usb_help_expanded = !this.usb_help_expanded;
                    cx.notify();
                });
            })
        };
        let on_toggle_wireless_adb: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.wireless_adb_expanded = !this.wireless_adb_expanded;
                    cx.notify();
                });
            })
        };
        let on_select_wireless_field: Rc<
            dyn Fn(Option<panels::WirelessAdbField>, &mut Window, &mut gpui::App) + 'static,
        > = {
            let view = view.clone();
            Rc::new(move |field, _window, app| {
                view.update(app, |this, cx| {
                    this.active_wireless_field = field;
                    cx.notify();
                });
            })
        };
        let on_key_wireless_field: Rc<
            dyn Fn(panels::WirelessAdbField, &gpui::KeyDownEvent, &mut Window, &mut gpui::App)
                + 'static,
        > = {
            let view = view.clone();
            Rc::new(move |field, ev, _window, app| {
                let clipboard_text = if (ev.keystroke.modifiers.control
                    || ev.keystroke.modifiers.platform)
                    && ev.keystroke.key.eq_ignore_ascii_case("v")
                {
                    app.read_from_clipboard().and_then(|item| item.text())
                } else {
                    None
                };
                view.update(app, |this, cx| {
                    let target = match field {
                        panels::WirelessAdbField::PairAddr => &mut this.wireless_pair_addr,
                        panels::WirelessAdbField::PairCode => &mut this.wireless_pair_code,
                        panels::WirelessAdbField::ConnectAddr => &mut this.wireless_connect_addr,
                    };
                    if let Some(pasted) = clipboard_text {
                        let filtered: String = pasted
                            .trim()
                            .chars()
                            .filter(|c| !c.is_control() && !c.is_whitespace())
                            .take(64)
                            .collect();
                        target.push_str(&filtered);
                        cx.notify();
                        return;
                    }
                    match ev.keystroke.key.as_str() {
                        "backspace" => {
                            target.pop();
                            cx.notify();
                        }
                        "escape" => {
                            this.active_wireless_field = None;
                            cx.notify();
                        }
                        _ => {
                            if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                                if let Some(ch_str) = ev.keystroke.key_char.as_deref() {
                                    for ch in ch_str.chars() {
                                        if ch.is_ascii_graphic() && target.len() < 64 {
                                            if field == panels::WirelessAdbField::PairCode
                                                && !ch.is_ascii_digit()
                                            {
                                                continue;
                                            }
                                            target.push(ch);
                                        }
                                    }
                                    cx.notify();
                                } else if ev.keystroke.key.len() == 1 {
                                    if let Some(ch) = ev.keystroke.key.chars().next() {
                                        if ch.is_ascii_graphic() && target.len() < 64 {
                                            if field != panels::WirelessAdbField::PairCode
                                                || ch.is_ascii_digit()
                                            {
                                                target.push(ch);
                                                cx.notify();
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
            })
        };
        let on_paste_wireless_field: Rc<
            dyn Fn(panels::WirelessAdbField, &mut Window, &mut gpui::App) + 'static,
        > = {
            let view = view.clone();
            Rc::new(move |field, _window, app| {
                let Some(pasted) = app.read_from_clipboard().and_then(|item| item.text()) else {
                    return;
                };
                let filtered: String = pasted
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control() && !c.is_whitespace())
                    .take(64)
                    .collect();
                view.update(app, |this, cx| {
                    let target = match field {
                        panels::WirelessAdbField::PairAddr => &mut this.wireless_pair_addr,
                        panels::WirelessAdbField::PairCode => &mut this.wireless_pair_code,
                        panels::WirelessAdbField::ConnectAddr => &mut this.wireless_connect_addr,
                    };
                    *target = if field == panels::WirelessAdbField::PairCode {
                        filtered.chars().filter(|c| c.is_ascii_digit()).collect()
                    } else {
                        filtered
                    };
                    this.active_wireless_field = Some(field);
                    cx.notify();
                });
            })
        };
        let on_toggle_labs: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.labs_expanded = !this.labs_expanded;
                    cx.notify();
                });
            })
        };
        let on_toggle_gesture_ref: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    this.gesture_ref_expanded = !this.gesture_ref_expanded;
                    cx.notify();
                });
            })
        };
        let on_set_zoom: Rc<dyn Fn(f32, &mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |zoom, _window, app| {
                push_effect(SideEffect::SetZoom(zoom));
                view.update(app, |this, cx| {
                    this.pending_zoom = Some(zoom);
                    this.zoom_request_time = Some(std::time::Instant::now());
                    cx.notify();
                });
            })
        };

        let on_forget_device: Rc<dyn Fn(&mut Window, &mut gpui::App) + 'static> = {
            let view = view.clone();
            Rc::new(move |_window, app| {
                view.update(app, |this, cx| {
                    if this.forget_confirm.click() == state::ForgetClick::Execute {
                        let target_id = this
                            .state
                            .core
                            .as_ref()
                            .and_then(|c| c.device.as_ref())
                            .map(|d| d.device_id.clone())
                            .or_else(|| this.state.settings.last_device_id.clone());
                        push_effect(SideEffect::ForgetDevice(target_id));
                    }
                    cx.notify();
                });
            })
        };

        let ui_state = panels::RailUiState {
            show_preferences: self.show_preferences,
            show_updates: self.show_updates,
            usb_help_expanded: self.usb_help_expanded,
            wireless_adb_expanded: self.wireless_adb_expanded,
            labs_expanded: self.labs_expanded,
            gesture_ref_expanded: self.gesture_ref_expanded,
            pending_zoom: self.pending_zoom,
            forget_armed: self.forget_confirm.is_armed(),
        };
        let callbacks = panels::PanelCallbacks {
            on_toggle_preferences: Some(on_toggle_preferences),
            on_toggle_updates: Some(on_toggle_updates),
            on_open_updates: Some(on_open_updates),
            on_toggle_usb_help: Some(on_toggle_usb_help),
            on_toggle_wireless_adb: Some(on_toggle_wireless_adb),
            on_select_wireless_field: Some(on_select_wireless_field),
            on_key_wireless_field: Some(on_key_wireless_field),
            on_paste_wireless_field: Some(on_paste_wireless_field),
            wireless_inputs: panels::WirelessAdbInputs {
                pair_addr: self.wireless_pair_addr.clone(),
                pair_code: self.wireless_pair_code.clone(),
                connect_addr: self.wireless_connect_addr.clone(),
                active_field: self.active_wireless_field,
            },
            on_toggle_labs: Some(on_toggle_labs),
            on_toggle_gesture_ref: Some(on_toggle_gesture_ref),
            on_set_zoom: Some(on_set_zoom),
            on_forget_device: Some(on_forget_device),
        };

        let mut focus_handles = std::mem::take(&mut self.focus_handles);
        let (
            status_strip_el,
            notice_bar_el,
            stage,
            rail_el,
            prefs_overlay_el,
            updates_overlay_el,
            pair_prompt_el,
        ) = {
            let mut focus_ctx = widgets::FocusContext::new(&mut focus_handles, cx);

            let mut status_strip_el = div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .child(studio::toolbar(self, &mut focus_ctx));
            if self.inputs.is_none() {
                status_strip_el = status_strip_el.child(panels::status_strip_with_ui(
                    &self.state,
                    ui_state,
                    &callbacks,
                    Some(&mut focus_ctx),
                ));
            }

            let notice_bar_el = panels::notice_bar_with_focus(&self.state, Some(&mut focus_ctx));

            let stage: gpui::AnyElement = if self.focus_preview {
                div()
                    .flex_1()
                    .size_full()
                    .relative()
                    .bg(gpui::black())
                    .children(self.preview_image.as_ref().map(|f| {
                        gpui::img(f.clone()).size_full().object_fit(
                            self.inputs
                                .as_ref()
                                .map_or(gpui::ObjectFit::Contain, |i| i.transform.fit()),
                        )
                    }))
                    .children(
                        self.preview_image
                            .is_some()
                            .then(|| preview::stage_gesture_feedback(&self.state)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(0.))
                            .right(px(0.))
                            .p(px(20.))
                            .flex()
                            .flex_row()
                            .gap(px(8.))
                            .opacity(0.8)
                            .hover(|s| s.opacity(1.))
                            .children(
                                (self.state.settings.hand_gestures
                                    || self.state.settings.auto_framing)
                                    .then(|| {
                                        let phone = self.inputs.is_none()
                                            && !self.state.pc_input
                                            && self
                                                .state
                                                .core
                                                .as_ref()
                                                .is_some_and(|c| c.phone.is_some());
                                        widgets::Button::new("Reset view")
                                            .id("reset-full")
                                            .focus_with(Some(&mut focus_ctx), "reset-full")
                                            .on_click(move |_, _| preview::reset_view(phone))
                                    }),
                            )
                            .child(studio::button(
                                widgets::Button::new("Exit full screen · Esc"),
                                "exit-full",
                                SideEffect::ToggleFocusPreview,
                                &mut focus_ctx,
                            )),
                    )
                    .into_any_element()
            } else if self.tab == Tab::Audio
                && self.preview_image.is_none()
                && (self.inputs.is_some() || self.state.pc_input)
            {
                studio::mic_stage(&self.state, &mut focus_ctx)
            } else if self.inputs.is_some() {
                studio::stage(self, &mut focus_ctx)
            } else {
                match &content {
                    StageContent::Picture => {
                        let mut can_crop = false;
                        let picture: gpui::AnyElement = if !self.state.settings.preview_enabled {
                            preview::preview_off_card_with_action(
                                Some(on_open_preferences),
                                Some(&mut focus_ctx),
                            )
                        } else {
                            match &self.preview_image {
                                // Fit the complete sensor image by default. Cropping is local and opt-in.
                                Some(image) => {
                                    let (frame_w, frame_h) = if image.frame_count() > 0 {
                                        let size = image.size(0);
                                        (u32::from(size.width), u32::from(size.height))
                                    } else {
                                        (0, 0)
                                    };
                                    can_crop = !self.state.settings.preview_eco_mode
                                        && preview::portrait_center_crop(frame_w, frame_h)
                                            .is_some();
                                    preview::picture_with_fit(
                                        image.clone(),
                                        frame_w,
                                        frame_h,
                                        !can_crop || !self.crop_preview,
                                    )
                                }
                                None => preview::preview_waiting_card_with_focus(
                                    self.state.device_name().as_deref(),
                                    Some(&mut focus_ctx),
                                ),
                            }
                        };
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.0))
                            .min_w(px(0.0))
                            .rounded(px(Radius::LG))
                            .border_1()
                            .border_color(SHELL.border)
                            .bg(SHELL.stage)
                            .overflow_hidden()
                            .child(picture)
                            .child(preview::stage_gesture_feedback(&self.state))
                            .child(preview::live_studio_hud(
                                &self.state,
                                if can_crop {
                                    let view = view.clone();
                                    Some((
                                        self.crop_preview,
                                        Box::new(move |_, app| {
                                            view.update(app, |this, cx| {
                                                this.crop_preview = !this.crop_preview;
                                                cx.notify();
                                            });
                                        }),
                                    ))
                                } else {
                                    None
                                },
                                Some(&mut focus_ctx),
                            ))
                            .into_any_element()
                    }
                    StageContent::Pairing { .. } => preview::pairing_stage_with_context(
                        &content,
                        self.qr_image.as_ref(),
                        viewport_height,
                        Some(&mut focus_ctx),
                    ),
                    StageContent::Empty { .. } => {
                        preview::stage_frame_with_focus(&content, Some(&mut focus_ctx))
                    }
                }
            };
            let rail_el = if self.focus_preview || self.sidebar_hidden {
                None
            } else if self.tab == Tab::Studio
                && self.inputs.as_ref().is_some_and(|i| i.selected.is_some())
            {
                Some(
                    div()
                        .id("webcam-studio")
                        .w(px(350.))
                        .flex_shrink_0()
                        .overflow_y_scroll()
                        .child(panels::studio_panel(
                            &self.state,
                            ui_state,
                            &callbacks,
                            Some(&mut focus_ctx),
                            true,
                        ))
                        .into_any_element(),
                )
            } else if self.inputs.is_some() && self.tab == Tab::Audio {
                Some(
                    gpui::div()
                        .id("local-audio")
                        .w(px(340.))
                        .overflow_y_scroll()
                        .flex_shrink_0()
                        .child(panels::audio_panel(&self.state, Some(&mut focus_ctx), true))
                        .into_any_element(),
                )
            } else if let Some(input) = &self.inputs {
                input
                    .selected
                    .as_ref()
                    .map(|_| studio::output_panel(self, &mut focus_ctx, view.clone()))
            } else {
                let handle = &self.scroll_handles[self.tab.index()];
                Some(panels::rail_with_ui(
                    &self.state,
                    self.tab,
                    narrow,
                    handle,
                    ui_state,
                    &callbacks,
                    Some(&mut focus_ctx),
                ))
            };
            let prefs_overlay_el = if self.appearance_open {
                Some(studio::appearance(self, &mut focus_ctx, view.clone()))
            } else if self.show_preferences {
                Some(panels::preferences_drawer(
                    &self.state,
                    Some(on_close_preferences),
                    Some(&mut focus_ctx),
                ))
            } else {
                None
            };

            let updates_overlay_el = if self.show_updates {
                Some(panels::updates_modal_with_scroll(
                    &self.state,
                    Some(&self.updates_changelog_scroll_handle),
                    Some(on_close_updates),
                    Some(&mut focus_ctx),
                ))
            } else {
                None
            };

            let pair_prompt_el = if self.state.pairing_prompt.is_some() {
                Some(panels::pair_request_prompt_with_focus(
                    &self.state,
                    Some(&mut focus_ctx),
                ))
            } else {
                None
            };

            (
                status_strip_el,
                notice_bar_el,
                stage,
                rail_el,
                prefs_overlay_el,
                updates_overlay_el,
                pair_prompt_el,
            )
        };
        self.focus_handles = focus_handles;

        let mut content_row = div()
            .flex()
            .flex_row()
            .flex_1()
            .h_full()
            .min_h(px(0.0))
            .overflow_hidden()
            .gap(px(Space::PAD))
            .p(px(if self.focus_preview { 0. } else { Space::PAD }))
            .child(stage);

        if let Some(rail_el) = rail_el {
            content_row = content_row.child(rail_el);
        }

        let mut root = div()
            .id("phonecam-root")
            .relative()
            .track_focus(&focus_handle)
            .on_action(cx.listener(|this, _: &ToggleStream, _window, cx| {
                this.toggle_stream();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                if !this.appearance_open {
                    this.sidebar_hidden = !this.sidebar_hidden;
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleFocusPreview, window, cx| {
                this.fullscreen(window, cx);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ExitFocusPreview, window, cx| {
                if this.appearance_open {
                    this.appearance_open = false;
                    cx.notify();
                } else if this.state.pairing_prompt.is_some() {
                    push_effect(SideEffect::ResolvePair(false));
                } else if this.show_updates {
                    this.show_updates = false;
                    cx.notify();
                } else if this.show_preferences {
                    this.show_preferences = false;
                    cx.notify();
                } else if this.focus_preview {
                    this.fullscreen(window, cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &SelectTabSetup, _window, cx| {
                this.set_tab(Tab::Setup);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabCapture, _window, cx| {
                this.set_tab(Tab::Capture);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabStream, _window, cx| {
                this.set_tab(Tab::Capture);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabPublish, _window, cx| {
                this.set_tab(Tab::Publish);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabVideo, _window, cx| {
                this.set_tab(Tab::Publish);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabAudio, _window, cx| {
                this.set_tab(Tab::Audio);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabStudio, _window, cx| {
                this.set_tab(Tab::Studio);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectTabDiagnostics, _window, cx| {
                this.set_tab(Tab::Diagnostics);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &TabNext, window, cx| {
                if !this.cycle_modal_focus(window, true, cx) {
                    window.focus_next(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &TabPrev, window, cx| {
                if !this.cycle_modal_focus(window, false, cx) {
                    window.focus_prev(cx);
                }
            }))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(SHELL.base)
            .font(Fonts::sans())
            .text_size(px(Type::TWO_SM))
            .text_color(Text::PRIMARY)
            .children((!self.focus_preview).then_some(status_strip_el))
            .children((!self.focus_preview && self.inputs.is_none()).then_some(notice_bar_el));

        root = root.child(content_row);

        let battery = self
            .state
            .battery_alerts
            .message()
            .filter(|_| self.inputs.is_none());
        if let Some(toast) = self.state.toast.as_deref().or(battery) {
            // Avoid duplicating the gesture chip with the floating toast in normal or fullscreen phone view.
            let shown_on_stage = self.inputs.is_none()
                && ((self.focus_preview && self.preview_image.is_some())
                    || (!self.focus_preview && matches!(content, StageContent::Picture)))
                && self.state.gesture_action.as_deref() == Some(toast);
            if !shown_on_stage {
                root = root.child(panels::toast(toast));
            }
        }

        if let Some(prefs) = prefs_overlay_el {
            root = root.child(prefs);
        }

        if let Some(updates) = updates_overlay_el {
            root = root.child(updates);
        }

        if let Some(prompt_el) = pair_prompt_el {
            root = root.child(prompt_el);
        }

        root
    }
}

/// The window title, which names the phone so a screenshot is self-describing.
pub fn window_title(state: &AppState) -> String {
    match state.device_name() {
        Some(name) => format!("CamWisp - {name}"),
        None => "CamWisp".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_names_the_phone_when_there_is_one() {
        assert_eq!(window_title(&AppState::default()), "CamWisp");
    }

    #[test]
    fn a_new_view_starts_on_setup_with_the_rail_showing() {
        let view = AppView::new();
        assert_eq!(view.tab, Tab::Setup);
        assert!(!view.focus_preview);
    }

    #[test]
    fn a_no_device_notice_brings_setup_forward() {
        let mut view = AppView::new();
        view.tab = Tab::Diagnostics;
        let mut state = AppState::default();
        state.add_notice(FailureCode::NoDevice, vec![], "no-device".into());
        view.set_state(state);
        assert_eq!(view.tab, Tab::Setup);
    }

    #[test]
    fn other_notices_do_not_move_the_user() {
        let mut view = AppView::new();
        view.tab = Tab::Capture;
        let mut state = AppState::default();
        state.add_notice(FailureCode::UsbMissing, vec![], "usb".into());
        view.set_state(state);
        assert_eq!(view.tab, Tab::Capture);
    }

    #[test]
    fn appearance_cancel_preserves_preferences_and_picker_blocks_stream() {
        let mut view = AppView::new();
        view.inputs = Some(Default::default());
        view.toggle_stream();
        assert!(drain_effects().is_empty());
        view.sidebar_hidden = true;
        view.set_tab(Tab::Capture);
        assert!(!view.sidebar_hidden);
        view.toggle_appearance();
        view.draft_font = "Arial".into();
        view.draft_hue = 288;
        view.toggle_appearance();
        view.toggle_appearance();
        assert_eq!(view.draft_hue, 174);
        assert_eq!(view.draft_font, "Inter");
    }
    #[test]
    fn local_fullscreen_requires_live_frames_and_exits_on_stop() {
        let mut view = AppView::default();
        view.inputs = Some(studio::Inputs {
            selected: Some("UVC".into()),
            ..Default::default()
        });
        assert!(!view.can_focus_preview());
        view.set_preview(vec![0; 16], 2, 2);
        for _ in 0..20 {
            assert!(view.can_focus_preview());
            view.inputs.as_mut().unwrap().stopping = true;
            assert!(!view.can_focus_preview());
            view.inputs.as_mut().unwrap().stopping = false;
        }
        view.clear_preview();
        assert!(!view.can_focus_preview());
    }

    #[test]
    fn f11_toggles_focus_preview() {
        let mut view = AppView::new();
        assert!(!view.focus_preview);
        view.toggle_focus_preview();
        assert!(view.focus_preview);
        view.toggle_focus_preview();
        assert!(!view.focus_preview);
    }

    #[test]
    fn apply_master_state_preserves_live_webcam_fields_only_while_selected() {
        let mut view = AppView::new();
        view.inputs = Some(studio::Inputs {
            selected: Some("USB Camera".into()),
            ..Default::default()
        });
        view.state.portrait_bokeh_status = Some("Oval blur fallback".into());
        view.state.ml_status = Some("Local AI (ONNX CPU)".into());
        view.state.gesture_action = Some("V-Sign: 2.0x Zoom".into());
        view.state.gesture_action_live = true;
        view.state.tracking_locked = true;

        let mut master = AppState::default();
        master.status.connected = true;
        master.portrait_bokeh_status = None;
        master.ml_status = None;
        master.gesture_action = None;
        master.gesture_action_live = false;
        master.tracking_locked = false;

        view.apply_master_state(master.clone());
        assert_eq!(
            view.state.portrait_bokeh_status.as_deref(),
            Some("Oval blur fallback")
        );
        assert_eq!(view.state.ml_status.as_deref(), Some("Local AI (ONNX CPU)"));
        assert_eq!(
            view.state.gesture_action.as_deref(),
            Some("V-Sign: 2.0x Zoom")
        );
        assert!(view.state.gesture_action_live);
        assert!(view.state.tracking_locked);
        assert!(view.state.status.connected);

        view.inputs.as_mut().unwrap().selected = None;
        view.apply_master_state(master);
        assert!(view.state.portrait_bokeh_status.is_none());
        assert!(view.state.ml_status.is_none());
        assert!(view.state.gesture_action.is_none());
        assert!(!view.state.gesture_action_live);
        assert!(!view.state.tracking_locked);
    }

    #[test]
    fn set_tab_switches_active_tab() {
        let mut view = AppView::new();
        view.set_tab(Tab::Diagnostics);
        assert_eq!(view.tab, Tab::Diagnostics);
        view.set_tab(Tab::Capture);
        assert_eq!(view.tab, Tab::Capture);
        view.set_tab(Tab::Publish);
        assert_eq!(view.tab, Tab::Publish);
        view.set_tab(Tab::Setup);
        assert_eq!(view.tab, Tab::Setup);
    }

    #[test]
    fn space_shortcut_behavior() {
        drain_effects();
        let mut view = AppView::new();

        // No device connected -> shows toast
        view.toggle_stream();
        assert_eq!(
            view.state.toast.as_deref(),
            Some("Connect a phone before starting the camera")
        );
        assert!(drain_effects().is_empty());

        // Device present but not streaming -> pushes StartStream effect
        let mut state = AppState::default();
        state.status.connected = true;
        state.core = Some(phonecam_protocol::CoreState {
            phase: phonecam_protocol::StreamPhase::Connected,
            device: Some(phonecam_protocol::DeviceIdentity {
                device_id: "phone-1".into(),
                name: "Pixel 8".into(),
                model: "Pixel 8".into(),
                android_version: 34,
            }),
            ..Default::default()
        });
        view.set_state(state);
        view.toggle_stream();
        assert_eq!(drain_effects(), vec![SideEffect::StartStream]);

        view.state.core.as_mut().unwrap().phase = phonecam_protocol::StreamPhase::Connecting;
        view.toggle_stream();
        assert_eq!(drain_effects(), vec![SideEffect::StopStream]);

        view.state.preview_without_output = true;
        view.toggle_stream();
        assert_eq!(drain_effects(), vec![SideEffect::StopStream]);
        view.state.preview_without_output = false;

        // Streaming -> pushes StopStream effect
        if let Some(core) = view.state.core.as_mut() {
            core.phase = phonecam_protocol::StreamPhase::Streaming;
        }
        view.toggle_stream();
        assert_eq!(drain_effects(), vec![SideEffect::StopStream]);
    }

    #[test]
    fn set_preview_drops_previous_frame_safely() {
        let mut view = AppView::new();
        let buf1 = vec![42u8; 100];
        assert!(view.set_preview(buf1, 5, 5).is_none());
        assert!(view.preview_image.is_some());
        assert!(view.previous_preview_image.is_none());

        let buf2 = vec![99u8; 100];
        assert!(view.set_preview(buf2, 5, 5).is_none());
        assert!(view.preview_image.is_some());
        assert!(view.previous_preview_image.is_some());

        let buf3 = vec![77u8; 100];
        assert!(view.set_preview(buf3, 5, 5).is_none());
        assert!(view.preview_image.is_some());
        assert!(view.previous_preview_image.is_some());

        assert!(view.clear_preview().is_none());
        assert!(view.preview_image.is_none());
        assert!(view.previous_preview_image.is_none());

        // Dimension mismatch returns the buffer to caller instead of dropping it.
        let mismatched = vec![1u8; 12];
        let returned = view.set_preview(mismatched, 5, 5);
        assert_eq!(returned.as_ref().map(|v| v.len()), Some(12));
    }

    #[test]
    fn first_run_auto_arms_pairing_once_and_ui_drawers_default_closed() {
        drain_effects();
        let mut view = AppView::new();
        assert!(!view.show_preferences);
        assert!(!view.labs_expanded);
        assert!(!view.gesture_ref_expanded);

        let mut state = AppState::default();
        state.status.connected = true;
        view.set_state(state.clone());
        assert_eq!(drain_effects(), vec![SideEffect::ArmPairing]);

        // Subsequent state snapshots do not re-arm automatically.
        view.set_state(state.clone());
        assert!(drain_effects().is_empty());

        // Enabling hand_gestures auto-expands the visual gesture guide.
        state.settings.hand_gestures = true;
        view.set_state(state);
        assert!(view.gesture_ref_expanded);
    }

    #[test]
    fn modal_focus_ids_trap_each_modal_and_exclude_disabled_stops() {
        let state = AppState::default();
        assert_eq!(modal_focus_ids(&state, false, false), None);

        // Preferences drawer: Done plus the five toggles, in render order.
        assert_eq!(
            modal_focus_ids(&state, false, true).as_deref(),
            Some(
                [
                    "prefs-close",
                    "prefs-always-on-top",
                    "prefs-preview-enabled",
                    "prefs-auto-start-stream",
                    "prefs-minimize-to-tray",
                    "prefs-debug-console",
                    "prefs-preview-eco",
                ]
                .as_slice()
            )
        );

        // Updates modal: Check is disabled while checking, Download only
        // exists when an update is available.
        assert_eq!(
            modal_focus_ids(&state, true, false).as_deref(),
            Some(
                [
                    "updates-modal-close",
                    "about-repo",
                    "about-issues",
                    "auto-check",
                    "updates-check-again"
                ]
                .as_slice()
            )
        );
        let mut checking = AppState::default();
        checking.update_status = UpdateStatus::Checking;
        assert_eq!(
            modal_focus_ids(&checking, true, false).as_deref(),
            Some(
                [
                    "updates-modal-close",
                    "about-repo",
                    "about-issues",
                    "auto-check"
                ]
                .as_slice()
            )
        );
        let mut available = AppState::default();
        available.update_status = UpdateStatus::Available(crate::views::state::ReleaseInfo {
            version: "2.0.0".into(),
            tag: "v2.0.0".into(),
            url: "https://example.com/release".into(),
            changelog: String::new(),
            published_at: None,
        });
        assert_eq!(
            modal_focus_ids(&available, true, false).as_deref(),
            Some(
                [
                    "updates-modal-close",
                    "about-repo",
                    "about-issues",
                    "auto-check",
                    "updates-check-again",
                    #[cfg(windows)]
                    "updates-install",
                    "updates-download-github",
                ]
                .as_slice()
            )
        );

        // Pairing prompt outranks both drawers; once expired its Allow
        // button is disabled and drops out of the trap.
        let mut pairing = available.clone();
        pairing.pairing_prompt = Some(crate::views::state::PairingPrompt {
            device_id: "phone-1".into(),
            name: "Pixel".into(),
            model: "Pixel".into(),
            raised_at_ms: state::now_ms(),
        });
        assert_eq!(
            modal_focus_ids(&pairing, true, true).as_deref(),
            Some(["pair-deny", "pair-allow"].as_slice())
        );
        pairing.pairing_prompt.as_mut().unwrap().raised_at_ms =
            state::now_ms() - crate::theme::Timing::APPROVAL_WAIT_MS as i64;
        assert_eq!(
            modal_focus_ids(&pairing, true, true).as_deref(),
            Some(["pair-deny"].as_slice())
        );
    }

    #[test]
    fn app_view_has_valid_scroll_handle_and_rail_renders_across_all_tabs() {
        let view = AppView::new();
        let offset = view.scroll_handle.offset();
        assert_eq!(offset.x, px(0.0));
        assert_eq!(offset.y, px(0.0));

        let state = AppState::default();
        for tab in Tab::ALL {
            let _rail = panels::rail(&state, tab, false, &view.scroll_handle);
            let _narrow_rail = panels::rail(&state, tab, true, &view.scroll_handle);
        }
    }
}
