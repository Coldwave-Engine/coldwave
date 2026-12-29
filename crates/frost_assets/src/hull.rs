//! The normals an outline's hull is pushed out along. An outline is the mesh drawn again,
//! its faces turned away from the eye only, each corner pushed out along its normal. Where
//! the mesh has a hard edge (a box's corner, a blade's rim) the corners at one place have
//! other normals, and pushed apart they leave a gap in the line. So each corner is pushed
//! along its smoothed normal: the normals of every corner of its mesh at its place, each
//! once, added and made one long. A corner alone at its place, or whose neighbours there
//! all share its normal, is smoothed as it is, and is not written down; the others are a
//! primitive's seams (`mesh.rs`). Worked out once, by the cook, in a fixed order, so the
//! same model has the same seams on every machine.

use crate::mesh::{from_octahedral, octahedral, Mesh, VERTEX};

/// Fills each primitive's seams of `mesh`, from its vertices' places and normals: those
/// of all its primitives together, which a hard edge between two materials divides too.
/// Corners at one place are those whose place is the same bits.
pub fn seams(mesh: &mut Mesh) {
    // Each corner's place and normal, by primitive and vertex.
    let corner = |vertex: &[u8; VERTEX]| {
        let word = |at: usize| u32::from_le_bytes(vertex[at..at + 4].try_into().expect("four bytes"));
        let short = |at: usize| i16::from_le_bytes([vertex[at], vertex[at + 1]]);
        ([word(0), word(4), word(8)], [short(12), short(14)])
    };
    let corners: Vec<([u32; 3], [i16; 2])> = mesh
        .primitives
        .iter()
        .flat_map(|primitive| primitive.vertices.as_chunks::<VERTEX>().0.iter().map(corner))
        .collect();
    let mut found = smoothed(&corners).into_iter().peekable();
    let mut first = 0u32;
    for primitive in &mut mesh.primitives {
        let count = (primitive.vertices.len() / VERTEX) as u32;
        primitive.seams.clear();
        while let Some((at, normal)) = found.next_if(|(at, _)| *at < first + count) {
            primitive.seams.push((at - first, normal));
        }
        first += count;
    }
}

/// The seams of a mesh given as each corner's place and normal (a mesh a script builds,
/// `mesh.make`), worked out as the cook works out a model's: each normal as the cook keeps
/// it, so a script's mesh and a model of the same corners have the same seams. Into
/// `into`, over what it held, as (corner, smoothed normal one long).
pub fn seams_of(places: &[[f32; 3]], normals: &[[f32; 3]], into: &mut Vec<(u32, [f32; 3])>) {
    let corners: Vec<([u32; 3], [i16; 2])> = places
        .iter()
        .enumerate()
        .map(|(at, place)| {
            let normal = normals.get(at).copied().unwrap_or([0.0, 1.0, 0.0]);
            (place.map(f32::to_bits), octahedral(normal))
        })
        .collect();
    into.clear();
    into.extend(smoothed(&corners).into_iter().map(|(at, normal)| (at, from_octahedral(normal))));
}

/// Of `corners` (each one's place, as bits, and its normal, as the cook keeps it), those
/// whose smoothed normal is not their own, in order, with that normal: the one algorithm
/// of the cook's seams and a script mesh's.
fn smoothed(corners: &[([u32; 3], [i16; 2])]) -> Vec<(u32, [i16; 2])> {
    let (ids, count) = places(corners.len(), |at| corners[at].0);
    // The corners at each place, one place after another.
    let mut starts = vec![0u32; count + 1];
    ids.iter().for_each(|place| starts[*place as usize + 1] += 1);
    (0..count).for_each(|place| starts[place + 1] += starts[place]);
    let mut normals = vec![[0i16; 2]; corners.len()];
    let mut next = starts.clone();
    for (place, (_, normal)) in ids.iter().zip(corners) {
        let at = &mut next[*place as usize];
        normals[*at as usize] = *normal;
        *at += 1;
    }
    let mut group = Vec::new();
    let smoothed: Vec<Option<[i16; 2]>> = (0..count)
        .map(|place| {
            let here = &normals[starts[place] as usize..starts[place + 1] as usize];
            if here.iter().all(|normal| *normal == here[0]) {
                return None;
            }
            // Each normal once, added in one order whatever order the corners come in.
            group.clear();
            group.extend_from_slice(here);
            group.sort_unstable();
            group.dedup();
            let mut sum = [0.0f32; 3];
            for normal in &group {
                let n = from_octahedral(*normal);
                (0..3).for_each(|axis| sum[axis] += n[axis]);
            }
            let long = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
            // Normals that undo each other (the two faces of a sheet) have no way out together.
            (long > 1e-3).then(|| octahedral(sum.map(|value| value / long)))
        })
        .collect();
    let own = ids.iter().zip(corners).enumerate();
    own.filter_map(|(at, (place, (_, own)))| {
        smoothed[*place as usize].filter(|normal| normal != own).map(|normal| (at as u32, normal))
    })
    .collect()
}

