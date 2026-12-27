//! Windows camera inputs. Discovery only reads device metadata. Activation requires
//! an explicit selection and rechecks the symbolic link on the capture thread.
use anyhow::{ensure, Context, Result};
use phonecam_media::YuvPlanes;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::{
    core::{Interface, GUID},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};

#[derive(Clone)]
pub struct Device {
    pub name: String,
    link: String,
}

fn eligible(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    !name.is_empty() && !name.starts_with("camwisp") && !name.starts_with("phonecam")
}

fn with_media<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    // SAFETY: Called on a dedicated thread. Each successful initialization
    // has a matching shutdown after all COM handles from work have dropped.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = match MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) {
            Ok(()) => {
                let result = work();
                let _ = MFShutdown();
                result
            }
            Err(e) => Err(e.into()),
        };
        CoUninitialize();
        result
    }
}

fn attributes() -> Result<IMFAttributes> {
    let mut attrs = None;
    // SAFETY: MF writes one reference into this initialized out parameter.
    unsafe { MFCreateAttributes(&mut attrs, 1)? };
    attrs.context("Media Foundation returned no attributes")
}

fn field(item: &IMFActivate, key: &GUID) -> Option<String> {
    // SAFETY: The same attribute supplies the UTF-16 length excluding the NUL.
    // GetString receives the full bounded slice, including terminator capacity.
    unsafe {
        let n = item.GetStringLength(key).ok()? as usize;
        if n == 0 || n > 32768 {
            return None;
        }
        let mut text = vec![0; n + 1];
        item.GetString(key, &mut text, None).ok()?;
        String::from_utf16(&text[..n]).ok()
    }
}

fn devices() -> Result<Vec<(Device, IMFActivate)>> {
    let attrs = attributes()?;
    let mut raw = std::ptr::null_mut();
    let mut count = 0;
    // SAFETY: MF returns count owned interface pointers in a COM allocation.
    // Move each reference once before releasing only the array storage.
    let handles = unsafe {
        attrs.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )?;
        MFEnumDeviceSources(&attrs, &mut raw, &mut count)?;
        ensure!(!raw.is_null() || count == 0, "Missing camera list");
        let mut handles = Vec::with_capacity(count as usize);
        for i in 0..count as usize {
            if let Some(item) = raw.add(i).read() {
                handles.push(item);
            }
        }
        CoTaskMemFree(Some(raw.cast()));
        handles
    };
    Ok(handles
        .into_iter()
        .filter_map(|item| {
            let name = field(&item, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME)?;
            let link = field(
                &item,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            )?;
            eligible(&name).then_some((Device { name, link }, item))
        })
        .collect())
}

pub fn list() -> Result<Vec<Device>> {
    with_media(|| Ok(devices()?.into_iter().map(|(d, _)| d).collect()))
}

fn pixels(w: u32, h: u32) -> Result<usize> {
    ensure!(
        w >= 2 && h >= 2 && w % 2 == 0 && h % 2 == 0 && w.max(h) <= 3840 && w.min(h) <= 2160,
        "Unsupported camera size"
    );
    Ok(w as usize * h as usize)
}

fn planes<'a>(nv12: &'a [u8], chroma: &'a mut [u8], w: u32, h: u32) -> Result<YuvPlanes<'a>> {
    let n = pixels(w, h)?;
    ensure!(
        nv12.len() == n + n / 2 && chroma.len() == n / 2,
        "Unexpected NV12 layout"
    );
    let (y, uv) = nv12.split_at(n);
    let (u, v) = chroma.split_at_mut(n / 4);
    for (i, pair) in uv.as_chunks::<2>().0.iter().enumerate() {
        u[i] = pair[0];
        v[i] = pair[1];
    }
    Ok(YuvPlanes {
        width: w,
        height: h,
        y,
        u,
        v,
        y_stride: w as usize,
        u_stride: w as usize / 2,
        v_stride: w as usize / 2,
    })
}

// YUY2 stores Y0 U Y1 V per pair. Average chroma vertically for 4:2:0.
fn unpack_yuy2(src: &[u8], dst: &mut [u8], w: u32, h: u32) -> Result<()> {
    let n = pixels(w, h)?;
    ensure!(
        src.len() == 2 * n && dst.len() == n + n / 2,
        "Unexpected YUY2 layout"
    );
    let (y, uv) = dst.split_at_mut(n);
    let width = w as usize;
    for ((rows, luma), color) in src
        .chunks_exact(width * 4)
        .zip(y.chunks_exact_mut(width * 2))
        .zip(uv.chunks_exact_mut(width))
    {
        let (top, bottom) = rows.split_at(width * 2);
        for x in 0..width {
            luma[x] = top[2 * x];
            luma[width + x] = bottom[2 * x];
            color[x] = (top[2 * x + 1] as u16 + bottom[2 * x + 1] as u16).div_ceil(2) as u8;
        }
    }
    Ok(())
}

