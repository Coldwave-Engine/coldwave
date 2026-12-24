//! The cook's drawing of a model into its two far pictures: every triangle of the
//! model, placed as its scene places it, drawn from each frame's way with no perspective,
//! the nearest surface kept at each sample. Whole numbers, + - * / and square roots alone.

use super::{axes, towards, Impostor, CUTOFF, FINER, FRAME, FRAMES};
use crate::gltf::{Gltf, Image};
use crate::texture::{halved, to_byte, Texture, LINEAR};

/// The files a model has the cook read beside it to draw it: its buffers and the
/// pictures it is painted by, each by its path from the model's folder; none for a shape.
pub(crate) fn files(model: &[u8]) -> Vec<String> {
    let mut files = crate::gltf::buffer_files(model);
    files.extend(crate::gltf::painted_files(model));
    files
}

/// One corner of a triangle as it is drawn: where it is in the model's frame, its normal,
/// its uv, its second uvs' v (its first's where it has none: what a material reads as
/// `uv2.y`) and its colour (linear, with alpha).
#[derive(Clone, Copy)]
struct Corner {
    at: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    second: f32,
    colour: [f32; 4],
}

/// How a triangle is painted: its picture (by its place among those read; none: white),
/// the alpha under which it is cut out (0: never), whether its normal is turned to whoever
/// sees its back, and how rough and how much of a metal it is, with the picture of both.
#[derive(Clone, Copy)]
struct Paint {
    picture: Option<usize>,
    cutoff: f32,
    both: bool,
    uv: [f32; 5],
    surface: [f32; 2],
    surfaces: Option<usize>,
}

