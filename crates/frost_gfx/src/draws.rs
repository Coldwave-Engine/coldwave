//! What the passes of a graph record to draw quads and meshes: one instanced draw a run,
//! each with its pipeline.

use super::{Command, Device, PipelineKind};
use crate::batch::{
    runs, Camera, MeshDraw, Quad, FIELD, GLASS, INSTANCE_BYTES, MATERIAL_BITS, MATERIAL_SHIFT, PIXEL, SHAPES,
    WRAPPED,
};
use crate::raster::mirrored;
use crate::shelf::{mix, BIG_PIXELS, MIXED};

/// What a pass draws meshes with: each material's pipeline (the plain one first, the
/// last `grounds` a ground's), and the pass's own for a material that has none; each
/// pipeline's variants by faces and mask, whether faces are culled, and whether a
/// masked part has a variant of its own (a lit pass's: by coverage or by its cutoff).
pub(super) struct Drawn<'a> {
    pub(super) by_material: &'a [u32],
    pub(super) grounds: usize,
    pub(super) pipeline: u32,
    pub(super) variants: &'a [(u32, [u32; 6])],
    /// Each pipeline's skinned variant, for a posed mesh (`skin.rs`).
    pub(super) skinned: &'a crate::skin::Skinned,
    /// Each lit pipeline's twin lit by a physical sky, when the frame has one.
    pub(super) physical: Option<&'a crate::physical::Physical>,
    /// Each lit pipeline's twin that writes no depth, for a see-through thing (`over.rs`).
    pub(super) over: &'a crate::over::Over,
    /// Each lit pipeline's outline twins (`outlines.rs`), in a pass that draws outlines.
    pub(super) outlines: Option<&'a crate::outlines::Outlines>,
    pub(super) cull: bool,
    /// A pass of how far ahead: its own fragment cuts a masked part, and it leaves out the fur
    /// of what is small in the picture.
    pub(super) distance: bool,
}

