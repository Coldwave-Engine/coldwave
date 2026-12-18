//! The render scale: a 3D scene drawn smaller than the frame and brought to it, with what
//! is drawn over it (the interface, text, every layer of the last pass) at the frame's own
//! size.
//!
//! Two halves. [`Graph::scaled`] is the graph a scaled frame is drawn through: the same
//! passes, but what wrote `frame` before the last pass of layers writes a target of its
//! own, which `resample` then brings to the frame. [`crate::Gfx::set_scale`] says how much
//! smaller: every target sized by the frame (`frame`, `frame/N`) is made that much
//! smaller, so the effects between them, the depth and the samples of an antialiased
//! pass all follow with no word of their own. A graph that is not scaled is drawn at
//! scale 1, which is the frame as it always was.

use crate::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work, FRAME};

/// The smallest scale: half the frame each way, a quarter of its pixels.
pub const SCALE_LEAST: f32 = 0.5;

/// The target a scaled graph draws its scene into. A graph that names a target so is
/// drawn unscaled ([`Graph::scaled`]).
pub const SCENE: &str = "frame.scaled";

impl Graph {
    /// This graph for a scene drawn smaller than the frame: every pass that writes
    /// `frame` writes `frame.scaled` instead, and `resample` brings that to the frame; but a
    /// last pass that draws layers into the frame stays as it is, after it, at the frame's
    /// size (the interface and text of a 3D game). None for a graph with nothing to
    /// scale: one whose only pass into the frame is that last pass of layers (every 2D
    /// game's implicit graph), or one that has a target of that name already.
    pub fn scaled(&self) -> Option<Self> {
        let mut graph = self.clone();
        let over = graph
            .passes
            .last()
            .is_some_and(|last| last.into == FRAME && matches!(last.work, Work::Layers { .. }));
        let after = graph.passes.split_off(graph.passes.len() - usize::from(over));
        let mut any = false;
        for pass in graph.passes.iter_mut().filter(|pass| pass.into == FRAME) {
            pass.into = SCENE.to_owned();
            any = true;
        }
        if !any || graph.targets.iter().any(|target| target.name == SCENE) {
            return None;
        }
        graph.targets.push(TargetSpec { name: SCENE.to_owned(), format: Format::Rgba8, size: Size::Frame });
        graph.passes.push(PassSpec {
            name: "frame.scale".to_owned(),
            work: Work::Effect { name: "resample".to_owned(), threshold: 0.0, strength: 0.0 },
            into: FRAME.to_owned(),
            read: vec![SCENE.to_owned()],
            depth: None,
        });
        graph.passes.extend(after);
        Some(graph)
    }
}

impl crate::Gfx {
    /// Draws every later frame with its frame-sized targets `scale` times the frame each
    /// way (0.5 to 1; outside, the nearest of those): with a graph from [`Graph::scaled`],
    /// the scene that much smaller than the frame. With any other graph only 1 draws the
    /// picture the graph's author meant. A new graph ([`crate::Gfx::use_graph`]) starts
    /// at 1 again.
    pub fn set_scale(&mut self, scale: f32) {
        self.runner.scale = if scale.is_finite() { scale.clamp(SCALE_LEAST, 1.0) } else { 1.0 };
    }

    /// Says how many pixels to a point the window has (2 on a Retina screen): an outline
    /// pass's ring is that many times wider in a frame drawn into the window. A picture
    /// drawn into a target is drawn at 1 whatever this is.
    pub fn set_points(&mut self, points: f32) {
        self.runner.points = if points.is_finite() { points.clamp(1.0, 4.0) } else { 1.0 };
    }
}

/// How many pixels each way a target of `kind` has in a frame of `frame` pixels drawn at
/// `scale`: a target sized by the frame follows the scale, one sized in pixels does not.
pub(crate) fn sized(kind: Size, frame: (u32, u32), scale: f32) -> (u32, u32) {
    let side = |of: u32| {
        let of = (of as f32 * scale).round() as u32;
        match kind {
            Size::Frame => of.max(1),
            Size::Divided(by) => of.div_ceil(by).max(1),
            Size::Pixels(pixels) => pixels,
        }
    };
    match kind {
        Size::Pixels(pixels) => (pixels, pixels),
        _ => (side(frame.0), side(frame.1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scaled_3d_graph_keeps_its_last_layers_at_the_frame_s_size_and_a_2d_one_is_not_scaled() {
        assert!(Graph::implicit().scaled().is_none(), "a 2D game's layers are its whole picture");
        let scaled = Graph::implicit_sky().scaled().expect("a 3D graph has a scene to scale");
        let into: Vec<(&str, &str)> =
            scaled.passes.iter().map(|pass| (pass.name.as_str(), pass.into.as_str())).collect();
        assert_eq!(
            into,
            [("sky", SCENE), ("meshes", SCENE), ("frame.scale", FRAME), ("layers", FRAME)],
            "the scene, then the frame"
        );
        let compiled = scaled.compile().expect("the scaled graph compiles");
        assert_eq!(compiled.steps.len(), 4);
        assert!(compiled.steps[3].bars && !compiled.steps[3].clear, "the layers draw over, with the bars");
        // A bloom's last pass is an effect into the frame: it is scaled too, the layers not.
        let bloomed = Graph::implicit_3d().bloomed(0.8, 1.0, false).scaled().unwrap();
        let last_two: Vec<&str> =
            bloomed.passes.iter().rev().take(2).map(|pass| pass.name.as_str()).collect();
        assert_eq!(last_two, ["layers", "frame.scale"]);
        assert!(bloomed.compile().is_ok());
        assert!(scaled.scaled().is_none(), "scaled once");
    }

    #[test]
    fn targets_sized_by_the_frame_follow_the_scale_and_a_scale_is_half_to_one() {
        assert_eq!(sized(Size::Frame, (960, 540), 1.0), (960, 540));
        assert_eq!(sized(Size::Frame, (960, 540), 0.5), (480, 270));
        assert_eq!(sized(Size::Divided(4), (960, 540), 0.5), (120, 68));
        assert_eq!(sized(Size::Divided(4), (960, 540), 1.0), (240, 135));
        assert_eq!(sized(Size::Pixels(64), (960, 540), 0.5), (64, 64));
        assert_eq!(sized(Size::Frame, (1, 1), 0.5), (1, 1));
    }
}