/// The far pictures of the model file `(path, source)`, a glTF file or a shape, drawn as its
/// first level is at rest from its plain pictures (what it names is read by `beside`).
pub(crate) fn bake(
    model: (&str, &[u8]),
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Impostor, String> {
    let (gltf, _) = crate::model::read(model, true, beside)?;
    let mut pictures = Vec::new();
    // Each triangle's corners, its paint and the way it faces.
    let mut triangles: Vec<([Corner; 3], Paint, [f32; 3])> = Vec::new();
    for placed in &gltf.placed {
        let (_, normals, determinant) = crate::model::linear(&placed.matrix);
        for primitive in &gltf.meshes[placed.mesh].primitives {
            let material = primitive.material.and_then(|at| gltf.materials.get(at));
            let base = material.map_or([1.0; 4], |material| material.base_colour);
            let mode = material.map_or("OPAQUE", |material| material.alpha_mode.as_str());
            let cutoff = match mode {
                "MASK" | "COVERAGE" => material.map_or(0.5, |material| material.alpha_cutoff).max(0.0),
                "BLEND" => 0.5,
                _ => 0.0,
            };
            let kept = if cutoff > 0.0 { (cutoff * 255.0).round().clamp(1.0, 255.0) as u8 } else { 0 };
            let mut read = |texture: Option<usize>, holds| {
                let image = texture.and_then(|texture| gltf.textures.get(texture).copied());
                image.map(|image| picture(&gltf, (image, holds), beside, &mut pictures)).transpose()
            };
            let paint = Paint {
                picture: read(
                    material.and_then(|material| material.base_colour_texture),
                    Holds::Colour(kept),
                )?,
                cutoff,
                both: material.is_some_and(|material| material.double_sided),
                uv: material.map_or([0.0, 0.0, 0.0, 1.0, 1.0], |material| material.uv),
                // A part with no material is no metal, as it is drawn.
                surface: material.map_or([1.0, 0.0], |material| [material.roughness, material.metallic]),
                surfaces: read(
                    material.and_then(|material| material.metallic_roughness_texture),
                    Holds::Surface,
                )?,
            };
            let colours = primitive.extras.iter().find(|(name, width, _)| name == "COLOR_0" && *width == 4);
            let seconds =
                primitive.extras.iter().find(|(name, width, _)| name == "TEXCOORD_1" && *width == 2);
            let corner = |index: u32, flat: [f32; 3]| {
                let index = index as usize;
                let uv = primitive.uvs.get(index).copied().unwrap_or([0.0; 2]);
                let normal = primitive
                    .normals
                    .get(index)
                    .map_or(flat, |normal| unit(crate::model::turn(&normals, *normal), flat));
                let own =
                    colours.map_or([1.0; 4], |(_, _, values)| std::array::from_fn(|c| values[index * 4 + c]));
                Corner {
                    at: crate::model::place(&placed.matrix, primitive.positions[index]),
                    normal,
                    uv,
                    second: seconds.map_or(uv[1], |(_, _, values)| values[index * 2 + 1]),
                    colour: std::array::from_fn(|c| own[c] * base[c]),
                }
            };
            for three in primitive.whole().as_chunks::<3>().0 {
                let at = three
                    .map(|index| crate::model::place(&placed.matrix, primitive.positions[index as usize]));
                // The face's own normal, for a file with none: by its winding as placed.
                let face = cross(sub(at[1], at[0]), sub(at[2], at[0]));
                let face = unit(if determinant < 0.0 { face.map(|n| -n) } else { face }, [0.0, 1.0, 0.0]);
                triangles.push((three.map(|index| corner(index, face)), paint, face));
            }
        }
    }
    if triangles.is_empty() {
        return Err("it has no triangle to draw far pictures from".to_owned());
    }
    let corners = || triangles.iter().flat_map(|(three, ..)| three.iter().map(|corner| corner.at));
    let low: [f32; 3] = std::array::from_fn(|a| corners().fold(f32::MAX, |low, at| low.min(at[a])));
    let high: [f32; 3] = std::array::from_fn(|a| corners().fold(f32::MIN, |high, at| high.max(at[a])));
    let middle = std::array::from_fn(|a| (low[a] + high[a]) / 2.0);
    let reach = corners().map(|at| dot(sub(at, middle), sub(at, middle))).fold(0.0, f32::max).sqrt();
    if !(reach > 0.0 && reach.is_finite()) {
        return Err(format!("it reaches {reach} metres from its middle, which no picture can show"));
    }
    // A pixel of nothing round each frame, so no frame is read into its neighbour.
    let reach = reach * FRAME as f32 / (FRAME - 2) as f32;
    let side = FRAME * FINER;
    let whole = (FRAMES * side) as usize;
    let mut colour = vec![0u8; whole * whole * 4];
    let mut normal = vec![0u8; whole * whole * 4];
    let mut second = vec![0u8; whole * whole * 4];
    // How rough and how much of a metal what is seen is, summed over every frame's samples.
    let (mut surface, mut seen_at) = ([0u64; 2], 0u64);
    let mut frame = Frame::new(side as usize);
    // Of each frame, how near the eye its samples are and how near what casts there is:
    // what the model's own shade is measured from.
    let mut nears: Vec<(Vec<f32>, Vec<f32>)> = Vec::new();
    for j in 0..FRAMES {
        for i in 0..FRAMES {
            let seen = towards(i, j, FRAMES);
            frame.clear();
            for (three, paint, face) in &triangles {
                if paint.both || dot(*face, seen) > 0.0 {
                    frame.draw((three, *face), paint, (seen, middle, reach), &pictures);
                }
            }
            nears.push((frame.near.clone(), frame.cast.clone()));
            for [_, rough, metal, _] in frame.second.as_chunks::<4>().0.iter().filter(|sample| sample[3] > 0)
            {
                surface = [surface[0] + u64::from(*rough), surface[1] + u64::from(*metal)];
                seen_at += 1;
            }
            let (left, top) = ((i * side) as usize, (j * side) as usize);
            for row in 0..side as usize {
                let to = ((top + row) * whole + left) * 4;
                let from = row * side as usize * 4;
                colour[to..to + side as usize * 4]
                    .copy_from_slice(&frame.colour[from..from + side as usize * 4]);
                normal[to..to + side as usize * 4]
                    .copy_from_slice(&frame.normal[from..from + side as usize * 4]);
                second[to..to + side as usize * 4]
                    .copy_from_slice(&frame.second[from..from + side as usize * 4]);
            }
        }
    }
    // Half as dense as it is measured as a whole: what each part of it is darker than that
    // is then its own, in its normals ([`shade`]).
    let dense = dense(&normal, &nears, reach) / 2.0;
    let there = normal.as_chunks::<4>().0.iter().filter(|sample| sample[3] > 0);
    let (count, away) = there.fold((0u64, 0u64), |(count, away), sample| {
        let facing = from_units(sample);
        (count + 1, away + u64::from(dot(facing, facing) < 0.25))
    });
    let away = (away as f64 / count.max(1) as f64) as f32;
    shade((&mut normal, &mut colour), &nears, (reach, dense));
    let card = card(&nears, (low[1], high[1], reach));
    drop(nears);
    // Down to a frame's own pixels: the colour as a picture's levels are, each keeping the
    // share of the samples its cutoff lets through; the normal weighted by what is there.
    let mut levels = Texture::made(whole as u32, whole as u32, colour, true, 0);
    levels.keep_coverage(CUTOFF);
    let down = FINER.trailing_zeros() as usize;
    let mut colour = levels.mips.swap_remove(down - 1);
    let (mut width, mut height) = (whole as u32, whole as u32);
    for _ in 0..down {
        (width, height, normal) = halved(&normal, width, height, false);
        second = halved(&second, width * 2, height * 2, false).2;
    }
    spread(&mut colour, width as usize, false);
    spread(&mut normal, width as usize, true);
    spread(&mut second, width as usize, true);
    let [rough, metal] = surface.map(|sum| (sum as f64 / (seen_at.max(1) * 255) as f64) as f32);
    // The normal picture's alpha is the second uvs' v.
    for (normal, second) in normal.as_chunks_mut::<4>().0.iter_mut().zip(second.as_chunks::<4>().0) {
        normal[3] = second[0];
    }
    Ok(Impostor {
        low,
        high,
        reach,
        card,
        dense,
        away,
        surface: [metal, rough],
        frames: FRAMES,
        colour: Texture::made(width, height, colour, true, 0).to_packed_bytes(None, CUTOFF),
        normal: Texture::made(width, height, normal, false, 0).to_packed_bytes(None, 0),
    })
}

/// How much of the sun gets `through` a way through the model `long` times its frames'
/// reach, were it as dense as `dense`: what a far place's own shade is worked out by
/// (`impostor.wgsl`'s `impostor_shade`, the same sum).
fn through(dense: f32, long: f32) -> f32 {
    let thin = 1.0 + dense * long;
    1.0 / (thin * thin)
}

/// The frames as suns see the model: of each its way, the right and the up of its picture,
/// and how near it what casts is at each sample, in `reach`es.
struct Suns<'a> {
    side: usize,
    ways: Vec<([f32; 3], [f32; 3], [f32; 3])>,
    nears: &'a [(Vec<f32>, Vec<f32>)],
}

