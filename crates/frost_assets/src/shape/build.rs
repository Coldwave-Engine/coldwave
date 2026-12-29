//! From a shape's surface to what the model importer reads: the triangles thinned to the
//! budget and to two coarser levels, each corner given its direction, its colour and the
//! bones that bend it, a primitive for each material, and the rig of the bones and sockets.
//!
//! A thinned triangle cuts through the surface between its corners, so what holds at a
//! corner is asked where the whole mesh's own triangles are, which lie on the surface: in
//! each that meets there, clear of the edge or the line the corner is on.

use super::contour::Raw;
use super::field::{Field, Own};
use super::thin::{Kind, Thinner, APART};
use super::{cross, dot, sub, unit, Shape, V3};
use crate::gltf::{Gltf, Material, Mesh, Placed, Primitive};
use crate::rig::{Drawn, Local, Node, Rig, Skin};

/// A move that takes the surface no farther than this share of the detail is free: the
/// flat of a box is two triangles however fine it was meshed.
const FREE: f64 = 0.05;
/// A coarser level is kept when it has at most this share of the level before.
const COARSER: f64 = 0.8;
/// The fewest triangles a coarser level is made with.
const FEWEST: usize = 100;
/// Two directions nearer than this (their dot product over it) are one: about 20 degrees.
const SAME: f64 = 0.94;
/// And nearer than this, the same way asked twice: under 3 degrees.
const EXACT: f64 = 0.999;
/// Two colours nearer than this in every part are one, and two lengths of hair.
const TINT: f64 = 0.04;
/// A place with this share of one paint has that paint alone.
const PURE: f64 = 0.99;

const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < TINT)
}

/// A side of the surface at a place: the way it faces, its colour and how long hair grows.
#[derive(Clone, Copy)]
struct Side {
    normal: V3,
    colour: [f64; 3],
    fur: f64,
}

/// What the surface is at one place of the mesh.
struct Seen {
    /// What the field says at the place itself.
    here: Side,
    /// And in each triangle of the whole mesh that meets there: the way the surface faces
    /// half way to the triangle's middle, and what the triangle is painted.
    beside: Vec<(Kind, Side)>,
    /// The bones that bend it, over all of those.
    bones: Vec<(usize, f64)>,
}

impl Seen {
    /// The side that a triangle painted `kind` and facing `face` shows at this place; `into`
    /// is the way the surface faces a little way into the triangle.
    fn side(&self, kind: Kind, face: Option<V3>, into: impl Fn() -> V3) -> Side {
        let mut alike: Vec<Side> =
            self.beside.iter().filter(|(of, _)| *of == kind).map(|(_, side)| *side).collect();
        // A triangle whose corner was moved here from another paint has the place's own.
        let Side { mut colour, mut fur, .. } = self.here;
        if !alike.is_empty() {
            let sum = alike.iter().fold([0.0; 3], |sum, side| add(sum, side.colour));
            let mean = sum.map(|part| part / alike.len() as f64);
            colour = if near(mean, colour) { colour } else { mean };
            let mean = alike.iter().map(|side| side.fur).sum::<f64>() / alike.len() as f64;
            fur = if (mean - fur).abs() < TINT { fur } else { mean };
        } else {
            alike = self.beside.iter().map(|(_, side)| *side).collect();
        }
        // The ways the surface faces here on the triangle's own side of any edge, each once:
        // the middle of them, or the field's own way at the place where it is that.
        let Some(face) = face else { return Side { normal: self.here.normal, colour, fur } };
        let mut all: Vec<V3> = alike.iter().map(|side| side.normal).collect();
        if all.iter().all(|way| dot(*way, face) < SAME) {
            // Its corner was moved here from that side, and no triangle of it was here before.
            all.push(into());
        }
        let nearer = |most: V3, next: V3| if dot(next, face) > dot(most, face) { next } else { most };
        let most = all.iter().copied().fold(self.here.normal, nearer);
        let mut ways: Vec<V3> = Vec::new();
        for way in all {
            if dot(way, most) > SAME && ways.iter().all(|known| dot(*known, way) < EXACT) {
                ways.push(way);
            }
        }
        let mean = unit(ways.into_iter().fold([0.0; 3], add)).unwrap_or(most);
        let normal = if dot(mean, self.here.normal) > EXACT { self.here.normal } else { mean };
        // Where the field turns within the triangle (a part thinner than a cell), the
        // triangle's own direction.
        Side { normal: if dot(face, normal) < APART { face } else { normal }, colour, fur }
    }
}

fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

/// One corner as it is written: a place of the mesh with a side of the surface there.
struct Corner {
    at: u32,
    side: Side,
}

/// One material's corners and triangles, level after level.
#[derive(Default)]
struct Part {
    corners: Vec<Corner>,
    indices: Vec<u32>,
    levels: Vec<(usize, f32)>,
}

struct Builder<'a> {
    shape: &'a Shape,
    field: &'a Field<'a>,
    raw: &'a Raw,
    /// Each place's triangles in the whole mesh, and what each triangle is painted.
    fans: &'a [Vec<u32>],
    kinds: &'a [Kind],
    detail: f64,
    /// What the surface is at each place of the mesh, asked once.
    seen: Vec<Option<Seen>>,
    /// Each place's corners written so far: the material's part and the corner in it.
    written: Vec<Vec<(usize, u32)>>,
    parts: Vec<Part>,
}

impl Builder<'_> {
    fn normal(&self, p: V3) -> V3 {
        self.field.normal(p, self.detail * 1e-3)
    }

    /// The colours of `owners`, each by its share.
    fn colour(&self, owners: &[Own]) -> [f64; 3] {
        owners.iter().fold([0.0; 3], |sum, own| {
            add(sum, self.shape.paints[own.paint].colour.map(|part| part * own.weight))
        })
    }

    /// How long hair grows on `owners`, each by its share.
    fn fur(&self, owners: &[Own]) -> f64 {
        owners.iter().map(|own| self.shape.paints[own.paint].fur * own.weight).sum()
    }

    /// What the surface is at the place `at` of the mesh.
    fn see(&self, at: u32) -> Seen {
        let place = self.raw.points[at as usize];
        let owners = self.field.owners(place);
        let here = Side { normal: self.normal(place), colour: self.colour(&owners), fur: self.fur(&owners) };
        let mut seen = Seen { here, beside: Vec::new(), bones: Vec::new() };
        for triangle in &self.fans[at as usize] {
            let (_, middle) = self.raw.places(self.raw.triangles[*triangle as usize]);
            let (owners, kind) = (self.field.owners(middle), self.kinds[*triangle as usize]);
            let (colour, fur) = match kind.paint.map(|paint| self.shape.paints[paint as usize]) {
                Some(paint) => (paint.colour, paint.fur),
                None => (self.colour(&owners), self.fur(&owners)),
            };
            let normal = self.normal(std::array::from_fn(|i| (place[i] + middle[i]) / 2.0));
            seen.beside.push((kind, Side { normal, colour, fur }));
            for own in &owners {
                let Some(bone) = own.bone else { continue };
                match seen.bones.iter_mut().find(|(known, _)| *known == bone) {
                    Some((_, weight)) => *weight += own.weight,
                    None => seen.bones.push((bone, own.weight)),
                }
            }
        }
        seen
    }

    /// Writes one level's triangles.
    fn level(&mut self, triangles: &[([u32; 3], Kind)], error: f64) {
        for (three, kind) in triangles {
            let ([a, b, c], middle) = self.raw.places(*three);
            let face = unit(cross(sub(b, a), sub(c, a)));
            let slot = kind.slot as usize;
            for corner in three {
                let at = *corner as usize;
                if self.seen[at].is_none() {
                    self.seen[at] = Some(self.see(*corner));
                }
                let into = || {
                    let place = self.raw.points[at];
                    let way = sub(middle, place);
                    let share = (0.5 * self.detail / dot(way, way).sqrt()).min(0.5);
                    self.normal(std::array::from_fn(|i| place[i] + way[i] * share))
                };
                let side = self.seen[at].as_ref().expect("seen above").side(*kind, face, into);
                // A corner written already at this place with this direction and colour is this one.
                let part = &mut self.parts[slot];
                let known = self.written[at].iter().find(|(of, index)| {
                    *of == slot && {
                        let known = part.corners[*index as usize].side;
                        dot(known.normal, side.normal) > SAME
                            && near(known.colour, side.colour)
                            && (known.fur - side.fur).abs() < TINT
                    }
                });
                let index = match known {
                    Some((_, index)) => *index,
                    None => {
                        part.corners.push(Corner { at: *corner, side });
                        let index = part.corners.len() as u32 - 1;
                        self.written[at].push((slot, index));
                        index
                    }
                };
                part.indices.push(index);
            }
        }
        for part in &mut self.parts {
            if part.levels.last().is_none_or(|(end, _)| *end < part.indices.len()) {
                part.levels.push((part.indices.len(), error as f32));
            }
        }
    }
}

