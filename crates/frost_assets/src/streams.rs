//! How a cooked model keeps a primitive's vertices, triangles and further numbers (VMSH 7):
//! every bit as the cook made it and every vertex where it was, laid out so that gzip makes
//! little of it. Each number of a vertex is a column of its own, written as its difference
//! from the vertex before, low bytes first and all of them together: neighbours are alike,
//! so most of those bytes are nought. What can be worked out is not written: a place
//! several vertices share (a hard edge, a seam of the uvs) is kept once, a tangent as its
//! difference from the one [`tangents`] makes, and a mesh's outline seams not at all.
//!
//! Measured on a large game's 543,382 vertices: 18.6 bytes a vertex with gzip before, its
//! triangles, further numbers and seams with it, 8.5 so. The sums a tangent is worked out
//! with are IEEE's own on every machine (no fused ones: Rust makes none by itself), so the
//! same bits come back in a browser.

use crate::mesh::{flags, from_octahedral, octahedral, Extra, Primitive, Reader, Writer, VERTEX};
use crate::tangents::tangents;

/// A signed number's bits as a whole number that is small when it is near nought.
fn small(difference: u32, bits: u32) -> u32 {
    let signed = (difference << (32 - bits)) as i32 >> (32 - bits);
    ((signed << 1) ^ (signed >> 31)) as u32
}

/// Writes one column of `count` numbers of `bytes` (2 or 4) bytes each.
pub(crate) fn put(out: &mut Writer, count: usize, bytes: usize, value: impl Fn(usize) -> u32) {
    let from = out.0.len();
    out.0.resize(from + count * bytes, 0);
    let planes = &mut out.0[from..];
    let mut before = 0u32;
    for at in 0..count {
        let now = value(at);
        let left = small(now.wrapping_sub(before), bytes as u32 * 8);
        before = now;
        for plane in 0..bytes {
            planes[plane * count + at] = (left >> (plane * 8)) as u8;
        }
    }
}

/// Reads one column back, handing `each` a vertex and its number (`bytes` bytes of it).
pub(crate) fn get(
    read: &mut Reader<'_>,
    count: usize,
    bytes: usize,
    mut each: impl FnMut(usize, u32),
) -> Result<(), String> {
    let planes = read.take(count.saturating_mul(bytes))?;
    let mut now = 0u32;
    let mut add = |at: usize, left: u32| {
        now = now.wrapping_add((left >> 1) ^ (left & 1).wrapping_neg());
        each(at, now);
    };
    let (low, high) = planes.split_at(count * 2);
    let (a, b) = low.split_at(count);
    if bytes == 2 {
        a.iter().zip(b).enumerate().for_each(|(at, (a, b))| add(at, u32::from_le_bytes([*a, *b, 0, 0])));
    } else {
        let (c, d) = high.split_at(count);
        let bytes = a.iter().zip(b).zip(c.iter().zip(d));
        bytes.enumerate().for_each(|(at, ((a, b), (c, d)))| add(at, u32::from_le_bytes([*a, *b, *c, *d])));
    }
    Ok(())
}

fn word(vertex: &[u8; VERTEX], at: usize) -> u32 {
    u32::from_le_bytes(vertex[at..at + 4].try_into().expect("four bytes"))
}

fn half(vertex: &[u8; VERTEX], at: usize) -> u32 {
    u32::from(u16::from_le_bytes([vertex[at], vertex[at + 1]]))
}

/// The tangent and its sign [`tangents`] makes of the whole mesh, a vertex after another,
/// as the 16-bit numbers a vertex keeps; nought where a primitive has none.
fn expected(vertices: &[[u8; VERTEX]], whole: &[u32], has: u32) -> Vec<[u16; 3]> {
    if has & flags::TANGENTS == 0 {
        return vec![[0; 3]; vertices.len()];
    }
    let float = |vertex: &[u8; VERTEX], at: usize| f32::from_bits(word(vertex, at));
    let places: Vec<[f32; 3]> = vertices.iter().map(|v| [0, 4, 8].map(|at| float(v, at))).collect();
    let normals: Vec<[f32; 3]> =
        vertices.iter().map(|v| from_octahedral([12, 14].map(|at| half(v, at) as u16 as i16))).collect();
    let uvs: Vec<[f32; 2]> = vertices.iter().map(|v| [20, 24].map(|at| float(v, at))).collect();
    let made = tangents(&places, &normals, &uvs, whole);
    made.into_iter()
        .map(|[x, y, z, sign]| {
            let [x, y] = octahedral([x, y, z]);
            [x as u16, y as u16, if sign < 0.0 { -32767i16 } else { 32767 } as u16]
        })
        .collect()
}

/// The indices of a primitive's first level, the whole mesh: every index when it says none.
fn whole(primitive: &Primitive) -> &[u32] {
    match primitive.levels.first() {
        Some(level) => &primitive.indices[level.first as usize..(level.first + level.count) as usize],
        None => &primitive.indices,
    }
}

/// How many bytes an index is written in.
pub(crate) fn index_bytes(vertices: usize) -> usize {
    if vertices <= usize::from(u16::MAX) {
        2
    } else {
        4
    }
}

