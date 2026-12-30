//! Windows camera inputs. Discovery only reads device metadata. Activation requires
//! an explicit selection and rechecks the symbolic link on the capture thread.
mod controls;
mod dshow;
use anyhow::{ensure, Context, Result};
pub use controls::Mailbox;
use phonecam_media::YuvPlanes;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::{
    core::{Interface, GUID},
    Win32::{Media::MediaFoundation::*, System::Com::*},
};

/// A single readiness bit follows the latest-frame mailbox. A camera callback
/// never queues images on GPUI, even while a modal or resize stalls rendering.
#[derive(Default)]
pub struct FrameReady(parking_lot::Mutex<(bool, Option<std::task::Waker>)>);

impl FrameReady {
    pub async fn wait_or_tick(ready: Option<&Self>, tick: impl std::future::Future) {
        let mut tick = std::pin::pin!(tick);
        std::future::poll_fn(|cx| {
            if ready.is_some_and(|s| s.poll(cx).is_ready()) || tick.as_mut().poll(cx).is_ready() {
                std::task::Poll::Ready(())
            } else {
                std::task::Poll::Pending
            }
        })
        .await;
    }

    pub fn signal(&self) {
        let wake = {
            let mut pending = self.0.lock();
            pending.0 = true;
            pending.1.take()
        };
        if let Some(wake) = wake {
            wake.wake();
        }
    }

    fn poll(&self, cx: &std::task::Context<'_>) -> std::task::Poll<()> {
        let mut pending = self.0.lock();
        if std::mem::take(&mut pending.0) {
            std::task::Poll::Ready(())
        } else {
            pending.1 = Some(cx.waker().clone());
            std::task::Poll::Pending
        }
    }
}

#[test]
fn webcam_readiness_coalesces_bursts_without_losing_early_frames() {
    use std::sync::{atomic::AtomicUsize, Arc};
    struct Count(AtomicUsize);
    impl std::task::Wake for Count {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }
    let count = Arc::new(Count(AtomicUsize::new(0)));
    let waker = std::task::Waker::from(count.clone());
    let cx = std::task::Context::from_waker(&waker);
    let ready = FrameReady::default();
    ready.signal();
    assert!(ready.poll(&cx).is_ready());
    assert!(ready.poll(&cx).is_pending());
    for _ in 0..10_000 {
        ready.signal();
    }
    assert_eq!(count.0.load(Ordering::Relaxed), 1);
    assert!(ready.poll(&cx).is_ready());
    assert!(ready.poll(&cx).is_pending());
}

#[derive(Clone)]
pub struct Device {
    pub name: String,
    link: String,
}

use phonecam_ui::views::studio::Composition;
impl Device {
    fn preset_path(&self) -> std::path::PathBuf {
        use sha2::{Digest, Sha256};
        crate::settings::data_dir().join(format!(
            "camera-{}.json",
            Sha256::digest(self.link.as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ))
    }
    pub fn load_view(&self) -> Composition {
        std::fs::read(self.preset_path())
            .ok()
            .and_then(|b| serde_json::from_slice::<Composition>(&b).ok())
            .filter(Composition::valid)
            .unwrap_or_default()
    }
    pub fn save_view(&self, view: Composition) -> Result<()> {
        ensure!(view.valid(), "Invalid view");
        crate::settings::write_private_atomic(&self.preset_path(), &serde_json::to_vec(&view)?)?;
        Ok(())
    }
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

// Compact an even, chroma-aligned rectangle in place before vision. No per-frame allocation.
fn crop(bytes: &mut [u8], w: u32, h: u32, t: Composition) -> (u32, u32) {
    if t.ratio == 0 && t.zoom == 0 {
        return (w, h);
    }
    let (mut a, mut b) = match t.ratio {
        1 => (16, 9),
        2 => (4, 3),
        3 => (1, 1),
        4 => (9, 16),
        _ => (w, h),
    };
    let (mut x, mut y) = (t.x, t.y);
    if t.rotation % 180 != 0 {
        if t.ratio != 0 {
            std::mem::swap(&mut a, &mut b);
        }
        (x, y) = (y, -x);
    }
    if t.rotation >= 180 {
        (x, y) = (-x, -y);
    }
    let zoom = 4 + u32::from(t.zoom);
    let cw = ((w.min(h * a / b) * 4 / zoom) & !1).max(2);
    let ch = ((h.min(w * b / a) * 4 / zoom) & !1).max(2);
    let left = ((w - cw) * (x + 4) as u32 / 8) & !1;
    let top = ((h - ch) * (y + 4) as u32 / 8) & !1;
    for row in 0..ch + ch / 2 {
        let src = (if row < ch {
            top + row
        } else {
            h + top / 2 + row - ch
        }) * w
            + left;
        bytes.copy_within(src as usize..(src + cw) as usize, (row * cw) as usize);
    }
    (cw, ch)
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

struct SendSample(IMFSample);

// SAFETY: Both `capture()` and Media Foundation's async callback pool operate inside
// the process MTA (`COINIT_MULTITHREADED`), and `ReadSlot` transfers exclusive ownership
// of the refcounted `IMFSample` under a `Mutex` from `OnReadSample` to the capture thread.
unsafe impl Send for SendSample {}

#[derive(Default)]
struct ReadSlot {
    result: Option<(windows::core::HRESULT, u32, Option<SendSample>)>,
    flushed: bool,
    closed: bool,
}

pub(super) struct AsyncReaderState {
    slot: parking_lot::Mutex<ReadSlot>,
    cv: parking_lot::Condvar,
}

impl AsyncReaderState {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            slot: parking_lot::Mutex::new(ReadSlot::default()),
            cv: parking_lot::Condvar::new(),
        })
    }

