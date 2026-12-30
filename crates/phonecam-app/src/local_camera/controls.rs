//! Driver objects stay on the capture MTA. Only plain values cross to GPUI.
use super::*;
use parking_lot::Mutex;
use phonecam_ui::views::studio::{Driver, Property, Request};
use std::collections::VecDeque;
use windows::Win32::Media::{
    DirectShow::*, KernelStreaming::KSPROPERTY_VIDEOPROCAMP_POWERLINE_FREQUENCY,
};

#[derive(Default)]
pub struct Mailbox {
    pub view: Mutex<Composition>,
    pub(super) pending: Mutex<VecDeque<Request>>,
    pub(super) state: Mutex<Option<Driver>>,
}
impl Mailbox {
    pub fn request(&self, request: Request) {
        // Coalesce repeats of the same setting, never discard an unrelated change
        // when the next UI event arrives before the next frame.
        let mut pending = self.pending.lock();
        pending.retain(|previous| match (*previous, request) {
            (Request::Format(_), Request::Format(_)) | (Request::Refresh, Request::Refresh) => {
                false
            }
            (Request::Adjust(i, _), Request::Adjust(j, _)) => i != j,
            _ => true,
        });
        if pending.len() < 16 {
            pending.push_back(request);
        }
    }
    pub fn take(&self) -> Option<Driver> {
        self.state.lock().take()
    }
}

enum Control {
    Lens(IAMCameraControl, CameraControlProperty),
    Image(IAMVideoProcAmp, VideoProcAmpProperty),
}

impl Control {
    fn read(&self, label: &'static str) -> Option<Property> {
        let (mut min, mut max, mut step, mut default, mut caps, mut value, mut flags) =
            (0, 0, 0, 0, 0, 0, 0);
        // SAFETY: All output addresses are distinct live locals. The interfaces never leave their owning MTA.
        unsafe {
            match self {
                Self::Lens(c, id) => {
                    c.GetRange(id.0, &mut min, &mut max, &mut step, &mut default, &mut caps)
                        .ok()?;
                    c.Get(id.0, &mut value, &mut flags).ok()?;
                }
                Self::Image(c, id) => {
                    c.GetRange(id.0, &mut min, &mut max, &mut step, &mut default, &mut caps)
                        .ok()?;
                    c.Get(id.0, &mut value, &mut flags).ok()?;
                }
            }
        }
        (step > 0 && min < max && (min..=max).contains(&value) && caps & 3 != 0).then_some(
            Property {
                label,
                min,
                max,
                step,
                value,
                auto: flags & 1 != 0,
                caps,
            },
        )
    }
    fn set(&self, value: i32, auto: bool) -> Result<()> {
        let flags = if auto { 1 } else { 2 };
        // SAFETY: Called synchronously with driver-reported property IDs on the source thread.
        unsafe {
            match self {
                Self::Lens(c, id) => c.Set(id.0, value, flags)?,
                Self::Image(c, id) => c.Set(id.0, value, flags)?,
            }
        }
        Ok(())
    }
}

fn allowed(p: &Property, request: Option<i32>) -> bool {
    match request {
        None => p.caps & 1 != 0,
        Some(value) => {
            p.caps & 2 != 0
                && (p.min..=p.max).contains(&value)
                && p.step > 0
                && (i64::from(value) - i64::from(p.min)) % i64::from(p.step) == 0
        }
    }
}

fn describe(mt: &IMFMediaType) -> Result<String> {
    // SAFETY: Read only immutable attributes from a live media type.
    unsafe {
        let size = mt.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let (w, h) = ((size >> 32) as u32, size as u32);
        pixels(w, h)?;
        let rate = mt.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0);
        let fps = if rate as u32 == 0 || rate >> 32 == 0 {
            "variable".to_string()
        } else {
            format!("{:.2} fps", (rate >> 32) as f64 / (rate as u32) as f64)
        };
        let subtype = mt.GetGUID(&MF_MT_SUBTYPE)?;
        let code = subtype.data1.to_le_bytes();
        let format = if code.iter().all(u8::is_ascii_graphic) {
            String::from_utf8_lossy(&code).into_owned()
        } else {
            format!("{:08X}", subtype.data1)
        };
        Ok(format!("{w} × {h} · {fps} · {format}"))
    }
}

