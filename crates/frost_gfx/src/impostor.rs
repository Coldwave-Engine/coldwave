//! Models drawn from their far pictures (`frost_assets::far`) as a mesh
//! ([`MeshDraw::impostors`](crate::MeshDraw)): corners that are not points of a model but
//! places of it, which `shaders/impostor.wgsl` makes, in each pass, the square one is drawn
//! as, with the frames of its model's pictures round the way it is seen, or the card its
//! shadow is cast from. A mesh may be one place, for a thing, or the thousands of a block of
//! a scatter: then each place is drawn only where it is small enough in the picture, which
//! costs the processor nothing, and a land's far places are a few draws however many.
//!
//! What a corner says is written at the top of the shader; [`square`] and [`card`] write
//! it, and [`Asked`] what a draw says.
//!
//! They are drawn by twins of the passes' pipelines (`Twins`) whose modules alone have the
//! shader, made as a game with far pictures loads (`run/warm.rs`): a game with none has the
//! pipelines, and the compiled code, it had before there were any.

use crate::raster::Mode;
use crate::stage::{GROUND, GROUND_PLAIN, IMPOSTOR};
use crate::MeshData;

mod reads;
pub use reads::lost;

/// What is added to the size of a screen door ([`MeshDraw::dither`](crate::MeshDraw)) for one
/// whose pixels are strewn and not in rows (`shaders/screen.wgsl`): what a model and its far
/// pictures change through, where rows would show as dots among leaves.
pub const GRAIN: f32 = 2.0;

/// The names a lit module's corners are asked by, by both backends, and the sky's light by the
/// light, given in a module that draws far places to the shader's own: the model's has, the
/// shader's has, and what the model's is left with.
const NAMES: [(&str, &str, &str); 3] = [
    ("fn mesh_vertex(", "fn impostor_vertex(", "fn model_vertex("),
    ("fn shadow_vertex(", "fn impostor_shadow_vertex(", "fn model_shadow_vertex("),
    ("fn sky_ambient(", "fn impostor_sky(", "fn model_sky("),
];

/// The lit meshes' fragment, whose lines these are looked for after.
const FRAGMENT: &str = "fn mesh_fragment(";

/// What of that fragment, and of the light it takes after it, is another in a module that
/// draws far places, line by line, as written and as carried.
const PIXEL: [(&str, &str); 9] = [
    // Its normal, from the frames read with its colour ([`PICTURE`]); its normal picture's
    // alpha is its model's second uvs' v (their u is 0).
    (
        "let normal_texel = textureSample(normal_picture, normal_sampler, uv).xyz;",
        "let normal_texel = far_normal;\nuv2 = vec2<f32>(0.0, far_second);",
    ),
    (
        "let sun_reaches = sunlit(corner.world + normalize(corner.normal) * view.shadowed.y, corner.world, normalize(corner.normal));",
        "let shadowed_at = impostor_shadowed(corner);\nlet sun_reaches = sunlit(shadowed_at + normalize(corner.normal) * view.shadowed.y, shadowed_at, normalize(corner.normal));",
    ),
    // Its place's own up, whichever face of the square is seen: its normals are along it.
    (
        "let flat_normal = select(1.0, -1.0, paint.look.y > 0.5 && front != (corner.origin.w > 0.0)) * normalize(corner.normal);",
        "let flat_normal = normalize(corner.normal);",
    ),
    (
        "let bent = vec3<f32>(bent_texel.xy * paint.surface.z, bent_texel.z);",
        "let bent = vec3<f32>(normal_texel.x, -normal_texel.z, normal_texel.y);",
    ),
    // What its material is told of it: its colour with its pictures in it, and the alpha its
    // model's corners have, not how much of the pixel it covers; its own normal in place of
    // the square's; and where its model's surface is.
    (
        "let painted = vec4<f32>(linear(color.rgb) * linear(picture.rgb), alpha);",
        "let painted = vec4<f32>(linear(color.rgb) * linear(picture.rgb), color.a * corner.origin.w);",
    ),
    ("corner_color = color;", "corner_color = vec4<f32>(encoded(painted.rgb), painted.a);"),
    ("face_normal = flat_normal;", "face_normal = impostor_normal(n, bent);"),
    (
        "let made = fragment(corner.world, n, corner.uv, painted, numbers());",
        "let made = fragment(impostor_surface(corner), impostor_normal(n, bent), corner.uv, painted, numbers());\nfar_faced = distance(lit_normal, n) < 0.01;\nsun_part = impostor_sun(corner, bent);",
    ),
    ("var sun = view.sun_color.rgb;", "var sun = view.sun_color.rgb;\nsun *= sun_part;"),
];

