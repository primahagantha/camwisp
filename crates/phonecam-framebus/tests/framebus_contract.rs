use phonecam_framebus::{FrameHeader, FrameState, HEADER_SIZE, LAYOUT_VERSION, MAGIC};
use std::mem::{align_of, offset_of, size_of};

#[test]
fn packed_header_matches_the_virtual_camera_abi() {
    assert_eq!(size_of::<FrameHeader>(), 68);
    assert_eq!(HEADER_SIZE, 68);
    assert_eq!(align_of::<FrameHeader>(), 1);
    assert_eq!(MAGIC, 0x5043_414D);
    assert_eq!(LAYOUT_VERSION, 2);
    assert_eq!(offset_of!(FrameHeader, magic), 0);
    assert_eq!(offset_of!(FrameHeader, layout_version), 4);
    assert_eq!(offset_of!(FrameHeader, width), 8);
    assert_eq!(offset_of!(FrameHeader, height), 12);
    assert_eq!(offset_of!(FrameHeader, stride_y), 16);
    assert_eq!(offset_of!(FrameHeader, stride_uv), 20);
    assert_eq!(offset_of!(FrameHeader, capacity), 24);
    assert_eq!(offset_of!(FrameHeader, pts_us), 28);
    assert_eq!(offset_of!(FrameHeader, frame_index), 36);
    assert_eq!(offset_of!(FrameHeader, state), 44);
    assert_eq!(offset_of!(FrameHeader, mirror), 48);
    assert_eq!(offset_of!(FrameHeader, rotation), 52);
    assert_eq!(offset_of!(FrameHeader, seq), 56);
    assert_eq!(offset_of!(FrameHeader, payload_bytes), 60);
    assert_eq!(offset_of!(FrameHeader, readers), 64);
    assert_eq!(FrameState::Waiting as u32, 0);
    assert_eq!(FrameState::Live as u32, 1);
    assert_eq!(FrameState::Stale as u32, 2);
    assert_eq!(FrameState::Disconnected as u32, 3);
}

// FrameReader is only implemented on Windows. This crate has no tempfile dependency.
#[cfg(windows)]
#[test]
fn mapped_publish_is_atomic_across_resize_reopen_and_disconnect() {
    use phonecam_framebus::{FrameReader, FrameWriter};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
            let _ = std::fs::remove_dir(self.0.parent().unwrap());
        }
    }

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("camwisp-framebus-{}-{unique}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let scratch = Scratch(dir.join("framebus.bin"));
    let path = scratch.0.to_str().unwrap();
    let mut writer = FrameWriter::open_at(path, 64, 48).unwrap();
    let mut reader = FrameReader::open(path).unwrap();
    let second_reader = FrameReader::open(path).unwrap();
    assert_eq!(writer.reader_count(), 2);

    let seq = reader.seq();
    assert_eq!(seq % 2, 0);
    let mut pixels = Vec::new();
    writer
        .publish_with(42_000, FrameState::Live, Some(90), |dst| {
            assert_eq!(reader.seq(), seq.wrapping_add(1));
            dst[..64 * 48].fill(90);
            assert!(
                reader.read(&mut pixels).is_none(),
                "reader accepted an incomplete payload"
            );
            dst[64 * 48..].fill(133);
            true
        })
        .unwrap();
    assert_eq!(reader.seq(), seq.wrapping_add(2));
    let first = reader.read(&mut pixels).unwrap();
    assert_eq!(
        (first.width, first.height, first.pts_us, first.state),
        (64, 48, 42_000, FrameState::Live)
    );
    assert!(pixels[..64 * 48].iter().all(|&byte| byte == 90));
    assert!(pixels[64 * 48..].iter().all(|&byte| byte == 133));

    let good_pixels = pixels.clone();
    writer
        .publish_with(75_000, FrameState::Live, Some(64), |dst| {
            dst[..64 * 48].fill(64);
            assert_eq!(reader.seq(), seq.wrapping_add(3));
            assert_eq!(reader.read(&mut pixels), Some(first));
            assert_eq!(
                pixels, good_pixels,
                "read exposed a partially overwritten frame"
            );
            dst[64 * 48..].fill(105);
            true
        })
        .unwrap();
    let second = reader.read(&mut pixels).unwrap();
    assert_eq!(second.frame_index, first.frame_index + 1);
    assert_eq!(second.pts_us, 75_000);
    assert!(pixels[..64 * 48].iter().all(|&byte| byte == 64));
    assert!(pixels[64 * 48..].iter().all(|&byte| byte == 105));

    assert!(writer.resize(96, 64).unwrap());
    let resized_seq = reader.seq();
    assert_ne!(resized_seq, seq.wrapping_add(4));
    assert_eq!(resized_seq % 2, 0);
    assert_eq!(writer.reader_count(), 2);
    drop(writer);
    let mut writer = FrameWriter::open_at(path, 96, 64).unwrap();
    assert_eq!(writer.reader_count(), 2);
    assert_eq!(writer.frame_index(), second.frame_index);
    drop(second_reader);
    assert_eq!(writer.reader_count(), 1);

    writer.publish_placeholder("synthetic disconnect").unwrap();
    let slate = reader.read(&mut pixels).unwrap();
    assert_eq!(
        (slate.width, slate.height, slate.pts_us, slate.state),
        (96, 64, 0, FrameState::Disconnected)
    );
    assert_eq!(slate.frame_index, second.frame_index + 1);
    assert_eq!(pixels.len(), 96 * 64 * 3 / 2);
    assert!(pixels[..96 * 64].iter().all(|&byte| byte == 16));
    assert!(pixels[96 * 64..].iter().all(|&byte| byte == 128));
}