    fn reset_for_read(&self) {
        let mut guard = self.slot.lock();
        guard.result = None;
        guard.flushed = false;
    }

    fn wait_flush(&self, reader: &IMFSourceReader, stream: u32, timeout: std::time::Duration) {
        {
            let mut guard = self.slot.lock();
            guard.flushed = false;
        }
        // SAFETY: Reader is live on its owning thread. OnFlush signals `cv`.
        if unsafe { reader.Flush(stream) }.is_err() {
            return;
        }
        let deadline = std::time::Instant::now() + timeout;
        let mut guard = self.slot.lock();
        while !guard.flushed {
            let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) else {
                break;
            };
            self.cv.wait_for(&mut guard, remaining);
        }
    }

    fn close(&self, reader: &IMFSourceReader, stream: u32, already_flushed: bool) {
        if !already_flushed {
            self.wait_flush(reader, stream, std::time::Duration::from_millis(250));
        }
        let mut guard = self.slot.lock();
        guard.closed = true;
        guard.result = None;
    }

    fn read_sample(
        &self,
        reader: &IMFSourceReader,
        stream: u32,
        stop: &AtomicBool,
        timeout: std::time::Duration,
    ) -> Result<Option<(u32, Option<IMFSample>)>> {
        self.reset_for_read();
        // SAFETY: Async reader returns immediately and delivers completion on `ReaderCallback`.
        unsafe {
            reader
                .ReadSample(stream, 0, None, None, None, None)
                .context("Read video frame")?;
        }
        let deadline = std::time::Instant::now() + timeout;
        let mut guard = self.slot.lock();
        loop {
            if stop.load(Ordering::Acquire) {
                drop(guard);
                self.wait_flush(reader, stream, std::time::Duration::from_millis(250));
                return Ok(None);
            }
            if let Some((hr, flags, sample)) = guard.result.take() {
                drop(guard);
                hr.ok().context("Camera sample delivery failed")?;
                return Ok(Some((flags, sample.map(|s| s.0))));
            }
            if std::time::Instant::now() >= deadline {
                drop(guard);
                self.wait_flush(reader, stream, std::time::Duration::from_millis(250));
                anyhow::bail!("Camera stopped delivering frames");
            }
            self.cv
                .wait_for(&mut guard, std::time::Duration::from_millis(100));
        }
    }
}

#[windows::core::implement(IMFSourceReaderCallback)]
struct ReaderCallback(std::sync::Arc<AsyncReaderState>);

impl IMFSourceReaderCallback_Impl for ReaderCallback_Impl {
    fn OnReadSample(
        &self,
        hrstatus: windows::core::HRESULT,
        _dwstreamindex: u32,
        dwstreamflags: u32,
        _lltimestamp: i64,
        psample: windows::core::Ref<IMFSample>,
    ) -> windows::core::Result<()> {
        let mut guard = self.0.slot.lock();
        if !guard.closed {
            let sample = psample.as_ref().cloned().map(SendSample);
            guard.result = Some((hrstatus, dwstreamflags, sample));
        }
        self.0.cv.notify_all();
        Ok(())
    }

    fn OnFlush(&self, _dwstreamindex: u32) -> windows::core::Result<()> {
        let mut guard = self.0.slot.lock();
        guard.flushed = true;
        self.0.cv.notify_all();
        Ok(())
    }

