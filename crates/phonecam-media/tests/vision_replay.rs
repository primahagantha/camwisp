//! Deterministic Gate 0 replay and regression diagnostic suite for PhoneCam vision.
//!
//! Covers full synthetic frame sequences (without requiring a physical phone or webcam):
//! - Gesture temporal behavior (long 10s hold, 1-frame dropout, post-stall gap, side-arm entry)
//! - Face detection lighting/aspect/zero-contrast behavior (portrait 4:5, beige wall)
//! - Portrait bokeh & matte consistency
//! - Local ONNX runtime / model discovery & session probe (when installed in `Program Files\PhoneCam`)

use phonecam_media::{
    apply_ar_overlay_with_landmarks, apply_background_effect_with_matte,
    apply_lut_preset_with_strength, apply_portrait_bokeh_with_matte, apply_studio_vignette,
    ArOverlayMode, AutoFramingTracker, BackgroundMode, EffectsScratch, FaceDetector,
    GestureDetector, GestureMode, HandGesture, LocalVisionEngine, LutPreset, SegFailurePolicy,
    VisionConfig,
};

// Synthetic wrist, knuckles and joints in meters. Each finger can extend or
// curl into the palm. Index-to-thumb contact represents an OK pinch.
fn synthetic_keypoints(extended: u8, pinch: bool) -> phonecam_media::HandKeypoints {
    let mut world = [[0.0f32; 3]; 21];
    for (finger, (x, y, slope)) in [
        (-0.032, -0.080, -0.28),
        (-0.010, -0.085, -0.08),
        (0.012, -0.082, 0.12),
        (0.034, -0.075, 0.30),
    ]
    .into_iter()
    .enumerate()
    {
        let base = 5 + 4 * finger;
        world[base] = [x, y, 0.0];
        let joints = if extended & (2 << finger) != 0 {
            [0.030, 0.052, 0.072].map(|len| [x + len * slope, y - len, 0.0])
        } else {
            [
                [x, y - 0.024, -0.012],
                [x, y + 0.005, -0.025],
                [x, y + 0.030, -0.015],
            ]
        };
        world[base + 1..base + 4].copy_from_slice(&joints);
    }
    let thumb = if pinch {
        world[6..9].copy_from_slice(&[
            [-0.042, -0.105, -0.010],
            [-0.055, -0.100, -0.015],
            [-0.058, -0.082, -0.010],
        ]);
        [
            [-0.028, -0.020, 0.0],
            [-0.045, -0.045, -0.005],
            [-0.055, -0.068, -0.008],
            world[8],
        ]
    } else if extended & 1 != 0 {
        [
            [-0.025, -0.020, 0.0],
            [-0.046, -0.042, 0.0],
            [-0.068, -0.066, 0.0],
            [-0.088, -0.090, 0.0],
        ]
    } else {
        [
            [-0.022, -0.022, 0.0],
            [-0.028, -0.048, -0.010],
            [-0.015, -0.065, -0.018],
            [0.002, -0.068, -0.020],
        ]
    };
    world[1..5].copy_from_slice(&thumb);
    phonecam_media::HandKeypoints {
        lm_crop: world.map(|[x, y, z]| [112.0 + x * 700.0, 140.0 + y * 700.0, z * 700.0]),
        lm_img_norm: world.map(|[x, y, _]| [0.58 + x * 1.5, 0.65 + y * 1.5]),
        img_aspect: 16.0 / 9.0,
        lm_world: world,
        confidence: 0.95,
        handedness: 0.5,
    }
}

#[test]
fn extended_poses_are_silent_in_core_three_and_fire_once_in_all_six() {
    for (hand, expected) in [
        (synthetic_keypoints(2, false), HandGesture::IndexPoint),
        (synthetic_keypoints(28, true), HandGesture::PinchOk),
    ] {
        for mode in [GestureMode::CoreThree, GestureMode::AllSix] {
            let mut detector = GestureDetector::with_mode(mode);
            let hits: Vec<_> = (1..=30)
                .filter_map(|frame| {
                    let event = detector.detect_from_keypoints_dt(&[hand], None, None, 50);
                    event.triggered.then_some((frame, event.gesture))
                })
                .collect();
            if mode == GestureMode::CoreThree {
                assert!(
                    hits.is_empty(),
                    "{expected:?} generated a command in {mode:?}: {hits:?}"
                );
            } else {
                assert_eq!(
                    hits,
                    [(10, expected)],
                    "unexpected debounce or duplicate command for {expected:?}"
                );
            }
        }
    }
}

