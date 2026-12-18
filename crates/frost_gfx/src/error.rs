//! Graphics errors. Each has a stable code and suggests what to try.

use std::fmt;

/// Why a graphics operation was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GfxError {
    /// This machine offers no graphics adapter that the engine can use.
    NoAdapter {
        /// What the graphics backend reported.
        reason: String,
    },
    /// An adapter exists but would not open a device.
    NoDevice {
        /// What the graphics backend reported.
        reason: String,
    },
    /// A target or an image was asked for with a side of zero, or larger than the device
    /// allows.
    BadSize {
        /// The width asked for, in pixels.
        width: u32,
        /// The height asked for, in pixels.
        height: u32,
        /// The longest side the device allows, in pixels.
        max: u32,
    },
    /// The pixels of a target could not be read back.
    Readback {
        /// What the graphics backend reported.
        reason: String,
    },
    /// A window cannot be drawn into, or stopped accepting frames and did not recover.
    Surface {
        /// What the graphics backend reported.
        reason: String,
    },
    /// An image was given a number of bytes that is not four for each of its pixels.
    PixelCount {
        /// The width given, in pixels.
        width: u32,
        /// The height given, in pixels.
        height: u32,
        /// How many bytes came with it.
        bytes: usize,
    },
    /// The graphics backend this program was built with cannot do what was asked.
    Unsupported {
        /// What was asked for.
        what: &'static str,
    },
    /// The frame graph does not compile, or asks for a pass this build does not draw.
    Graph {
        /// Why, naming the pass or target.
        reason: String,
    },
    /// A frame cannot be shared with another program on this machine (`frame.show`).
    Shared {
        /// Why: the system, the device, or a picture the system did not make.
        reason: String,
    },
}

impl GfxError {
    /// A stable code for tools and agents. Codes are never reused.
    pub fn code(&self) -> &'static str {
        match self {
            GfxError::NoAdapter { .. } => "E0201",
            GfxError::NoDevice { .. } => "E0202",
            GfxError::BadSize { .. } => "E0203",
            GfxError::Readback { .. } => "E0204",
            GfxError::Surface { .. } => "E0205",
            GfxError::Unsupported { .. } => "E0206",
            GfxError::PixelCount { .. } => "E0207",
            GfxError::Graph { .. } => "E0208",
            GfxError::Shared { .. } => "E0209",
        }
    }
}

impl fmt::Display for GfxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.code())?;
        match self {
            GfxError::NoAdapter { reason } => write!(
                f,
                "no graphics adapter is available ({reason}). Run on a machine with Metal, Vulkan or Direct3D 12, or install a software Vulkan driver such as lavapipe."
            ),
            GfxError::NoDevice { reason } => write!(
                f,
                "the graphics adapter would not open a device ({reason}). Update the graphics driver and try again."
            ),
            GfxError::BadSize { width, height, max } => write!(
                f,
                "a {width}x{height} target or image cannot be made. Each side must be from 1 to {max} pixels."
            ),
            GfxError::Readback { reason } => write!(
                f,
                "the target's pixels could not be read back ({reason}). Try again; if it repeats, the graphics device was lost."
            ),
            GfxError::PixelCount { width, height, bytes } => write!(
                f,
                "a {width}x{height} image was given {bytes} bytes, but needs {}: four (red, green, blue, alpha) for each pixel, rows from the top. Decode the picture to RGBA first.",
                u64::from(*width) * u64::from(*height) * 4
            ),
            GfxError::Unsupported { what } => write!(
                f,
                "{what} is not available with the browser's WebGPU, which draws into the page's canvas only. Do it in a native run, such as `frost run --headless`."
            ),
            GfxError::Graph { reason } => write!(f, "the frame graph cannot be drawn: {reason}."),
            GfxError::Shared { reason } => write!(
                f,
                "the frame cannot be shared with another program ({reason}). Sharing needs macOS and its Metal device; anywhere else ask for the picture with `frame.capture`."
            ),
            GfxError::Surface { reason } => write!(
                f,
                "the window cannot be drawn into ({reason}). Close the window and start again; if it repeats, update the graphics driver."
            ),
        }
    }
}

impl std::error::Error for GfxError {}