/// How every pass reads what a model is painted with, and how it reads a far place's: of its
/// frames round the way it is seen.
const PICTURE: (&str, &str) = (
    "let picture = textureSample(base_picture, paint_sampler, uv);",
    "let picture = impostor_picture(corner);",
);

/// A far place's corner has the way it is seen where a model's has where it was: it moved as
/// the eye did.
const MOTION: (&str, &str) = (
    "motion_of(corner.world, corner.then, corner.tangent.w > 0.5)",
    "motion_of(corner.world, corner.world, false)",
);

/// The part's own picture as a material reads it, and what it reads on a far place: a picture
/// that is white there. The place's colour has its model's pictures in it already, so what a
/// material multiplies by it (`corner_color`, `color`) comes out as it does on the model.
const WHITE: [(&str, &str); 2] = [("base_picture", "surface_picture"), ("paint_sampler", "surface_sampler")];

/// A material's function `own`, as it stands in a module, in one that draws far places.
pub(crate) fn whitened(own: &str) -> String {
    let white = |name: &str| WHITE.iter().find(|(read, _)| *read == name).map(|(_, white)| *white);
    crate::own::renamed(own, |name| white(name).map(str::to_owned))
}

/// The engine's part `wgsl` of the lit meshes' module, as written or as carried, made one that
/// draws far places.
pub(crate) fn module(wgsl: String) -> String {
    let (before, after) = wgsl.split_at(wgsl.find(FRAGMENT).expect("main.wgsl has the lit fragment"));
    let hooked = |text: &str, hooks: &[(&str, &str)]| {
        hooks.iter().fold(text.to_owned(), |text, (line, hooked)| text.replacen(line, hooked, 1))
    };
    let model = before.to_owned() + &hooked(after, &PIXEL);
    let model = hooked(&model, &NAMES.map(|(name, _, model)| (name, model)));
    [PICTURE, MOTION].iter().fold(model, |wgsl, (line, hooked)| wgsl.replace(line, hooked))
        + &hooked(IMPOSTOR, &NAMES.map(|(name, own, _)| (own, name)))
}

/// The pipelines far places are drawn by.
#[derive(Debug, Default)]
pub(crate) struct Twins {
    /// Each pass's twin of its pipeline of a material, by the plain one's number.
    lit: Vec<(u32, u32)>,
    /// The one their cards are cast by, whatever their material: none moves them.
    pub(crate) cards: Option<u32>,
    tried: bool,
}

impl Twins {
    /// Makes them, once they are `wanted`, of each pass's own pipeline of each material
    /// among `made`. One the device refuses draws nothing.
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        wanted: bool,
        made: &[(u32, crate::graph::PipelineKind, Mode)],
        (materials, effects): (&[crate::graph::MaterialSpec], &[crate::graph::EffectSpec]),
    ) {
        if !wanted || std::mem::replace(&mut self.tried, true) {
            return;
        }
        for (plain, kind, mode) in made {
            if let Some(mode) = twin(kind, *mode) {
                self.lit.extend(device.pipeline(kind, materials, effects, mode).ok().map(|id| (*plain, id)));
            }
        }
        let cards = Mode { impostors: true, ..Mode::default() };
        self.cards = device.shadow_pipeline(materials, 0, cards).ok();
    }

    /// The twin of the pass's pipeline `plain`, where it has one.
    pub(crate) fn of(&self, plain: u32) -> Option<u32> {
        self.lit.iter().find(|(known, _)| *known == plain).map(|(_, twin)| *twin)
    }

    /// How many were made: it grows, so their own twins (`physical.rs`, `many.rs`) are made.
    pub(crate) fn count(&self) -> usize {
        self.lit.len()
    }
}

/// The mode of the twin of a pass's pipeline of `kind` in `mode`: both faces of a square,
/// cut out as its pictures are, through its places' own doors. None for one that is itself a
/// variant, and for a ground's.
pub(crate) fn twin(kind: &crate::graph::PipelineKind, mode: Mode) -> Option<Mode> {
    use crate::graph::PipelineKind::{Distance, Meshes};
    let (Meshes(_, _, material, _) | Distance(_, _, material)) = kind else { return None };
    let own = mode.faces == 0 && !mode.mask && !mode.coverage;
    let coverage = mode.samples > 1;
    (own && ![GROUND, GROUND_PLAIN].contains(material)).then_some(Mode {
        impostors: true,
        dither: true,
        mask: !coverage,
        coverage,
        ..mode
    })
}