#[test]
fn ambiguous_two_hand_pinch_interrupts_hold_without_rearming_after_firing() {
    let pinch = synthetic_keypoints(28, true);
    let mut near = pinch;
    near.lm_crop[4][0] += 34.0;
    near.lm_world[4][2] += 0.04;
    let second = synthetic_keypoints(0, false);
    for mode in [GestureMode::AllSix, GestureMode::StudioSixteen] {
        let mut single = GestureDetector::with_mode(mode);
        assert_eq!(
            (0..20)
                .filter(|_| single
                    .detect_from_keypoints_dt(&[near], None, None, 100)
                    .triggered)
                .count(),
            1
        );
        let mut detector = GestureDetector::with_mode(mode);
        for _ in 0..10 {
            detector.detect_from_keypoints_dt(&[], None, None, 100);
        }
        for _ in 0..4 {
            assert!(
                !detector
                    .detect_from_keypoints_dt(&[pinch], None, None, 100)
                    .triggered
            );
        }
        let event = detector.detect_from_keypoints_dt(&[near, second], None, None, 100);
        assert!(!event.triggered);
        assert!(event.ambiguous);
        for _ in 0..4 {
            assert!(
                !detector
                    .detect_from_keypoints_dt(&[pinch], None, None, 100)
                    .triggered
            );
        }
        let event = detector.detect_from_keypoints_dt(&[pinch], None, None, 100);
        assert_eq!(event.gesture, HandGesture::PinchOk);
        assert!(event.triggered);
        for _ in 0..20 {
            assert!(
                !detector
                    .detect_from_keypoints_dt(&[near, second], None, None, 100)
                    .triggered
            );
        }
        for _ in 0..8 {
            assert!(
                !detector
                    .detect_from_keypoints_dt(&[pinch], None, None, 100)
                    .triggered
            );
        }
    }
}

#[test]
fn thumbs_up_pixel_classifier_is_gated_by_gesture_mode() {
    let (w, h) = (320, 240);
    let mut frame = solid_bgra(w, h, 50, 50, 50);
    fill_rect(&mut frame, w, 130, 190, 120, 175, 120, 150, 210);
    fill_rect(&mut frame, w, 130, 145, 90, 120, 120, 150, 210);
    for mode in [GestureMode::CoreThree, GestureMode::AllSix] {
        let mut detector = GestureDetector::with_mode(mode);
        let hits: Vec<_> = (1..=30)
            .filter_map(|frame_num| {
                let event = detector.detect_with_dt(&frame, w, h, None, 50);
                event.triggered.then_some((frame_num, event.gesture))
            })
            .collect();
        if mode == GestureMode::CoreThree {
            assert!(
                hits.is_empty(),
                "thumb pose generated a CoreThree command: {hits:?}"
            );
        } else {
            assert_eq!(hits, [(10, HandGesture::ThumbsUp)]);
        }
    }
}

#[test]
fn studio_gesture_requires_release_and_cooldown_after_invalid_keypoints() {
    let palm = synthetic_keypoints(31, false);
    let mut detector = GestureDetector::with_mode(GestureMode::StudioSixteen);
    let mut sample = |hands: &[phonecam_media::HandKeypoints]| {
        detector.detect_from_keypoints_dt(hands, None, None, 50)
    };
    for _ in 0..20 {
        assert!(!sample(&[]).triggered);
    }
    for _ in 0..9 {
        assert!(!sample(&[palm]).triggered);
    }
    let first = sample(&[palm]);
    assert!(first.triggered);
    assert_eq!(first.gesture, HandGesture::OpenPalm);

    // Genuine release clears the held pose, but a new hold cannot fire in the
    // 1.5 second cooldown, even when exposure to the pose exceeds 500 ms.
    for _ in 0..4 {
        assert!(!sample(&[]).triggered);
    }
    for _ in 0..25 {
        assert!(!sample(&[palm]).triggered);
    }
    for _ in 0..9 {
        assert!(!sample(&[palm]).triggered);
    }
    let second = sample(&[palm]);
    assert!(second.triggered);
    assert_eq!(second.gesture, HandGesture::OpenPalm);

    let mut invalid_world = palm;
    invalid_world.lm_world[9][0] = f32::NAN;
    let mut invalid_location = palm;
    invalid_location.lm_img_norm[9][0] = 1.25;
    for (invalid, label) in [
        (
            phonecam_media::HandKeypoints {
                confidence: f32::NAN,
                ..palm
            },
            "non-finite confidence",
        ),
        (invalid_location, "out-of-range palm center"),
        (invalid_world, "non-finite world coordinate"),
    ] {
        for _ in 0..40 {
            assert!(!sample(&[invalid]).triggered);
        }
        for _ in 0..25 {
            assert!(!sample(&[palm]).triggered, "{label} rearmed a held pose");
        }
    }
    for _ in 0..4 {
        assert!(!sample(&[]).triggered);
    }
    for _ in 0..9 {
        assert!(!sample(&[palm]).triggered);
    }
    assert!(
        sample(&[palm]).triggered,
        "a release followed by a fresh hold should rearm"
    );
}

