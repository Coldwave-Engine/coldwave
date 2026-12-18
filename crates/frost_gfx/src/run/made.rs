//! The graph's targets and each effect's bind group, made for one size of frame.

use super::{effect_numbers, BufferUse, Device, Runner, EFFECT_BYTES};
use crate::batch::View3;
use crate::graph::{Format, Work};

impl Runner {
    /// Whether a part painted with the model's material `material` is a flat mirror's: one
    /// the graph's mirror names (`Work::Mirror`).
    #[cfg(feature = "mirror")]
    pub(crate) fn mirrors(&self, material: Option<&str>) -> bool {
        let Some(material) = material else { return false };
        self.graph.steps.iter().any(|step| match &step.work {
            Work::Mirror { materials, .. } => materials.iter().any(|name| name == material),
            _ => false,
        })
    }

    /// `paint` saying whether its part is a flat mirror's ([`Runner::mirrors`]): what a
    /// device puts a part on it with, so its factors say so (`Paint::numbers`).
    #[cfg(feature = "mirror")]
    pub(crate) fn mirrored<'a>(&self, paint: &crate::Paint<'a>) -> crate::Paint<'a> {
        crate::Paint { mirror: self.mirrors(paint.material), ..*paint }
    }

    /// The target step `at` draws its samples into, and whether a later step of the frame
    /// draws into them again; when none does, they are resolved and not written out.
    pub(super) fn samples(&self, at: usize) -> Option<(u32, bool)> {
        let step = &self.graph.steps[at];
        let again = |later: &crate::graph::Step| {
            later.into == step.into && matches!(later.work, Work::Meshes | Work::Sky)
        };
        let sampled = self.made.multisample[step.into.unwrap_or(self.graph.slots.len())]?;
        Some((sampled, self.graph.steps[at + 1..].iter().any(again)))
    }

    /// Makes the graph's targets for a frame `size`, and each effect's bind group.
    pub(super) fn make<D: Device + ?Sized>(&mut self, device: &mut D, size: (u32, u32), window: bool) {
        self.unmake(device);
        let scale = self.scale;
        self.made.sizes.clear();
        self.made.written.clear();
        for (slot, &(format, kind)) in self.graph.slots.iter().enumerate() {
            let (width, height) = crate::scaled::sized(kind, size, scale);
            // A distance pass is single-sampled, and so is the depth it tests.
            #[cfg(not(feature = "mirror"))]
            let distance = |step: &crate::graph::Step| {
                step.work == Work::Distance && step.depth.is_some_and(|(at, _)| at == slot)
            };
            // And a flat mirror's.
            #[cfg(feature = "mirror")]
            let distance = |step: &crate::graph::Step| {
                (step.work == Work::Distance || step.work.mirrors())
                    && step.depth.is_some_and(|(at, _)| at == slot)
            };
            let single = self.graph.steps.iter().any(distance);
            let samples = if format == Format::Depth && !single { self.graph.raster.samples } else { 1 };
            self.made.slots.push(device.target(format, width, height, samples, false));
            self.made.sizes.push((width, height));
        }
        if self.graph.raster.samples > 1 {
            self.made.multisample.resize(self.graph.slots.len() + 1, None);
            for step in &self.graph.steps {
                if !matches!(step.work, Work::Meshes | Work::Sky) {
                    continue;
                }
                let slot = step.into.unwrap_or(self.graph.slots.len());
                if self.made.multisample[slot].is_some() {
                    continue;
                }
                let (format, (w, h)) = step
                    .into
                    .map_or((Format::Rgba8, size), |at| (self.graph.slots[at].0, self.made.sizes[at]));
                self.made.multisample[slot] = Some(device.target(
                    format,
                    w,
                    h,
                    self.graph.raster.samples,
                    step.into.is_none() && window,
                ));
            }
        }
        for step in &self.graph.steps {
            let Work::Effect { threshold, strength, .. } = step.work else {
                self.made.effects.push(None);
                self.made.written.push((0, 0));
                continue;
            };
            let written = step.into.map_or(size, |slot| self.made.sizes[slot]);
            let buffer = device.buffer(EFFECT_BYTES, BufferUse::Uniform);
            device.write(buffer, &effect_numbers(written, [threshold, strength], &View3::default()));
            self.made.written.push(written);
            let read = |at: usize| self.made.slots[step.read[at.min(step.read.len() - 1)]];
            let group = device.effect([read(0), read(1)], buffer);
            self.made.effects.push(Some((group, buffer)));
        }
        // A pass of layers that reads a target reads its backdrop, bound as a picture.
        for step in &self.graph.steps {
            let picture = match (&step.work, step.read.first()) {
                (Work::Layers { .. }, Some(&slot)) => Some(device.picture(self.made.slots[slot])),
                _ => None,
            };
            self.made.pictures.push(picture);
        }
        (self.made.size, self.made.scale) = (size, scale);
        self.made.window = window;
    }
}
