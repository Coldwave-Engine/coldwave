//! What a frame does for a graph's `taa` pass (`steady.rs` says why): the view drawn a part
//! of a pixel aside, `taa`'s numbers, and what it wrote kept by `taa_keep` into a target of
//! the runner's own, made with the graph's targets and let go with them.
//!
//! There are two such targets: a frame reads one and keeps into the other, and what it kept
//! counts only once the next frame begins. Beside each distance pass a third holds each
//! surface's motion, which it writes beside how far ahead it is (`shaders/motion.wgsl`):
//! every distance pipeline of a graph with `taa` writes it, so a pass of another size has
//! its own. `taa` reads that of the pass it reads, in the place of its distance. What moved by
//! itself is told by `moves.rs`, which follows the same two frames as this. A still
//! (`Gfx::still`, for a picture read back) keeps nothing of the frames before: the world's
//! picture alone, whatever was drawn before it. A frame drawn again (`Gfx::draw_again`, a
//! film's, which keeps what its frames before kept) reads what the first drawing read, and
//! draws the same picture. A frame a browser did not show (a pipeline not built yet) keeps
//! nothing.

use super::{effect_numbers, BufferUse, Command, Dest, Device, Runner, Things, EFFECT_BYTES};
use crate::batch::{Before, View3};
use crate::focused;
use crate::graph::{Format, MaterialSpec, PipelineKind, Work};
use crate::raster::Mode;
use crate::steady::{cut, jitter, moved, reprojection, KEEP, TAA};

/// `taa`'s kept picture and what finds it again.
#[derive(Debug)]
pub(super) struct Kept {
    /// The `taa` step, and the size it writes.
    pub(super) at: usize,
    size: (u32, u32),
    /// What it wrote, with each pixel's distance (half floats): the one read is `read`.
    pub(super) history: [u32; 2],
    read: usize,
    /// Each surface's motion (half floats) beside each distance step, by the step, the size
    /// of its target; and the one `taa` reads.
    motions: Vec<(usize, u32)>,
    pub(super) motion: u32,
    /// `taa`'s bind group reading the second (the first is the step's own, `Made::effects`).
    pub(super) second: Option<u32>,
    /// `taa_keep`'s bind group, uniforms and pipeline.
    group: u32,
    buffer: u32,
    pipeline: u32,
    /// The frames kept since the target was made or the camera cut: 0, none.
    frames: u32,
    /// How many of them count, fewer while the lens changes ([`focused::settled`]).
    settled: u32,
    /// This frame's camera, unmoved, and clock, and the last frame's; and what this frame
    /// kept, its camera and clock, which count when the next frame begins.
    now: Option<Seen>,
    before: Option<Seen>,
    pending: Option<Seen>,
    /// This frame's numbers for `taa` ([`Runner::steady_numbers`]).
    numbers: [f32; 20],
}

/// What a graph with `taa` (`steadied`) asks of a pipeline of `kind`, besides the rest of its
/// mode: its distance passes write each surface's motion (`Mode::motion`), each into a
/// target of its own ([`Kept::beside`]), placing each corner twice only for a material of
/// `materials` whose functions read the clock (`Mode::clocked`); and its meshes passes but a
/// flat mirror's mark what see-through things cover (`Mode::marks`). And what any graph asks of
/// a distance pass: that it draw whole things alone (`Mode::whole`), but for a material whose
/// functions throw pixels away.
pub(super) fn mode(steadied: bool, kind: &PipelineKind, materials: &[MaterialSpec]) -> Mode {
    #[cfg(feature = "mirror")]
    let mirrored = matches!(kind, PipelineKind::Meshes(.., lit) if lit.mirrored);
    #[cfg(not(feature = "mirror"))]
    let mirrored = false;
    let lit = matches!(kind, PipelineKind::Meshes(..) | PipelineKind::Specks(..));
    let distance = matches!(kind, PipelineKind::Distance(..));
    // A ground's (a number past the graph's materials) and the plain one's are placed by none.
    let material = match kind {
        PipelineKind::Distance(_, _, material) => material.checked_sub(1),
        _ => None,
    };
    let material = material.and_then(|at| materials.get(at as usize));
    // Any word `clock` counts, however spaced from its bracket: one too many places a
    // corner twice for nothing; one too few would follow it as if still. So does any `discard`.
    let word = |wgsl: &str, asked: &str| {
        wgsl.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|word| word == asked)
    };
    let says = |asked: &str| {
        let said = |stage: &Option<crate::graph::Stage>| stage.as_ref().is_some_and(|s| word(&s.wgsl, asked));
        material.is_some_and(|material| material.stages().into_iter().any(said))
    };
    Mode {
        motion: steadied && distance,
        whole: distance && !says("discard"),
        clocked: steadied && says("clock"),
        marks: steadied && lit && !mirrored,
        ..Mode::default()
    }
}