/// Adds to `commands` those that draw `draws` with the view bound as `group`: one
/// instanced draw a run of one mesh in one material, each material's runs with its
/// pipeline; a mesh not among the frame's `meshes` is not drawn. Returns the draws.
pub(super) fn draw_meshes<D: Device + ?Sized>(
    commands: &mut Vec<Command>,
    (draws, opaque): (&[MeshDraw], Option<&[bool]>),
    runs: &[(usize, usize)],
    with: &Drawn<'_>,
    group: u32,
    meshes: &[D::Mesh],
) -> u64 {
    let (mut calls, mut bound_material) = (0, None);
    for &(first, count) in runs {
        let (mesh, material, tile, mirror, skin, over, outlined) = key(&draws[first], with.cull);
        // A tile out of the view is not drawn.
        if tile.is_some_and(|tile| !tile.seen) {
            continue;
        }
        // A ground's pipelines are the last of the pass's, after the materials': in its
        // layers, then in its colour (one for both where the pass has one). A painted
        // one's are twins of the first (below).
        let at = match material {
            crate::stage::GROUND | crate::stage::PAINTED | crate::stage::GRASS => {
                with.by_material.len().wrapping_sub(with.grounds)
            }
            crate::stage::GROUND_PLAIN => with.by_material.len().wrapping_sub(1),
            // Fur's are twins of a plain mesh's (below).
            crate::stage::FUR => 0,
            material => material as usize,
        };
        let fur = crate::stage::fur(material);
        if fur && with.distance && !outlined {
            continue;
        }
        let mut wanted = with.by_material.get(at).copied().unwrap_or(with.pipeline);
        if let Some(given) = meshes.get(mesh as usize) {
            // A scatter's far places by the pass's twin that draws them (`impostor.rs`); of
            // what is chosen below it has a physical sky's twin and the many lights' alone.
            if draws[first].impostors {
                let Some(twin) = with.skinned.far.of(wanted) else { continue };
                wanted = twin;
            }
            let (double, mask) = D::paint(given);
            let faces = match (with.cull && !double, mirror && with.cull) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            };
            let masked = usize::from(mask && !with.distance) * 3;
            if let Some((_, choices)) = with.variants.iter().find(|(base, _)| *base == wanted) {
                wanted = choices[faces + masked];
            }
            if skin {
                wanted = with.skinned.of(wanted);
            }
            // A run of whole things goes by the pipeline that neither throws a pixel away nor
            // blends, so a card that finds what is hidden before it lights (Apple's) lights only
            // what shows; one with a thing in it that fades, by its twin that does both, whose
            // zero door keeps every pixel. Fades are instance data, never a run key.
            // A masked part's pass cuts it by a variant of its own; a distance pass has none,
            // and its twin does that too.
            let whole = !D::blends(given)
                && !(with.distance && mask)
                && match opaque {
                    Some(opaque) => opaque[first..first + count].iter().all(|opaque| *opaque),
                    None => draws[first..first + count].iter().all(is_opaque),
                };
            if !whole && !fur {
                wanted = with.skinned.door(wanted);
            }
            if let Some(physical) = with.physical {
                wanted = physical.of(wanted);
            }
            // A painted ground's tiles by their painted twin (`painted.rs`), which every lit
            // pass has; a pass of how far ahead has none and draws them as a ground's.
            if material == crate::stage::PAINTED {
                wanted = with.skinned.painted.ground.of(wanted).unwrap_or(wanted);
            }
            // A painted ground's grass by its twin; a pass with none (of how far ahead)
            // draws none of it.
            if material == crate::stage::GRASS {
                let Some(twin) = with.skinned.painted.grass.of(wanted) else { continue };
                wanted = twin;
            }
            // A thing's fur by its twin; none of it in a pass that has none (a flat mirror's).
            if fur {
                let Some(twin) = with.skinned.painted.fur.of(wanted) else { continue };
                wanted = twin;
            }
            // The passes it is drawn in: one, or a see-through thing's far side and then
            // its near side (mirrored, its faces turn the other way).
            let [both, far, near] = if over == 0 || fur { [wanted; 3] } else { with.over.of(wanted) };
            let passes = match (over == 2 && far != near, mirror) {
                (false, _) => [Some(both), None],
                (true, false) => [Some(far), Some(near)],
                (true, true) => [Some(near), Some(far)],
            };
            let tile = tile.map(|tile| (tile.level, tile.at));
            // A whole thing's outline: its hull with the same instances, drawn before it (where
            // the thing then covers what it draws over the thing) and after it (its depth, and
            // where one part of it stands before another), `outlines.rs`. A masked part's hull
            // would be its cards', so it has none.
            let hull = with
                .outlines
                .filter(|_| outlined && !fur && !mask)
                .and_then(|outlines| outlines.of(wanted, mirror));
            let [before, after] = hull.map_or([None; 2], |[before, after]| [Some(before), Some(after)]);
            let lit = passes.into_iter().flatten().map(|at| (at, false));
            for (wanted, outline) in
                before.map(|at| (at, true)).into_iter().chain(lit).chain(after.map(|at| (at, true)))
            {
                if bound_material != Some(wanted) {
                    commands.push(Command::Pipeline(wanted));
                    commands.push(Command::View(group));
                    bound_material = Some(wanted);
                }
                let opaque = whole && material == 0 && !outline && tile.is_none() && !mask;
                commands.push(Command::Mesh {
                    mesh,
                    first: first as u32,
                    count: count as u32,
                    tile,
                    opaque,
                    outline,
                });
                calls += 1;
            }
        }
    }
    calls
}

/// The specks of `draws`, from `first` on, one draw a run of one mesh and at most `longest`:
/// last, added over everything else, from where they are in the one buffer of this frame's
/// meshes. Returns the draws.
pub(super) fn draw_specks<D: Device + ?Sized>(
    commands: &mut Vec<Command>,
    draws: &[MeshDraw],
    mut first: usize,
    longest: usize,
    meshes: &[D::Mesh],
) -> u64 {
    let mut calls = 0;
    while first < draws.len() {
        let mesh = draws[first].mesh;
        let count = draws[first..].iter().take(longest).take_while(|draw| draw.mesh == mesh).count();
        if (mesh as usize) < meshes.len() {
            let (first, count) = (first as u32, count as u32);
            commands.push(Command::Mesh { mesh, first, count, tile: None, opaque: false, outline: false });
            calls += 1;
        }
        first += count;
    }
    calls
}