/// Writes `primitive`'s triangles, vertices and further numbers.
pub(crate) fn write(primitive: &Primitive, out: &mut Writer) {
    let vertices = primitive.vertices.as_chunks::<VERTEX>().0;
    let count = vertices.len();
    put(out, primitive.indices.len(), index_bytes(count), |at| primitive.indices[at]);
    // Each vertex's place: how far back it is among those seen, 0 for a new one.
    let (places, _) = crate::hull::places(count, |at| [0, 4, 8].map(|axis| word(&vertices[at], axis)));
    let mut firsts = Vec::new();
    let back: Vec<u32> = (places.iter().enumerate())
        .map(|(at, place)| {
            let next = firsts.len() as u32;
            if *place == next {
                firsts.push(at);
            }
            next - place
        })
        .collect();
    out.words(&[firsts.len() as u32]);
    put(out, count, 4, |at| back[at]);
    for axis in 0..3 {
        put(out, firsts.len(), 4, |at| word(&vertices[firsts[at]], axis * 4));
    }
    for (at, bytes) in [(12, 2), (14, 2), (20, 4), (24, 4), (30, 2)] {
        put(out, count, bytes, |vertex| match bytes {
            2 => half(&vertices[vertex], at),
            _ => word(&vertices[vertex], at),
        });
    }
    let made = expected(vertices, whole(primitive), primitive.flags);
    for (column, at) in [16, 18, 28].into_iter().enumerate() {
        put(out, count, 2, |vertex| half(&vertices[vertex], at).wrapping_sub(made[vertex][column].into()));
    }
    out.pad();
    out.words(&[primitive.extras.len() as u32]);
    for extra in &primitive.extras {
        out.text(&extra.name);
        out.words(&[extra.width]);
        let width = extra.width as usize;
        for column in 0..width {
            put(out, count, 4, |at| extra.values[at * width + column].to_bits());
        }
    }
}

