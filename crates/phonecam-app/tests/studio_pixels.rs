use phonecam_media::effects::{
    apply_ar_overlay_with_landmarks, apply_background_effect_with_matte,
    apply_lut_preset_with_strength, apply_lut_with_strength, apply_portrait_bokeh_with_matte,
    apply_studio_vignette, draw_pointer, ArOverlayMode, BackgroundMode, EffectsScratch, Lut3D,
    LutPreset, SegFailurePolicy,
};

const SIDE: usize = 128;

fn pixel(frame: &[u8], x: usize, y: usize) -> [u8; 4] {
    let index = 4 * (y * SIDE + x);
    frame[index..index + 4].try_into().unwrap()
}

fn person_and_wall() -> (Vec<u8>, Vec<u8>) {
    let mut frame = Vec::with_capacity(SIDE * SIDE * 4);
    let mut matte = Vec::with_capacity(SIDE * SIDE);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let head = (49..79).contains(&x) && (24..58).contains(&y);
            let torso = (40..88).contains(&x) && (56..114).contains(&y);
            let stitch = if x % 2 == 0 { 32 } else { 78 };
            let wall = if (x / 4 + y / 4) % 2 == 0 { 255 } else { 176 };
            if head || torso {
                frame.extend([stitch, 92, 138, 255]);
                matte.push(255);
            } else {
                frame.extend([wall, wall, wall, 255]);
                // A soft matte over a bright wall at the shoulder is a halo risk.
                matte.push(if (36..40).contains(&x) && (64..110).contains(&y) {
                    96
                } else {
                    0
                });
            }
        }
    }
    (frame, matte)
}

fn effect(
    frame: &mut [u8],
    matte: &[u8],
    dimensions: (u32, u32),
    mode: BackgroundMode,
    image: Option<&[u8]>,
    rotation: u32,
) {
    apply_background_effect_with_matte(
        frame,
        SIDE as u32,
        SIDE as u32,
        matte,
        dimensions.0,
        dimensions.1,
        mode,
        0.7,
        image,
        SegFailurePolicy::PrivacySafe,
        None,
        rotation,
        true,
        &mut EffectsScratch::new(),
    );
}

#[test]
fn bokeh_reduces_wall_edge_energy_and_preserves_sharp_foreground() {
    fn energy(
        frame: &[u8],
        x_range: std::ops::Range<usize>,
        y_range: std::ops::Range<usize>,
    ) -> u32 {
        y_range
            .map(|y| {
                x_range
                    .clone()
                    .map(|x| u32::from(pixel(frame, x, y)[0].abs_diff(pixel(frame, x + 1, y)[0])))
                    .sum::<u32>()
            })
            .sum()
    }

    let (original, matte) = person_and_wall();
    let original_wall = energy(&original, 8..28, 12..108);
    let original_person = energy(&original, 51..75, 67..100);
    let mut last_wall = original_wall;
    for amount in [0.7, 1.0] {
        let mut output = original.clone();
        apply_portrait_bokeh_with_matte(
            &mut output,
            SIDE as u32,
            SIDE as u32,
            &matte,
            SIDE as u32,
            SIDE as u32,
            amount,
            &mut EffectsScratch::new(),
        );
        let wall = energy(&output, 8..28, 12..108);
        assert!(
            wall * 2 < original_wall,
            "blur {amount} retained wall edge energy {wall}/{original_wall}"
        );
        assert!(
            wall <= last_wall,
            "raising blur strength sharpened the wall"
        );
        assert_eq!(energy(&output, 51..75, 67..100), original_person);
        last_wall = wall;
    }
}

#[test]
fn flat_backdrops_replace_wall_without_a_bright_shoulder_halo() {
    let (original, matte) = person_and_wall();
    for (mode, expected) in [
        (BackgroundMode::Solid(0x182030), [0x30, 0x20, 0x18, 255]),
        (BackgroundMode::ChromaKey(0x00B140), [0x40, 0xB1, 0, 255]),
    ] {
        let mut output = original.clone();
        effect(
            &mut output,
            &matte,
            (SIDE as u32, SIDE as u32),
            mode,
            None,
            0,
        );
        assert_eq!(
            pixel(&output, 12, 12),
            expected,
            "{mode:?} left the wall visible"
        );
        assert_eq!(
            pixel(&output, 63, 78),
            pixel(&original, 63, 78),
            "{mode:?} changed the person"
        );
        let shoulder = pixel(&output, 38, 80);
        assert!(
            shoulder[2] <= 130,
            "{mode:?} retained bright wall at the shoulder: {shoulder:?}"
        );
    }
}

