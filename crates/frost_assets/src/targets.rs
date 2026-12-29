//! The shapes of a glTF model (its morph targets, a modeller's shape keys): what the cook
//! reads of them. A target moves some corners of a primitive when it has a weight. Targets
//! of one name are one shape whichever mesh they are on (a smile moves the face, the lashes
//! and the teeth together), so a model has one list of shapes, by name ([`Names`]).
//!
//! A primitive keeps of each shape the corners it moves and no others
//! ([`crate::mesh::Moves`]), each move as whole numbers of a step of the shape's own: a
//! corner that moves by less than a 32,767th of what the shape moves most does not move. A
//! target that says no normals (most exporters leave them out) is given them: the change
//! between the smoothed normals of its corners before and after.
//!
//! The weights a file gives its targets at rest are in the corners once read, so a shape's
//! weight counts from there. That rest is a node's own: a mesh two nodes draw with other weights
//! is a mesh each, and targets of one name with other weights are a shape each, of that name. A
//! face weighs every shape of the name, each from its own rest; a clip weighs those of the node
//! it moves. Two targets of one name and one weight in a mesh are one shape, which moves a
//! corner by both.

use serde_json::Value;

use crate::gltf::{floats, list, Gltf, Mesh, Placed, Primitive};
use crate::mesh::{Moved, Moves};
use crate::model::turn;
use crate::tangents::{cross, sub, unit};

/// The most shapes a model has: a row of the picture the device reads them from.
pub(crate) const MOST: usize = 1024;

/// One target of a primitive: the shape it is part of, and how it moves each corner and
/// changes its normal (empty where the file says no normals).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Target {
    pub shape: u32,
    pub places: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

/// The shapes of a file, and which of them the targets of what it draws are.
#[derive(Clone, Debug, Default)]
pub(crate) struct Names {
    /// Each shape: its name, and what it weighs at rest, from which its weight counts.
    pub(crate) shapes: Vec<(String, f32)>,
    /// By mesh: the shape each target is, by its place in `shapes`, where no node says other
    /// weights.
    meshes: Vec<Vec<u32>>,
    /// By node: the same for the mesh it draws.
    nodes: Vec<Option<Vec<u32>>>,
    /// How many shapes the file has past [`MOST`]: a target's of a place past `shapes` is one.
    past: usize,
}

impl Names {
    /// The shape each target of `mesh` is where `node` draws it.
    pub(crate) fn of(&self, mesh: usize, node: Option<usize>) -> &[u32] {
        let own = node.and_then(|node| self.nodes.get(node)?.as_ref());
        own.or_else(|| self.meshes.get(mesh)).map_or(&[], Vec::as_slice)
    }

    /// The shapes left out for want of room, in words.
    pub(crate) fn lost(&self) -> Option<String> {
        (self.past > 0).then(|| {
            format!(
                "it has {} shapes (morph targets), and the last {} are not read: a model has at most {MOST}; export the ones the game shows",
                self.shapes.len() + self.past,
                self.past
            )
        })
    }

    /// The shape called `name` that weighs `rest` at rest, a new one when it is the first.
    fn shape(&mut self, name: &str, rest: f32) -> u32 {
        let known = self.shapes.iter().position(|(known, weight)| known == name && *weight == rest);
        let at = known.unwrap_or_else(|| {
            self.shapes.push((name.to_owned(), rest));
            self.shapes.len() - 1
        });
        at as u32
    }
}