impl<'a> Suns<'a> {
    fn new(nears: &'a [(Vec<f32>, Vec<f32>)]) -> Self {
        let ways = (0..FRAMES * FRAMES).map(|at| {
            let seen = towards(at % FRAMES, at / FRAMES, FRAMES);
            let (right, up) = axes(seen);
            (seen, right, up)
        });
        Self { side: (FRAME * FINER) as usize, ways: ways.collect(), nears }
    }

    /// For the surface at sample `x`, `y` of `frame`, facing `normal`: each sun it is turned
    /// to, as how far it is turned to it, how far that sun's light comes through the ball the
    /// frames fill to where a far place takes the surface to be (half way from the frame's
    /// square to the near side of the ball), and whether it reaches the surface past the rest
    /// of the model.
    fn reaching(
        &self,
        (frame, x, y): (usize, usize, usize),
        normal: [f32; 3],
        reach: f32,
        each: &mut dyn FnMut(f32, f32, bool),
    ) {
        // A surface is hidden by what is nearer by more than a shadow map's pixel or two there,
        // which for a far model is about a tenth of its reach.
        let give = 0.1;
        // Where it is from the model's middle, the reach one long.
        let part = |n: usize| (n as f32 + 0.5) / self.side as f32 * 2.0 - 1.0;
        let (across, down) = (part(x), -part(y));
        let (seen, right, up) = self.ways[frame];
        let on = |near: f32| -> [f32; 3] {
            std::array::from_fn(|a| right[a] * across + up[a] * down + seen[a] * near)
        };
        let point = on(self.nears[frame].0[y * self.side + x] / reach);
        let taken = on(0.5 * (1.0 - across * across - down * down).max(0.0).sqrt());
        for ((way, right, up), (_, cast)) in self.ways.iter().zip(self.nears) {
            let turned = dot(normal, *way);
            if turned <= 0.0 {
                continue;
            }
            let sample = |n: f32| ((n * 0.5 + 0.5) * self.side as f32) as i64;
            let (sx, sy) = (sample(dot(point, *right)), sample(-dot(point, *up)));
            let inside = sx >= 0 && sy >= 0 && (sx as usize) < self.side && (sy as usize) < self.side;
            let along = dot(point, *way);
            let reached = !inside || cast[sy as usize * self.side + sx as usize] <= along + give;
            // The way out of the ball round the middle, towards that sun.
            let out = dot(taken, *way);
            let long = (-out + (out * out - dot(taken, taken) + 1.0).max(0.0).sqrt()).max(0.0);
            each(turned, long, reached);
        }
    }
}