    fn OnEvent(
        &self,
        _dwstreamindex: u32,
        _pevent: windows::core::Ref<IMFMediaEvent>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
}

pub fn capture(
    device: &Device,
    stop: &AtomicBool,
    mailbox: &Mailbox,
    mut publish: impl FnMut(YuvPlanes<'_>, Composition) -> Result<()>,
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
        let source: IMFMediaSource = match unsafe { handle.ActivateObject() } {
            Ok(source) => source,
            Err(err)
                if err.code() == windows::Win32::Foundation::E_ACCESSDENIED
                    && device.name.eq_ignore_ascii_case("DroidCam Video") =>
            {
                return dshow::capture(device, stop, mailbox, publish)
                    .context("DroidCam compatibility capture");
            }
            Err(err) => return Err(err).context("Activate video source"),
        };
        let async_state = AsyncReaderState::new();
        let result = (|| -> Result<()> {
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let callback: IMFSourceReaderCallback = ReaderCallback(async_state.clone()).into();
            let attrs = attributes()?;
            // SAFETY: The reader retains `callback` via COM refcounting; `callback` only holds
            // an `Arc<AsyncReaderState>` with no borrowed stack pointers.
            let reader = unsafe {
                attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
                attrs.SetUnknown(&MF_SOURCE_READER_ASYNC_CALLBACK, &callback)?;
                MFCreateSourceReaderFromMediaSource(&source, &attrs).context("Open video reader")?
            };
            // SAFETY: Synchronous negotiation on the reader's owning thread before any ReadSample.
            let (mut yuy2, mut w, mut h) = negotiate(|subtype| unsafe {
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
            let mut controls = controls::Controls::open(&source, &reader, stream, mailbox)?;
            let mut got_first = false;
            let mut already_flushed = false;
            while !stop.load(Ordering::Acquire) {
                if let Some(format) = controls.poll(&reader, stream, mailbox, Some(&async_state))? {
                    (yuy2, w, h) = format;
                    let n = pixels(w, h)?;
                    packed.resize(if yuy2 { 2 * n } else { 0 }, 0);
                    nv12.resize(n + n / 2, 0);
                    chroma.resize(n / 2, 0);
                }
                let timeout = std::time::Duration::from_secs(if got_first { 3 } else { 15 });
                let Some((flags, sample)) =
                    async_state.read_sample(&reader, stream, stop, timeout)?
                else {
                    already_flushed = true;
                    break;
                };
                if stop.load(Ordering::Acquire) {
                    break;
                }
                ensure!(
                    flags & !(MF_SOURCE_READERF_STREAMTICK.0 as u32) == 0,
                    "Camera stopped or changed format"
                );
                if let Some(sample) = sample {
                    got_first = true;
                    if yuy2 {
                        copy_frame(&sample, &mut packed)?;
                        unpack_yuy2(&packed, &mut nv12, w, h)?;
                    } else {
                        copy_frame(&sample, &mut nv12)?;
                    }
                    let view = *mailbox.view.lock();
                    let (cw, ch) = crop(&mut nv12, w, h, view);
                    let n = (cw * ch) as usize;
                    publish(
                        planes(&nv12[..n + n / 2], &mut chroma[..n / 2], cw, ch)?,
                        view,
                    )?;
                }
            }
            async_state.close(&reader, stream, already_flushed);
            Ok(())
        })();
        {
            let mut guard = async_state.slot.lock();
            guard.closed = true;
            guard.result = None;
        }
        // SAFETY: The reader has dropped after flushing. Release the activation on the same thread.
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
    fn composition_isolated_by_source_and_never_restores_publication() {
        let a = Device {
            name: "Camera".into(),
            link: "synthetic-A".into(),
        };
        let b = Device {
            name: a.name.clone(),
            link: "synthetic-B".into(),
        };
        let saved = Composition {
            ratio: 3,
            rotation: 90,
            output: true,
            ..Default::default()
        };
        a.save_view(saved).unwrap();
        assert_eq!(a.load_view(), saved);
        assert_eq!(b.load_view(), Composition::default());
        assert!(a.save_view(Composition { x: 9, ..saved }).is_err());
        assert_eq!(a.load_view(), saved);
    }

    #[test]
    fn crop_preserves_chroma_and_edges_across_all_aspects() {
        let original: Vec<u8> = (0..192).collect();
        for ratio in 0..=4 {
            for rotation in [0, 90, 180, 270] {
                for zoom in 0..=4 {
                    for x in [-4, 0, 4] {
                        for y in [-4, 0, 4] {
                            let mut bytes = original.clone();
                            let (w, h) = crop(
                                &mut bytes,
                                16,
                                8,
                                Composition {
                                    ratio,
                                    rotation,
                                    zoom,
                                    x,
                                    y,
                                    ..Default::default()
                                },
                            );
                            assert!(w >= 2 && h >= 2 && w % 2 == 0 && h % 2 == 0);
                            let offset = bytes[0] as usize;
                            let (w, h) = (w as usize, h as usize);
                            assert!(offset % 16 + w <= 16 && offset / 16 + h <= 8);
                            for row in 0..h + h / 2 {
                                let src = if row < h {
                                    offset + row * 16
                                } else {
                                    128 + (offset / 32 + row - h) * 16 + offset % 16
                                };
                                assert_eq!(&bytes[row * w..(row + 1) * w], &original[src..src + w]);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn private_mirror_is_independent_of_public_mirror() {
        use crate::runtime::{PublishScratch, Runtime};
        let rt = Runtime::new(&phonecam_ui::views::Settings {
            vcam_enabled: false,
            preview_enabled: true,
            ..Default::default()
        });
        let mut scratch = PublishScratch::default();
        for preview in [false, true] {
            for output in [false, true] {
                rt.orient_webcam(preview, output, 0);
                let mut chroma = [0; 2];
                let p = planes(&[16, 235, 16, 235, 128, 128], &mut chroma, 2, 2).unwrap();
                assert!(!rt.publish_local(p, &mut scratch));
                let f = rt.frames.lock().take().unwrap();
                assert_eq!(f.bgra[0] > 200, preview);
                assert_eq!(f.bgra[4] > 200, !preview);
                assert!(rt.writer.lock().is_none());
            }
        }
    }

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
        runtime.orient_webcam(false, false, 90);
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
