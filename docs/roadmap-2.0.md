# CamWisp 2.0 roadmap

This page tracks development toward 2.0. The desktop and Android packages remain at 1.9.0 with the release gate closed. Timings, captures and live test results stay in local ignored storage.

## Foundations in the repository

| Roadmap | Available in code | Work before enabling |
| --- | --- | --- |
| A2, F05 | Per-stage latency budgets, bounded sample windows and validated clock-offset intervals | Add stage timestamps and a negotiated clock exchange. Display unavailable stages explicitly. |
| A3, F07 | Bitrate-first policy on the existing nine-rung ladder, with dwell thresholds and phone-state confirmation | Wire runtime to the new policy. Exercise congestion, stalled encoders and manual and thermal overrides on a scoped device. |
| A6, E15, E16 | Mono short-term K-weighted loudness and RMS, sample and estimated true peak, digital clip count, bounded gain matching and sample limiting | Integrate processing with the existing audio lane. Expand separately to mixer routing and chain editing. |
| A4, B8, E04, F03, G02–G03 | Persisted failover consent, emergency audio mute and workstation lock policies | Add consent and privacy actions to the runtime and UI. Coordinate local and phone capture shutdown and output slate publication. |
| B10, G20, J12, J14 | Versioned portable video and built-in effects presets with validated import and a reviewable diff | Add local file dialogs, explicit review, transactional application and rollback. Scene history, portable controls and other project settings are separate work. |
| F06, W04 | Orientation-aware advertised size/rate matching. Local Media Foundation and DirectShow format changes reject a different negotiated rate. | Verify rejection and rollback against native drivers. Keep a confirmed phone configuration and acknowledge changes only after the requested stream is usable. |

## Coordinator wiring

### Runtime

- Keep one latency budget and a desktop `Instant` origin per active session or source generation. Reset both on reconnect, clock reset, source change or suspend. At the existing capture and encode boundaries on the phone, measure capture and encode from the same monotonic clock. Leave a capture stage unavailable if the sensor timestamp source cannot be aligned. Measure queue dwell from encoder enqueue to socket write. In `run_video`, measure transport from phone socket write to desktop packet receipt, decode around the existing single decoder, and FX around the existing effects pass. Associate stamps with one unique frame. Carry a bounded frame identifier and timestamps through the preview mailbox into the main window. Skip dropped stages and present samples from duplicate frames.
- Negotiate timing metadata on the authenticated control channel before using `ClockCalibration::from_exchange`. Match the four monotonic timestamps to the same request and session. Apply an age, uncertainty and relative drift limit appropriate to the platform clocks. Pass `None` to `set_calibration` on failure. The existing ping/pong RTT and raw PTS are insufficient to measure one-way transport. Keep existing message and packet layouts for peers without the extension.
- In `tick_quality`, call `observe_bitrate_first` in Auto using monotonic elapsed milliseconds, `PhoneState.bitrate` as the applied encoder target and the configured bitrate as the ceiling. Build `BitrateLimits.allowed_rungs` from the selected camera using `CameraCapability::resolve` and `advertises_video_mode`, then intersect with the configured size and FPS separately. Send `DesktopToPhone::SetVideo` with `QualityUpdate.bitrate_bps`. Keep the phone's current size and FPS for same-rung requests so Android can use the existing in-place bitrate path. Confirm rung changes with `confirm` and bitrate changes with `confirm_bitrate` on the existing `PhoneToDesktop::State` branch. Release state and quality locks before sending. Announce the confirmed target and reset pending state on manual selection and generation changes. Keep the existing emergency override in manual mode.
- In `run_audio`, initialize an `AudioMeter` for the negotiated rate and recreate it with a new source or rate. Feed aligned PCM or normalized samples from the existing voice/output path. Take snapshots at the existing meter publication cadence and clear peaks after publishing. A future A/B chain can calculate trim with `gain_match_db`, then apply `AudioLimiter` in place before output conversion. Apply separate meters and mute gates for input, monitor and program when the mixer is introduced. Preserve the existing VU meter and VB-Cable routing.
- Add a runtime privacy latch that suppresses publication before stopping capture. Evict old preview frames and write the disconnected slate immediately while keeping the virtual camera registered. When `PrivacyAction.mute_audio` is true, stop both source and routed audio and flush buffered playback. Keep privacy active across reconnect and unlock until an explicit resume. Workstation lock closes camera and audio when enabled. Emergency mode always closes video and mutes audio by default. Do not auto-start recording on unlock. For failover, obtain prior permission for the transport choice and require per-transition consent by default. Reauthenticate the same paired peer, enforce the existing pin and nonce rules, and allow only one active session.
- Treat preset application as a settings transaction. Review `PortablePreset::prepare_import` against the latest settings, then apply the candidate only after confirmation. Keep untouched fields from that same snapshot. Confirm the resulting video mode and retain the last accepted profile for rollback when camera or encoder configuration fails. During source switches, bring the new source up in private preview, then publish only after explicit confirmation. Preserve privacy latch and output state during rollback.

### Main window and UI