/// The shapes `root` names: a target by its mesh's `extras.targetNames` (or its first
/// primitive's), else `MESH N`; the first [`MOST`] of them.
pub(crate) fn names(root: &Value) -> Names {
    let nodes = list(root, "nodes");
    let mut out = Names { nodes: vec![None; nodes.len()], ..Names::default() };
    for (at, mesh) in list(root, "meshes").iter().enumerate() {
        let parts = list(mesh, "primitives");
        let count = parts.iter().map(|part| list(part, "targets").len()).max().unwrap_or(0);
        let named = |of: &Value| of["extras"]["targetNames"].as_array().cloned();
        let named = named(mesh).or_else(|| parts.first().and_then(named)).unwrap_or_default();
        let called = mesh["name"].as_str().map_or_else(|| format!("mesh {at}"), str::to_owned);
        let name = |target: usize| {
            let name = named.get(target).and_then(Value::as_str).filter(|name| !name.is_empty());
            name.map_or_else(|| format!("{called} {target}"), str::to_owned)
        };
        let names: Vec<String> = (0..count).map(name).collect();
        let mut shapes = |of: &Value| -> Vec<u32> {
            names.iter().zip(weights(of, count)).map(|(name, rest)| out.shape(name, rest)).collect()
        };
        // The mesh's own weights are no shapes of the model where every node says others.
        let draws = |node: &Value| node["mesh"].as_u64() == Some(at as u64);
        let own = |node: &Value| !list(node, "weights").is_empty();
        let drawn = || nodes.iter().enumerate().filter(|(_, node)| draws(node));
        let mesh = match drawn().next().is_none() || drawn().any(|(_, node)| !own(node)) {
            true => shapes(mesh),
            false => Vec::new(),
        };
        let nodes: Vec<(usize, Vec<u32>)> =
            drawn().filter(|(_, node)| own(node)).map(|(node, said)| (node, shapes(said))).collect();
        nodes.into_iter().for_each(|(node, shapes)| out.nodes[node] = Some(shapes));
        out.meshes.push(mesh);
    }
    out.past = out.shapes.len().saturating_sub(MOST);
    out.shapes.truncate(MOST);
    out
}

/// The `count` weights a mesh or a node says, 0 for one left out.
fn weights(of: &Value, count: usize) -> Vec<f32> {
    let said = list(of, "weights");
    (0..count).map(|at| said.get(at).and_then(Value::as_f64).unwrap_or(0.0) as f32).collect()
}

/// The targets of `primitive`, a part of a mesh, for its `corners` corners: which shape each is
/// says who draws it ([`settle`]). And what of them does not read, one sentence each: a target
/// whose places do not moves nothing, one whose normals do not is given them.
pub(crate) fn read(
    root: &Value,
    buffers: &[Vec<u8>],
    primitive: &Value,
    corners: usize,
) -> (Vec<Target>, Vec<String>) {
    let read = |target: &Value, name: &str| -> Result<Vec<[f32; 3]>, String> {
        let Some(at) = target[name].as_u64() else { return Ok(Vec::new()) };
        let flat = floats(root, buffers, at as usize, 3)?;
        match flat.len() == corners * 3 && flat.iter().all(|value| value.is_finite()) {
            true => Ok(flat.as_chunks::<3>().0.to_vec()),
            false => Err("it does not have one place a vertex".to_owned()),
        }
    };
    let mut lost = Vec::new();
    let targets = list(primitive, "targets").iter().enumerate().map(|(at, target)| {
        let still = Target { shape: 0, places: vec![[0.0; 3]; corners], normals: Vec::new() };
        let mut out = match read(target, "POSITION") {
            Ok(places) if places.is_empty() => still,
            Ok(places) => Target { places, ..still },
            Err(why) => {
                lost.push(format!(
                    "the POSITION of morph target {at} is not read, {why}: it moves nothing here"
                ));
                return still;
            }
        };
        match read(target, "NORMAL") {
            Ok(normals) => out.normals = normals,
            Err(why) => {
                lost.push(format!("the NORMAL of morph target {at} is not read, {why}: it is made anew"))
            }
        }
        out
    });
    (targets.collect(), lost)
}

/// Has the corners of every mesh drawn stand where its shapes' weights at rest put them where it
/// is drawn, a mesh for each way it is weighed; and says what each shape weighs then.
pub(crate) fn settle(gltf: &mut Gltf, names: &Names) {
    gltf.rest = names.shapes.iter().map(|(_, rest)| *rest).collect();
    let mut settled: Vec<(usize, &[u32], usize)> = Vec::new();
    for placed in &mut gltf.placed {
        let (mesh, of) = (placed.mesh, names.of(placed.mesh, placed.node));
        if of.is_empty() {
            continue;
        }
        let known = settled.iter().find(|(known, shapes, _)| *known == mesh && *shapes == of);
        placed.mesh = known.map(|(_, _, at)| *at).unwrap_or_else(|| {
            let mut at = mesh;
            if settled.iter().any(|(known, ..)| *known == mesh) {
                // As it was read: the first is stood only once all are known.
                at = gltf.meshes.len();
                gltf.meshes.push(gltf.meshes[mesh].clone());
            }
            settled.push((mesh, of, at));
            at
        });
    }
    for (_, of, at) in settled {
        for primitive in &mut gltf.meshes[at].primitives {
            primitive.targets.iter_mut().zip(of).for_each(|(target, shape)| target.shape = *shape);
            primitive.targets.retain(|target| (target.shape as usize) < gltf.rest.len());
            stand(primitive, &gltf.rest);
            primitive.targets = joined(std::mem::take(&mut primitive.targets));
        }
    }
}