fn solid_bgra(w: usize, h: usize, b: u8, g: u8, r: u8) -> Vec<u8> {
    let mut buf = vec![0u8; w * h * 4];
    for px in buf.as_chunks_mut::<4>().0 {
        px[0] = b;
        px[1] = g;
        px[2] = r;
        px[3] = 255;
    }
    buf
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    bgra: &mut [u8],
    w: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    b: u8,
    g: u8,
    r: u8,
) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            let idx = (y * w + x) * 4;
            bgra[idx] = b;
            bgra[idx + 1] = g;
            bgra[idx + 2] = r;
            bgra[idx + 3] = 255;
        }
    }
}

fn make_open_palm_frame(w: usize, h: usize) -> Vec<u8> {
    let mut bgra = solid_bgra(w, h, 40, 40, 40);
    // Palm base + 4 vertical fingers + thumb spread
    let cx = w / 2;
    let cy = (h * 60) / 100;
    fill_rect(
        &mut bgra,
        w,
        cx - 35,
        cx + 35,
        cy - 20,
        cy + 35,
        120,
        150,
        210,
    );
    fill_rect(
        &mut bgra,
        w,
        cx - 34,
        cx - 22,
        cy - 82,
        cy - 20,
        120,
        150,
        210,
    );
    fill_rect(
        &mut bgra,
        w,
        cx - 14,
        cx - 2,
        cy - 90,
        cy - 20,
        120,
        150,
        210,
    );
    fill_rect(
        &mut bgra,
        w,
        cx + 6,
        cx + 18,
        cy - 88,
        cy - 20,
        120,
        150,
        210,
    );
    fill_rect(
        &mut bgra,
        w,
        cx + 24,
        cx + 36,
        cy - 75,
        cy - 20,
        120,
        150,
        210,
    );
    bgra
}

fn make_side_entering_palm(w: usize, h: usize) -> Vec<u8> {
    let mut bgra = solid_bgra(w, h, 40, 40, 40);
    // Narrow forearm entering from left edge x=0..70, widening into ~64px palm x=70..130,
    // followed by 4 right-pointing fingers x=131..194.
    fill_rect(&mut bgra, w, 0, 70, 108, 136, 120, 150, 210);
    fill_rect(&mut bgra, w, 70, 130, 90, 154, 120, 150, 210);
    fill_rect(&mut bgra, w, 131, 184, 88, 99, 120, 150, 210);
    fill_rect(&mut bgra, w, 131, 194, 106, 117, 120, 150, 210);
    fill_rect(&mut bgra, w, 131, 190, 124, 135, 120, 150, 210);
    fill_rect(&mut bgra, w, 131, 178, 142, 153, 120, 150, 210);
    bgra
}

#[test]
fn gate0_repro_gesture_temporal_metrics() {
    let (w, h) = (320, 240);
    let palm = make_open_palm_frame(w, h);
    let blank = solid_bgra(w, h, 40, 40, 40);

    // 1. 10-second steady hold at 30 Hz (300 frames @ 33 ms)
    let mut det = GestureDetector::with_mode(GestureMode::CoreThree);
    let mut triggers_10s = 0u32;
    for _ in 0..300 {
        let ev = det.detect_with_dt(&palm, w, h, None, 33);
        if ev.triggered {
            triggers_10s += 1;
        }
    }

    // 2. 1-frame dropout after 430ms hold before triggering
    let mut det_drop = GestureDetector::with_mode(GestureMode::CoreThree);
    for _ in 0..13 {
        let _ = det_drop.detect_with_dt(&palm, w, h, None, 33); // ~429ms
    }
    let _ = det_drop.detect_with_dt(&blank, w, h, None, 33);
    let progress_after_drop = det_drop.hold_progress();
    let mut after_resume = det_drop.detect_with_dt(&palm, w, h, None, 33);
    for _ in 0..3 {
        if after_resume.triggered {
            break;
        }
        after_resume = det_drop.detect_with_dt(&palm, w, h, None, 33);
    }

    // 3. Post-stall 1000ms gap on single observation
    let mut det_stall = GestureDetector::with_mode(GestureMode::CoreThree);
    let ev_stall = det_stall.detect_with_dt(&palm, w, h, None, 1000);

    // 4. Side-entering horizontal palm from x=0 edge
    let side_palm = make_side_entering_palm(w, h);
    let mut det_side = GestureDetector::with_mode(GestureMode::CoreThree);
    let mut side_best = HandGesture::None;
    for _ in 0..18 {
        let ev = det_side.detect_with_dt(&side_palm, w, h, None, 33);
        if ev.gesture != HandGesture::None {
            side_best = ev.gesture;
        }
    }

    println!(
        "[GATE0_REPRO] 10s_hold_triggers={triggers_10s} drop_hold_progress={progress_after_drop:.3} \
         resume_trig={} stall_1000ms_trig={} side_palm_class={:?}",
        after_resume.triggered, ev_stall.triggered, side_best
    );
    assert_eq!(
        triggers_10s, 1,
        "continuous 10s hold must fire once until released"
    );
    assert!(
        progress_after_drop >= 0.70,
        "1-frame dropout grace should preserve hold progress"
    );
    assert!(
        after_resume.triggered,
        "holding past 500ms after 1-frame grace must trigger"
    );
    assert!(
        !ev_stall.triggered,
        "single post-stall frame gap must never trigger immediately"
    );
    assert_eq!(
        side_best,
        HandGesture::OpenPalm,
        "side-entering horizontal arm + open palm should sever forearm cleanly"
    );
}