/// The meshes, materials and rig of `shape`, whose surface is `raw`, as the model
/// importer takes a glTF file's; `name` is the mesh's.
pub(super) fn build(
    shape: &Shape,
    field: &Field,
    raw: Raw,
    detail: f64,
    name: &str,
) -> Result<(Gltf, Rig), String> {
    let fans = raw.fans();
    let kinds: Vec<Kind> = raw
        .triangles
        .iter()
        .map(|three| {
            let (paint, share) = field.paint(raw.places(*three).1);
            Kind { slot: shape.paints[paint].slot as u32, paint: (share > PURE).then_some(paint as u32) }
        })
        .collect();
    let mut builder = Builder {
        shape,
        field,
        raw: &raw,
        fans: &fans,
        kinds: &kinds,
        detail,
        seen: raw.points.iter().map(|_| None).collect(),
        written: vec![Vec::new(); raw.points.len()],
        parts: shape.slots.iter().map(|_| Part::default()).collect(),
    };
    let mut thinner = Thinner::new(&raw, &fans, &kinds);
    let error = thinner.thin(shape.triangles as usize, FREE * detail);
    let whole = thinner.left();
    builder.level(&whole, error);
    let mut before = whole.len();
    for share in [2, 4] {
        // A mesh already this small has no coarser level worth a second draw.
        if whole.len() / share < FEWEST {
            break;
        }
        let error = thinner.thin(whole.len() / share, 0.0);
        let level = thinner.left();
        if (level.len() as f64) <= COARSER * before as f64 {
            before = level.len();
            builder.level(&level, error);
        }
    }

    // Each place's bones: the four that hold it most, their shares adding to one.
    let skinned = !shape.bones.is_empty();
    let held = |place: u32| -> ([f32; 4], [f32; 4]) {
        let mut bones = builder.seen[place as usize].as_ref().map_or(Vec::new(), |seen| seen.bones.clone());
        bones.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        bones.truncate(4);
        let sum: f64 = bones.iter().map(|(_, weight)| weight).sum();
        let (mut joints, mut weights) = ([0.0; 4], [0.0; 4]);
        for (slot, (bone, weight)) in bones.iter().enumerate() {
            (joints[slot], weights[slot]) = (*bone as f32, (weight / sum) as f32);
        }
        if bones.is_empty() {
            weights[0] = 1.0;
        }
        (joints, weights)
    };

    let mut gltf = Gltf::default();
    let mut mesh = Mesh { name: name.to_owned(), primitives: Vec::new() };
    for (slot, part) in builder.parts.iter().enumerate() {
        if part.indices.is_empty() {
            continue;
        }
        let said = &shape.slots[slot];
        let lit = said.glow > 0.0;
        gltf.materials.push(Material {
            name: said.name.clone(),
            base_colour: [1.0; 4],
            metallic: said.metal as f32,
            roughness: said.rough as f32,
            emissive: if lit { said.colour.map(|c| c as f32) } else { [0.0; 3] },
            base_colour_texture: None,
            metallic_roughness_texture: None,
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            emissive_strength: if lit { said.glow as f32 } else { 1.0 },
            alpha_mode: "OPAQUE".to_owned(),
            alpha_cutoff: 0.5,
            double_sided: false,
            uv: crate::mesh::NO_TRANSFORM,
        });
        let mut colours = Vec::with_capacity(part.corners.len() * 4);
        let (mut joints, mut weights) = (Vec::new(), Vec::new());
        for corner in &part.corners {
            colours.extend(corner.side.colour.map(|c| c as f32));
            colours.push(corner.side.fur as f32);
            if skinned {
                let (j, w) = held(corner.at);
                joints.extend(j);
                weights.extend(w);
            }
        }
        let mut extras = vec![("COLOR_0".to_owned(), 4, colours)];
        if skinned {
            extras.push(("JOINTS_0".to_owned(), 4, joints));
            extras.push(("WEIGHTS_0".to_owned(), 4, weights));
        }
        mesh.primitives.push(Primitive {
            positions: part
                .corners
                .iter()
                .map(|corner| raw.points[corner.at as usize].map(|x| x as f32))
                .collect(),
            normals: part.corners.iter().map(|corner| corner.side.normal.map(|x| x as f32)).collect(),
            tangents: Vec::new(),
            uvs: Vec::new(),
            extras,
            indices: part.indices.clone(),
            material: Some(gltf.materials.len() - 1),
            levels: part.levels.clone(),
            targets: Vec::new(),
        });
    }
    gltf.meshes.push(mesh);

    let rig = rig(shape, name);
    let node = skinned.then(|| rig.nodes.len() - 1);
    gltf.placed.push(Placed { mesh: 0, node, name: name.to_owned(), matrix: IDENTITY });
    Ok((gltf, rig))
}

