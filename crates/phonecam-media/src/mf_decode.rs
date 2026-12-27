use crate::{DecodeError, Dimensions, YuvPlanes};
use std::ffi::c_void;
extern "C" {
    fn cw_open(w: u32, h: u32) -> *mut c_void;
    fn cw_close(decoder: *mut c_void);
    fn cw_decode(
        decoder: *mut c_void,
        src: *const u8,
        size: u32,
        time: *mut i64,
        dst: *mut u8,
    ) -> i32;
}
pub(super) struct Hardware {
    handle: *mut c_void,
    pub dims: Dimensions,
    planar: Vec<u8>,
    pending: u8,
}
impl Drop for Hardware {
    fn drop(&mut self) {
        // SAFETY: unique handle from cw_open. The raw pointer keeps this owner thread-local.
        unsafe { cw_close(self.handle) }
    }
}
impl Hardware {
    pub fn open(dims: Dimensions) -> Option<Self> {
        let Dimensions {
            width: w,
            height: h,
        } = dims;
        if w < 2 || h < 2 || w % 2 != 0 || h % 2 != 0 || w.max(h) > 3840 || w.min(h) > 2160 {
            return None;
        }
        // SAFETY: validated dimensions bound both the native staging texture and Rust allocation.
        let handle = unsafe { cw_open(w, h) };
        if handle.is_null() {
            return None;
        }
        Some(Self {
            handle,
            dims,
            planar: vec![0; (w * h * 3 / 2) as usize],
            pending: 0,
        })
    }
    pub fn decode(&mut self, input: &[u8], pts: u64) -> Result<(YuvPlanes<'_>, u64), DecodeError> {
        let len = u32::try_from(input.len()).map_err(|_| DecodeError::Rejected)?;
        let mut stamp = pts.min((i64::MAX / 10) as u64) as i64 * 10;
        // SAFETY: synchronous caller retains input, exclusive output is exactly w*h*3/2.
        // The C++ bridge copies only the validated rectangle, skipping texture padding.
        let code = unsafe {
            cw_decode(
                self.handle,
                input.as_ptr(),
                len,
                &mut stamp,
                self.planar.as_mut_ptr(),
            )
        };
        if code as u32 == 0xc00d6d72 && self.pending < 6 {
            self.pending += 1;
            return Err(DecodeError::NoPicture);
        }
        if code != 0 {
            tracing::warn!("GPU decoder failed: {code:x}");
            return Err(DecodeError::Rejected);
        }
        self.pending = 0;
        let Dimensions { width, height } = self.dims;
        let n = (width * height) as usize;
        let (y, uv) = self.planar.split_at(n);
        let (u, v) = uv.split_at(n / 4);
        Ok((
            YuvPlanes {
                width,
                height,
                y,
                u,
                v,
                y_stride: width as usize,
                u_stride: width as usize / 2,
                v_stride: width as usize / 2,
            },
            (stamp.max(0) / 10) as u64,
        ))
    }
}