/// A frame's camera, not moved aside, and its clock.
#[derive(Clone, Copy, Debug)]
struct Seen {
    clip: [f32; 16],
    clock: f32,
    lens: Option<[f32; 2]>,
    /// Its view model's clip.
    held: Option<[f32; 16]>,
}

impl Kept {
    /// Draws this frame's `view` aside of the last's ([`jitter`]) and works out `taa`'s
    /// numbers: where each pixel was the frame before, unless the camera cut ([`cut`]), which
    /// keeps nothing. The view says what the frame before was ([`Before`]): this one, where
    /// nothing is kept. Whether the frame last drawn was kept, and whether any is.
    pub(super) fn jitter(&mut self, view: &mut View3) -> (bool, bool) {
        let last = self.pending.take();
        if let Some(kept) = last {
            (self.before, self.read) = (Some(kept), 1 - self.read);
            self.frames = self.frames.saturating_add(1);
        }
        let found = self.before.and_then(|before| reprojection(&view.clip, &before.clip, view.eye));
        let found = found.filter(|matrix| !cut(matrix));
        if found.is_none() {
            self.frames = 0;
        }
        self.numbers = [0.0; 20];
        let lenses = self.before.map_or([None; 2], |before| [before.lens, view.lens]);
        self.settled = focused::settled(lenses, self.settled + 1).min(self.frames);
        if let Some(matrix) = found {
            let perspective = view.clip[3] != 0.0 || view.clip[7] != 0.0 || view.clip[11] != 0.0;
            self.numbers[..16].copy_from_slice(&matrix);
            self.numbers[16..18].copy_from_slice(&[f32::from(u8::from(perspective)), self.settled as f32]);
        }
        let [x, y] = jitter(self.frames);
        let aside = [2.0 * x / self.size.0.max(1) as f32, 2.0 * y / self.size.1.max(1) as f32];
        let now = Seen { clip: view.clip, clock: view.clock, lens: view.lens, held: view.held };
        let before = self.before.filter(|_| found.is_some()).unwrap_or(now);
        self.now = Some(now);
        let kept = self.frames > 0;
        view.before = Some(Before {
            clip: before.clip,
            aside,
            ago: now.clock - before.clock,
            kept,
            held: before.held,
            moves: 0,
        });
        moved(&mut view.clip, aside);
        if let Some(held) = view.held.as_mut() {
            moved(held, aside);
        }
        (last.is_some(), kept)
    }

    /// Where step `at` draws, `into` but for a distance pass, whose pipelines write each
    /// surface's motion beside how far ahead it is: into the step's own.
    pub(super) fn beside<'a, V: ?Sized>(&self, at: usize, into: Dest<'a, V>) -> Dest<'a, V> {
        let motion = self.motions.iter().find(|(step, _)| *step == at).map(|(_, motion)| *motion);
        match (into, motion) {
            (Dest::Target(target), Some(motion)) => Dest::Beside(target, motion),
            (into, _) => into,
        }
    }

    /// After step `at`, when it is `taa`: keeps what it wrote for the next frame.
    pub(super) fn keep<D: Device + ?Sized>(&mut self, device: &mut D, at: usize, things: Things<'_, D>) {
        if at != self.at {
            return;
        }
        let commands = [
            Command::Pipeline(self.pipeline),
            Command::Effect(self.group),
            Command::Draw { vertices: 3, first: 0, count: 1 },
        ];
        device.pass(KEEP, Dest::Target(self.history[1 - self.read]), None, None, &commands, things, None);
        self.pending = self.now.take();
    }

    /// `taa`'s bind group for step `at`: the one reading what this frame reads, or `group`,
    /// the step's own, for any other step.
    pub(super) fn group(&self, at: usize, group: u32) -> u32 {
        match self.second {
            Some(second) if at == self.at && self.read == 1 => second,
            _ => group,
        }
    }

    /// The target `taa` reads this frame: what it kept the frame before.
    #[cfg_attr(not(feature = "mirror"), allow(dead_code))]
    pub(super) fn kept(&self) -> u32 {
        self.history[self.read]
    }

    /// The frame is drawn again: what its first drawing kept does not count.
    pub(super) fn again(&mut self) {
        self.pending = None;
    }

    /// Keeps nothing of the frames before: the next frame starts again, as after a cut.
    pub(super) fn forget(&mut self) {
        (self.frames, self.before, self.pending) = (0, None, None);
    }

    /// Lets go of what it made on `device`.
    pub(super) fn free<D: Device + ?Sized>(self, device: &mut D) {
        device.free_group(self.group);
        self.second.into_iter().for_each(|group| device.free_group(group));
        device.free_buffer(self.buffer);
        let motions = self.motions.into_iter().map(|(_, motion)| motion);
        self.history.into_iter().chain(motions).for_each(|target| device.free_target(target));
    }
}