#[test]
fn gate0_repro_face_beige_wall_and_portrait_aspect() {
    let mut det = FaceDetector::new();

    // Featureless skin-toned rectangle (zero eye contrast)
    let (w, h) = (320, 240);
    let mut beige_wall = solid_bgra(w, h, 180, 120, 80);
    fill_rect(&mut beige_wall, w, 110, 210, 60, 190, 120, 150, 210);
    let wall_res = det.detect(&beige_wall, w, h);

    // Portrait 4:5 synthetic face (720x900)
    let mut det_portrait = FaceDetector::new();
    let (pw, ph) = (720, 900);
    let mut portrait = solid_bgra(pw, ph, 160, 120, 90);
    let (fcx, fcy, frx, fry) = (360.0f32, 360.0f32, 105.0f32, 130.0f32);
    for y in 0..ph {
        let dy = (y as f32 - fcy) / fry;
        for x in 0..pw {
            let dx = (x as f32 - fcx) / frx;
            if dx * dx + dy * dy <= 1.0 {
                let idx = (y * pw + x) * 4;
                portrait[idx] = 120;
                portrait[idx + 1] = 150;
                portrait[idx + 2] = 210;
                if (335..=365).contains(&y)
                    && ((300..=335).contains(&x) || (385..=420).contains(&x))
                {
                    portrait[idx] = 80;
                    portrait[idx + 1] = 100;
                    portrait[idx + 2] = 145;
                }
            }
        }
    }
    let portrait_res = det_portrait.detect(&portrait, pw, ph);

    println!(
        "[GATE0_REPRO] beige_wall_conf={:?} portrait_face={:?}",
        wall_res.map(|f| f.confidence),
        portrait_res.map(|f| (f.width, f.height, f.confidence))
    );
    assert!(
        wall_res.is_none(),
        "featureless beige wall must be rejected"
    );
    assert!(
        portrait_res.is_some(),
        "4:5 portrait synthetic face must be detected"
    );
}

#[test]
fn gate0_repro_onnx_probe_and_effects_smoke() {
    let mut engine = LocalVisionEngine::new(&VisionConfig::default());
    let mut bgra = solid_bgra(640, 360, 90, 120, 180);
    let _face = engine.detect_face_upright(&bgra, 640, 360);
    let mut matte = vec![0u8; 256 * 144];
    let seg_ok = engine.segment_person_upright(&bgra, 640, 360, &mut matte);
    println!(
        "[GATE0_REPRO] active_backend={:?} has_face_model={} has_seg_model={} seg_ok={} bokeh_label={}",
        engine.backend_status(),
        engine.has_face_model(),
        engine.has_segmentation_model(),
        seg_ok,
        engine.portrait_bokeh_status_label()
    );

    let mut scratch = EffectsScratch::default();
    let matte = vec![200u8; 256 * 144];
    apply_portrait_bokeh_with_matte(&mut bgra, 640, 360, &matte, 256, 144, 0.7, &mut scratch);
    apply_lut_preset_with_strength(&mut bgra, LutPreset::WarmStudio, 0.8);

    let mut tracker = AutoFramingTracker::default();
    tracker.step_with_dt(None, 0.033);
    let _crop = tracker.compute_crop_f32(640, 360);
}