/// The rig of a shape's bones and sockets: a node a bone, then a node a socket, then the
/// node that draws the mesh `name`, bent by one skin of every bone. Nothing for a shape
/// with no bone.
pub(super) fn rig(shape: &Shape, name: &str) -> Rig {
    let mut rig = Rig::default();
    if !shape.bones.is_empty() {
        let place = |at: V3, under: Option<usize>, turn: [f32; 4]| Local::Parts {
            t: sub(at, under.map_or([0.0; 3], |up| shape.bones[up].at)).map(|x| x as f32),
            r: turn,
            s: [1.0; 3],
        };
        for bone in &shape.bones {
            rig.nodes.push(Node {
                name: bone.name.clone(),
                parent: bone.parent,
                rest: place(bone.at, bone.parent, [0.0, 0.0, 0.0, 1.0]),
            });
        }
        for socket in &shape.sockets {
            let under = socket.bone.or(Some(0));
            rig.nodes.push(Node {
                name: socket.name.clone(),
                parent: under,
                rest: place(socket.at, under, quaternion(socket.turn)),
            });
        }
        let name = super::text::unnamed(name, &shape.bones, &shape.sockets);
        rig.nodes.push(Node { name, parent: None, rest: Local::Matrix(IDENTITY) });
        rig.drawn.push(Drawn { node: Some(rig.nodes.len() - 1), skin: Some(0) });
        let inverse = shape.bones.iter().map(|bone| {
            let mut m = IDENTITY;
            (m[12], m[13], m[14]) = (-bone.at[0] as f32, -bone.at[1] as f32, -bone.at[2] as f32);
            m
        });
        rig.skins.push(Skin { joints: (0..shape.bones.len()).collect(), inverse: inverse.collect() });
    }
    rig
}

/// A scene's `turn` (degrees about y, then its own x, then its own z) as a quaternion, x y z w.
pub(crate) fn quaternion([x, y, z]: V3) -> [f32; 4] {
    let about = |axis: usize, degrees: f64| {
        let (s, c) = super::sin_cos(degrees / 2.0);
        let mut q = [0.0, 0.0, 0.0, c];
        q[axis] = s;
        q
    };
    let times = |a: [f64; 4], b: [f64; 4]| {
        let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
        [
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ]
    };
    times(times(about(1, y), about(0, x)), about(2, z)).map(|n| n as f32)
}