fn select(
    reader: &IMFSourceReader,
    stream: u32,
    source: &IMFMediaType,
    async_state: Option<&AsyncReaderState>,
) -> Result<(bool, u32, u32)> {
    // SAFETY: Flushed before format change, using native types from this reader only.
    unsafe {
        let size = source.GetUINT64(&MF_MT_FRAME_SIZE)?;
        let rate = source.GetUINT64(&MF_MT_FRAME_RATE)?;
        if let Some(state) = async_state {
            state.wait_flush(reader, stream, std::time::Duration::from_millis(500));
        } else {
            reader.Flush(stream)?;
        }
        reader.SetCurrentMediaType(stream, None, source)?;
        negotiate(|subtype| {
            let mt = MFCreateMediaType()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
            mt.SetUINT64(&MF_MT_FRAME_SIZE, size)?;
            mt.SetUINT64(&MF_MT_FRAME_RATE, rate)?;
            reader.SetCurrentMediaType(stream, None, &mt)?;
            let current = reader.GetCurrentMediaType(stream)?;
            ensure!(
                current.GetUINT64(&MF_MT_FRAME_SIZE)? == size,
                "Unexpected dimensions"
            );
            if valid_frame_rate(rate) {
                ensure!(
                    same_frame_rate(rate, current.GetUINT64(&MF_MT_FRAME_RATE)?),
                    "Unexpected frame rate"
                );
            }
            Ok((
                current.GetGUID(&MF_MT_SUBTYPE)?,
                (size >> 32) as u32,
                size as u32,
            ))
        })
    }
}

fn valid_frame_rate(rate: u64) -> bool {
    rate >> 32 != 0 && rate as u32 != 0
}

fn same_frame_rate(a: u64, b: u64) -> bool {
    valid_frame_rate(a)
        && valid_frame_rate(b)
        && (a >> 32) * u64::from(b as u32) == (b >> 32) * u64::from(a as u32)
}

#[test]
fn equivalent_media_foundation_frame_rate_ratios_match() {
    let ratio =
        |numerator: u32, denominator: u32| (u64::from(numerator) << 32) | u64::from(denominator);
    assert!(same_frame_rate(ratio(60, 2), ratio(30, 1)));
    assert!(!same_frame_rate(ratio(30_000, 1_001), ratio(30, 1)));
    assert!(!same_frame_rate(ratio(0, 1), ratio(0, 1)));
    assert!(!same_frame_rate(ratio(30, 0), ratio(30, 1)));
}

