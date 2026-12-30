use phonecam_media::effects::{bgra_to_nv12, AutoFramingTracker, EffectsScratch};
use phonecam_media::{
    parse_avc_dimensions, write_planes_bgra, write_planes_nv12, Dimensions, FaceRect, YuvPlanes,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountAllocations;

thread_local! {
    static ALLOCATION_COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_allocation() {
    let _ = ALLOCATION_COUNT.try_with(|count| {
        if let Some(n) = count.get() {
            count.set(Some(n + 1));
        }
    });
}

// SAFETY: every operation forwards the original layout and pointer to System.
// The counter touches only a constant-initialized thread-local Cell.
unsafe impl GlobalAlloc for CountAllocations {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: GlobalAlloc's caller supplies a valid nonzero allocation layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller supplies a live allocation from System and its original layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        // SAFETY: the caller guarantees the layout describes ptr and new_size is valid.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNT_ALLOCATIONS: CountAllocations = CountAllocations;

#[test]
fn framing_follows_a_moving_face_then_keeps_the_locked_crop() {
    let mut tracker = AutoFramingTracker::new(1.65, 0.12);
    let (w, h) = (320, 180);
    let start = FaceRect::new(0.37, 0.36, 0.18, 0.24, 0.99);
    for _ in 0..120 {
        tracker.step_with_dt(Some(start), 1.0 / 60.0);
    }
    let initial = tracker.compute_crop(w, h);
    let moved = FaceRect::new(0.61, 0.36, 0.18, 0.24, 0.99);
    tracker.step_with_dt(Some(moved), 1.0 / 60.0);
    let first = tracker.compute_crop(w, h);
    let mut previous = first.x;
    for _ in 0..120 {
        tracker.step_with_dt(Some(moved), 1.0 / 60.0);
        let crop = tracker.compute_crop(w, h);
        assert!(
            crop.x >= previous && crop.x - previous <= 16,
            "crop jumped or moved away from the face"
        );
        assert_eq!((crop.x | crop.y | crop.width | crop.height) & 1, 0);
        assert!(crop.x + crop.width <= w && crop.y + crop.height <= h);
        assert!((1.25..=2.35).contains(&tracker.zoom));
        previous = crop.x;
    }
    let settled = tracker.compute_crop(w, h);
    assert!(settled.x > initial.x + 30);
    assert!(
        first.x + 20 < settled.x,
        "first frame snapped to the new center"
    );
    assert!(tracker.toggle_tracking_lock());
    for _ in 0..120 {
        tracker.step_with_dt(Some(start), 1.0 / 60.0);
        assert_eq!(tracker.compute_crop(w, h), settled);
    }

    // Warm up a real image resample, then require identical output without
    // allocating on the executing thread at the same dimensions.
    let mut source = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            source.extend([(x / 2) as u8, 70, 40, 255]);
        }
    }
    let mut output = vec![0; source.len()];
    let mut scratch = EffectsScratch::new();
    let crop = tracker.compute_crop_f32(w, h);
    let (w, h) = (w as usize, h as usize);
    AutoFramingTracker::crop_bgra_with_scratch(
        &source,
        w,
        h,
        crop,
        &mut output,
        w,
        h,
        &mut scratch,
    );
    let baseline = output.clone();
    let center = (h / 2 * w + w / 2) * 4;
    assert!(output[center] > source[center] + 15);
    ALLOCATION_COUNT.set(Some(0));
    let mut matches_baseline = true;
    for _ in 0..8 {
        tracker.step_with_dt(Some(start), 1.0 / 60.0);
        let crop = tracker.compute_crop_f32(w as u32, h as u32);
        output.fill(0);
        AutoFramingTracker::crop_bgra_with_scratch(
            &source,
            w,
            h,
            crop,
            &mut output,
            w,
            h,
            &mut scratch,
        );
        matches_baseline &= output == baseline;
    }
    let allocations = ALLOCATION_COUNT.replace(None);
    assert!(matches_baseline, "warm crop must preserve the same image");
    assert_eq!(
        allocations,
        Some(0),
        "steady-state framing allocated on the calling thread"
    );
}

#[test]
fn hd_color_conversion_matches_bt709_reference_and_ignores_stride_padding() {
    fn bt709(y: u8, u: u8, v: u8) -> [u8; 4] {
        let y = (f64::from(y) - 16.0) * 255.0 / 219.0;
        let cb = (f64::from(u) - 128.0) * 255.0 / 224.0;
        let cr = (f64::from(v) - 128.0) * 255.0 / 224.0;
        let b = y + 1.8556 * cb;
        let g = y - 0.187324 * cb - 0.468124 * cr;
        let r = y + 1.5748 * cr;
        [b, g, r, 255.0].map(|channel| channel.round().clamp(0.0, 255.0) as u8)
    }

    for (w, h, y_pad, uv_pad) in [(1280, 720, 0, 3), (1920, 1080, 5, 4), (1282, 720, 1, 2)] {
        let ys = w + y_pad;
        let us = w / 2 + uv_pad;
        let vs = us + 1;
        let mut y = vec![0xFE; ys * h];
        let mut u = vec![0xFD; us * h / 2];
        let mut v = vec![0xFC; vs * h / 2];
        // Bands of in-gamut colors, constant over each chroma sample.
        let bars = [
            [16, 128, 128],
            [235, 128, 128],
            [118, 103, 167],
            [149, 150, 108],
            [112, 170, 118],
        ];
        for cy in 0..h / 2 {
            for cx in 0..w / 2 {
                let [luma, cb, cr] = bars[(cx + cy) % bars.len()];
                u[cy * us + cx] = cb;
                v[cy * vs + cx] = cr;
                for row in [cy * 2, cy * 2 + 1] {
                    y[row * ys + cx * 2..row * ys + cx * 2 + 2].fill(luma);
                }
            }
        }
        let planes = YuvPlanes {
            width: w as u32,
            height: h as u32,
            y: &y,
            u: &u,
            v: &v,
            y_stride: ys,
            u_stride: us,
            v_stride: vs,
        };
        let mut nv12 = vec![0; w * h * 3 / 2];
        let mut bgra = vec![0; w * h * 4];
        assert!(write_planes_nv12(&planes, &mut nv12));
        assert!(write_planes_bgra(&planes, &mut bgra, w));
        for (row, dst) in nv12[..w * h].chunks_exact(w).enumerate() {
            assert_eq!(dst, &y[row * ys..row * ys + w]);
        }
        for (i, &pair) in nv12[w * h..].as_chunks::<2>().0.iter().enumerate() {
            let (cy, cx) = (i / (w / 2), i % (w / 2));
            assert_eq!(pair, [u[cy * us + cx], v[cy * vs + cx]]);
        }
        for (i, px) in bgra.as_chunks::<4>().0.iter().enumerate() {
            let (row, col) = (i / w, i % w);
            let expected = bt709(
                y[row * ys + col],
                u[(row / 2) * us + col / 2],
                v[(row / 2) * vs + col / 2],
            );
            assert!(
                px.iter()
                    .zip(expected)
                    .all(|(&actual, reference)| actual.abs_diff(reference) <= 1),
                "BT.709 mismatch at {w}x{h} ({col}, {row}): {px:?} vs {expected:?}"
            );
        }
        let mut roundtrip = vec![0; nv12.len()];
        bgra_to_nv12(&bgra, w as u32, h as u32, &mut roundtrip);
        assert!(
            roundtrip
                .iter()
                .zip(nv12)
                .all(|(&actual, reference)| actual.abs_diff(reference) <= 2),
            "BT.709 round trip changed visible sample values at {w}x{h}"
        );
    }
}

#[test]
fn real_annex_b_sps_reports_cropped_dimensions_and_rejects_incomplete_sizes() {
    // Baseline x264 SPS NALs from 30 FPS synthetic black input.
    let cases: [(u32, u32, &[u8]); 3] = [
        (1280, 720, b"\x67\x42\xc0\x1f\xda\x01\x40\x16\xec\x04\x40\0\0\x03\0\x40\0\0\x0f\x03\xc6\x0c\xa8"),
        (1920, 1080, b"\x67\x42\xc0\x28\xda\x01\xe0\x08\x9f\x97\x01\x10\0\0\x03\0\x10\0\0\x03\x03\xc0\xf1\x83\x2a"),
        (3840, 2160, b"\x67\x42\xc0\x33\xda\0\xf0\x01\x0f\xb0\x11\0\0\x03\0\x01\0\0\x03\0\x3c\x0f\x18\x32\xa0"),
    ];
    for (width, height, sps) in cases {
        let mut packet = vec![0, 0, 0, 1];
        packet.extend_from_slice(sps);
        assert_eq!(
            parse_avc_dimensions(&packet),
            Some(Dimensions { width, height })
        );
        for cut in 0..10 {
            assert_eq!(
                parse_avc_dimensions(&packet[..cut]),
                None,
                "truncated {width}x{height} SPS at byte {cut}"
            );
        }
        packet[4] = 0x68;
        assert_eq!(parse_avc_dimensions(&packet), None, "PPS misread as SPS");
        packet[4] = 0x67;
        packet[8..].fill(0);
        assert_eq!(
            parse_avc_dimensions(&packet),
            None,
            "incomplete Exp-Golomb dimensions accepted"
        );
    }
}