#[test]
fn privacy_safe_slates_every_pixel_for_invalid_mattes() {
    let (original, _) = person_and_wall();
    let uniform = vec![255; SIDE * SIDE];
    let dims = (SIDE as u32, SIDE as u32);
    let corrupt: Vec<u8> = (0..SIDE * SIDE)
        .map(|i| if (i + i / SIDE) % 2 == 0 { 255 } else { 0 })
        .collect();
    let mut exposed = Vec::new();
    for mode in [
        BackgroundMode::Blur,
        BackgroundMode::Solid(0x182030),
        BackgroundMode::ChromaKey(0x00B140),
        BackgroundMode::Image,
    ] {
        for (label, matte, dimensions) in [
            ("missing", &[][..], (0, 0)),
            ("empty with dimensions", &[][..], dims),
            ("truncated", &uniform[..uniform.len() - 1], dims),
            ("uniform foreground", &uniform, dims),
            ("one pixel", &[255][..], (1, 1)),
            ("checkerboard", &corrupt, dims),
        ] {
            let mut output = original.clone();
            effect(&mut output, matte, dimensions, mode, Some(&original), 0);
            if let Some((i, &px)) = output
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .find(|(_, px)| **px != [0x1B, 0x18, 0x18, 255])
            {
                exposed.push((mode, label, i, px));
            }
        }
    }
    assert!(
        exposed.is_empty(),
        "expected full #18181B slate; first non-slate pixel for each failure: {exposed:?}"
    );
}

#[cfg(windows)]
#[test]
fn image_composites_upright_in_each_display_rotation() {
    use phonecam_app::runtime::{PublishScratch, Runtime};
    use phonecam_media::{transform_bgra_bytes, VisionComputeMode, YuvPlanes};
    use phonecam_ui::views::state::Settings;

    struct ResetTestProfile;
    impl Drop for ResetTestProfile {
        fn drop(&mut self) {
            phonecam_app::settings::set_data_dir_override_for_test(None);
        }
    }

    let (upright_person, upright_matte) = person_and_wall();
    let colors = [
        [19, 31, 201, 255],
        [23, 193, 41, 255],
        [202, 17, 59, 255],
        [52, 191, 217, 255],
    ];
    let temp = tempfile::tempdir().unwrap();
    let image_file = temp.path().join("quadrants.png");
    let size = SIDE as u32;
    image::RgbaImage::from_fn(size, size, |x, y| {
        let quadrant = usize::from(y >= size / 2) * 2 + usize::from(x >= size / 2);
        let [b, g, r, a] = colors[quadrant];
        image::Rgba([r, g, b, a])
    })
    .save(&image_file)
    .unwrap();
    phonecam_app::settings::set_data_dir_override_for_test(Some(temp.path().to_owned()));
    let _profile = ResetTestProfile;
    let runtime = Runtime::new(&Settings {
        vcam_enabled: false,
        preview_enabled: true,
        preview_eco_mode: false,
        vision_compute_mode: VisionComputeMode::PureRustOnly,
        ..Settings::default()
    });
    runtime.load_background_image(&image_file).unwrap();
    let mut scratch = PublishScratch::default();
    let y = vec![140; SIDE * SIDE];
    let chroma = vec![128; SIDE * SIDE / 4];
    let planes = YuvPlanes {
        width: size,
        height: size,
        y: &y,
        u: &chroma,
        v: &chroma,
        y_stride: SIDE,
        u_stride: SIDE / 2,
        v_stride: SIDE / 2,
    };
    let matte_bgra: Vec<_> = upright_matte.iter().flat_map(|&v| [v; 4]).collect();
    for rotation in [0, 90, 180, 270] {
        runtime.orient_webcam(false, false, rotation);
        runtime.publish_local(planes, &mut scratch);
        assert_eq!(scratch.cached_bg_bgra.len(), upright_person.len());
        let inverse = (360 - rotation) % 360;
        let mut sensor = vec![0; upright_person.len()];
        let mut sensor_matte_bgra = sensor.clone();
        transform_bgra_bytes(&upright_person, &mut sensor, size, size, false, inverse);
        transform_bgra_bytes(
            &matte_bgra,
            &mut sensor_matte_bgra,
            size,
            size,
            false,
            inverse,
        );
        let sensor_matte: Vec<_> = sensor_matte_bgra
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[0])
            .collect();
        effect(
            &mut sensor,
            &sensor_matte,
            (size, size),
            BackgroundMode::Image,
            Some(&scratch.cached_bg_bgra),
            rotation,
        );
        let mut display = sensor.clone();
        transform_bgra_bytes(&sensor, &mut display, size, size, false, rotation);
        for ((x, y), color) in [(10, 10), (117, 10), (10, 117), (117, 117)]
            .into_iter()
            .zip(colors)
        {
            assert_eq!(
                pixel(&display, x, y),
                color,
                "backdrop orientation at {rotation} degrees"
            );
        }
        assert_eq!(pixel(&display, 63, 78), pixel(&upright_person, 63, 78));
    }
}

