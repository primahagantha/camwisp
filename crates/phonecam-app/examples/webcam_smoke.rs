//! Interactive, opt-in test. Never enable output or dispatch arbitrary side effects.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    use gpui::{AnyWindowHandle, App, AppContext, Keystroke, WindowOptions};
    use phonecam_app::{
        local_camera,
        runtime::{PublishScratch, Runtime},
    };
    use phonecam_ui::{
        views::{studio::Inputs, AppView},
        SideEffect,
    };
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        time::{Duration, Instant},
    };
    let formats = std::env::args().nth(2).as_deref() == Some("--formats");
    let soak = std::env::args().nth(2).as_deref() == Some("--soak");
    let synthetic = std::env::args().nth(1).as_deref() == Some("--synthetic");
    anyhow::ensure!(
        !(soak || formats) || !synthetic,
        "Soak requires an explicitly selected live input"
    );
    let devices = if synthetic {
        Vec::new()
    } else {
        local_camera::list()?
    };
    let Some(name) = std::env::args().nth(1) else {
        for device in devices {
            println!("{}", device.name);
        }
        return Ok(());
    };
    anyhow::ensure!(
        phonecam_app::cli::env_var_os_alias("CAMWISP_DATA_DIR", "PHONECAM_DATA_DIR").is_some(),
        "Choose a disposable test profile"
    );
    let mut matches = devices.into_iter().filter(|d| d.name == name);
    let device = matches.next();
    anyhow::ensure!(synthetic || device.is_some(), "Camera not found");
    anyhow::ensure!(matches.next().is_none(), "Ambiguous camera name");
    let passed = Arc::new(AtomicBool::new(false));
    let result = passed.clone();
    let run = move |cx: &mut App| {
        cx.text_system()
            .add_fonts(phonecam_ui::bundled_fonts())
            .unwrap();
        phonecam_ui::bind_keys(cx);
        let opening = cx.open_window(WindowOptions::default(), move |_, cx| {
            cx.new(|cx| {
                let mut view = AppView::new();
                view.inputs = Some(Inputs {
                    selected: Some(name),
                    preview_only: true,
                    ..Default::default()
                });
                view.set_focus_handle(cx.focus_handle());
                view
            })
        });
        cx.spawn(async move |cx| {
            let window = opening.await.unwrap();
            cx.update(move |cx| {
        window
            .update(cx, |v, w, cx| w.focus(v.focus_handle.as_ref().unwrap(), cx))
            .unwrap();
        let handle = AnyWindowHandle::from(window);
        let stop = Arc::new(AtomicBool::new(false));
        let runtime = Runtime::new(&phonecam_ui::views::Settings {
            preview_enabled: true,
            vcam_enabled: false,
            ..Default::default()
        });
        let master = Runtime::new(&phonecam_ui::views::Settings {
            vcam_enabled: false,
            ..Default::default()
        });
        let start = Instant::now();
        let limit = Duration::from_secs(if soak { 1830 } else { 45 });
        let mailbox = Arc::new(local_camera::Mailbox::default());
        let ready = Arc::new(local_camera::FrameReady::default());
        let worker = {
            let ready = ready.clone();
            let stop = stop.clone();
            let rt = runtime.clone();
            let mailbox = mailbox.clone();
            std::thread::spawn(move || {
                let mut scratch = PublishScratch::default();

                let mut frames = 0;
                let Some(device) = device else {
                    let y = vec![120; 640 * 360];
                    let uv = vec![128; 320 * 180];
                    while !stop.load(Ordering::Acquire) && start.elapsed() < Duration::from_secs(60)
                    {
                        let p = phonecam_media::YuvPlanes {
                            width: 640,
                            height: 360,
                            y: &y,
                            u: &uv,
                            v: &uv,
                            y_stride: 640,
                            u_stride: 320,
                            v_stride: 320,
                        };
                        assert!(!rt.publish_local(p, &mut scratch));
                        ready.signal();
                        frames += 1;
                        std::thread::sleep(Duration::from_millis(33));
                    }
                    return Ok(frames);
                };
                let mut last = Instant::now();
                let mut max_gap = Duration::ZERO;
                let mut reports = 0;
                let mut switch = 0;
                let mut modes = Vec::new();
                let mut next_switch = Instant::now();
                let mut awaiting = None;
                local_camera::capture(&device, &stop, &mailbox, |planes, view| {
                    rt.orient_webcam(view.preview, view.output, view.rotation);
                    if frames > 0 {
                        max_gap = max_gap.max(last.elapsed());
                    }
                    last = Instant::now();
                    if start.elapsed().as_secs() / 60 > reports {
                        reports += 1;
                        println!("minute {reports} received {frames} max gap {max_gap:?}");
                        max_gap = Duration::ZERO;
                    }
                    if let Some(driver) = mailbox.take() {
                        if formats {
                            if modes.is_empty() {
                                for size in ["640 × 480", "1280 × 720"] {
                                    let id = driver
                                        .modes
                                        .iter()
                                        .position(|m| {
                                            m.starts_with(size) && m.contains("30.00 fps")
                                        })
                                        .ok_or_else(|| {
                                            anyhow::anyhow!("Required mode unavailable")
                                        })?;
                                    modes.push(id);
                                }
                            }
                            if let Some((index, requested_at)) = awaiting.take() {
                                let elapsed = Instant::now().duration_since(requested_at);
                                anyhow::ensure!(
                                    driver.requested == Some(index)
                                        && driver.warning.is_none()
                                        && driver.actual.ends_with(&driver.modes[index]),
                                    "Format switch failed"
                                );
                                switch += 1;
                                println!("mode {switch} first sample {elapsed:?}");
                                next_switch = Instant::now() + Duration::from_millis(600);
                            }
                        }
                        println!(
                            "reader {} formats {} controls {} warning {:?}",
                            driver.actual,
                            driver.modes.len(),
                            driver.properties.len(),
                            driver.warning
                        );
                    }
                    if formats && awaiting.is_none() && Instant::now() >= next_switch {
                        if switch == 20 {
                            stop.store(true, Ordering::Release);
                        } else if !modes.is_empty() {
                            let index = modes[switch % 2];
                            awaiting = Some((index, Instant::now()));
                            mailbox.request(phonecam_ui::views::studio::Request::Format(index));
                        }
                    }
                    assert!(!rt.publish_local(planes, &mut scratch));
                    if rt.frames.lock().is_some() {
                        ready.signal();
                    }
                    frames += 1;
                    if start.elapsed() > limit + Duration::from_secs(2) {
                        stop.store(true, Ordering::Release);
                    }
                    Ok(())
                })?;
                anyhow::ensure!(!formats || switch == 20, "Incomplete mode switches");
                Ok::<_, anyhow::Error>(frames)
            })
        };
        cx.spawn(async move |cx| {
            let mut steps = 0;
            let mut due: Option<Instant> = None;
            let mut displayed = 0;
            let mut ok = false;
            let mut live_since = None;
            let mut phase = None;
            let mut last_frame = Instant::now();
            let mut last_count = 0;
            let mut last_report = 0;
            while !worker.is_finished() && start.elapsed() < limit {
                let tick = cx.background_executor().timer(Duration::from_millis(30));
                local_camera::FrameReady::wait_or_tick(Some(&ready), tick).await;
                let frame = runtime.frames.lock().take();
                if let Some(f) = frame {
                    if window
                        .update(cx, |v, w, cx| {
                            if let Some(b) = v.set_preview_in(f.bgra, f.width, f.height, Some(w)) {
                                runtime.return_buffer(b);
                            }
                            cx.notify();
                        })
                        .is_err()
                    {
                        break;
                    }
                    displayed += 1;
                    last_frame = Instant::now();
                    live_since.get_or_insert(last_frame);
                    if due.is_none() {
                        println!("first frame {:?}", start.elapsed());
                        due = Some(Instant::now() + Duration::from_millis(600));
                    }
                }
                if formats {
                    ok=displayed>=20;
                    continue;
                }
                if soak {
                    if last_frame.elapsed() > Duration::from_secs(10) {
                        break;
                    }
                    let Some(first) = live_since else { continue };
                    let elapsed = first.elapsed().as_secs();
                    if elapsed / 60 > last_report {
                        last_report = elapsed / 60;
                        println!(
                            "minute {last_report} preview submissions {}",
                            displayed - last_count
                        );
                        last_count = displayed;
                        if last_report >= 8 {
                            // Report session residency only. No pixels or detected poses.
                            let s = runtime.vision().latest_results();
                            println!("vision backend {:?} face_model {} matte_model {} hand_model {}",
                                s.backend, s.has_face_model, s.has_segmentation_model, s.keypoint_gestures);
                        }
                    }
                    if elapsed >= 1800 {
                        ok = last_report == 30;
                        break;
                    }
                    let next = elapsed / 10;
                    if phase != Some(next) {
                        phase = Some(next);
                        exercise(&runtime, &master, &mailbox, next as usize);
                        let state = runtime.state.lock().clone();
                        if window
                            .update(cx, |v, _, cx| {
                                v.state = state;
                                if let Some(i) = v.inputs.as_mut() {
                                    i.transform = *mailbox.view.lock();
                                }
                                cx.notify();
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                    continue;
                }
                if due.is_none_or(|t| Instant::now() < t) {
                    continue;
                }
                let expected = steps % 2 == 1;
                let state = window
                    .update(cx, |v, w, _| {
                        (
                            v.focus_preview,
                            w.is_fullscreen(),
                            v.inputs.as_ref().is_some_and(|i| i.preview_only),
                        )
                    })
                    .ok();
                if state != Some((expected, expected, true)) {
                    println!("unexpected fullscreen state at step {steps} {state:?}");
                    break;
                }
                if steps == 40 {
                    // Exercise loss while full screen, with no further frames handed to the view.
                    window
                        .update(cx, |v, w, cx| {
                            v.fullscreen(w, cx);
                            cx.notify();
                        })
                        .unwrap();
                    cx.background_executor()
                        .timer(Duration::from_millis(400))
                        .await;
                    ok = window
                        .update(cx, |v, w, cx| {
                            let entered = v.focus_preview && w.is_fullscreen();
                            v.clear_preview_in(Some(w));
                            v.inputs.as_mut().unwrap().selected = None;
                            cx.notify();
                            entered
                        })
                        .unwrap_or(false);
                    cx.background_executor()
                        .timer(Duration::from_millis(400))
                        .await;
                    ok &= window
                        .update(cx, |v, w, cx| {
                            !v.focus_preview
                                && !w.is_fullscreen()
                                && v.preview_image.is_none()
                                && v.focus_control("source-refresh", w, cx)
                        })
                        .unwrap_or(false);
                    break;
                }
                let key = match steps % 4 {
                    0 => "f11",
                    1 => "escape",
                    _ => "enter",
                };
                if key == "enter" {
                    let id = if expected { "exit-full" } else { "fullscreen" };
                    if !window
                        .update(cx, |v, w, cx| v.focus_control(id, w, cx))
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
                handle
                    .update(cx, |_, w, cx| {
                        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                    })
                    .unwrap();
                for e in phonecam_ui::drain_effects() {
                    if matches!(e, SideEffect::ToggleFocusPreview) {
                        window
                            .update(cx, |v, w, cx| {
                                v.fullscreen(w, cx);
                                cx.notify();
                            })
                            .unwrap();
                    }
                }
                steps += 1;
                due = Some(Instant::now() + Duration::from_millis(400));
            }
            stop.store(true, Ordering::Release);
            let elapsed = start.elapsed();
            let wait = Instant::now();
            while !worker.is_finished() && wait.elapsed() < Duration::from_secs(4) {
                cx.background_executor()
                    .timer(Duration::from_millis(20))
                    .await;
            }
            if worker.is_finished() {
                match worker.join() {
                    Ok(Ok(frames)) => {
                        println!(
                            "steps {steps}, captured {frames}, submitted {displayed}, elapsed {elapsed:?}"
                        );
                        result.store(
                            ok && (formats || ((soak || steps == 40) && displayed >= 40)),
                            Ordering::Release,
                        );
                    }
                    Ok(Err(e)) => eprintln!("Camera error {e:#}"),
                    Err(_) => eprintln!("Worker failed"),
                }
            }
            cx.update(|cx| cx.quit());
        }).detach();
        });
        }).detach();
    };
    gpui_platform::application().run(run);
    anyhow::ensure!(passed.load(Ordering::Acquire), "Incomplete preview test");
    Ok(())
}

/// Ten-second phases, one source, no publication or audio. The test profile is disposable.
#[cfg(windows)]
fn exercise(
    rt: &phonecam_app::runtime::Runtime,
    master: &phonecam_app::runtime::Runtime,
    mailbox: &phonecam_app::local_camera::Mailbox,
    phase: usize,
) {
    use phonecam_media::{
        effects::FramingPreset, ArOverlayMode, BackgroundMode, GestureMode, LutPreset,
    };
    use phonecam_ui::views::studio::Composition;
    let minute = phase / 6;
    let cycle = phase % 6;
    let mut view = Composition::default();
    if (2..=5).contains(&minute) {
        view.rotation = (phase % 4) as u32 * 90;
        view.preview = phase % 2 == 1;
        view.ratio = (phase % 5) as u8;
        view.zoom = (phase % 4) as u8;
        view.x = (phase % 9) as i8 - 4;
        view.y = -view.x;
        view.fill = cycle % 2 == 1;
    }
    *mailbox.view.lock() = view;
    let presets = LutPreset::all();
    let accessories = ArOverlayMode::all();
    let ar = if (12..=16).contains(&minute) {
        accessories[(phase - 72) % accessories.len()]
    } else {
        ArOverlayMode::Off
    };
    // Reactivate after two idle periods to exercise lazy session reloads.
    let restart = matches!(minute, 24 | 26);
    let tracking = (9..=11).contains(&minute) || restart;
    let gestures = (17..=20).contains(&minute) || restart;
    let blur = (7..=8).contains(&minute) || minute == 21 || restart;
    let mut settings = phonecam_ui::views::Settings {
        preview_enabled: true,
        vcam_enabled: false,
        preview_eco_mode: matches!(minute, 1 | 5 | 8 | 10 | 16 | 20 | 21 | 23 | 25 | 27 | 29),
        vision_compute_mode: match minute {
            9 | 17 => phonecam_media::VisionComputeMode::PureRustOnly,
            10 | 18 => phonecam_media::VisionComputeMode::CpuOnly,
            _ => phonecam_media::VisionComputeMode::AutoDirectMl,
        },
        vision_max_fps: if minute % 2 == 1 { 15 } else { 30 },
        auto_framing: tracking || minute == 21,
        group_framing: minute == 10,
        hand_gestures: gestures || minute == 21,
        gesture_mode: match (minute, cycle) {
            (17, 0..=2) => GestureMode::CoreThree,
            (17, _) => GestureMode::AllSix,
            (19.., _) => GestureMode::StudioSixteen,
            _ => GestureMode::StudioTen,
        },
        ar_overlay_mode: ar,
        ar_opacity: if cycle % 2 == 1 { 65 } else { 100 },
        portrait_blur: blur,
        portrait_blur_intensity: 0.3 + cycle as f32 * 0.1,
        background_mode: match cycle % 3 {
            1 => BackgroundMode::Solid(0x163547),
            2 => BackgroundMode::ChromaKey(0x00B140),
            _ => BackgroundMode::Blur,
        },
        vignette_enabled: minute == 6 && cycle % 2 == 1,
        show_zebra_clipping: minute == 4,
        show_thirds_grid: minute == 4,
        ..Default::default()
    };
    if minute == 6 || minute == 21 {
        settings.lut_preset = presets[cycle % presets.len()];
        settings.lut_strength = 0.8;
    }
    master.state.lock().settings = settings;
    rt.sync_local_effects(master);
    rt.set_gesture_rehearsal(gestures);
    if tracking {
        rt.local_preset(FramingPreset::all()[cycle % 3]);
    }
}
