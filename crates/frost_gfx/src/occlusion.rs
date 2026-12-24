//! Ambient occlusion: the passes a graph gains for it ([`Graph::occluded`]), and the
//! numbers its effect is written with, worked out here so a test holds the WGSL to them.
//!
//! A game has only direct light and one light that is everywhere, so every unlit corner is
//! one flat colour. Ambient occlusion shades that one light, and the sky a metal mirrors,
//! by how open each pixel is: a `distance` pass draws how far ahead of the eye each mesh's
//! surface is, `ao` (`effects/ao.wgsl`) looks around each pixel of that for what rises over
//! its surface, `ao_blur` softens the answer, and the lit meshes read it at their own
//! pixel. A lamp's light and the sun's are never shaded by it, nor a glow, nor the layers.

use crate::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work};

/// The pixel of a `distance` pass's target where nothing is drawn: the four bytes, least
/// first, of 2 to the 30 metres ahead, which `ao` reads as nothing there.
pub(crate) const NOTHING_AHEAD: [u8; 4] = 1_073_741_824f32.to_le_bytes();

/// How many looks `ao` takes around a pixel.
pub const LOOKS: usize = 12;

/// Look `i` of `ao`, in a disc one across: the square root of (i + 0.5) / 12 from the
/// middle, so every look stands for as much of the disc, and the golden angle on from the
/// look before, so no two are in a line; to the nearest 1/1024 ([`on_grid`]).
pub fn look(i: usize) -> [f64; 2] {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    let (out, angle) = (((i as f64 + 0.5) / LOOKS as f64).sqrt(), i as f64 * golden);
    [on_grid(out * angle.cos()), on_grid(out * angle.sin())]
}

/// The turn `ao` gives its looks at the pixel `x`, `y`, as a cosine and a sine: one of
/// sixteen, by the pixel's place in a 4 by 4 square in the order of an ordered dither, so
/// that two pixels side by side are never turned alike; a tenth of a radian on, to the
/// nearest 1/1024 ([`on_grid`]).
pub fn turn(x: u32, y: u32) -> [f64; 2] {
    const ORDER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let angle = f64::from(ORDER[((x & 3) + (y & 3) * 4) as usize]) / 16.0 * std::f64::consts::TAU + 0.1;
    [on_grid(angle.cos()), on_grid(angle.sin())]
}

/// `value` to the nearest 1/1024. A look turned by a turn is then exact in `f32`: each
/// product has at most 22 bits and their sum fits in 24, so a backend that fuses a multiply
/// and an add finds the same pixel as one that does not.
pub fn on_grid(value: f64) -> f64 {
    (value * 1024.0).round() / 1024.0
}

impl Graph {
    /// This graph with ambient occlusion (`[render] ao`) within `radius` metres, darkened
    /// `strength` times (0 to 1): before its first pass that draws meshes, `ao_seen` draws
    /// the meshes' distance ahead into `ao_distance` (tested against `ao_depth`, or the meshes'
    /// own: `Self::shared_depth`), both the frame's size; `ao_occlude` works out how open every other pixel of it is each way
    /// into `ao_rough` and `ao_soften` softens that into `ao`, both half the frame each way
    /// (a quarter of the pixels, and of the cost, which was most of a large frame's);
    /// every pass that draws meshes then reads `ao` and `ao_distance`, and brings the one
    /// back to its own pixels by the other (`open`, `shaders/occlusion.wgsl`). A graph that
    /// draws no meshes is as it was. A `Pass` part named `ao_occlude` sets the radius and
    /// the strength each frame.
    pub fn occluded(mut self, radius: f32, strength: f32) -> Self {
        let Some(first) = self.passes.iter().position(|pass| pass.work == Work::Meshes) else {
            return self;
        };
        for pass in self.passes.iter_mut().filter(|pass| pass.work == Work::Meshes) {
            pass.read = vec!["ao".to_owned(), "ao_distance".to_owned()];
        }
        for (name, format, size) in [
            ("ao_distance", Format::Rgba8, Size::Frame),
            ("ao_depth", Format::Depth, Size::Frame),
            ("ao_rough", Format::Rgba8, Size::Divided(2)),
            ("ao", Format::Rgba8, Size::Divided(2)),
        ] {
            self.targets.push(TargetSpec { name: name.to_owned(), format, size });
        }
        let pass = |name: &str, work: Work, read: &[&str], into: &str| PassSpec {
            name: name.to_owned(),
            work,
            into: into.to_owned(),
            read: read.iter().map(|target| (*target).to_owned()).collect(),
            depth: None,
        };
        let effect = |name: &str| Work::Effect { name: name.to_owned(), threshold: radius, strength };
        let seen = PassSpec {
            depth: Some("ao_depth".to_owned()),
            ..pass("ao_seen", Work::Distance, &[], "ao_distance")
        };
        let added = [
            seen,
            pass("ao_occlude", effect("ao"), &["ao_distance"], "ao_rough"),
            pass("ao_soften", effect("ao_blur"), &["ao_rough", "ao_distance"], "ao"),
        ];
        self.passes.splice(first..first, added);
        self
    }