/// What every pass of quads binds: the camera's uniforms, the instance buffer, and the
/// shapes' buffer with its length when the frame has a shape; and the runs of quads
/// drawn inside a rectangle ([`crate::Batch::clips`]), seen by `camera` in a target
/// `size` pixels.
#[derive(Clone, Copy)]
pub(super) struct Bound<'a> {
    pub(super) uniforms: u32,
    pub(super) instances: u32,
    pub(super) shapes: Option<(u32, u64)>,
    pub(super) clips: &'a [(u32, u32, [f32; 4], f32)],
    pub(super) camera: Camera,
    pub(super) size: (u32, u32),
    /// A pass of layers' backdrop as a picture, for its boxes of glass.
    pub(super) backdrop: Option<u32>,
    /// A pass of layers' pipelines of each material's sprites, by material number less one
    /// (`sprite.wgsl`); empty: a material's quads are drawn as plain ones.
    pub(super) sprites: &'a [u32],
    /// A pass of layers with a stencil: the masks it cuts ([`crate::masks`]).
    #[cfg(feature = "masks")]
    pub(super) cutting: Option<crate::masks::Cutting<'a>>,
}
/// Beside a pipeline of quads: its shapes', pixel (`pixel`), lit (`lights2d`) and mixing (`MIXED`) twins.
pub(super) type Beside = [Option<u32>; BESIDE];
#[cfg(not(feature = "lights2d"))]
pub(super) const BESIDE: usize = if cfg!(feature = "pixel") { 3 } else { 2 };
#[cfg(feature = "lights2d")]
pub(super) const BESIDE: usize = crate::lights::BESIDE;
/// Where the twin that mixes shelves is in a [`Beside`].
pub(super) const MIXING: usize = BESIDE - 1;
/// For each of a graph's `kinds` of pipeline, made as the device's `made`, what is beside it.
pub(super) fn beside(kinds: &[PipelineKind], made: &[u32]) -> Vec<Beside> {
    let at = |of: PipelineKind| kinds.iter().position(|other| *other == of).map(|at| made[at]);
    let of = |kind: &PipelineKind| match kind {
        #[cfg(feature = "lights2d")]
        PipelineKind::Quads(format) => crate::lights::beside(*format, &at),
        #[cfg(all(feature = "pixel", not(feature = "lights2d")))]
        PipelineKind::Quads(format) => [
            at(PipelineKind::Shapes(*format)),
            at(PipelineKind::Pixel(*format)),
            at(PipelineKind::Mixed(*format)),
        ],
        #[cfg(not(any(feature = "pixel", feature = "lights2d")))]
        PipelineKind::Quads(format) => [at(PipelineKind::Shapes(*format)), at(PipelineKind::Mixed(*format))],
        _ => [None; BESIDE],
    };
    kinds.iter().map(of).collect()
}
/// Adds to `commands` the draws of `range` of the quads, one instanced draw a run of one image or of shapes,
/// with `pipelines` (the quads', and those beside them) and what is `bound`; a clip's quads are drawn inside
/// its scissor, and none when it holds no whole pixel. Returns how many draws that is.
pub(super) fn draw_quads(
    commands: &mut Vec<Command>,
    runs_of: &mut Vec<[u32; 2]>,
    bound: &Bound,
    images: &crate::shelf::Seen,
    quads: &[Quad],
    range: std::ops::Range<usize>,
    pipelines: (u32, Beside),
) -> u64 {
    if range.is_empty() {
        return 0;
    }
    commands.push(Command::Uniforms(bound.uniforms));
    // The masks' quads follow the batch's (`masks::pack`).
    #[cfg(feature = "masks")]
    let all = quads.len() + bound.cutting.map_or(0, |cutting| cutting.masks.quads.len());
    #[cfg(not(feature = "masks"))]
    let all = quads.len();
    commands.push(Command::Instances(bound.instances, all as u64 * INSTANCE_BYTES as u64));
    // The masks the quads drawn last are in.
    #[cfg(feature = "masks")]
    let mut chain: &[u32] = &[];
    let whole = [0, 0, bound.size.0, bound.size.1];
    let (mut calls, mut at, mut scissor) = (0, range.start, whole);
    // The pipeline bound, kept from one scissor to the next.
    let mut current = None;
    let clips = bound
        .clips
        .iter()
        .filter(|(from, to, ..)| (*to as usize) > range.start && (*from as usize) < range.end);
    for &(from, to, rect, radius) in clips.chain([&(range.end as u32, range.end as u32, [0.0; 4], 0.0)]) {
        let (from, to) = ((from as usize).max(at), (to as usize).min(range.end));
        let inside = (from..to, bound.camera.pixels_of(rect, bound.size), radius > 0.0);
        for (piece, wanted, rounded) in [(at..from, whole, false), inside] {
            // A clip with no whole pixel in it draws nothing.
            if piece.is_empty() || wanted[2] == 0 || wanted[3] == 0 {
                continue;
            }
            if wanted != scissor {
                commands.push(Command::Scissor(wanted));
                scissor = wanted;
            }
            let quads = (quads, piece);
            #[cfg(feature = "masks")]
            {
                let runs = (&mut *runs_of, &mut current, &mut chain);
                calls += masked_runs(commands, runs, bound, (images, rounded), quads, pipelines);
            }
            #[cfg(not(feature = "masks"))]
            {
                calls +=
                    draw_runs(commands, (runs_of, &mut current), bound, (images, rounded), quads, pipelines);
            }
        }
        at = to.max(at);
    }
    #[cfg(feature = "masks")]
    if let Some(cutting) = bound.cutting {
        calls += cutting.go(commands, chain, &[], &images.firsts);
    }
    if scissor != whole {
        commands.push(Command::Scissor(whole));
    }
    calls
}