/// The normal a picture's three bytes are.
fn from_units(bytes: &[u8]) -> [f32; 3] {
    [0, 1, 2].map(|c| f32::from(bytes[c]) / 127.5 - 1.0)
}

/// How dense the model is to the sun: the number by which [`through`], of the way from a
/// point of its surface to the sun through the ball its frames fill, comes nearest whether
/// the sun reaches that point past the rest of the model. Measured over its frames
/// (`normal`, at their finer size; `nears` how near the eye each one's samples are, and how
/// near what casts there is, in `reach`es): a sample in sixty-four, from every frame's way its surface is
/// turned to. What is cut out of a triangle casts with it, as it does in a shadow map, which
/// draws no picture. A solid cone is thin (its surface sees the sun wherever it faces it), a
/// crown of leaves dense.
fn dense(normal: &[u8], nears: &[(Vec<f32>, Vec<f32>)], reach: f32) -> f32 {
    let suns = Suns::new(nears);
    let (side, whole) = (suns.side, FRAMES as usize * suns.side);
    // The densities tried, each the one before times the square root of two; and for each
    // the sum of its squared misses.
    let tried: Vec<f32> =
        std::iter::successors(Some(0.0625f32), |one| Some(one * std::f32::consts::SQRT_2)).take(20).collect();
    let mut missed = vec![0.0f64; tried.len() + 1];
    for frame in 0..suns.ways.len() {
        let (left, top) = (frame % FRAMES as usize * side, frame / FRAMES as usize * side);
        for y in (4..side).step_by(8) {
            for x in (4..side).step_by(8) {
                let at = ((top + y) * whole + left + x) * 4;
                if normal[at + 3] == 0 {
                    continue;
                }
                let facing = from_units(&normal[at..]);
                suns.reaching((frame, x, y), facing, reach, &mut |turned, long, reached| {
                    let reached = if reached { 1.0 } else { 0.0 };
                    for (miss, dense) in missed.iter_mut().zip(std::iter::once(&0.0).chain(&tried)) {
                        let off = through(*dense, long) - reached;
                        *miss += f64::from(turned * off * off);
                    }
                });
            }
        }
    }
    let best = (0..missed.len()).min_by(|a, b| missed[*a].total_cmp(&missed[*b])).unwrap_or(0);
    if best == 0 {
        0.0
    } else {
        tried[best - 1]
    }
}