    /// This graph with the distance pass before its first that draws meshes, whoever put it
    /// there, drawing into their depth in place of one of its own; None where it cannot.
    /// [`Graph::compile`] asks, when all else has added its passes. The meshes then test what it
    /// left and do not clear it, so what it hides is not lit, as behind a depth prepass, and
    /// drawing them twice costs little more than once. It can where they have one sample and
    /// both depths one size, nothing else uses its own, and nothing before them uses theirs.
    pub(crate) fn shared_depth(&self) -> Option<Self> {
        let first = self.passes.iter().position(|pass| pass.work == Work::Meshes)?;
        let seen = self.passes[..first].iter().rposition(|pass| pass.work == Work::Distance)?;
        let (own, theirs) = (self.passes[seen].depth.as_ref()?, self.passes[first].depth.as_ref()?);
        let size = |name: &String| self.targets.iter().find(|target| target.name == *name).map(|t| t.size);
        let used = |pass: &PassSpec, name: &String| {
            pass.into == *name || pass.depth.as_ref() == Some(name) || pass.read.contains(name)
        };
        let others = |name: &String, until: usize| {
            self.passes[..until].iter().enumerate().any(|(at, pass)| at != seen && used(pass, name))
        };
        if self.raster.samples != 1
            || own == theirs
            || size(own) != size(theirs)
            || others(own, self.passes.len())
            || others(theirs, first)
        {
            return None;
        }
        let mut graph = self.clone();
        graph.targets.retain(|target| target.name != *own);
        graph.passes[seen].depth = Some(theirs.clone());
        Some(graph)
    }
}