/// Reads them into `primitive`, whose levels and flags are read already.
pub(crate) fn read(
    primitive: &mut Primitive,
    (count, indices, size): (usize, usize, usize),
    read: &mut Reader<'_>,
) -> Result<(), String> {
    let mask = if size == 2 { 0xffff } else { u32::MAX };
    get(read, indices, size, |_, index| primitive.indices.push(index & mask))?;
    primitive.reaches(count)?;
    let places = read.word()? as usize;
    let mut back = Vec::new();
    get(read, count, 4, |_, far| back.push(far))?;
    let mut firsts: Vec<[u32; 3]> = Vec::new();
    for axis in 0..3 {
        get(read, places, 4, |at, value| {
            if axis == 0 {
                firsts.push([value, 0, 0]);
            } else {
                firsts[at][axis] = value;
            }
        })?;
    }
    let mut vertices = vec![[0u8; VERTEX]; count];
    let mut next = 0u32;
    for (vertex, far) in vertices.iter_mut().zip(&back) {
        let place = next.checked_sub(*far).and_then(|at| firsts.get(at as usize));
        let place = place.ok_or("a vertex names a place the primitive does not have")?;
        next += u32::from(*far == 0);
        for (axis, value) in place.iter().enumerate() {
            vertex[axis * 4..axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    for (at, bytes) in [(12, 2), (14, 2), (20, 4), (24, 4), (30, 2)] {
        get(read, count, bytes, |vertex, value| {
            vertices[vertex][at..at + bytes].copy_from_slice(&value.to_le_bytes()[..bytes]);
        })?;
    }
    let made = expected(&vertices, whole(primitive), primitive.flags);
    for (column, at) in [16, 18, 28].into_iter().enumerate() {
        get(read, count, 2, |vertex, value| {
            let value = (value as u16).wrapping_add(made[vertex][column]);
            vertices[vertex][at..at + 2].copy_from_slice(&value.to_le_bytes());
        })?;
    }
    read.pad()?;
    primitive.vertices = vertices.into_flattened();
    for _ in 0..read.word()? {
        let (name, across) = read.extra()?;
        let mut values = Vec::new();
        for column in 0..across {
            get(read, count, 4, |at, value| {
                if column == 0 {
                    values.resize((at + 1) * across, 0.0);
                }
                values[at * across + column] = f32::from_bits(value);
            })?;
        }
        primitive.extras.push(Extra { name, width: across as u32, values });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Level, Mesh};
    use crate::Model;

    /// A sheet of `side` by `side` squares whose corners each square has to itself, so every
    /// place inside is four vertices', with uvs, tangents of its own turned a little from
    /// the worked out ones, and numbers no sum gives: a NaN with bits set, minus nought.
    fn sheet(side: usize) -> Model {
        let mut primitive = Primitive {
            material: None,
            flags: flags::NORMALS | flags::TANGENTS | flags::UVS,
            min: [0.0; 3],
            max: [1.0; 3],
            radius: 1.0,
            vertices: Vec::new(),
            indices: Vec::new(),
            levels: Vec::new(),
            left_out: 0,
            extras: Vec::new(),
            seams: Vec::new(),
            shapes: Vec::new(),
        };
        let height = |x: usize, z: usize| ((x * 7 + z * 13) % 11) as f32 * 0.031 - 0.1;
        for z in 0..side {
            for x in 0..side {
                let first = primitive.vertex_count() as u32;
                primitive.indices.extend([0, 2, 1, 1, 2, 3].map(|corner| first + corner));
                for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (cx, cz) = (x + dx, z + dz);
                    let mut vertex = [0u8; VERTEX];
                    let floats = [cx as f32 * 0.37, height(cx, cz), if cz == 0 { -0.0 } else { cz as f32 }];
                    let uvs = [cx as f32 * 0.25, f32::from_bits(0x7fc0_1234 * u32::from(cx == 3))];
                    for (at, value) in [0, 4, 8, 20, 24].into_iter().zip(floats.into_iter().chain(uvs)) {
                        vertex[at..at + 4].copy_from_slice(&value.to_le_bytes());
                    }
                    let normal = octahedral([0.1 * (x % 3) as f32, 0.9, 0.2]);
                    let tangent = [32_000i16 - (x % 5) as i16, (z % 7) as i16 - 3];
                    let sign = if x % 2 == 0 { 32767i16 } else { -32767 };
                    let halves = [normal[0], normal[1], tangent[0], tangent[1], sign, 0x1234];
                    for (at, value) in [12, 14, 16, 18, 28, 30].into_iter().zip(halves) {
                        vertex[at..at + 2].copy_from_slice(&value.to_le_bytes());
                    }
                    primitive.vertices.extend(vertex);
                }
            }
        }
        let count = primitive.indices.len() as u32;
        primitive.levels =
            vec![Level { first: 0, count, error: 0.0 }, Level { first: count - 6, count: 6, error: 0.5 }];
        let values = (0..primitive.vertex_count() * 3).map(|at| at as f32 * -0.1).collect();
        primitive.extras.push(Extra { name: "_WIND".into(), width: 3, values });
        Model { meshes: vec![Mesh { name: "sheet".into(), primitives: vec![primitive] }], ..Model::default() }
    }

    #[test]
    fn every_bit_of_a_primitive_comes_back_in_its_order_and_its_seams_are_worked_out_again() {
        // The larger has more vertices than two bytes count.
        for side in [1, 9, 130] {
            let mut model = sheet(side);
            crate::hull::seams(&mut model.meshes[0]);
            let bytes = model.to_bytes();
            let back = Model::from_bytes(&bytes).unwrap();
            let (was, is) = (&model.meshes[0].primitives[0], &back.meshes[0].primitives[0]);
            assert!(was.vertices == is.vertices, "{side}: the vertices are other bytes");
            assert!(was.seams == is.seams && (side == 1 || !is.seams.is_empty()), "{side}: other seams");
            assert!((&was.indices, &was.extras, &was.levels) == (&is.indices, &is.extras, &is.levels));
            assert_eq!(back.to_bytes(), bytes);
            // Cut anywhere, it is refused, never a wrong read or a stop.
            for cut in (0..bytes.len()).step_by(1 + bytes.len() / 300) {
                assert!(Model::from_bytes(&bytes[..cut]).is_err(), "{side}: cut at {cut}");
            }
        }
    }

    #[test]
    fn a_place_or_an_index_past_the_primitive_s_own_is_refused() {
        let model = sheet(2);
        let bytes = model.to_bytes();
        // After the head (20 and 16 of the mesh's), the primitive's 8, 28, 20 and two levels.
        let indices = 20 + 16 + 56 + 24;
        let mut wrong = bytes.clone();
        wrong[indices] = 200;
        assert!(Model::from_bytes(&wrong).unwrap_err().contains("an index or a level"));
        let back = indices + 24 * 2 + 4;
        let mut wrong = bytes;
        wrong[back] = 9;
        assert!(Model::from_bytes(&wrong).unwrap_err().contains("a place the primitive does not have"));
    }

    #[test]
    fn a_model_of_version_6_is_read_as_it_was() {
        let model = sheet(3);
        let primitive = &model.meshes[0].primitives[0];
        let mut out = Writer(b"VMSH".to_vec());
        out.words(&[6, 1, 0, 0]);
        out.text("sheet");
        out.words(&[1, u32::MAX, primitive.flags]);
        out.floats(&[0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
        out.words(&[36, 54, 2, 2, 0, 0, 54, 0, 48, 6]);
        out.floats(&[0.5]);
        out.0.extend(&primitive.vertices);
        primitive.indices.iter().for_each(|index| out.0.extend((*index as u16).to_le_bytes()));
        out.words(&[1]);
        out.text("_WIND");
        out.words(&[3]);
        out.floats(&primitive.extras[0].values);
        out.words(&[1, 5, 0xffff_0002, 0]);
        let read = Model::from_bytes(&out.0).unwrap();
        let read = &read.meshes[0].primitives[0];
        assert!(read.vertices == primitive.vertices && read.indices == primitive.indices);
        assert_eq!((&read.levels, &read.extras), (&primitive.levels, &primitive.extras));
        assert_eq!(read.seams, vec![(5, [2, -1])]);
    }
}