pub(super) struct Properties(Vec<(&'static str, Control)>);
impl Properties {
    pub(super) fn probe(source: &impl Interface) -> Self {
        let mut properties = Vec::new();
        if let Ok(lens) = source.cast::<IAMCameraControl>() {
            for (label, id) in [
                ("Focus", CameraControl_Focus),
                ("Exposure", CameraControl_Exposure),
                ("Zoom", CameraControl_Zoom),
                ("Pan", CameraControl_Pan),
                ("Tilt", CameraControl_Tilt),
            ] {
                properties.push((label, Control::Lens(lens.clone(), id)));
            }
        }
        if let Ok(image) = source.cast::<IAMVideoProcAmp>() {
            for (label, id) in [
                ("White balance", VideoProcAmp_WhiteBalance),
                ("Gain", VideoProcAmp_Gain),
                // Optional KS extension. Never offer it unless both range and readback work.
                (
                    "Anti-flicker",
                    VideoProcAmpProperty(KSPROPERTY_VIDEOPROCAMP_POWERLINE_FREQUENCY.0),
                ),
                ("Backlight", VideoProcAmp_BacklightCompensation),
                ("Brightness", VideoProcAmp_Brightness),
                ("Contrast", VideoProcAmp_Contrast),
                ("Saturation", VideoProcAmp_Saturation),
                ("Sharpness", VideoProcAmp_Sharpness),
            ] {
                properties.push((label, Control::Image(image.clone(), id)));
            }
        }
        properties.retain(|(label, c)| c.read(label).is_some());
        Self(properties)
    }
    pub(super) fn values(&self) -> Vec<(usize, Property)> {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(id, (label, c))| c.read(label).map(|p| (id, p)))
            .collect()
    }
    pub(super) fn snapshot_manual(&self) -> Vec<(&'static str, i32)> {
        self.0
            .iter()
            .filter_map(|(label, c)| c.read(label).filter(|p| !p.auto).map(|p| (*label, p.value)))
            .collect()
    }
    pub(super) fn restore_manual(&self, saved: &[(&'static str, i32)]) {
        for &(label, value) in saved {
            if let Some((_, c)) = self.0.iter().find(|(name, _)| *name == label) {
                if let Some(cur) = c.read(label) {
                    if allowed(&cur, Some(value)) {
                        let _ = c.set(value, false);
                    }
                }
            }
        }
    }
    pub(super) fn adjust(&self, index: usize, value: Option<i32>) -> Option<&'static str> {
        let Some((label, c)) = self.0.get(index) else {
            return Some("Control unavailable.");
        };
        let Some(old) = c.read(label) else {
            return Some("Could not read the camera setting.");
        };
        if !allowed(&old, value) {
            return Some("Setting outside the current camera range.");
        }
        if c.set(value.unwrap_or(old.value), value.is_none()).is_ok()
            && c.read(label)
                .is_some_and(|p| p.auto == value.is_none() && value.is_none_or(|v| v == p.value))
        {
            return None;
        }
        let _ = c.set(old.value, old.auto);
        Some("Camera rejected the change. Check the current value.")
    }
}

pub(super) struct Controls {
    modes: Vec<(String, IMFMediaType)>,
    properties: Properties,
    requested: Option<usize>,
    active: Option<usize>,
    original: IMFMediaType,
}

impl Controls {
    pub(super) fn open(
        source: &IMFMediaSource,
        reader: &IMFSourceReader,
        stream: u32,
        mailbox: &Mailbox,
    ) -> Result<Self> {
        let mut modes = Vec::new();
        // SAFETY: Enumerate synchronously, retaining the COM references only for this capture.
        let original = unsafe {
            for index in 0..256 {
                let Ok(mt) = reader.GetNativeMediaType(stream, index) else {
                    break;
                };
                if let Ok(label) = describe(&mt) {
                    if mt.GetUINT64(&MF_MT_FRAME_RATE).is_ok()
                        && !modes.iter().any(|(v, _)| v == &label)
                    {
                        modes.push((label, mt));
                    }
                }
            }
            reader.GetCurrentMediaType(stream)?
        };
        let properties = Properties::probe(source);
        let controls = Self {
            modes,
            properties,
            requested: None,
            active: None,
            original,
        };
        controls.report(reader, stream, mailbox, None);
        Ok(controls)
    }
    fn report(
        &self,
        reader: &IMFSourceReader,
        stream: u32,
        mailbox: &Mailbox,
        warning: Option<&'static str>,
    ) {
        // SAFETY: Reader is live on the capture thread.
        let actual = unsafe { reader.GetCurrentMediaType(stream) }
            .ok()
            .and_then(|mt| describe(&mt).ok())
            .unwrap_or_else(|| "Unavailable".into());
        let properties = self.properties.values();
        let state = Driver {
            modes: self.modes.iter().map(|(label, _)| label.clone()).collect(),
            requested: self.requested,
            active: self.active,
            actual,
            properties,
            warning,
        };
        *mailbox.state.lock() = Some(state);
    }
    pub(super) fn poll(
        &mut self,
        reader: &IMFSourceReader,
        stream: u32,
        mailbox: &Mailbox,
        async_state: Option<&AsyncReaderState>,
    ) -> Result<Option<(bool, u32, u32)>> {
        let Some(request) = mailbox.pending.lock().pop_front() else {
            return Ok(None);
        };
        let mut warning = None;
        let mut resize = None;
        match request {
            Request::Refresh => {}
            Request::Adjust(index, value) => warning = self.properties.adjust(index, value),
            Request::Format(index) => {
                if let Some((_, mt)) = self.modes.get(index) {
                    self.requested = Some(index);
                    resize = Some(match select(reader, stream, mt, async_state) {
                        Ok(format) => {
                            self.active = Some(index);
                            format
                        }
                        Err(_) => {
                            warning = Some("Format unavailable. Restored the previous format.");
                            self.requested = self.active;
                            if let Some(prev) = self.active {
                                select(reader, stream, &self.modes[prev].1, async_state)?
                            } else {
                                // SAFETY: Restore the exact output type captured at initial negotiation.
                                unsafe {
                                    reader.SetCurrentMediaType(stream, None, &self.original)?;
                                    let size = self.original.GetUINT64(&MF_MT_FRAME_SIZE)?;
                                    (
                                        self.original.GetGUID(&MF_MT_SUBTYPE)?
                                            == MFVideoFormat_YUY2,
                                        (size >> 32) as u32,
                                        size as u32,
                                    )
                                }
                            }
                        }
                    });
                }
            }
        }
        self.report(reader, stream, mailbox, warning);
        Ok(resize)
    }
}

#[test]
fn rapid_changes_only_replace_the_same_setting() {
    let mailbox = Mailbox::default();
    mailbox.request(Request::Format(1));
    mailbox.request(Request::Adjust(0, Some(10)));
    mailbox.request(Request::Format(2));
    mailbox.request(Request::Refresh);
    assert_eq!(
        *mailbox.pending.lock(),
        [
            Request::Adjust(0, Some(10)),
            Request::Format(2),
            Request::Refresh
        ]
    );
}

#[test]
fn driver_bounds_and_auto_are_independent() {
    let mut p = Property {
        label: "Focus",
        min: -10,
        max: 10,
        step: 2,
        value: 0,
        auto: false,
        caps: 2,
    };
    assert!(allowed(&p, Some(-8)));
    assert!(!allowed(&p, Some(-9)));
    assert!(!allowed(&p, Some(12)));
    assert!(!allowed(&p, None));
    p.caps = 1;
    assert!(allowed(&p, None));
    assert!(!allowed(&p, Some(0)));
}
