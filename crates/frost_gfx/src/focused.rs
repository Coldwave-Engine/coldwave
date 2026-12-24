//! The camera's lens ([`View3::lens`], `Camera.focus` and `Camera.blur`): what is as far ahead
//! as the focus is sharp, and what is nearer or farther is spread into discs.
//!
//! A thin lens spreads a point `ahead` metres away over a disc `blur * |1 - focus / ahead|` wide
//! ([`SPREAD`]): `blur`, a share of the picture's height, for what is very far, whatever the size
//! of the picture. Seven passes make it, from the meshes' target and how far ahead each surface
//! is (`effects/lens_*.wgsl`): the picture at half and a quarter of its size with each pixel's
//! spread, how far what is before the focus reaches (three small ones), the discs, and the two
//! pictures put together.
//!
//! They run before `taa`, not after it. `taa` draws the meshes a part of a pixel aside each
//! frame, and their distances with them: what a pixel shows and how far it is then belong to one
//! another, a hair thinner than a pixel is in focus in the frames that hit it and the blurred
//! picture is there in the others, and `taa` makes the edge of the two as it makes every edge.
//! After it the picture stands still while its distances do not, and hair would tremble.
//!
//! See-through things and specks are as blurred as what is behind them, whose distance they
//! have. Only a game that asks has the passes ([`Graph::lensed`]); in a frame with no lens they
//! change nothing.

use crate::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work, FRAME};
use crate::shipped::shipped;
use crate::stage::three;
use crate::view3::View3;

/// The passes, by the effects they run, and the targets they write.
const HALF: (&str, &str) = ("lens_half", "lens_halved");
const NEAR: (&str, &str) = ("lens_near", "lens_nearest_16");
/// The same again, from its own target: in one step each of so few pixels reads 256, which the
/// few parts of a card that draw a small target do slowly (1.2 ms; 0.05 in two, on an M4 Max).
const NEARER: (&str, &str) = ("lens_nearer", "lens_nearest_32");
const WIDE: (&str, &str) = ("lens_wide", "lens_widest");
const QUARTER: (&str, &str) = ("lens_quarter", "lens_quartered");
const BLUR: (&str, &str) = ("lens_blur", "lens_blurred");
const SHARP: (&str, &str) = ("lens_sharp", "lens_whole");
/// The target what the meshes draw into the frame goes to, for the lens to read.
const SCENE: &str = "lens_scene";

/// The lens's effects, which no graph of a game's own names: name, how many targets it reads,
/// and its text.
pub(crate) const EFFECTS: [(&str, usize, &str); 6] = [
    (HALF.0, 2, three(shipped!(include_str!("effects/lens_half.wgsl")))),
    (QUARTER.0, 1, three(shipped!(include_str!("effects/lens_quarter.wgsl")))),
    (NEAR.0, 1, three(shipped!(include_str!("effects/lens_near.wgsl")))),
    (WIDE.0, 1, three(shipped!(include_str!("effects/lens_wide.wgsl")))),
    (BLUR.0, 3, three(shipped!(include_str!("effects/lens_blur.wgsl")))),
    (SHARP.0, 3, three(shipped!(include_str!("effects/lens_sharp.wgsl")))),
];

/// How far a surface spreads, with its disc's radius held to a 33rd of the picture's height and
/// 64 pixels, as far as `lens_wide` looks; and colour to and from linear light, for a target of
/// encoded colour. In the modules of [`EFFECTS`].
pub(crate) const SPREAD: &str = shipped!(
    "// How far, in pixels of a picture `tall`, a surface `ahead` spreads: under 0 before the focus.
fn lens_spread(ahead: f32, tall: f32) -> f32 {
    let lens = numbers()[0];
    let most = min(0.03 * tall, 64.0);
    return clamp(0.5 * lens.y * tall * (1.0 - lens.x / max(ahead, 0.0001)), -most, most);
}
// Four pixels as one, each with how far it spreads in alpha. Those the lens spreads count, by
// how far: a pixel at the edge of what is in focus holds what is behind it alone, so none of
// the thing is spread round it. One before the focus is spread over the rest, so it goes first.
fn lens_mixed(under: array<vec4<f32>, 4>) -> vec4<f32> {
    var each = under;
    var far = vec4<f32>(0.0);
    var near = vec4<f32>(0.0);
    var all = vec2<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let counts = vec2<f32>(max(each[i].a, 0.0) + 0.0001, max(-each[i].a, 0.0));
        far += each[i] * counts.x;
        near += each[i] * counts.y;
        all += counts;
    }
    if min(min(each[0].a, each[1].a), min(each[2].a, each[3].a)) < -0.5 { return near / all.y; }
    return far / all.x;
}
fn lens_linear(colour: vec3<f32>, encoded: bool) -> vec3<f32> {
    if !encoded { return colour; }
    return select(pow((colour + 0.055) / 1.055, vec3<f32>(2.4)), colour / 12.92, colour <= vec3<f32>(0.04045));
}
fn lens_coded(light: vec3<f32>, encoded: bool) -> vec3<f32> {
    if !encoded { return light; }
    return select(1.055 * pow(light, vec3<f32>(1.0 / 2.4)) - 0.055, light * 12.92, light <= vec3<f32>(0.0031308));
}
"
);