// Request decoded output only. MF may insert its MJPEG decoder for compressed sources.
fn negotiate(mut select: impl FnMut(GUID) -> Result<(GUID, u32, u32)>) -> Result<(bool, u32, u32)> {
    let mut last = None;
    for subtype in [MFVideoFormat_NV12, MFVideoFormat_YUY2] {
        match select(subtype).and_then(|(actual, w, h)| {
            ensure!(actual == subtype, "Unexpected camera subtype");
            pixels(w, h)?;
            Ok((actual == MFVideoFormat_YUY2, w, h))
        }) {
            Ok(mode) => return Ok(mode),
            Err(err) => last = Some(err),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("No output format")))
        .context("Select a camera with NV12 or YUY2 output. MJPEG requires a Windows decoder.")
}

fn copy_frame(sample: &IMFSample, dst: &mut [u8]) -> Result<()> {
    // SAFETY: Retain the sample and buffer until the copy completes. 2D
    // buffers strip driver pitch. Linear samples must be tightly packed.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        if let Ok(surface) = buffer.cast::<IMF2DBuffer>() {
            ensure!(
                surface.GetContiguousLength()? as usize == dst.len(),
                "Unexpected surface size"
            );
            surface.ContiguousCopyTo(dst)?;
        } else {
            let mut ptr = std::ptr::null_mut();
            let mut length = 0;
            buffer.Lock(&mut ptr, None, Some(&mut length))?;
            let valid = !ptr.is_null() && length as usize == dst.len();
            if valid {
                dst.copy_from_slice(std::slice::from_raw_parts(ptr, dst.len()));
            }
            buffer.Unlock()?;
            ensure!(valid, "Unexpected camera buffer size");
        }
    }
    Ok(())
}

