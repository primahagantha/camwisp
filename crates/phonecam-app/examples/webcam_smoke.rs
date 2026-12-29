//! Interactive, opt-in test. Never enable output or dispatch arbitrary side effects.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    use gpui::{AnyWindowHandle, App, AppContext, Application, Keystroke, WindowOptions};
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
    let synthetic = std::env::args().nth(1).as_deref() == Some("--synthetic");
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
        std::env::var_os("PHONECAM_DATA_DIR").is_some(),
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
        let window = cx
            .open_window(WindowOptions::default(), |_, cx| {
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
            })
            .unwrap();
        window
            .update(cx, |v, w, _| w.focus(v.focus_handle.as_ref().unwrap()))
            .unwrap();
        let handle = AnyWindowHandle::from(window);
        let stop = Arc::new(AtomicBool::new(false));
        let runtime = Runtime::new(&phonecam_ui::views::Settings {
            preview_enabled: true,
            vcam_enabled: false,
            ..Default::default()
        });
        let start = Instant::now();
        let worker = {
            let stop = stop.clone();
            let rt = runtime.clone();
            std::thread::spawn(move || {
                let mut scratch = PublishScratch::default();
                let mailbox = local_camera::Mailbox::default();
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
                        frames += 1;
                        std::thread::sleep(Duration::from_millis(33));
                    }
                    return Ok(frames);
                };
                local_camera::capture(&device, &stop, &mailbox, |planes, _| {
                    if let Some(driver) = mailbox.take() {
                        println!(
                            "formats {} controls {}",
                            driver.modes.len(),
                            driver.properties.len()
                        );
                    }
                    assert!(!rt.publish_local(planes, &mut scratch));
                    frames += 1;
                    if start.elapsed() > Duration::from_secs(60) {
                        stop.store(true, Ordering::Release);
                    }
                    Ok(())
                })?;
                Ok::<_, anyhow::Error>(frames)
            })
        };
        cx.spawn(async move |cx| {
            let mut steps = 0;
            let mut due: Option<Instant> = None;
            let mut displayed = 0;
            let mut ok = false;
            while !worker.is_finished() && start.elapsed() < Duration::from_secs(45) {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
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
                    if due.is_none() {
                        println!("first frame {:?}", start.elapsed());
                        due = Some(Instant::now() + Duration::from_millis(600));
                    }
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
                            v.fullscreen(w);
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
                        .update(cx, |v, w, _| {
                            !v.focus_preview
                                && !w.is_fullscreen()
                                && v.preview_image.is_none()
                                && v.focus_control("source-refresh", w)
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
                        .update(cx, |v, w, _| v.focus_control(id, w))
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
                                v.fullscreen(w);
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
                        result.store(ok && steps == 40 && displayed >= 40, Ordering::Release);
                    }
                    Ok(Err(e)) => eprintln!("Camera error {e:#}"),
                    Err(_) => eprintln!("Worker failed"),
                }
            }
            cx.update(|cx| cx.quit()).unwrap();
        }).detach();
    };
    Application::new().run(run);
    anyhow::ensure!(passed.load(Ordering::Acquire), "Incomplete preview test");
    Ok(())
}