/// The text of the lens's effect `name`, if it is one.
pub(crate) fn text(name: &str) -> Option<&'static str> {
    EFFECTS.iter().find(|(known, ..)| *known == name).map(|(_, _, text)| *text)
}

/// How many of `kept` frames `taa` averages count once the lens went from the first of these
/// to the second. What it blurs has no edges left that would tell the old picture there from
/// the new one: a line it held in focus would stay for a second. So a lens that jumps to
/// another focus keeps nothing, and one that is pulled there keeps the fewer the faster.
pub(crate) fn settled([before, now]: [Option<[f32; 2]>; 2], kept: u32) -> u32 {
    let change = match (before, now) {
        (Some(before), Some(now)) => (0..2).map(|k| (now[k] / before[k]).ln().abs()).sum::<f32>(),
        (None, None) => 0.0,
        _ => f32::INFINITY,
    };
    kept.min((0.2 / change) as u32)
}

/// The numbers of the lens's pass that runs effect `name` this frame, over what is `own` to it:
/// the focus and the blur where the others have theirs (`numbers()`).
pub(crate) fn numbers(name: &str, view: &View3, own: [f32; 10]) -> [f32; 10] {
    let mut numbers = own;
    if text(name).is_some() {
        [numbers[2], numbers[3]] = view.lens.unwrap_or_default();
    }
    numbers
}

impl Graph {
    /// This graph with the camera's lens ([`View3::lens`]): its passes run on what the first
    /// pass that draws meshes writes, before what reads it next (`taa`, else the bloom or a
    /// curve) or draws layers over it, and that and all after read and draw into what they give
    /// in its place. How far ahead each surface is comes from the graph's `distance` pass, or
    /// one of the lens's own. A graph that draws no meshes is as it was, and so is one with the
    /// lens already.
    pub fn lensed(mut self) -> Self {
        let draws = |pass: &PassSpec| pass.work == Work::Meshes;
        if self.passes.iter().any(|pass| pass.name == SHARP.0) {
            return self;
        }
        let Some(first) = self.passes.iter().position(draws) else { return self };
        let ahead = self.ahead(first, "lens");
        let first = self.passes.iter().position(draws).expect("found above");
        let drawn = self.passes[first].into.clone();
        let declared = self.targets.iter().find(|target| target.name == drawn);
        let (format, size) = declared.map_or((Format::Rgba8, Size::Frame), |t| (t.format, t.size));
        let after = self.after_meshes(first);
        // What the meshes write, which the lens reads, and what the rest reads after it.
        let (scene, shown) = if drawn == FRAME {
            for pass in self.passes[..after].iter_mut().filter(|pass| pass.into == FRAME) {
                pass.into = SCENE.to_owned();
            }
            self.targets.push(TargetSpec { name: SCENE.to_owned(), format, size });
            (SCENE.to_owned(), FRAME.to_owned())
        } else {
            for pass in &mut self.passes[after..] {
                let read = pass.read.iter_mut().filter(|read| **read == drawn);
                read.for_each(|read| *read = SHARP.1.to_owned());
                if pass.into == drawn {
                    pass.into = SHARP.1.to_owned();
                }
            }
            self.targets.push(TargetSpec { name: SHARP.1.to_owned(), format, size });
            (drawn, SHARP.1.to_owned())
        };
        let part = |by: u32| match size {
            Size::Frame => Size::Divided(by),
            Size::Divided(of) => Size::Divided(of * by),
            Size::Pixels(pixels) => Size::Pixels(pixels.div_ceil(by)),
        };
        let encoded = f32::from(u8::from(format == Format::Rgba8));
        let passes = [
            (HALF.0, HALF.1, vec![scene.clone(), ahead.clone()], Some(part(2))),
            (QUARTER.0, QUARTER.1, vec![HALF.1.to_owned()], Some(part(4))),
            (NEAR.0, NEAR.1, vec![QUARTER.1.to_owned()], Some(part(16))),
            (NEARER.0, NEARER.1, vec![NEAR.1.to_owned()], Some(part(32))),
            (WIDE.0, WIDE.1, vec![NEARER.1.to_owned()], Some(part(32))),
            (BLUR.0, BLUR.1, vec![HALF.1.to_owned(), WIDE.1.to_owned(), QUARTER.1.to_owned()], Some(part(2))),
            (SHARP.0, shown.as_str(), vec![scene, ahead, BLUR.1.to_owned()], None),
        ];
        for (at, (name, into, read, size)) in passes.into_iter().enumerate() {
            if let Some(size) = size {
                self.targets.push(TargetSpec { name: into.to_owned(), format: Format::Rgba16Float, size });
            }
            let effect = if name == NEARER.0 { NEAR.0 } else { name };
            let work = Work::Effect { name: effect.to_owned(), threshold: encoded, strength: 0.0 };
            let pass = PassSpec { name: name.to_owned(), work, into: into.to_owned(), read, depth: None };
            self.passes.insert(after + at, pass);
        }
        self
    }

