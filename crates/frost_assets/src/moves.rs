//! The shapes of a cooked model (a glTF's morph targets): how each moves the corners of each
//! primitive, and how they are written (VMSH, after the rig, only for a model with some).
//! Only the corners a shape moves are kept, each move as whole numbers of a step of the
//! shape's own there, by column as a primitive's vertices are (`streams.rs`).

use crate::mesh::{Mesh, Reader, Writer};
use crate::rig::Shape;
use crate::streams::{get, put};

/// How one shape moves a primitive: the corners it moves, in their order.
#[derive(Clone, Debug, PartialEq)]
pub struct Moves {
    /// The shape, by its place in [`crate::rig::Rig::shapes`].
    pub shape: u32,
    /// What one of a move's whole numbers is, in the model's units.
    pub step: f32,
    /// The corners it moves.
    pub corners: Vec<Moved>,
}

/// One corner a shape moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    /// The vertex, by its place in the primitive.
    pub at: u32,
    /// How far it moves at a weight of 1, in steps ([`Moves::step`]).
    pub place: [i16; 3],
    /// How its normal changes, in 127ths.
    pub normal: [i8; 3],
}

impl Moves {
    /// Each corner it moves, how far and how its normal changes, at a weight of 1.
    pub fn each(&self) -> impl Iterator<Item = (u32, [f32; 3], [f32; 3])> + '_ {
        self.corners.iter().map(|moved| {
            let place = moved.place.map(|c| f32::from(c) * self.step);
            (moved.at, place, moved.normal.map(|c| f32::from(c) / 127.0))
        })
    }
}

/// Writes the model's `shapes`, then what they do to each primitive of `meshes`.
pub(crate) fn write(shapes: &[Shape], meshes: &[Mesh], out: &mut Writer) {
    out.words(&[shapes.len() as u32]);
    for shape in shapes {
        out.text(&shape.name);
        out.words(&[shape.node as u32]);
    }
    for primitive in meshes.iter().flat_map(|mesh| &mesh.primitives) {
        out.words(&[primitive.shapes.len() as u32]);
        for moves in &primitive.shapes {
            let corners = &moves.corners;
            out.words(&[moves.shape, corners.len() as u32]);
            out.floats(&[moves.step]);
            put(out, corners.len(), 4, |at| corners[at].at);
            for axis in 0..3 {
                put(out, corners.len(), 2, |at| u32::from(corners[at].place[axis] as u16));
            }
            for axis in 0..3 {
                put(out, corners.len(), 2, |at| corners[at].normal[axis] as u32 & 0xffff);
            }
            out.pad();
        }
    }
}

/// Reads them back, the moves into `meshes`, refusing a shape, a joint (of `nodes`) or a
/// corner the model has not, and a shape that moves a primitive twice.
pub(crate) fn read(read: &mut Reader<'_>, meshes: &mut [Mesh], nodes: usize) -> Result<Vec<Shape>, String> {
    let bad = || "a shape of it names what the model does not have".to_owned();
    let mut shapes = Vec::new();
    for _ in 0..read.word()? {
        let (name, node) = (read.text()?, read.word()? as usize);
        // A model with no nodes has its shapes on none: 0.
        if node >= nodes.max(1) {
            return Err(bad());
        }
        shapes.push(Shape { name, node });
    }
    for primitive in meshes.iter_mut().flat_map(|mesh| &mut mesh.primitives) {
        let vertices = primitive.vertex_count();
        for _ in 0..read.word()? {
            let (shape, count, step) = (read.word()?, read.word()? as usize, read.float()?);
            let twice = primitive.shapes.iter().any(|known| known.shape == shape);
            if shape as usize >= shapes.len() || count > vertices || twice {
                return Err(bad());
            }
            let mut corners = vec![Moved { at: 0, place: [0; 3], normal: [0; 3] }; count];
            get(read, count, 4, |at, value| corners[at].at = value)?;
            for axis in 0..3 {
                get(read, count, 2, |at, value| corners[at].place[axis] = value as u16 as i16)?;
            }
            for axis in 0..3 {
                get(read, count, 2, |at, value| corners[at].normal[axis] = value as u8 as i8)?;
            }
            read.pad()?;
            let rising = corners.windows(2).all(|two| two[0].at < two[1].at);
            if !rising || corners.last().is_some_and(|last| last.at as usize >= vertices) {
                return Err(bad());
            }
            primitive.shapes.push(Moves { shape, step, corners });
        }
    }
    Ok(shapes)
}