/// Adds `much` of `by` to `to`, corner by corner.
fn add(to: &mut [[f32; 3]], by: &[[f32; 3]], much: f32) {
    for (at, by) in to.iter_mut().zip(by) {
        *at = std::array::from_fn(|c| at[c] + by[c] * much);
    }
}

/// Moves the corners of `primitive` as much as each of its targets' shapes weighs at `rest`, and
/// turns their normals: by what a target says of them, else by how the smoothed ones change.
fn stand(primitive: &mut Primitive, rest: &[f32]) {
    let Primitive { positions, normals, targets, indices, .. } = primitive;
    for target in targets.iter() {
        let weight = rest[target.shape as usize];
        if weight == 0.0 {
            continue;
        }
        if !target.normals.is_empty() || normals.is_empty() {
            add(positions, &target.places, weight);
            add(normals, &target.normals, weight);
            continue;
        }
        let before = positions.clone();
        add(positions, &target.places, weight);
        let whole =
            Whole { positions: &before, normals: &[], triangles: &indices[..], origin: &[], flat: false };
        let (was, now) = (smooth(&before, &whole), smooth(positions, &whole));
        for (normal, (was, now)) in normals.iter_mut().zip(was.into_iter().zip(now)) {
            if was != now {
                *normal = unit(std::array::from_fn(|c| normal[c] + now[c] - was[c]), *normal);
            }
        }
    }
}

/// `targets` with those of one shape made one: together they move a corner by both. Its normals
/// are made anew where one of them says none.
fn joined(targets: Vec<Target>) -> Vec<Target> {
    let mut out: Vec<Target> = Vec::with_capacity(targets.len());
    for target in targets {
        let Some(same) = out.iter_mut().find(|known| known.shape == target.shape) else {
            out.push(target);
            continue;
        };
        add(&mut same.places, &target.places, 1.0);
        match target.normals.is_empty() {
            true => same.normals.clear(),
            false => add(&mut same.normals, &target.normals, 1.0),
        }
    }
    out
}

/// How one shape moves the corners of a primitive the cook placed: a place and a change of
/// normal each.
pub(crate) struct Change {
    shape: u32,
    corners: Vec<([f32; 3], [f32; 3])>,
}

/// The primitive as the cook has it before it is welded: where its corners are, their
/// normals, its triangles, the corner of the source each came from, and whether its normals
/// are its triangles' own.
pub(crate) struct Whole<'a> {
    pub(crate) positions: &'a [[f32; 3]],
    pub(crate) normals: &'a [[f32; 3]],
    pub(crate) triangles: &'a [u32],
    pub(crate) origin: &'a [usize],
    pub(crate) flat: bool,
}

/// What `source`'s targets do to `whole`, placed by the `columns` of its node's matrix, its
/// normals by `normal`'s.
pub(crate) fn changes(
    source: &Primitive,
    whole: &Whole<'_>,
    (columns, normal): (&[[f32; 3]; 3], &[[f32; 3]; 3]),
) -> Vec<Change> {
    let change = |target: &Target| {
        let places: Vec<[f32; 3]> =
            whole.origin.iter().map(|from| turn(columns, target.places[*from])).collect();
        let moved: Vec<[f32; 3]> =
            whole.positions.iter().zip(&places).map(|(p, d)| std::array::from_fn(|c| p[c] + d[c])).collect();
        let normals: Vec<[f32; 3]> = if whole.flat {
            let faces = whole.triangles.as_chunks::<3>().0.iter().flat_map(|three| {
                let [a, b, c] = three.map(|at| moved[at as usize]);
                [unit(cross(sub(b, a), sub(c, a)), whole.normals[three[0] as usize]); 3]
            });
            faces.zip(whole.normals).map(|(now, was)| sub(now, *was)).collect()
        } else if target.normals.is_empty() {
            let (was, now) = (smooth(whole.positions, whole), smooth(&moved, whole));
            now.into_iter().zip(was).map(|(now, was)| sub(now, was)).collect()
        } else {
            let given = whole.origin.iter().zip(whole.normals).map(|(from, was)| {
                let (n, d) = (source.normals[*from], target.normals[*from]);
                if d == [0.0; 3] {
                    return [0.0; 3];
                }
                sub(unit(turn(normal, std::array::from_fn(|c| n[c] + d[c])), *was), *was)
            });
            given.collect()
        };
        Change { shape: target.shape, corners: places.into_iter().zip(normals).collect() }
    };
    source.targets.iter().map(change).collect()
}