    /// The first pass after the meshes pass `first` draws that reads their target or draws layers
    /// into it: what is done to the meshes' picture is done before it.
    pub(crate) fn after_meshes(&self, first: usize) -> usize {
        let drawn = &self.passes[first].into;
        let next = |pass: &PassSpec| {
            pass.read.contains(drawn) || (pass.into == *drawn && matches!(pass.work, Work::Layers { .. }))
        };
        self.passes[first + 1..].iter().position(next).map_or(self.passes.len(), |at| first + 1 + at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(graph: &Graph) -> Vec<&str> {
        graph.passes.iter().map(|pass| pass.name.as_str()).collect()
    }

    #[test]
    fn the_lens_runs_on_the_meshes_picture_before_taa_and_what_follows_reads_it() {
        let taa = Graph::implicit_3d().steadied(1.0);
        let lens = taa.clone().lensed();
        let at = names(&lens).iter().position(|name| *name == SHARP.0).unwrap();
        assert_eq!(
            names(&lens)[at - 6..=at + 1],
            [HALF.0, QUARTER.0, NEAR.0, NEARER.0, WIDE.0, BLUR.0, SHARP.0, "taa"]
        );
        assert_eq!(lens.passes.len(), taa.passes.len() + 7, "`taa`'s distances, and none of its own");
        assert_eq!(lens.passes[at].read, ["taa_scene", "taa_distance", BLUR.1]);
        assert_eq!(lens.passes[at + 1].read, [SHARP.1, "taa_distance"]);
        lens.compile().unwrap();
        assert_eq!(lens.clone().lensed(), lens, "asked again, it is as it was");
        assert_eq!(Graph::implicit().lensed(), Graph::implicit(), "a graph of quads alone");
    }

    #[test]
    fn a_picture_drawn_into_the_frame_goes_by_a_target_and_layers_are_drawn_after_the_lens() {
        let lens = Graph::implicit_sky().lensed();
        let at = |name: &str| names(&lens).iter().position(|known| *known == name).unwrap();
        assert!(at("lens_seen") < at("meshes"), "its own distances");
        assert_eq!(lens.passes[at("meshes")].into, SCENE);
        assert_eq!(lens.passes[at("sky")].into, SCENE);
        assert_eq!(lens.passes[at(SHARP.0)].into, FRAME);
        let layers = |pass: &PassSpec| matches!(pass.work, Work::Layers { .. });
        let over = lens.passes.iter().position(layers).unwrap();
        assert!(over > at(SHARP.0) && lens.passes[over].into == FRAME);
        lens.compile().unwrap();
    }

    #[cfg(feature = "wgpu")]
    #[test]
    fn each_module_of_the_lens_validates_without_a_device() {
        for (name, ..) in EFFECTS {
            let wgsl = crate::stage::effect_module(&[], name, true, false).unwrap();
            let shader = naga::front::wgsl::parse_str(&wgsl)
                .unwrap_or_else(|error| panic!("{name}: {}", error.emit_to_string(&wgsl)));
            let flags = naga::valid::ValidationFlags::all();
            naga::valid::Validator::new(flags, naga::valid::Capabilities::default())
                .validate(&shader)
                .unwrap_or_else(|error| panic!("{name}: {}", error.emit_to_string(&wgsl)));
        }
    }

    #[test]
    fn a_lens_that_jumps_keeps_no_frame_and_one_that_is_pulled_a_few() {
        let near = Some([7.0, 0.01]);
        assert_eq!(settled([near, near], 40), 40);
        assert_eq!(settled([None, None], 40), 40, "no lens");
        assert_eq!(settled([near, Some([60.0, 0.01])], 40), 0);
        assert_eq!(settled([near, None], 40), 0);
        // A subject that walks, and a pull across a street in a second.
        assert_eq!(settled([near, Some([7.01, 0.01])], 40), 40);
        assert_eq!(settled([near, Some([7.28, 0.01])], 40), 5);
    }

    #[test]
    fn a_lens_gives_its_passes_its_numbers_and_no_other() {
        let own = std::array::from_fn(|at| at as f32);
        let view = View3 { lens: Some([7.0, 0.01]), ..View3::default() };
        assert_eq!(numbers(BLUR.0, &view, own)[..5], [0.0, 1.0, 7.0, 0.01, 4.0]);
        assert_eq!(numbers(BLUR.0, &View3::default(), own)[2..4], [0.0, 0.0]);
        assert_eq!(numbers("blur", &view, own), own);
    }
}