impl Runner {
    /// Makes `taa`'s kept picture, of the size its step writes, once the graph's targets
    /// are made: None for a graph with no `taa`, or whose `taa` reads no distance pass's
    /// target (none [`crate::Graph::steadied`] makes).
    pub(super) fn make_steady<D: Device + ?Sized>(&self, device: &mut D) -> Option<Kept> {
        let at = self
            .graph
            .steps
            .iter()
            .position(|step| matches!(&step.work, Work::Effect { name, .. } if name == TAA))?;
        let step = &self.graph.steps[at];
        let into = step.into.expect("a graph's `taa` writes a target of its own (checked)");
        // The distance pass whose target it reads, and whose motion it reads in its place: the
        // last before it into that slot, which two targets whose lives do not meet may share.
        let read = self.graph.steps[..at]
            .iter()
            .rposition(|other| other.work == Work::Distance && other.into == Some(step.read[1]))?;
        let size = self.made.sizes[into];
        let history = [(); 2].map(|()| device.target(Format::Rgba16Float, size.0, size.1, 1, false));
        // What each distance pass writes beside its target, its size (every distance
        // pipeline of a graph with `taa` writes it: `Mode::motion`).
        let motions: Vec<(usize, u32)> = (self.graph.steps.iter().enumerate())
            .filter(|(_, step)| step.work == Work::Distance)
            .filter_map(|(at, step)| {
                let (width, height) = self.made.sizes[step.into?];
                Some((at, device.target(Format::Rgba16Float, width, height, 1, false)))
            })
            .collect();
        let motion = motions.iter().find(|(at, _)| *at == read).map(|(_, motion)| *motion);
        let motion = motion.expect("a distance pass writes a target");
        let buffer = device.buffer(EFFECT_BYTES, BufferUse::Uniform);
        device.write(buffer, &effect_numbers(size, [0.0; 10], &View3::default(), &[0.0; 20]));
        // `taa_keep` reads what `taa` wrote, each surface's motion with how far ahead it is,
        // and the frame `taa` read, whose alpha says what see-through things covered.
        let (written, frame) = (self.made.slots[into], self.made.slots[step.read[0]]);
        let group = device.effect([written, motion, frame], buffer);
        let keep = PipelineKind::Effect(KEEP.to_owned(), Format::Rgba16Float, false);
        let pipeline =
            self.graph.pipelines.iter().position(|kind| *kind == keep).expect("compiled beside `taa`");
        let pipeline = self.pipelines[pipeline];
        Some(Kept {
            at,
            size,
            history,
            read: 0,
            motions,
            motion,
            second: None,
            group,
            buffer,
            pipeline,
            frames: 0,
            settled: 0,
            now: None,
            before: None,
            pending: None,
            numbers: [0.0; 20],
        })
    }

    /// `taa`'s numbers for step `at`: its reprojection and the two of `Pass.steady`
    /// (`effects/taa.wgsl`); zeros for any other step, and in a frame that drew no meshes.
    pub(super) fn steady_numbers(&self, at: usize) -> [f32; 20] {
        match self.made.steady.as_ref() {
            Some(kept) if kept.at == at && kept.now.is_some() => kept.numbers,
            _ => [0.0; 20],
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::graph::{Format, MaterialSpec, PipelineKind, Stage};

    /// A material reads the clock by the word, however it is spaced from its bracket: its
    /// distance pipeline places each corner again at the kept frame's clock.
    #[test]
    fn a_material_reads_the_clock_by_the_word() {
        let material = |wgsl: &str| MaterialSpec {
            vertex: Some(Stage { file: "sway.wgsl".to_owned(), wgsl: wgsl.to_owned() }),
            ..MaterialSpec::default()
        };
        let distance = PipelineKind::Distance(Format::Rgba8, true, 1);
        let clocked = |wgsl: &str| super::mode(true, &distance, &[material(wgsl)]).clocked;
        assert!(clocked("let t = clock();") && clocked("let t = clock ();") && clocked("clock\n()"));
        assert!(!clocked("let t = clocks();") && !clocked("let t = 1.0;"));
        assert!(!super::mode(false, &distance, &[material("clock()")]).clocked, "only with `taa`");
    }
}