/// The smoothed normal of each corner of `whole`, its corners at `at`: its triangles' own
/// about its place at rest, the larger the more, added.
fn smooth(at: &[[f32; 3]], whole: &Whole<'_>) -> Vec<[f32; 3]> {
    let (places, count) =
        crate::hull::places(whole.positions.len(), |corner| whole.positions[corner].map(f32::to_bits));
    let mut sums = vec![[0.0f32; 3]; count];
    for three in whole.triangles.as_chunks::<3>().0 {
        let [a, b, c] = three.map(|corner| at[corner as usize]);
        let face = cross(sub(b, a), sub(c, a));
        for corner in three {
            let sum = &mut sums[places[*corner as usize] as usize];
            *sum = std::array::from_fn(|c| sum[c] + face[c]);
        }
    }
    places.iter().map(|place| unit(sums[*place as usize], [0.0; 3])).collect()
}

impl Change {
    /// What tells the corner `at` from another the shape moves otherwise: nothing for one it
    /// leaves alone.
    pub(crate) fn key(&self, at: usize, out: &mut Vec<u8>) {
        let (place, normal) = self.corners[at];
        if place != [0.0; 3] || normal != [0.0; 3] {
            out.extend(self.shape.to_le_bytes());
            out.extend(place.iter().chain(&normal).flat_map(|value| value.to_le_bytes()));
        }
    }

    /// What the primitive keeps of it, `kept` being the corner each of its vertices is. None
    /// for a shape that moves none of them.
    pub(crate) fn moves(&self, kept: &[usize]) -> Option<Moves> {
        let most = kept.iter().flat_map(|at| self.corners[*at].0).fold(0.0f32, |most, c| most.max(c.abs()));
        let step = if most > 0.0 { most / 32767.0 } else { 1.0 };
        let corners = kept.iter().enumerate().filter_map(|(vertex, at)| {
            let (place, normal) = self.corners[*at];
            let place = place.map(|c| (c / step).round() as i16);
            let normal = normal.map(|c| (c * 127.0).round().clamp(-127.0, 127.0) as i8);
            (place != [0; 3] || normal != [0; 3]).then_some(Moved { at: vertex as u32, place, normal })
        });
        let moves = Moves { shape: self.shape, step, corners: corners.collect() };
        (!moves.corners.is_empty()).then_some(moves)
    }
}

/// The joint each shape is part of, by the shapes' order: the one that holds the most of
/// what it moves, as [`crate::rig::Rig`]'s nodes; a mesh with no skin's own node. What a
/// layer from a joint down takes.
pub(crate) fn joints(meshes: &[Mesh], placed: &[Placed], rig: &crate::rig::Rig, shapes: usize) -> Vec<usize> {
    let mut held: Vec<std::collections::BTreeMap<usize, f32>> = vec![Default::default(); shapes];
    for (placed, drawn) in placed.iter().zip(&rig.drawn) {
        let Some(node) = drawn.node else { continue };
        let skin = drawn.skin.and_then(|skin| rig.skins.get(skin));
        for primitive in &meshes[placed.mesh].primitives {
            let extra = |name: &str| primitive.extras.iter().find(|(known, ..)| known == name);
            let bound = extra("JOINTS_0").zip(extra("WEIGHTS_0")).zip(skin);
            for target in &primitive.targets {
                let held = &mut held[target.shape as usize];
                for (at, by) in target.places.iter().enumerate() {
                    let long = by.iter().map(|c| c.abs()).sum::<f32>();
                    if long == 0.0 {
                        continue;
                    }
                    let Some(((joints, weights), skin)) = bound else {
                        *held.entry(node).or_default() += long;
                        continue;
                    };
                    for k in at * 4..at * 4 + 4 {
                        if let Some(joint) = skin.joints.get(joints.2[k] as usize) {
                            *held.entry(*joint).or_default() += long * weights.2[k];
                        }
                    }
                }
            }
        }
    }
    held.iter()
        .map(|held| {
            let most = held.iter().fold(
                (0, 0.0f32),
                |most, (node, held)| {
                    if *held > most.1 {
                        (*node, *held)
                    } else {
                        most
                    }
                },
            );
            most.0
        })
        .collect()
}