/// Makes each normal shorter where the sun, wherever it stands, reaches less of the surface
/// than [`through`] says of a model as `dense` everywhere: the gaps between boughs are then
/// darker in the sun than the boughs, as they are in the model's own shadow. A pixel of the
/// frames at a time, by the sample at its middle, whose colour and normal the whole pixel
/// takes: the mean of all under it is smooth, where a crown drawn from its leaves is lit leaf
/// by leaf. The levels below are means of many such pixels, and right.
fn shade(
    (normal, colour): (&mut [u8], &mut [u8]),
    nears: &[(Vec<f32>, Vec<f32>)],
    (reach, dense): (f32, f32),
) {
    let suns = Suns::new(nears);
    let (side, fine, whole) = (suns.side, FINER as usize, FRAMES as usize * suns.side);
    for frame in 0..suns.ways.len() {
        let (left, top) = (frame % FRAMES as usize * side, frame / FRAMES as usize * side);
        for (y, x) in (0..side).step_by(fine).flat_map(|y| (0..side).step_by(fine).map(move |x| (y, x))) {
            let offset = |n: usize| ((top + y + n / fine) * whole + left + x + n % fine) * 4;
            // From the middle on, the first that has anything.
            let there = |n: &usize| normal[offset(*n) + 3] > 0;
            let Some(first) = (0..fine * fine).map(|n| (n + fine * fine / 2) % (fine * fine)).find(there)
            else {
                continue;
            };
            let facing = from_units(&normal[offset(first)..]);
            let (mut reached, mut thought) = (0.0, 0.0);
            let sample = (frame, x + first % fine, y + first / fine);
            suns.reaching(sample, facing, reach, &mut |turned, long, there| {
                reached += if there { turned } else { 0.0 };
                thought += turned * through(dense, long);
            });
            // Never to nothing: which way it faces is still to be read of it.
            let left = (reached / thought.max(1e-6)).clamp(0.1, 1.0);
            let made = facing.map(|n| to_unit(n * left));
            let leaf = [0, 1, 2].map(|c| colour[offset(first) + c]);
            for at in (0..fine * fine).map(offset) {
                normal[at..at + 3].copy_from_slice(&made);
                colour[at..at + 3].copy_from_slice(&leaf);
            }
        }
    }
}

/// The model's half width at five heights from `low` to `high`, from the frames that see
/// it from the side, those round the rim of `nears`: over each quarter of its height, half the
/// mean of what a row holds there that casts (a shadow map draws no picture, so what is cut
/// out of a triangle casts with it), and at each of the five heights the mean of the quarters
/// it is between, so a card that wide covers as much as the model does.
fn card(nears: &[(Vec<f32>, Vec<f32>)], (low, high, reach): (f32, f32, f32)) -> [f32; 5] {
    let side = (FRAME * FINER) as usize;
    let (mut held, mut rows) = ([0u64; 4], [0u64; 4]);
    for (at, (_, cast)) in (0u32..).zip(nears) {
        let (i, j) = (at % FRAMES, at / FRAMES);
        if ![i, j].iter().any(|n| *n == 0 || *n == FRAMES - 1) {
            continue;
        }
        let (_, up) = axes(towards(i, j, FRAMES));
        for (row, samples) in cast.chunks_exact(side).enumerate() {
            // The height on the model's own up axis this row of the frame is level with.
            let above = (0.5 - (row as f32 + 0.5) / side as f32) * 2.0 * reach / up[1];
            let part = (above + (high - low) / 2.0) / (high - low) * 4.0;
            if (0.0..4.0).contains(&part) {
                held[part as usize] += samples.iter().filter(|near| **near > f32::MIN).count() as u64;
                rows[part as usize] += 1;
            }
        }
    }
    let sample = 2.0 * reach / side as f32;
    let quarter = |at: usize| held[at] as f32 / rows[at].max(1) as f32 * sample / 2.0;
    let between = |at: usize| (quarter(at - 1) + quarter(at)) / 2.0;
    [quarter(0), between(1), between(2), between(3), quarter(3)]
}

