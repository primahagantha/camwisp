//! Offline single-frame or --clips (30 frames at simulated 15 fps) diagnostic without camera I/O.
use phonecam_media::{GestureMode, LocalVisionEngine, VisionConfig};
use std::{collections::BTreeMap, io::Read, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let models =
        PathBuf::from(args.next().ok_or("Expected local model directory")?).canonicalize()?;
    let mut engine = LocalVisionEngine::new(&VisionConfig {
        ort_dylib_path: Some(models.clone()),
        model_dir: Some(models),
        gesture_mode: GestureMode::StudioSixteen,
        ..Default::default()
    });
    let mut args = args.peekable();
    let clips = args.next_if(|v| v == "--clips").is_some();
    let side = if clips { 256 } else { 384 };
    let mut frame = vec![0; side * side * 4];
    for input in args {
        let path = PathBuf::from(input);
        let mut file = std::fs::File::open(&path)?;
        let size = file.metadata()?.len();
        if size == 0 || !size.is_multiple_of(frame.len() as u64) {
            return Err("Expected complete BGRA frames".into());
        }
        let mut trace = if clips && std::env::var_os("CAMWISP_TRACE_POSE").is_some() {
            Some(std::io::BufWriter::new(std::fs::File::create(
                path.with_extension("motion.csv"),
            )?))
        } else {
            None
        };
        let mut counts = BTreeMap::new();
        if clips && !size.is_multiple_of(30 * frame.len() as u64) {
            return Err("Incomplete clip".into());
        }
        let mut triggers = BTreeMap::new();
        for i in 0..size / frame.len() as u64 {
            file.read_exact(&mut frame)?;
            if !clips || i % 30 == 0 {
                engine.reset();
            }
            let face = engine.detect_face_upright(&frame, side, side);
            let res = engine.detect_gesture_upright(
                &frame,
                side,
                side,
                face,
                if clips { 67 } else { 33 },
            );
            if let Some(out) = trace.as_mut() {
                use std::io::Write;
                let e = res.event;
                writeln!(
                    out,
                    "{i},{:?},{},{},{},{}",
                    e.gesture, e.center_x, e.center_y, e.confidence, e.triggered
                )?;
            }
            if res.event.triggered {
                *triggers
                    .entry(res.event.gesture.display_name())
                    .or_insert(0usize) += 1;
            }
            if !engine.has_hand_models() || !engine.has_face_model() {
                return Err("Missing hand or face models".into());
            }
            *counts
                .entry(res.event.gesture.display_name())
                .or_insert(0usize) += 1;
        }
        println!(
            "{} {counts:?} triggers={triggers:?}",
            path.file_stem().unwrap_or_default().to_string_lossy()
        );
    }
    Ok(())
}