#[test]
fn luts_vignette_and_cube_have_distinct_pixel_behavior() {
    let palette = [
        144, 144, 144, 255, 80, 120, 180, 255, 194, 119, 26, 255, 45, 176, 64, 255,
    ];
    let mut outputs = Vec::new();
    for &preset in LutPreset::all() {
        let mut output = palette;
        apply_lut_preset_with_strength(&mut output, preset, 0.0);
        assert_eq!(output, palette, "zero strength changed {preset:?}");
        apply_lut_preset_with_strength(&mut output, preset, 1.0);
        if preset == LutPreset::None {
            assert_eq!(output, palette);
        } else {
            assert_ne!(output, palette, "{preset:?} did not grade any colors");
            assert!(
                !outputs.contains(&output),
                "{preset:?} duplicated a previous grade"
            );
            outputs.push(output);
        }
        match preset {
            LutPreset::WarmStudio => assert!(output[2] > output[0]),
            LutPreset::CoolCorporate => assert!(output[2] < output[0]),
            LutPreset::Monochrome => assert!(output
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[0] == px[1] && px[1] == px[2])),
            _ => {}
        }
    }
    assert_eq!(outputs.len(), 5);

    let original = [144, 144, 144, 255].repeat(SIDE * SIDE);
    let mut vignette = original.clone();
    apply_studio_vignette(&mut vignette, SIDE as u32, SIDE as u32, 0.0);
    assert_eq!(vignette, original);
    apply_studio_vignette(&mut vignette, SIDE as u32, SIDE as u32, 1.0);
    let corner = pixel(&vignette, 0, 0);
    let center = pixel(&vignette, SIDE / 2, SIDE / 2);
    assert!(corner[0] + 20 < center[0]);
    assert_eq!(center, [144, 144, 144, 255]);

    // Red changes fastest in .cube files. Swap red and blue while preserving
    // green and alpha, including samples between lattice points.
    let mut cube = String::from("LUT_3D_SIZE 2\n");
    for blue in [0, 1] {
        for green in [0, 1] {
            for red in [0, 1] {
                use std::fmt::Write as _;
                writeln!(cube, "{blue} {green} {red}").unwrap();
            }
        }
    }
    let lut = Lut3D::from_cube_str(&cube).unwrap();
    let mut transformed = palette;
    apply_lut_with_strength(&mut transformed, &lut, 1.0);
    for (output, input) in transformed
        .as_chunks::<4>()
        .0
        .iter()
        .zip(palette.as_chunks::<4>().0)
    {
        let expected = [input[2], input[1], input[0], input[3]];
        assert!(
            output
                .iter()
                .zip(expected)
                .all(|(&actual, reference)| actual.abs_diff(reference) <= 1),
            "expected cube B/R swap of {input:?}, got {output:?}"
        );
    }
    for invalid in [
        "LUT_1D_SIZE 2\n0 0 0\n1 1 1\n".to_owned(),
        "LUT_3D_SIZE 2\n0 0 0\n".to_owned(),
        cube.replacen("0 0 0\n", "0 NaN 0\n", 1),
    ] {
        assert!(
            Lut3D::from_cube_str(&invalid).is_err(),
            "malformed cube was accepted"
        );
    }
}

#[test]
fn each_ar_mode_draws_only_around_its_anchor() {
    let size = 256u32;
    let original = [45, 72, 94, 255].repeat((size * size) as usize);
    let landmarks = [
        (0.43, 0.48),
        (0.57, 0.48),
        (0.50, 0.54),
        (0.46, 0.59),
        (0.54, 0.59),
    ];
    assert_eq!(ArOverlayMode::all().len(), 19);
    for &mode in ArOverlayMode::all() {
        let mut output = original.clone();
        apply_ar_overlay_with_landmarks(&mut output, size, size, None, 0, mode);
        assert_eq!(output, original, "{mode:?} drew without landmarks");
        if mode == ArOverlayMode::Pointer {
            draw_pointer(&mut output, size, size, 0, (0.5, 0.48));
        } else {
            apply_ar_overlay_with_landmarks(&mut output, size, size, Some(landmarks), 0, mode);
        }
        let changed: Vec<_> = output
            .as_chunks::<4>()
            .0
            .iter()
            .zip(original.as_chunks::<4>().0)
            .enumerate()
            .filter_map(|(i, (px, original_px))| {
                (px != original_px).then_some((i % size as usize, i / size as usize))
            })
            .collect();
        if mode == ArOverlayMode::Off {
            assert!(changed.is_empty());
        } else {
            assert!(
                changed.len() >= 12,
                "{mode:?} drew only {} pixels",
                changed.len()
            );
            assert!(
                changed
                    .iter()
                    .all(|&(x, y)| (65..191).contains(&x) && (45..185).contains(&y)),
                "{mode:?} drew away from its anchor"
            );
        }
    }
}