/// Which place each of `count` corners is at, places counted in the order they first come,
/// and how many there are: those of the same bits are one.
pub(crate) fn places(count: usize, place: impl Fn(usize) -> [u32; 3]) -> (Vec<u32>, usize) {
    // A table of (first corner there, its place), found by the place's bits mixed.
    let size = (count * 2).next_power_of_two();
    let mut table = vec![(u32::MAX, 0u32); size];
    let mut found = 0u32;
    let ids = (0..count)
        .map(|at| {
            let here = place(at);
            let mixed = here.iter().fold(0u64, |sum, word| {
                (sum ^ u64::from(*word)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
            });
            let mut slot = mixed as usize & (size - 1);
            loop {
                match table[slot] {
                    (u32::MAX, _) => {
                        table[slot] = (at as u32, found);
                        found += 1;
                        return found - 1;
                    }
                    (first, id) if place(first as usize) == here => return id,
                    _ => slot = (slot + 1) & (size - 1),
                }
            }
        })
        .collect();
    (ids, found as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{flags, Level, Primitive};

    fn vertex(at: [f32; 3], normal: [f32; 3]) -> [u8; VERTEX] {
        let mut bytes = [0u8; VERTEX];
        for (k, value) in at.iter().enumerate() {
            bytes[k * 4..k * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        let [x, y] = octahedral(normal);
        bytes[12..14].copy_from_slice(&x.to_le_bytes());
        bytes[14..16].copy_from_slice(&y.to_le_bytes());
        bytes
    }

    fn primitive(corners: &[([f32; 3], [f32; 3])]) -> Primitive {
        Primitive {
            material: None,
            flags: flags::NORMALS,
            min: [0.0; 3],
            max: [1.0; 3],
            radius: 1.0,
            vertices: corners.iter().flat_map(|(at, normal)| vertex(*at, *normal)).collect(),
            indices: vec![0, 1, 2],
            levels: vec![Level { first: 0, count: 3, error: 0.0 }],
            left_out: 0,
            extras: Vec::new(),
            seams: Vec::new(),
            shapes: Vec::new(),
        }
    }

    #[test]
    fn a_corner_of_three_faces_is_pushed_out_along_their_diagonal_and_a_smooth_one_as_it_is() {
        let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let corner = [1.0, 1.0, 1.0];
        let smooth = [0.6, 0.8, 0.0];
        // Two faces in one primitive and the third in another: a seam between materials.
        let mut mesh = Mesh {
            name: "box".into(),
            primitives: vec![
                primitive(&[(corner, x), (corner, y), ([5.0, 0.0, 0.0], smooth), ([5.0, 0.0, 0.0], smooth)]),
                primitive(&[(corner, z), ([1.0, 0.0, 0.0], z), ([0.0, 1.0, 0.0], z)]),
            ],
        };
        seams(&mut mesh);
        let diagonal = octahedral([1.0 / 3.0f32.sqrt(); 3]);
        assert_eq!(mesh.primitives[0].seams, vec![(0, diagonal), (1, diagonal)]);
        assert_eq!(mesh.primitives[1].seams, vec![(0, diagonal)]);
        let back = from_octahedral(diagonal);
        assert!(back.iter().all(|axis| (axis - 1.0 / 3.0f32.sqrt()).abs() < 1e-4), "{back:?}");
        // Again, the same: nothing is added twice.
        let before = mesh.clone();
        seams(&mut mesh);
        assert_eq!(mesh, before);
    }

    #[test]
    fn the_two_faces_of_a_sheet_keep_their_own_normals() {
        let at = [0.0, 0.0, 0.0];
        let mut mesh = Mesh {
            name: "sheet".into(),
            primitives: vec![primitive(&[(at, [0.0, 1.0, 0.0]), (at, [0.0, -1.0, 0.0])])],
        };
        seams(&mut mesh);
        assert!(mesh.primitives[0].seams.is_empty());
    }

    #[test]
    fn a_script_mesh_has_the_seams_a_model_of_the_same_corners_has() {
        let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let corners =
            [([1.0, 1.0, 1.0], x), ([1.0, 1.0, 1.0], y), ([0.0, 0.0, 0.0], z), ([1.0, 1.0, 1.0], z)];
        let mut mesh = Mesh {
            name: "corner".into(),
            primitives: vec![primitive(&corners[..2]), primitive(&corners[2..])],
        };
        seams(&mut mesh);
        let (places, normals): (Vec<_>, Vec<_>) = corners.iter().copied().unzip();
        let mut found = vec![(9, [0.0; 3])];
        seams_of(&places, &normals, &mut found);
        let cooked: Vec<(u32, [f32; 3])> = mesh
            .primitives
            .iter()
            .scan(0u32, |first, primitive| {
                let at = *first;
                *first += (primitive.vertices.len() / VERTEX) as u32;
                Some(primitive.seams.iter().map(move |(corner, n)| (at + corner, from_octahedral(*n))))
            })
            .flatten()
            .collect();
        assert_eq!(found, cooked);
        assert_eq!(found.iter().map(|(at, _)| *at).collect::<Vec<_>>(), vec![0, 1, 3]);
    }
}