/// What a model's places are drawn from: its box, how far its pictures' frames reach from the
/// middle of that, and how many frames a side its pictures have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kind {
    /// The least corner of the model's box.
    pub low: [f32; 3],
    /// Its most.
    pub high: [f32; 3],
    /// From the middle to the edge of a frame.
    pub reach: f32,
    /// Frames a side: 2 to 16.
    pub frames: u32,
    /// The alpha of its model's corners, which a game's material may read: their mean.
    pub alpha: u8,
}

/// One place: the rows of the matrix its model stands by, in the drawn thing's frame.
pub type Place = [[f32; 4]; 3];

/// How a draw's places are chosen, each by its own size in the picture and how far off it is
/// ([`MeshDraw::uv`](crate::MeshDraw) and `emission`). A thing's one place has none: the
/// processor chose it, and its door is its draw's `dither`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    /// How far ahead of the eye one of a metre is as large as its kind's size.
    pub ahead: f32,
    /// How far either way of that size both the model and the square are drawn, a part of it.
    pub band: f32,
    /// Whether the two then share the pixels through the screen door; else both are whole.
    pub door: bool,
    /// From how far off a place shrinks into the ground, and where it is gone; 0, 0: never.
    pub far: [f32; 2],
}

impl Asked {
    /// What a draw says of it: its `uv` and its `emission`.
    pub fn said(&self) -> ([f32; 2], [f32; 4]) {
        ([self.ahead, self.far[1]], [self.band, self.far[0], f32::from(u8::from(self.door)), 0.0])
    }

    /// The door a place's model is drawn through (0: whole), its `size` in the picture a part of the
    /// one it changes at; None where its square stands for it. The square's side of it is the
    /// shader's (`impostor_corner`), so the two are never drawn by neither.
    pub fn model(&self, size: f32) -> Option<f32> {
        let share = (size - 1.0 + self.band) / (2.0 * self.band);
        (share > 0.0).then_some(if self.door && share < 1.0 { GRAIN + share } else { 0.0 })
    }
}

/// What every corner of a place says of it.
struct Said {
    /// Where it stands (its model's origin), in the frame it stands in, and the way from there
    /// to the middle of its box.
    origin: [f32; 3],
    middle: [f32; 3],
    /// Its own up axis there, one long.
    up: [f32; 3],
    /// Its half height as it stands, its size across, and the longest side of its box.
    half: f32,
    across: f32,
    long: f32,
    /// Its turn about its up axis: the cosine, and whether the sine is below 0.
    cosine: f32,
    back: bool,
    /// Half as wide as its box, a part of how far its frames reach.
    deep: f32,
    /// Frames a side of its pictures, and the alpha of its model's corners.
    frames: u8,
    alpha: u8,
}

/// How long each of a place's own axes is.
fn scales(rows: &Place) -> [f32; 3] {
    std::array::from_fn(|a| rows.iter().map(|row| row[a] * row[a]).sum::<f32>().sqrt())
}

fn said(kind: &Kind, rows: &Place) -> Said {
    let scale = scales(rows);
    let axis = |a: usize| rows.map(|row| row[a] / scale[a].max(f32::MIN_POSITIVE));
    let (along, up) = (axis(0), axis(1));
    let centre: [f32; 3] = std::array::from_fn(|a| (kind.low[a] + kind.high[a]) / 2.0);
    let side = |a: usize| (kind.high[a] - kind.low[a]) * scale[a];
    let flip = if up[1] < 0.0 { -1.0 } else { 1.0 };
    // Its turn about its own up: what is left once straight up is leaned to its up
    // (`impostor_stood` in the shader), as a cosine and the sine's sign.
    let above = up.map(|n| n * flip);
    let stood = |v: [f32; 2]| {
        let t = above[0] * v[0] + above[2] * v[1];
        let k = t / (1.0 + above[1]);
        [v[0] - above[0] * k, -t, v[1] - above[2] * k]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    Said {
        origin: rows.map(|r| r[3]),
        middle: rows.map(|r| r[0] * centre[0] + r[1] * centre[1] + r[2] * centre[2]),
        up,
        half: side(1) / 2.0,
        across: scale[0].max(scale[2]),
        long: side(0).max(side(1)).max(side(2)),
        cosine: dot(along, stood([1.0, 0.0])).clamp(-1.0, 1.0),
        back: -flip * dot(along, stood([0.0, 1.0])) < 0.0,
        deep: (((kind.high[0] - kind.low[0]) + (kind.high[2] - kind.low[2])) / (4.0 * kind.reach)).max(0.01),
        frames: kind.frames.clamp(2, 16) as u8,
        alpha: kind.alpha,
    }
}

fn corner(data: &mut MeshData, said: &Said, card: bool, uv: [f32; 2], uv2: f32) {
    data.positions.push(said.origin);
    data.normals.push(said.up);
    data.colors.push([said.frames, u8::from(card), u8::from(said.back), said.alpha]);
    data.uvs.push(uv);
    data.uv2s.push([uv2, said.long]);
    let [x, y, z] = said.middle;
    data.tangents.push([x, y, z, said.deep]);
}

/// Adds the square one place of `kind` is drawn as to `data`: four corners, two triangles.
pub fn square(kind: &Kind, place: &Place, data: &mut MeshData) {
    let said = said(kind, place);
    let (wide, tall) = (kind.reach * said.across, kind.reach * scales(place)[1]);
    let first = data.positions.len() as u32;
    for (right, top) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        corner(data, &said, false, [said.cosine, right * wide], top * tall);
    }
    data.indices.extend([0, 1, 2, 0, 2, 3].map(|n| first + n));
}