/// [`draw_runs`] of quads drawn with one scissor, each part of them in one set of masks,
/// the stencil taken to them first; `chain` is the masks of the quads drawn before, and
/// after.
#[cfg(feature = "masks")]
fn masked_runs<'a>(
    commands: &mut Vec<Command>,
    (runs_of, current, chain): (&mut Vec<[u32; 2]>, &mut Option<u32>, &mut &'a [u32]),
    bound: &Bound<'a>,
    (images, rounded): (&crate::shelf::Seen, bool),
    (quads, piece): (&[Quad], std::ops::Range<usize>),
    pipelines: (u32, Beside),
) -> u64 {
    let (mut calls, mut from, end) = (0, piece.start, piece.end);
    while from < end {
        let till = bound.cutting.map_or(end, |cutting| cutting.masks.next_change(from, end));
        if let Some(cutting) = bound.cutting {
            let now = cutting.masks.chain(from);
            if now != *chain {
                calls += cutting.go(commands, chain, now, &images.firsts);
                (*chain, *current) = (now, None);
            }
        }
        calls +=
            draw_runs(commands, (runs_of, current), bound, (images, rounded), (quads, from..till), pipelines);
        from = till;
    }
    calls
}

/// [`draw_quads`] of quads drawn with one scissor, every one a shape when `rounded`;
/// `current` is the pipeline bound before them, and after.
fn draw_runs(
    commands: &mut Vec<Command>,
    (runs_of, current): (&mut Vec<[u32; 2]>, &mut Option<u32>),
    bound: &Bound,
    (images, rounded): (&crate::shelf::Seen, bool),
    (quads, range): (&[Quad], std::ops::Range<usize>),
    (pipeline, beside): (u32, Beside),
) -> u64 {
    let shapes = beside[0];
    // Plain quads go by the shapes' pipeline once it is bound (`batch::runs`).
    let can = shapes.is_some() && bound.shapes.is_some();
    // A quad over this many of the quads' units covers more than `BIG_PIXELS` of the target.
    let camera = bound.camera;
    let per_unit = (bound.size.0 as f32 / (camera.right - camera.left))
        * (bound.size.1 as f32 / (camera.top - camera.bottom));
    let big = BIG_PIXELS / per_unit.abs().max(f32::MIN_POSITIVE);
    runs(&quads[range.clone()], &images.firsts, (rounded, can && *current == shapes, can), runs_of);
    if beside[MIXING].is_some() {
        mix(runs_of, &images.set_of, &quads[range.clone()], big);
    }
    let mut first = range.start as u32;
    // Draws that begin only because the picture before was on another shelf (of another
    // size): what `frost bench --draw` says pictures of one size or an atlas would save.
    let (mut shelf, mut sizes) = (0, 0);
    for &[image, count] in runs_of.iter() {
        // A material's run (`batch::runs`); the shapes' run, `SHAPES`, has every bit.
        let material = if image == SHAPES { 0 } else { (image & MATERIAL_BITS) >> MATERIAL_SHIFT };
        let image = if material != 0 { image & !MATERIAL_BITS } else { image };
        #[cfg(feature = "lights2d")]
        let (image, pipeline) = crate::lights::run(image, pipeline, &beside);
        let picture = match image {
            SHAPES | GLASS => 0,
            _ => image & !(WRAPPED | FIELD | PIXEL),
        };
        sizes += u64::from(picture != 0 && shelf != 0 && picture != shelf);
        shelf = picture;
        // Shapes, and the fields of a picture, are drawn by the shapes' pipeline.
        let shaped = image == SHAPES || image & FIELD != 0;
        let wanted = match (shaped, shapes, bound.shapes) {
            (true, Some(shapes), Some(_)) => shapes,
            (true, _, _) => {
                // No pipeline or buffer for shapes: drawn as nothing rather than as boxes.
                first += count;
                continue;
            }
            // A material's quads, by its sprites' pipeline (`sprite.wgsl`).
            _ if material != 0 => bound.sprites.get(material as usize - 1).copied().unwrap_or(pipeline),
            // A world quad of a pixel-perfect game (`batch::PIXEL`).
            #[cfg(feature = "pixel")]
            _ if image & PIXEL != 0 => beside[1].unwrap_or(pipeline),
            _ if image & MIXED != 0 => beside[MIXING].unwrap_or(pipeline),
            _ => pipeline,
        };
        if *current != Some(wanted) {
            frost_profile::work("quad_pipelines", 1);
            commands.push(Command::Pipeline(wanted));
            // A material's quads read their numbers from the shapes' buffer too.
            if let (true, Some((buffer, bytes))) = (shaped || material != 0, bound.shapes) {
                commands.push(Command::Shapes(buffer, bytes));
            }
            *current = Some(wanted);
        }
        commands.push(match image {
            SHAPES | GLASS => Command::Image(0),
            _ => Command::Image(image & !(FIELD | PIXEL)),
        });
        // A glass box's backdrop, as group 1, after which it stays.
        if let (GLASS, Some(backdrop)) = (image, bound.backdrop) {
            commands.push(Command::Picture(backdrop));
        }
        commands.push(Command::Draw { vertices: 4, first, count });
        first += count;
    }
    frost_profile::work("quad_draws", runs_of.len() as u64);
    frost_profile::work("size_draws", sizes);
    runs_of.len() as u64
}
/// Pipeline membership, independent of a screen door's per-instance share: mesh, material,
/// tile, mirrored (where it matters), posed, how it is blended, outlined (fur, which never is:
/// drawn by a `distance` pass).
pub(super) type Key = (u32, u32, Option<crate::Tile>, bool, bool, u8, bool);
pub(super) fn key(draw: &MeshDraw, cull: bool) -> Key {
    let over = if !draw.over() {
        0
    } else if draw.adds() {
        1
    } else {
        2
    };
    let outlined = draw.outlined();
    let turned = cull || over == 2 || outlined;
    (
        draw.mesh,
        draw.material,
        draw.tile,
        turned && mirrored(draw),
        draw.skin != 0,
        over,
        outlined || draw.ahead(),
    )
}
/// Runs persist until a mesh, material, winding, skin kind or blend membership changes.
#[derive(Debug, Default)]
pub(super) struct Runs {
    keys: Vec<Key>,
    pub(super) ranges: Vec<(usize, usize)>,
    cull: bool,
}
impl Runs {
    pub(super) fn keep(&mut self, draws: &[MeshDraw], previous: &[MeshDraw], cull: bool) {
        let mut changed = self.keys.len() != draws.len() || self.cull != cull;
        for (at, draw) in draws.iter().enumerate() {
            if self.cull == cull && previous.get(at) == Some(draw) && at < self.keys.len() {
                continue;
            }
            let key = key(draw, cull);
            if let Some(old) = self.keys.get_mut(at) {
                changed |= *old != key;
                *old = key;
            } else {
                self.keys.push(key);
            }
        }
        self.keys.truncate(draws.len());
        self.cull = cull;
        if changed {
            self.make();
        }
    }

