//! Offline single-frame diagnostic. No hold simulation, training or camera I/O.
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
    let mut frame = vec![0; 384 * 384 * 4];
    for input in args {
        let path = PathBuf::from(input);
        let mut file = std::fs::File::open(&path)?;
        let size = file.metadata()?.len();
        if size == 0 || !size.is_multiple_of(frame.len() as u64) {
            return Err("Expected complete BGRA frames".into());
        }
        let mut counts = BTreeMap::new();
        for _ in 0..size / frame.len() as u64 {
            file.read_exact(&mut frame)?;
            engine.reset();
            let face = engine.detect_face_upright(&frame, 384, 384);
            let res = engine.detect_gesture_upright(&frame, 384, 384, face, 33);
            if !engine.has_hand_models() || !engine.has_face_model() {
                return Err("Missing hand or face models".into());
            }
            *counts
                .entry(res.event.gesture.display_name())
                .or_insert(0usize) += 1;
        }
        println!(
            "{} {counts:?}",
            path.file_stem().unwrap_or_default().to_string_lossy()
        );
    }
    Ok(())
}
