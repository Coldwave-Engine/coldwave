//! The graphics interface the browser's device draws through, by name: what a window's
//! timings name (`Gfx::backend`; the `wgpu` side's is at the end of `gfx.rs`).

impl crate::Gfx {
    /// The graphics interface the device draws through: the browser's own WebGPU.
    pub fn backend(&self) -> &'static str {
        "WebGPU"
    }
}