- In `main.rs`, load `settings::load_privacy_policy` before creating the runtime. Enable the app's `Win32_System_RemoteDesktop` Windows feature and register the existing native window with `WTSRegisterSessionNotification` using `NOTIFY_FOR_THIS_SESSION`. Dispatch `WM_WTSSESSION_CHANGE` with `WTS_SESSION_LOCK` to the same privacy action used by the keyboard shortcut and control. Call `WTSUnRegisterSessionNotification` on shutdown. Unlock can update the UI while the privacy latch remains active.
- In the GPUI preview update, send a timestamp back for the same unique frame when the application submits it. Label this boundary **Preview submission** until a platform presentation timestamp is available. Use the optical measurement procedure for capture-to-display claims.
- In `phonecam-ui`, add presentation fields for p50, p95, max, budget and clock uncertainty. Display **Unavailable** for missing samples and show RTT in its own field. Present applied bitrate and active resolution separately. Show audio dBFS, short-term LUFS estimate, estimated true peak and clipping count beside the existing VU meter. Keep the UI model independent of the core library by passing display values from the app.
- Add lock, emergency mute and failover choices backed by `settings::save_privacy_policy`. Provide keyboard and visible controls for emergency stop and explicit resume, with an active privacy indicator. Read preset files with the length bound in `PortablePreset::MAX_JSON_BYTES`. Render the before/after diff before applying. Export through `PortablePreset::from_settings` and `to_json` to a user-selected local file. Custom background images, LUT files, device details, routing and privacy choices remain profile-local.

## Product and platform work

| Roadmap | Remaining work and prerequisites |
| --- | --- |
| A1, B3, C5, G11, J09, L02, L05 | Shared-texture GPU pipeline and parallel canvases need device-loss handling and hardware validation on hybrid GPUs and supported inference backends. Preserve a single decode and a bounded CPU fallback. |
| A4, F01–F04, F06 | Live transport and lens ownership, handoff and rollback need authenticated USB/Wi-Fi sessions and representative Camera2 devices. Confirm the first usable frame and test permission revocation and device loss. |
| A5, E01 | A Windows virtual microphone requires a signed driver package, install and uninstall validation, mute behavior and interoperability with real capture clients. Keep VB-Cable available while the separate package is developed. |
| A7, B6, E14, F18–F19, G04 | Echo cancellation, source selection and monitoring need explicit playback-loopback permission, drift compensation and real endpoint checks. Keep source, monitor and program distinct. |
| F20 | A compact device health view needs current power, link and thermal states. Keep charging and temperature separate from connection failures. |
| A8–A10, B1–B2, G09–G10, G14–G16, J01–J04, J10–J11, J13, J15 | Scenes, document capture, multi-camera layouts and operator controls need new runtime and UI paths. Concurrent front/rear capture requires device-reported Camera2 combinations, consent and thermal testing. Validate mixed local and phone inputs, keyboard access and real MIDI or pedal devices. Exclude the CamWisp virtual output from eligible inputs. |
| B4–B5, C4, E18–E19, F08–F17 | Better matting, relighting, document alignment and AR assets need local model or effect development and tests across representative lighting and hardware. Fail closed where the effect protects sensitive output. |
| B7, E02–E07, E17, G01, G05–G08, G17–G18, J07–J08, J16, L01, L03–L04 | Recording needs explicit start, persistent indication, independent bounded queues, reclaimable storage and crash recovery. Verify OS capture permissions, encoder availability, long-session sync and disk/endpoint failure. Hardware encoding and window capture depend on the platform. |
| B9, E08–E13, E20, G12–G13, G19, J05–J06, L06 | Teleprompter, private controls, authenticated cues and accessibility need UI and runtime integration. Verify that all operator surfaces stay out of published, recorded and shared pixels. |
| C1, L07–L08 | Linux and ARM64 packages need physical PipeWire/V4L2 and Windows ARM64 verification, ABI and installer checks, and fresh and upgrade coverage with pairing intact. |
| C2 | macOS output needs a Core Media I/O Camera Extension, Apple entitlements, signing and notarization. Verify meeting clients on supported Intel and Apple Silicon systems. |
| C3 | iOS capture needs an AVFoundation app, device provisioning and real-device checks for capture permission, background restrictions and transport. Start with Wi-Fi and evaluate wired support separately. |

## Cargo manifest cleanup

| Manifest diagnostic | Coordinator edit |
| --- | --- |
| `phonecam-core`: unused dependency `windows` | Remove the `[target.'cfg(windows)'.dependencies]` table from `crates/phonecam-core/Cargo.toml`. The workspace dependency still serves other crates. |
| `phonecam-media`: unused dependency `phonecam-framebus` | Move `phonecam-framebus = { workspace = true }` from regular to dev-dependencies in `crates/phonecam-media/Cargo.toml`. The `publish_bench` example uses it. |
| `phonecam-ui`: unused dependency `phonecam-core` | Remove `phonecam-core = { workspace = true }` from `crates/phonecam-ui/Cargo.toml`. Pass the roadmap readouts through the app's UI model. |

Run a workspace check once without `--locked` after those edits to refresh the workspace entries in `Cargo.lock`. Verify that the core entry loses `windows`, the UI entry loses `phonecam-core`, and the media entry retains `phonecam-framebus` for its example. Check the locked workspace and all targets afterward. Keep the workspace version and release gate as they are.