#[test]
fn gate4_personal_calibration_background_modes_and_2d_ar_smoke() {
    // 1. Personal gesture prototype capture + negative clutter rejection
    let (w, h) = (320, 240);
    let palm = make_open_palm_frame(w, h);
    let mut det = GestureDetector::with_mode(GestureMode::CoreThree);
    assert!(det.capture_prototype_from_frame(HandGesture::OpenPalm, &palm, w, h, None, None));
    assert_eq!(det.prototype_bank().core_three_counts(), [1, 0, 0]);
    let blank = solid_bgra(w, h, 40, 40, 40);
    assert!(!det.capture_prototype_from_frame(HandGesture::OpenPalm, &blank, w, h, None, None));

    // 2. Background modes: Solid + PrivacySafe matte failure
    let mut frame = solid_bgra(320, 180, 120, 130, 140);
    let mut matte = vec![0u8; 256 * 144];
    for y in 40..120 {
        for x in 100..156 {
            matte[y * 256 + x] = 255;
        }
    }
    let mut scratch = EffectsScratch::default();
    apply_background_effect_with_matte(
        &mut frame,
        320,
        180,
        &matte,
        256,
        144,
        BackgroundMode::Solid(0x001E293B),
        0.7,
        None,
        SegFailurePolicy::Convenience,
        None,
        0,
        true,
        &mut scratch,
    );
    // Corner pixel is background -> replaced with Studio Dark (R=0x1E, G=0x29, B=0x3B)
    assert_eq!((frame[0], frame[1], frame[2]), (0x3B, 0x29, 0x1E));

    // Absent matte + PrivacySafe draws darkened slate, never leaking raw background
    let mut private_frame = solid_bgra(160, 90, 220, 220, 220);
    apply_background_effect_with_matte(
        &mut private_frame,
        160,
        90,
        &[],
        0,
        0,
        BackgroundMode::ChromaKey(0x0000B140),
        0.8,
        None,
        SegFailurePolicy::PrivacySafe,
        None,
        0,
        true,
        &mut scratch,
    );
    assert!(private_frame[0] < 40 && private_frame[1] < 40 && private_frame[2] < 40);

    // 3. 2D AR overlay + vignette
    let lm = Some([
        (0.40, 0.45),
        (0.60, 0.45),
        (0.50, 0.56),
        (0.43, 0.68),
        (0.57, 0.68),
    ]);
    let mut ar_frame = solid_bgra(320, 180, 180, 180, 180);
    apply_ar_overlay_with_landmarks(
        &mut ar_frame,
        320,
        180,
        lm,
        90,
        ArOverlayMode::StudioGlasses,
    );
    apply_studio_vignette(&mut ar_frame, 320, 180, 0.85);
    assert!(ar_frame[0] < 160);
}

#[test]
fn gate5_staged_hand_models_and_keypoint_pipeline_smoke() {
    use phonecam_media::{compute_keypoint_mlp_probs, extract_keypoint_features, HandKeypoints};

    let cfg = VisionConfig {
        gesture_mode: GestureMode::CoreThree,
        ..VisionConfig::default()
    };
    let mut engine = LocalVisionEngine::new(&cfg);
    let blank = solid_bgra(320, 180, 40, 40, 40);
    let res = engine.detect_gesture_upright(&blank, 320, 180, None, 33);
    assert_eq!(res.event.gesture, HandGesture::None);
    assert!(!res.event.triggered);

    // If `dist/unpacked/models` + `onnxruntime.dll` are present, verify hand models load cleanly.
    if std::path::Path::new("dist/unpacked/models/palm_detection_mediapipe_2023feb.onnx").is_file()
        && std::path::Path::new(r"C:\Program Files\PhoneCam\models\onnxruntime.dll").is_file()
    {
        assert!(engine.has_hand_models());
    }

    // Verify 34-D feature extraction + 8 KB MLP executes cleanly on valid keypoints.
    let mut world = [[0.0f32; 3]; 21];
    world[9] = [0.0, -0.08, 0.0];
    let kp = HandKeypoints {
        lm_crop: [[112.0, 112.0, 0.0]; 21],
        lm_img_norm: [[0.5, 0.5]; 21],
        img_aspect: 16.0 / 9.0,
        lm_world: world,
        confidence: 0.9,
        handedness: 0.5,
    };
    let feats = extract_keypoint_features(&kp).expect("valid palm scale");
    let probs = compute_keypoint_mlp_probs(&feats);
    let sum: f32 = probs.iter().sum();
    assert!((sum - 1.0).abs() < 1e-4);
}