pub fn capture(
    device: &Device,
    stop: &AtomicBool,
    mut publish: impl FnMut(YuvPlanes<'_>) -> Result<()>,
) -> Result<()> {
    with_media(|| {
        let (_, handle) = devices()?
            .into_iter()
            .find(|(d, _)| d.link == device.link && d.name == device.name)
            .context("Selected camera disconnected")?;
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        // SAFETY: Activate only the selected capture source on its owning MTA.
        let source: IMFMediaSource = unsafe { handle.ActivateObject()? };
        let result = (|| -> Result<()> {
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let attrs = attributes()?;
            // SAFETY: The reader and media types remain live for negotiation.
            let reader = unsafe {
                attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
                MFCreateSourceReaderFromMediaSource(&source, &attrs)?
            };
            // SAFETY: Synchronous negotiation on the reader's owning thread.
            let (yuy2, w, h) = negotiate(|subtype| unsafe {
                let format = MFCreateMediaType()?;
                format.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                format.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
                reader.SetCurrentMediaType(stream, None, &format)?;
                let current = reader.GetCurrentMediaType(stream)?;
                let size = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
                Ok((
                    current.GetGUID(&MF_MT_SUBTYPE)?,
                    (size >> 32) as u32,
                    size as u32,
                ))
            })?;
            let n = pixels(w, h)?;
            let mut packed = vec![0; if yuy2 { 2 * n } else { 0 }];
            let mut nv12 = vec![0; n + n / 2];
            let mut chroma = vec![0; n / 2];
            while !stop.load(Ordering::Acquire) {
                let mut flags = 0;
                let mut sample = None;
                // SAFETY: Synchronous reader writes only to the local out parameters.
                unsafe {
                    reader.ReadSample(
                        stream,
                        0,
                        None,
                        Some(&mut flags),
                        None,
                        Some(&mut sample),
                    )?;
                }
                if stop.load(Ordering::Acquire) {
                    break;
                }
                ensure!(
                    flags & !(MF_SOURCE_READERF_STREAMTICK.0 as u32) == 0,
                    "Camera stopped or changed format"
                );
                if let Some(sample) = sample {
                    if yuy2 {
                        copy_frame(&sample, &mut packed)?;
                        unpack_yuy2(&packed, &mut nv12, w, h)?;
                    } else {
                        copy_frame(&sample, &mut nv12)?;
                    }
                    publish(planes(&nv12, &mut chroma, w, h)?)?;
                }
            }
            Ok(())
        })();
        // SAFETY: The reader has dropped. Release the activation on the same thread.
        unsafe {
            let _ = handle.ShutdownObject();
        }
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_checks_decoded_type_and_size() {
        assert_eq!(negotiate(|t| Ok((t, 640, 480))).unwrap(), (false, 640, 480));
        assert_eq!(
            negotiate(|t| {
                ensure!(t == MFVideoFormat_YUY2, "unsupported");
                Ok((t, 640, 480))
            })
            .unwrap(),
            (true, 640, 480)
        );
        assert!(negotiate(|_| Ok((MFVideoFormat_MJPG, 640, 480))).is_err());
        assert!(negotiate(|t| Ok((t, 641, 480))).is_err());
    }
    #[test]
    fn yuy2_subsamples_each_pair_of_rows() {
        let input = [1, 0, 2, 255, 3, 3, 4, 255, 5, 200, 6, 50, 7, 0, 8, 10];
        let mut dst = [0; 12];
        unpack_yuy2(&input, &mut dst, 2, 4).unwrap();
        assert_eq!(dst, [1, 2, 3, 4, 5, 6, 7, 8, 2, 255, 100, 30]);
        assert!(unpack_yuy2(&input[..15], &mut dst, 2, 4).is_err());
    }
    #[test]
    fn padded_yuy2_surface_reaches_planar_output() -> Result<()> {
        with_media(|| {
            let mut bytes = [0u8; 34 * 16 * 2];
            // SAFETY: The surface is in memory only and the compact buffer covers all 16 rows.
            let sample = unsafe {
                let sample = MFCreateSample()?;
                let buffer = MFCreate2DMediaBuffer(34, 16, MFVideoFormat_YUY2.data1, false)?;
                for (i, pair) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    pair.copy_from_slice(&[(i / 17) as u8, 20, 200, 180]);
                }
                buffer.cast::<IMF2DBuffer>()?.ContiguousCopyFrom(&bytes)?;
                sample.AddBuffer(&buffer)?;
                sample
            };
            bytes.fill(0);
            copy_frame(&sample, &mut bytes)?;
            let mut output = [0; 816];
            unpack_yuy2(&bytes, &mut output, 34, 16)?;
            let mut chroma = [0; 272];
            let p = planes(&output, &mut chroma, 34, 16)?;
            for (i, row) in p.y.as_chunks::<34>().0.iter().enumerate() {
                assert_eq!(row[..2], [i as u8, 200]);
            }
            assert_eq!(p.u, &[20; 136]);
            assert_eq!(p.v, &[180; 136]);
            Ok(())
        })
    }

    #[test]
    fn synthetic_mf_surface_preserves_rows() -> Result<()> {
        with_media(|| {
            // SAFETY: Allocate only an in-memory surface. Both slices match the
            // compact size of a 34x16 NV12 sample, independent of row pitch.
            let sample = unsafe {
                let sample = MFCreateSample()?;
                let buffer = MFCreate2DMediaBuffer(34, 16, MFVideoFormat_NV12.data1, false)?;
                let input: Vec<_> = (0..816).map(|v| v as u8).collect();
                buffer.cast::<IMF2DBuffer>()?.ContiguousCopyFrom(&input)?;
                sample.AddBuffer(&buffer)?;
                sample
            };
            let mut frame = [0u8; 816];
            copy_frame(&sample, &mut frame)?;
            assert!(frame.iter().enumerate().all(|(i, b)| *b == i as u8));
            assert!(copy_frame(&sample, &mut frame[..800]).is_err());
            Ok(())
        })
    }

    #[test]
    fn synthetic_local_input_reaches_preview_without_phone_or_output() {
        use crate::runtime::{PublishScratch, Runtime};
        let settings = phonecam_ui::views::state::Settings {
            vcam_enabled: false,
            preview_enabled: true,
            person_focus: false,
            ..Default::default()
        };
        let runtime = Runtime::new(&settings);
        runtime.sync_output_transform(false, 90);
        let mut scratch = PublishScratch::default();
        let mut chroma = [0; 4];
        for luma in [16, 235] {
            let mut nv12 = [128; 12];
            nv12[..8].fill(luma);
            let input = planes(&nv12, &mut chroma, 4, 2).unwrap();
            assert!(!runtime.publish_local(input, &mut scratch));
            let frame = runtime.frames.lock().take().unwrap();
            assert_eq!((frame.width, frame.height), (2, 4));
            assert_eq!(frame.bgra.len(), 32);
            assert_eq!(frame.bgra[0] > 200, luma == 235);
            assert!(runtime.adb.lock().is_none());
            assert!(runtime.outbox.lock().is_empty());
        }
    }

    #[test]
    fn excludes_current_and_old_outputs() {
        for name in [
            "CamWisp Camera (Windows Virtual Camera)",
            " phoneCAM Camera",
            "CamWisp",
            "",
        ] {
            assert!(!eligible(name));
        }
        assert!(eligible("Camera (NVIDIA Broadcast)"));
        assert!(eligible("USB Webcam"));
    }

    #[test]
    fn validates_nv12_and_preserves_chroma_order() {
        let mut uv = [0; 4];
        let bytes = [1, 2, 3, 4, 5, 6, 7, 8, 10, 20, 30, 40];
        let p = planes(&bytes, &mut uv, 4, 2).unwrap();
        assert_eq!(p.u, &[10, 30]);
        assert_eq!(p.v, &[20, 40]);
        let mut out = [0; 12];
        assert!(phonecam_media::write_planes_nv12(&p, &mut out));
        assert_eq!(out, bytes);
        assert!(planes(&bytes[..11], &mut uv, 4, 2).is_err());
        assert!(pixels(3, 4).is_err());
        assert!(pixels(0, 2).is_err());
        assert!(pixels(u32::MAX - 1, 2).is_err());
    }
}