impl crate::graph::Compiled {
    /// Whether a `distance` pass fills a depth that the next pass to test it does not clear
    /// ([`Graph::shared_depth`]): its pipelines then draw a little farther (`Mode::fills`).
    pub(crate) fn fills(&self) -> bool {
        let depths = |at: usize| self.steps[at..].iter().filter_map(|step| step.depth);
        self.steps.iter().enumerate().any(|(at, step)| {
            step.work == Work::Distance
                && step.depth.is_some_and(|(slot, _)| {
                    depths(at + 1).find(|(later, _)| *later == slot).is_some_and(|(_, clears)| !clears)
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Lit, PipelineKind};
    #[cfg(feature = "mirror")]
    const SHADED: Lit = Lit { occlusion: true, mirror: false, mirrored: false, ssr: false };
    #[cfg(not(feature = "mirror"))]
    const SHADED: Lit = true;

    /// The numbers of a WGSL `array<vec2<f32>, N>` named `name` in `text`.
    fn table(text: &str, name: &str) -> Vec<[f64; 2]> {
        let from = text.find(&format!("const {name} = array")).expect("the table is in the effect");
        let body = &text[from..from + text[from..].find(");").unwrap()];
        body.split("vec2<f32>(")
            .skip(1)
            .map(|pair| {
                let pair = &pair[..pair.find(')').unwrap()];
                let mut numbers = pair.split(',').map(|number| number.trim().parse::<f64>().unwrap());
                [numbers.next().unwrap(), numbers.next().unwrap()]
            })
            .collect()
    }

    #[test]
    fn the_effect_s_looks_and_turns_are_the_ones_worked_out_here() {
        let wgsl = include_str!("effects/ao.wgsl");
        let looks = table(wgsl, "AO_KERNEL");
        assert_eq!(looks.len(), LOOKS);
        for (i, written) in looks.iter().enumerate() {
            let [x, y] = look(i);
            assert!((written[0] - x).abs() < 1e-6 && (written[1] - y).abs() < 1e-6, "look {i}: {written:?}");
        }
        let turns = table(wgsl, "AO_TURNS");
        assert_eq!(turns.len(), 16);
        for (at, written) in turns.iter().enumerate() {
            let [c, s] = turn(at as u32 % 4, at as u32 / 4);
            assert!((written[0] - c).abs() < 1e-6 && (written[1] - s).abs() < 1e-6, "turn {at}: {written:?}");
        }
    }

    #[test]
    fn the_looks_fill_a_disc_evenly_and_the_turns_differ_between_neighbours() {
        let looks: Vec<[f64; 2]> = (0..LOOKS).map(look).collect();
        // Inside the disc, further out each time, and their middle is the disc's.
        let out: Vec<f64> = looks.iter().map(|[x, y]| x.hypot(*y)).collect();
        assert!(out.iter().all(|out| *out < 1.0) && out.windows(2).all(|pair| pair[0] < pair[1]));
        let middle = looks.iter().fold([0.0, 0.0], |sum, look| [sum[0] + look[0], sum[1] + look[1]]);
        assert!(middle[0].abs() / 12.0 < 0.05 && middle[1].abs() / 12.0 < 0.05, "{middle:?}");
        // Every quarter of the disc has its share of them: 3 of 12, give or take one.
        for quarter in 0..4 {
            let inside = looks
                .iter()
                .filter(|[x, y]| (*x >= 0.0) == (quarter & 1 == 0) && (*y >= 0.0) == (quarter & 2 == 0))
                .count();
            assert!((2..=4).contains(&inside), "quarter {quarter} has {inside} looks");
        }
        // Sixteen turns, each one long, no two alike, and never the same beside or below.
        let turns: Vec<[f64; 2]> = (0..16).map(|at| turn(at % 4, at / 4)).collect();
        for (at, [c, s]) in turns.iter().enumerate() {
            assert!((c * c + s * s - 1.0).abs() < 2e-3);
            assert!(turns[..at].iter().all(|other| (other[0] - c).abs() + (other[1] - s).abs() > 0.1));
        }
        assert_eq!(turn(5, 2), turn(1, 6), "the square of turns repeats every four pixels");
        // Every look turned by every turn is exact in f32, so fused or not it is the same.
        for [c, s] in &turns {
            for [x, y] in &looks {
                let (c32, s32, x32, y32) = (*c as f32, *s as f32, *x as f32, *y as f32);
                assert_eq!(f64::from(x32 * c32 - y32 * s32), x * c - y * s);
                assert_eq!(f64::from(x32 * s32 + y32 * c32), x * s + y * c);
            }
        }
    }

    #[test]
    fn nothing_ahead_is_a_number_every_backend_clears_a_target_to() {
        assert_eq!(NOTHING_AHEAD, [0, 0, 128, 78]);
        assert_eq!(f32::from_le_bytes(NOTHING_AHEAD), 1_073_741_824.0);
    }

    #[test]
    fn a_graph_gains_three_passes_before_its_meshes_which_read_the_occlusion() {
        let graph = Graph::implicit_sky().occluded(0.5, 1.0);
        let names: Vec<&str> = graph.passes.iter().map(|pass| pass.name.as_str()).collect();
        assert_eq!(names, ["sky", "ao_seen", "ao_occlude", "ao_soften", "meshes", "layers"]);
        assert_eq!(graph.passes[4].read, ["ao", "ao_distance"]);
        let compiled = graph.compile().unwrap();
        assert!(compiled.culled.is_empty());
        let kinds = &compiled.pipelines;
        assert!(kinds.contains(&PipelineKind::Distance(Format::Rgba8, true, 0)));
        assert!(kinds.contains(&PipelineKind::Distance(Format::Rgba8, true, crate::stage::GROUND)));
        assert!(kinds.contains(&PipelineKind::Meshes(Format::Rgba8, true, 0, SHADED)));
        assert!(!kinds.contains(&PipelineKind::Meshes(Format::Rgba8, true, 0, Lit::default())));
        // With a bloom too, the meshes still read it, into the bloom's scene.
        let both = Graph::implicit_3d().bloomed(0.8, 1.0, false).occluded(0.5, 1.0).compile().unwrap();
        let meshes = both.steps.iter().find(|step| step.name == "meshes").unwrap();
        assert_eq!(meshes.names, ("scene".to_owned(), vec!["ao".to_owned(), "ao_distance".to_owned()]));
        // Only occlusion is read by meshes: one asked to read anything else is refused.
        let mut other = Graph::implicit_sky().occluded(0.5, 1.0);
        other.passes.retain(|pass| pass.name != "ao_soften");
        other.passes[3].read = vec!["ao_rough".to_owned()];
        assert!(other.compile().is_err(), "a meshes pass reads nothing but the softened occlusion");
    }

    /// What the distance hides is not lit: it clears and fills the meshes' own depth, which
    /// they test and do not clear, and no other is made. Where they have four samples, or a
    /// pass before drew into it, or it is of another size, it has a depth of its own.
    #[test]
    fn the_distance_fills_the_meshes_own_depth_where_it_can() {
        let shares = |graph: &Graph| {
            let compiled = graph.compile().unwrap();
            let of =
                |work| compiled.steps.iter().rev().find(|step| step.work == work).unwrap().depth.unwrap();
            let ((seen, clears), (meshes, again)) = (of(Work::Distance), of(Work::Meshes));
            assert!(clears && again == (seen != meshes));
            assert_eq!(compiled.fills(), !again);
            !again
        };
        // Ambient occlusion's, `taa`'s after it or alone, an outline's and an effect's.
        let plain = Graph::implicit_sky().occluded(0.5, 1.0);
        for graph in [
            plain.clone(),
            plain.clone().steadied(1.0),
            Graph::implicit_3d().steadied(1.0),
            Graph::implicit_3d().outlined(),
            Graph::implicit_sky().bloomed(0.8, 1.0, false).occluded(0.5, 1.0).outlined(),
        ] {
            assert!(shares(&graph));
        }
        let mut sampled = plain.clone();
        sampled.raster.samples = 4;
        assert!(!shares(&sampled));
        // A distance pass before it, into the meshes' depth.
        let mut before = plain.clone();
        before.targets.push(TargetSpec { name: "far".to_owned(), format: Format::Rgba8, size: Size::Frame });
        let seen = before.passes.iter().position(|pass| pass.work == Work::Distance).unwrap();
        let own = PassSpec {
            name: "own".to_owned(),
            into: "far".to_owned(),
            depth: Some("depth".to_owned()),
            ..before.passes[seen].clone()
        };
        before.passes.insert(seen, own);
        assert_eq!(before.shared_depth(), None);
        // Meshes at half the frame's size, whose distance is the whole frame's.
        let mut half = plain;
        half.targets.iter_mut().find(|target| target.name == "depth").unwrap().size = Size::Divided(2);
        assert_eq!(half.shared_depth(), None);
    }

    #[test]
    fn a_graph_with_no_meshes_and_one_never_asked_are_as_they_were() {
        assert_eq!(Graph::implicit().occluded(0.5, 1.0), Graph::implicit());
        let plain = Graph::implicit_3d().compile().unwrap();
        assert!(plain.pipelines.contains(&PipelineKind::Meshes(Format::Rgba8, true, 0, Lit::default())));
        assert!(!plain.pipelines.iter().any(|kind| matches!(kind, PipelineKind::Distance(..))));
    }
}