    /// Takes the keys a survey made of the whole list, the first `end` of them.
    pub(super) fn take(&mut self, keys: &[Key], end: usize, cull: bool) {
        if self.cull == cull && self.keys == keys[..end] {
            return;
        }
        self.keys.clear();
        self.keys.extend_from_slice(&keys[..end]);
        self.cull = cull;
        self.make();
    }

    fn make(&mut self) {
        self.ranges.clear();
        let mut first = 0;
        while first < self.keys.len() {
            let key = self.keys[first];
            // Alpha-over needs each thing's far then near side; addition needs one run.
            let count = if key.5 == 2 {
                1
            } else {
                self.keys[first..].iter().take_while(|next| **next == key).count()
            };
            self.ranges.push((first, count));
            first += count;
        }
    }
}

/// Whether nothing shows through it, by its own look: no opacity, no blend, no door and no
/// far picture, which is a square with a model's outline cut out of it.
/// Opacity-only fades and explicit depth-writing blends still shade what is behind them:
/// they are blended, and must never seed the opaque depth prepass.
pub(super) fn is_opaque(draw: &MeshDraw) -> bool {
    draw.look[2] <= 0.5 && draw.look[3] >= 1.0 && draw.dither == 0.0 && !draw.impostors
}

/// Shadow runs ignore alpha's colour ordering and winding, just as their pipeline does.
pub(super) fn shadow_key(draw: &MeshDraw) -> (u32, u32, Option<crate::Tile>, bool, bool) {
    (draw.mesh, draw.material, draw.tile, draw.skin != 0, draw.adds())
}

