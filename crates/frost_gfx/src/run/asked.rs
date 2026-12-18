//! What a runner answers of the frame it drew last: its graph, and each step's draws,
//! time and target.

#[cfg(feature = "wgpu")]
use super::Format;
use super::{Compiled, Runner};

impl Runner {
    /// The graph as compiled.
    pub(crate) fn graph(&self) -> &Compiled {
        &self.graph
    }

    /// The draw calls each step of the graph made in the last frame drawn, in the steps'
    /// order; empty before a frame is drawn.
    pub(crate) fn drawn(&self) -> &[u32] {
        &self.drawn
    }

    /// The milliseconds each step of the graph took on the CPU in the last frame drawn,
    /// in the steps' order; empty before a frame is drawn. Not the GPU's time.
    pub(crate) fn took(&self) -> &[f64] {
        &self.took
    }

    /// A declared target as the last frame left it: the device's number for it, its
    /// size and format. `None` for a name the graph does not keep, or before a frame.
    #[cfg(feature = "wgpu")]
    pub(crate) fn target(&self, name: &str) -> Option<(u32, (u32, u32), Format)> {
        let (_, slot) = self.graph.targets.iter().find(|(target, _)| target == name)?;
        let made = *self.made.slots.get(*slot)?;
        Some((made, self.made.sizes[*slot], self.graph.slots[*slot].0))
    }
}