/// What a picture is read as: a colour, each of its levels keeping the share this alpha
/// lets through (0: as averaged), or how rough and how much of a metal a surface is.
#[derive(Clone, Copy, PartialEq)]
enum Holds {
    Colour(u8),
    Surface,
}

/// The pictures read so far, each by its place in its file and what it was read as.
type Pictures = Vec<((usize, Holds), Texture)>;

/// The picture `image` of the file with every level, read once as what it `holds`: its
/// place among `pictures`.
fn picture(
    gltf: &Gltf,
    (image, holds): (usize, Holds),
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    pictures: &mut Pictures,
) -> Result<usize, String> {
    if let Some(at) = pictures.iter().position(|(known, _)| *known == (image, holds)) {
        return Ok(at);
    }
    let bytes = match gltf.images.get(image) {
        Some(Image::Inside(bytes)) => bytes.clone(),
        Some(Image::Beside(name)) => beside(name)?,
        None => return Err(format!("a texture names image {image}, which the file does not have")),
    };
    let (width, height, rgba) =
        crate::picture::decode(&bytes).map_err(|reason| format!("its picture {image}: {reason}"))?;
    let mut texture = Texture::made(width, height, rgba, holds != Holds::Surface, 0);
    if let Holds::Colour(kept @ 1..) = holds {
        texture.keep_coverage(kept);
    }
    pictures.push(((image, holds), texture));
    Ok(pictures.len() - 1)
}

/// One frame while it is drawn: for each sample how near the surface there is, its colour
/// (sRGB bytes; alpha 255 where there is one), its normal in the model's frame, and its second uvs' v, how rough it is and how much of a metal
/// (alpha likewise).
struct Frame {
    side: usize,
    near: Vec<f32>,
    /// How near the nearest triangle is, whatever is cut out of it.
    cast: Vec<f32>,
    colour: Vec<u8>,
    normal: Vec<u8>,
    second: Vec<u8>,
}

impl Frame {
    fn new(side: usize) -> Self {
        Self {
            side,
            near: vec![f32::MIN; side * side],
            cast: vec![f32::MIN; side * side],
            colour: vec![0; side * side * 4],
            normal: vec![0; side * side * 4],
            second: vec![0; side * side * 4],
        }
    }

    fn clear(&mut self) {
        self.near.fill(f32::MIN);
        self.cast.fill(f32::MIN);
        self.colour.fill(0);
        self.normal.fill(0);
        self.second.fill(0);
    }

