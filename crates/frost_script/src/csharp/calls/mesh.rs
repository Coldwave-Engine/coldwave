//! `Mesh.Make` and `Mesh.Rewrite` (calls 88 and 89), as Luau's `mesh.make` and
//! `mesh.rewrite`: one record of the write buffer each, the mesh's name a text and its
//! lists after it in the arena, each number its 32 bits in two units, low first. The world
//! takes the mesh when the step returns, as every write of a C# step.
use frost_core::{Built, World};

use super::{queue::Record, Calls, Change};

/// A mesh's name and what it is to become.
#[derive(Clone, Debug)]
pub(crate) enum Meshed {
    /// `Mesh.Make`: the whole mesh.
    Made(String, Built),
    /// `Mesh.Rewrite`: the corners' new places and normals.
    Rewritten(String, Vec<[f32; 3]>, Vec<[f32; 3]>),
}

/// Reads `count` words from `arena` at `*at`, moving past them.
fn words<'a>(arena: &'a [u16], at: &mut usize, count: f64) -> Option<impl Iterator<Item = u32> + 'a> {
    let count = count as usize;
    let end = at.checked_add(count.checked_mul(2)?)?;
    let units = arena.get(*at..end)?;
    *at = end;
    Some(units.as_chunks::<2>().0.iter().map(|[low, high]| u32::from(*low) | (u32::from(*high) << 16)))
}

/// Three, or two, numbers at a time: a list that is not whole is refused in words.
fn grouped<const N: usize>(
    call: &str,
    what: &str,
    numbers: impl Iterator<Item = u32>,
    float: bool,
) -> Result<Vec<[f32; N]>, String> {
    let numbers: Vec<u32> = numbers.collect();
    if !numbers.len().is_multiple_of(N) {
        return Err(format!(
            "`{call}` was given {} numbers in `{what}`, which is not {N} a corner",
            numbers.len()
        ));
    }
    Ok(numbers
        .as_chunks::<N>()
        .0
        .iter()
        .map(|group| group.map(|n| if float { f32::from_bits(n) } else { n as f32 }))
        .collect())
}

impl Calls {
    /// Takes a `Mesh.Make` or `Mesh.Rewrite` record: see the top of this file.
    pub(super) fn mesh_written(
        &mut self,
        world: &World,
        record: &Record,
        arena: &[u16],
        name: String,
    ) -> Result<(), String> {
        let call = if record.op == 88 { "Mesh.Make" } else { "Mesh.Rewrite" };
        if !crate::rules::spatial(world) {
            return Err(format!("`{call}{}", crate::rules::FLAT));
        }
        let bad = || "the C# write buffer has an invalid mesh: rebuild the scripts".to_owned();
        let mut at = record.handle as usize;
        let points = grouped::<3>(call, "points", words(arena, &mut at, record.a).ok_or_else(bad)?, true)?;
        let triangles: Vec<u32> = words(arena, &mut at, record.b).ok_or_else(bad)?.collect();
        let normals = grouped::<3>(call, "normals", words(arena, &mut at, record.c).ok_or_else(bad)?, true)?;
        let meshed = if record.op == 89 {
            Meshed::Rewritten(name, points, normals)
        } else {
            let uvs = grouped::<2>(call, "uvs", words(arena, &mut at, record.d).ok_or_else(bad)?, true)?;
            let colors: Vec<u32> = words(arena, &mut at, record.e).ok_or_else(bad)?.collect();
            if !triangles.len().is_multiple_of(3) {
                return Err(format!(
                    "`{call}` was given {} corners in `triangles`, which is not three a triangle",
                    triangles.len()
                ));
            }
            if let Some(wrong) = colors.iter().find(|color| **color > 0xff_ffff) {
                return Err(format!(
                    "`{call}` needs each of `colors` to be a colour, 0xRRGGBB, and {} is not",
                    *wrong as i32
                ));
            }
            let triangles = triangles.as_chunks::<3>().0.to_vec();
            Meshed::Made(name, Built { points, triangles, normals, uvs, colors })
        };
        self.change(Change::Mesh(Box::new(meshed)), record.line);
        Ok(())
    }
}

/// Does a `Mesh.Make` or `Mesh.Rewrite` when the step returns.
pub(super) fn apply(world: &mut World, meshed: Meshed) -> Result<(), String> {
    match meshed {
        Meshed::Made(name, built) => world.make_mesh(&name, built),
        Meshed::Rewritten(name, points, normals) => world.rewrite_mesh(&name, &points, &normals),
    }
}
