//! The calls into `ogg.c`, the C file that holds stb_vorbis: the one file of this crate
//! with `unsafe` in it. A [`Decoder`] is safe to use from anywhere.
//!
//! The decoder is for sounds a game ships. It is never given a file from a player or
//! the network.
#![allow(unsafe_code)]

use std::ffi::{c_int, c_uchar, c_uint, c_void};
use std::ptr::NonNull;
use std::sync::Arc;

unsafe extern "C" {
    fn frost_ogg_open(data: *const c_uchar, length: c_int, error: *mut c_int) -> *mut c_void;
    fn frost_ogg_close(decoder: *mut c_void);
    fn frost_ogg_info(decoder: *mut c_void, out3: *mut c_uint);
    fn frost_ogg_read(decoder: *mut c_void, channels: c_int, out: *mut f32, floats: c_int) -> c_int;
    #[cfg(any(feature = "mixer", test))]
    fn frost_ogg_seek(decoder: *mut c_void, moment: c_uint) -> c_int;
}

/// An open Ogg Vorbis file: it decodes on from where it is, and can be put anywhere.
#[derive(Debug)]
pub(crate) struct Decoder {
    handle: NonNull<c_void>,
    /// The file. The decoder reads from it as it goes, so it lives as long; what an
    /// `Arc` points at is never changed or moved.
    _data: Arc<[u8]>,
    rate: u32,
    channels: usize,
    moments: usize,
}

// SAFETY: the decoder is one heap allocation of the C library's with no ties to the
// thread that made it, and the file it reads is owned beside it. Every call takes
// `&mut self`, so only one thread is ever in the library with this handle.
unsafe impl Send for Decoder {}

impl Decoder {
    /// Opens a file. The error is the library's own number for what is wrong with it.
    pub(crate) fn open(data: Arc<[u8]>) -> Result<Self, i32> {
        let length = c_int::try_from(data.len()).map_err(|_| 0)?;
        let mut error: c_int = 0;
        // SAFETY: `data` is `length` readable bytes and `error` one writable int. The
        // decoder keeps the pointer; `data` is stored in the result and outlives it.
        let handle = unsafe { frost_ogg_open(data.as_ptr(), length, &mut error) };
        let handle = NonNull::new(handle).ok_or(error)?;
        let mut info = [0 as c_uint; 3];
        // SAFETY: `handle` is a decoder that was just opened; `info` is three writable ints.
        unsafe { frost_ogg_info(handle.as_ptr(), info.as_mut_ptr()) };
        let [rate, channels, moments] = info;
        Ok(Self { handle, _data: data, rate, channels: channels as usize, moments: moments as usize })
    }

    /// Samples of one channel in a second.
    pub(crate) fn rate(&self) -> u32 {
        self.rate
    }

    /// How many channels the file has.
    pub(crate) fn channels(&self) -> usize {
        self.channels
    }

    /// How many moments the whole file is.
    pub(crate) fn moments(&self) -> usize {
        self.moments
    }

    /// Decodes the next moments into `out`, the channels of each side by side, and
    /// returns how many moments that was: 0 at the end. `out` is filled in whole moments.
    pub(crate) fn read(&mut self, out: &mut [f32]) -> usize {
        let floats = c_int::try_from(out.len()).unwrap_or(c_int::MAX);
        // SAFETY: `handle` is open until `drop`; `out` is `floats` writable floats, and
        // the library writes whole moments of `channels` and never more than `floats`.
        let moments =
            unsafe { frost_ogg_read(self.handle.as_ptr(), self.channels as c_int, out.as_mut_ptr(), floats) };
        moments.max(0) as usize
    }

    /// Makes `moment` the next one read. False when it is past the end.
    #[cfg(any(feature = "mixer", test))]
    pub(crate) fn seek(&mut self, moment: usize) -> bool {
        let Ok(moment) = c_uint::try_from(moment) else { return false };
        // SAFETY: `handle` is open until `drop`. The library checks the number.
        unsafe { frost_ogg_seek(self.handle.as_ptr(), moment) != 0 }
    }
}

impl Drop for Decoder {
    fn drop(&mut self) {
        // SAFETY: `handle` came from `frost_ogg_open` and is closed once, here.
        unsafe { frost_ogg_close(self.handle.as_ptr()) };
    }
}