#[cfg(test)]
mod tests {
    fn whole() -> crate::MeshDraw {
        crate::MeshDraw {
            mesh: 0,
            rows: [[0.0; 4]; 3],
            color: crate::Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: crate::MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: crate::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        }
    }

    #[test]
    fn opacity_and_depth_writing_transparency_never_seed_depth() {
        let mut draw = whole();
        assert!(super::is_opaque(&draw));
        draw.look[3] = 0.5;
        assert!(!super::is_opaque(&draw));
        draw.look[3] = 1.0;
        draw.look[2] = crate::MeshDraw::BLEND + crate::MeshDraw::WRITES_DEPTH;
        assert!(!super::is_opaque(&draw));
        draw.look[2] = -1.0;
        draw.dither = -0.5;
        assert!(!super::is_opaque(&draw));
    }

    // Its look is its model's, a whole one: drawn as whole, the square would show round the
    // tree, and one seeding the depth would hide the land behind it.
    #[test]
    fn a_far_picture_is_not_opaque_though_its_model_is() {
        let model = whole();
        let far = crate::MeshDraw { impostors: true, ..model };
        assert!(super::is_opaque(&model) && !super::is_opaque(&far));
    }

    #[cfg(feature = "fur")]
    #[test]
    fn fur_a_distance_pass_leaves_out_is_a_run_of_its_own() {
        let mut near = whole();
        (near.material, near.look[2]) = (crate::stage::FUR, crate::MeshDraw::BLEND);
        let far = near;
        near.outline[0] = 0.5;
        assert!(super::key(&near, true).6 && !super::key(&far, true).6 && !near.outlined());
    }
}