/// Adds the card one place of `kind` casts its shadow from to `data`: as wide either way
/// as `widths` say at five heights from its model's lowest to its highest. Ten corners,
/// eight triangles.
pub fn card(kind: &Kind, widths: &[f32; 5], place: &Place, data: &mut MeshData) {
    let said = said(kind, place);
    // Under a sun right above it, its heights are spread as far as it is wide.
    let most = widths.iter().fold(0.0, |most: f32, width| most.max(*width)) * said.across;
    let first = data.positions.len() as u32;
    for (level, width) in widths.iter().enumerate() {
        let up = level as f32 / 2.0 - 1.0;
        for side in [-1.0, 1.0] {
            corner(data, &said, true, [up * said.half, side * width * said.across], up * most);
        }
    }
    for level in 0..4 {
        data.indices.extend([0, 1, 2, 1, 3, 2].map(|n| first + level * 2 + n));
    }
}

/// Adds two corners no triangle names to `data`, at `low` and `high`: a mesh is culled by
/// the box of its corners, and a mesh of places has them where its places stand, not as
/// far as they reach. Give it the box its places fill.
pub fn hold(low: [f32; 3], high: [f32; 3], data: &mut MeshData) {
    let nothing = Kind { low: [0.0; 3], high: [0.0; 3], reach: 1.0, frames: 2, alpha: 0 };
    let stands = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
    for origin in [low, high] {
        corner(data, &Said { origin, ..said(&nothing, &stands) }, false, [0.0; 2], 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lit module as a game with no far place draws with it has nothing of theirs, in any
    /// mode; in their twins' each line of theirs stands once, whatever else is hooked in.
    #[test]
    fn every_line_hooked_is_where_it_is_looked_for_once_and_no_other_module_has_any() {
        let plain = crate::stage::module(&[], 0, false, crate::graph::Lit::default());
        let after = &plain[plain.find(FRAGMENT).unwrap()..];
        for (name, own, _) in NAMES {
            assert_eq!([plain.matches(name).count(), IMPOSTOR.matches(own).count()], [1, 1], "{name}");
        }
        // In the fragment itself, up to the next function; the sun's light, in all after it.
        let fragment = &after[..after.find("\nfn ").unwrap()];
        let [pixel @ .., sun] = &PIXEL;
        for (line, _) in pixel {
            assert_eq!(fragment.matches(line).count(), 1, "{line}");
        }
        assert_eq!(after.matches(sun.0).count(), 1);
        let every = Mode {
            coverage: true,
            mask: true,
            skin: true,
            dither: true,
            physical: true,
            #[cfg(feature = "3d")]
            many: true,
            motion: true,
            clocked: true,
            #[cfg(feature = "baked")]
            baked: true,
            ..Mode::default()
        };
        for mode in [Mode::default(), every] {
            let made = |mode| crate::stage::meshes(&[], 0, (false, crate::graph::Lit::default()), mode);
            let without = made(mode);
            for word in [
                "impostor",
                "sun_part",
                "sun_mapped",
                "model_vertex",
                "shadowed_at",
                "far_normal",
                "far_faced",
            ] {
                assert!(!without.contains(word), "{word} in a module that draws no far place");
            }
            let with = made(Mode { impostors: true, ..mode });
            for (_, hooked) in PIXEL {
                assert_eq!(with.matches(hooked).count(), 1, "{hooked}");
            }
            for (name, own, model) in NAMES {
                assert_eq!([name, own, model].map(|name| with.matches(name).count()), [1, 0, 1], "{name}");
            }
            #[cfg(feature = "wgpu")]
            {
                let module = naga::front::wgsl::parse_str(&with).expect("the module parses");
                naga::valid::Validator::new(
                    naga::valid::ValidationFlags::all(),
                    naga::valid::Capabilities::default(),
                )
                .validate(&module)
                .expect("and is valid");
            }
        }
    }

    /// Rows that lean straight up toward +x by `lean` after a turn by `turn` about it, `scale`
    /// times as large, at `at`.
    fn stood(lean: f32, turn: f32, scale: f32, at: [f32; 3]) -> Place {
        let ((ls, lc), (s, c)) = (lean.sin_cos(), turn.sin_cos());
        // The lean (about -z) times the turn.
        let m = [[lc * c, ls, lc * s], [-ls * c, lc, -ls * s], [-s, 0.0, c]];
        std::array::from_fn(|r| [m[r][0] * scale, m[r][1] * scale, m[r][2] * scale, at[r]])
    }

    /// A place's corners say where it stands, how it leans and turns and how large its
    /// square is: read back as the shader reads them.
    #[test]
    fn a_place_s_corners_say_its_lean_its_turn_and_its_size() {
        let kind = Kind { low: [-2.0, 0.0, -2.0], high: [2.0, 10.0, 2.0], reach: 6.0, frames: 8, alpha: 191 };
        // A third of a turn about up, then leaned a little toward +x; twice as large.
        let turn = 120f32.to_radians();
        let mut data = MeshData::default();
        let place = stood(0.2, turn, 2.0, [5.0, 1.0, -3.0]);
        square(&kind, &place, &mut data);
        card(&kind, &[0.5, 2.0, 3.0, 2.0, 0.5], &place, &mut data);
        assert_eq!((data.positions.len(), data.indices.len()), (14, 30));
        let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
        // It stands where its rows say, to the bit: what is drawn by chance goes by that place.
        let (s, c) = 0.2f32.sin_cos();
        assert!(data.positions.iter().all(|at| *at == [5.0, 1.0, -3.0]));
        // Its middle is five metres up its model, twice as large, leaned; and it is a third
        // as wide as its frames reach.
        assert!(data.tangents.iter().all(|at| near(at, &[10.0 * s, 10.0 * c, 0.0, 1.0 / 3.0])));
        assert!(near(&data.normals[0], &[s, c, 0.0]));
        assert_eq!(data.colors[0], [8, 0, 0, 191], "its sine above 0");
        assert!(near(&[data.uvs[0][0]], &[turn.cos()]));
        for (at, corner) in [[-12.0, -12.0], [12.0, -12.0], [12.0, 12.0], [-12.0, 12.0]].iter().enumerate() {
            assert!(near(&[data.uvs[at][1], data.uv2s[at][0]], corner));
        }
        assert!(data.uv2s.iter().all(|uv2| near(&[uv2[1]], &[20.0])), "its longest side as it stands");
        // The card: five heights from its foot to its top, as wide as the kind says, twice.
        assert!(data.colors[4..].iter().all(|color| *color == [8, 1, 0, 191]));
        let card: Vec<[f32; 2]> = data.uvs[4..].to_vec();
        assert!(
            near(&card[0], &[-10.0, -1.0]) && near(&card[5], &[0.0, 6.0]) && near(&card[9], &[10.0, 1.0])
        );
        let spread: Vec<f32> = data.uv2s[4..].iter().step_by(2).map(|uv2| uv2[0]).collect();
        assert!(near(&spread, &[-6.0, -3.0, 0.0, 3.0, 6.0]), "spread as far as it is wide");
        // The box it is culled by: two corners more, in no triangle.
        hold([-1.0; 3], [9.0; 3], &mut data);
        assert_eq!((data.positions.len(), data.indices.len()), (16, 30));
        assert_eq!(data.positions[14..], [[-1.0; 3], [9.0; 3]]);
    }

    /// A crown that starts eight metres over the ground, on a trunk that is another kind's, or
    /// a model made far from its origin: its middle is where its model's is.
    #[test]
    fn a_model_that_stands_away_from_its_origin_has_its_square_there() {
        for (low, high) in [(8.0, 11.0), (-12.0, -2.0), (3.0, 3.01)] {
            let kind =
                Kind { low: [4.0, low, -1.0], high: [6.0, high, 1.0], reach: 6.0, frames: 8, alpha: 255 };
            let mut data = MeshData::default();
            square(&kind, &stood(0.0, 0.0, 2.0, [0.0; 3]), &mut data);
            assert!(data.positions.iter().all(|at| *at == [0.0; 3]));
            for middle in &data.tangents {
                assert!((middle[0] - 10.0).abs() < 1e-5 && (middle[1] - (low + high)).abs() < 1e-5);
            }
        }
    }
}