    /// Draws one triangle, `face` the way it faces, as it is seen from `seen` (pointing to the eye), the frame
    /// `reach` from `middle` to its edge.
    fn draw(
        &mut self,
        (three, face): (&[Corner; 3], [f32; 3]),
        paint: &Paint,
        (seen, middle, reach): ([f32; 3], [f32; 3], f32),
        pictures: &Pictures,
    ) {
        let (right, up) = axes(seen);
        let side = self.side as f64;
        // Each corner in samples, from the frame's top left, and how near the eye it is.
        let on = three.map(|corner| {
            let from = sub(corner.at, middle);
            let x = (f64::from(dot(from, right) / reach) * 0.5 + 0.5) * side;
            let y = (0.5 - f64::from(dot(from, up) / reach) * 0.5) * side;
            (x, y, dot(from, seen))
        });
        let area = (on[1].0 - on[0].0) * (on[2].1 - on[0].1) - (on[2].0 - on[0].0) * (on[1].1 - on[0].1);
        if area == 0.0 || !area.is_finite() {
            return;
        }
        let uvs = three.map(|corner| moved(corner.uv, paint.uv));
        // Each picture at the level whose pixels are about a sample across on the triangle.
        let levelled = |at: Option<usize>| {
            let texture = &pictures[at?].1;
            let across = (uvs[1][0] - uvs[0][0]) * (uvs[2][1] - uvs[0][1])
                - (uvs[2][0] - uvs[0][0]) * (uvs[1][1] - uvs[0][1]);
            let mut pixels =
                f64::from(across.abs()) * f64::from(texture.width) * f64::from(texture.height) / area.abs();
            let mut level = 0;
            while pixels >= 2.0 && level < texture.mips.len() {
                pixels /= 4.0;
                level += 1;
            }
            Some((texture, level))
        };
        let (texture, surfaces) = (levelled(paint.picture), levelled(paint.surfaces));
        let low = |pick: fn(&(f64, f64, f32)) -> f64| on.iter().map(pick).fold(f64::MAX, f64::min);
        let high = |pick: fn(&(f64, f64, f32)) -> f64| on.iter().map(pick).fold(f64::MIN, f64::max);
        let first = |n: f64| (n - 0.5).ceil().max(0.0) as usize;
        let last = |n: f64| ((n - 0.5).floor().min(side - 1.0)) as i64;
        let (x0, x1) = (first(low(|p| p.0)), last(high(|p| p.0)));
        let (y0, y1) = (first(low(|p| p.1)), last(high(|p| p.1)));
        for y in y0 as i64..=y1 {
            for x in x0 as i64..=x1 {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let edge = |a: usize, b: usize| {
                    (on[b].0 - on[a].0) * (py - on[a].1) - (on[b].1 - on[a].1) * (px - on[a].0)
                };
                let weights = [edge(1, 2) / area, edge(2, 0) / area, edge(0, 1) / area];
                if weights.iter().any(|weight| *weight < 0.0) {
                    continue;
                }
                let weights = weights.map(|weight| weight as f32);
                let mix = |pick: &dyn Fn(usize) -> f32| {
                    pick(0) * weights[0] + pick(1) * weights[1] + pick(2) * weights[2]
                };
                let near = mix(&|c| on[c].2);
                let at = y as usize * self.side + x as usize;
                self.cast[at] = self.cast[at].max(near / reach);
                if near <= self.near[at] {
                    continue;
                }
                let uv = [mix(&|c| uvs[c][0]), mix(&|c| uvs[c][1])];
                let texel = texture.map_or([255; 4], |(texture, level)| read(texture, level, uv));
                let tint: [f32; 4] = std::array::from_fn(|channel| mix(&|c| three[c].colour[channel]));
                if paint.cutoff > 0.0 && f32::from(texel[3]) / 255.0 * tint[3] < paint.cutoff {
                    continue;
                }
                self.near[at] = near;
                let normal: [f32; 3] = std::array::from_fn(|axis| mix(&|c| three[c].normal[axis]));
                let normal = unit(normal, seen);
                // Turned over where the triangle's back is seen, as the model's is: by the
                // triangle and not by the normal, which leaves often have from their crown.
                let normal = if dot(face, seen) < 0.0 { normal.map(|n| -n) } else { normal };
                // Leaves that face away from the eye take no sun from its side; beside as many
                // that face it, their normals would leave no side at all. So they count for
                // next to nothing: a pixel's normal is of those facing the eye, as short as
                // they are few.
                let normal = if dot(normal, seen) < -0.1 { normal.map(|n| n * -0.1) } else { normal };
                for channel in 0..3 {
                    self.colour[at * 4 + channel] = tinted(texel[channel], tint[channel]);
                    self.normal[at * 4 + channel] = to_unit(normal[channel]);
                }
                self.colour[at * 4 + 3] = 255;
                self.normal[at * 4 + 3] = 255;
                // Rough in a picture's green, metal in its blue, as glTF has them.
                let of = surfaces.map_or([255; 4], |(texture, level)| read(texture, level, uv));
                let part = |n: f32| (n.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                let [rough, metal] = [0, 1].map(|n| part(paint.surface[n] * f32::from(of[n + 1]) / 255.0));
                let second = part(mix(&|c| three[c].second));
                self.second[at * 4..at * 4 + 4].copy_from_slice(&[second, rough, metal, 255]);
            }
        }
    }
}

/// A number from -1 to 1 as a byte.
fn to_unit(n: f32) -> u8 {
    ((n * 0.5 + 0.5) * 255.0 + 0.5) as u8
}

/// A uv through a material's texture transform (offset x and y, a turn, sizes).
fn moved(uv: [f32; 2], [ox, oy, turn, sx, sy]: [f32; 5]) -> [f32; 2] {
    if [ox, oy, turn, sx, sy] == [0.0, 0.0, 0.0, 1.0, 1.0] {
        return uv;
    }
    let (sine, cosine) = crate::scatter::sin_cos(f64::from(turn));
    let (sine, cosine) = (sine as f32, cosine as f32);
    let (x, y) = (uv[0] * sx, uv[1] * sy);
    [cosine * x + sine * y + ox, cosine * y - sine * x + oy]
}

/// The pixel of `texture`'s level `level` at `uv`, the picture repeating.
fn read(texture: &Texture, level: usize, uv: [f32; 2]) -> [u8; 4] {
    let (width, height) = crate::texture::level_size(texture.width, texture.height, level as u32);
    let pixels = if level == 0 { &texture.rgba } else { &texture.mips[level - 1] };
    let wrapped = |n: f32, side: u32| {
        let part = n - n.floor();
        ((part * side as f32) as u32).min(side - 1) as usize
    };
    let at = (wrapped(uv[1], height) * width as usize + wrapped(uv[0], width)) * 4;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// A picture's byte times a factor in linear light, as a byte again.
fn tinted(byte: u8, by: f32) -> u8 {
    if by == 1.0 {
        return byte;
    }
    let light = f32::from(LINEAR[byte as usize]) * by.max(0.0);
    to_byte(light.min(65535.0) as u32)
}

/// Spreads what is there into what is not, frame by frame, eight pixels far: a pixel with
/// no alpha takes the mean of its neighbours that have something. A colour keeps its
/// alpha (what is cut out stays cut out, and reads the colour beside it at its rim); a
/// normal picture is then whole (`whole`: every alpha 255).
fn spread(pixels: &mut [u8], width: usize, whole: bool) {
    let frame = FRAME as usize;
    let mut there: Vec<bool> = pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[3] > 0).collect();
    for _ in 0..8 {
        let before = there.clone();
        let was = pixels.to_vec();
        for y in 0..width {
            for x in 0..width {
                if before[y * width + x] {
                    continue;
                }
                let (mut sums, mut count) = ([0u32; 3], 0u32);
                for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    // Within its own frame alone.
                    let inside = nx >= 0
                        && ny >= 0
                        && nx as usize / frame == x / frame
                        && ny as usize / frame == y / frame
                        && (nx as usize) < width
                        && (ny as usize) < width;
                    if !inside || !before[ny as usize * width + nx as usize] {
                        continue;
                    }
                    let from = (ny as usize * width + nx as usize) * 4;
                    (0..3).for_each(|channel| sums[channel] += u32::from(was[from + channel]));
                    count += 1;
                }
                if count > 0 {
                    let to = (y * width + x) * 4;
                    (0..3).for_each(|channel| {
                        pixels[to + channel] = ((sums[channel] + count / 2) / count) as u8
                    });
                    there[y * width + x] = true;
                }
            }
        }
    }
    if whole {
        for (pixel, there) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&there) {
            if !there {
                // Nothing near: a normal that points up.
                pixel[..3].copy_from_slice(&[128, 255, 128]);
            }
            pixel[3] = 255;
        }
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `v` made one long, or `fallback` when it has no length.
fn unit(v: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    let long = dot(v, v).sqrt();
    if long > 0.0 && long.is_finite() {
        v.map(|n| n / long)
    } else {
        fallback
    }
}
