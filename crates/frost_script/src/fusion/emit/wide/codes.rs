//! The four-lane instruction of each one-row operation the wide loops and the vectors
//! written by hand take (`shape.rs`, `emit/vector.rs`): each computes, lane by lane, what
//! the one-row instruction computes.

use super::shape::Lane;
use crate::fusion::tree::{Binary, Scalar, Unary};

/// The four-lane instruction of `op` on lanes of `lane`, which gives lanes of the same kind.
pub(in crate::fusion::emit) fn unary_code(op: Unary, lane: Lane) -> Option<u32> {
    Some(match (op, lane) {
        (Unary::Neg, Lane::F32) => 0xE1,
        (Unary::Neg, Lane::F64) => 0xED,
        (Unary::Neg, Lane::I32) => 0xA1,
        (Unary::Abs, Lane::F32) => 0xE0,
        (Unary::Abs, Lane::F64) => 0xEC,
        (Unary::Abs, Lane::I32) => 0xA0,
        (Unary::Sqrt, Lane::F32) => 0xE3,
        (Unary::Sqrt, Lane::F64) => 0xEF,
        (Unary::BitNot, Lane::I32) | (Unary::Not, Lane::M32 | Lane::M64) => 0x4D,
        (Unary::Ceil, Lane::F32) => 0x67,
        (Unary::Floor, Lane::F32) => 0x68,
        (Unary::Trunc, Lane::F32) => 0x69,
        (Unary::Nearest, Lane::F32) => 0x6A,
        (Unary::Ceil, Lane::F64) => 0x74,
        (Unary::Floor, Lane::F64) => 0x75,
        (Unary::Trunc, Lane::F64) => 0x7A,
        (Unary::Nearest, Lane::F64) => 0x94,
        _ => return None,
    })
}

/// The four-lane instruction of `op` on lanes of `of`, and the kind of lane it gives.
pub(in crate::fusion::emit) fn binary_code(of: Scalar, op: Binary) -> Option<(Lane, u32)> {
    use Binary::{Add, And, Div, Eq, Ge, Gt, Le, Lt, Max, Min, Mul, Ne, Or, Sub, Xor};
    Some(match (of, op) {
        (Scalar::F32, Add) => (Lane::F32, 0xE4),
        (Scalar::F32, Sub) => (Lane::F32, 0xE5),
        (Scalar::F32, Mul) => (Lane::F32, 0xE6),
        (Scalar::F32, Div) => (Lane::F32, 0xE7),
        (Scalar::F32, Eq) => (Lane::M32, 0x41),
        (Scalar::F32, Ne) => (Lane::M32, 0x42),
        (Scalar::F32, Lt) => (Lane::M32, 0x43),
        (Scalar::F32, Gt) => (Lane::M32, 0x44),
        (Scalar::F32, Le) => (Lane::M32, 0x45),
        (Scalar::F32, Ge) => (Lane::M32, 0x46),
        (Scalar::F64, Add) => (Lane::F64, 0xF0),
        (Scalar::F64, Sub) => (Lane::F64, 0xF1),
        (Scalar::F64, Mul) => (Lane::F64, 0xF2),
        (Scalar::F64, Div) => (Lane::F64, 0xF3),
        (Scalar::F64, Eq) => (Lane::M64, 0x47),
        (Scalar::F64, Ne) => (Lane::M64, 0x48),
        (Scalar::F64, Lt) => (Lane::M64, 0x49),
        (Scalar::F64, Gt) => (Lane::M64, 0x4A),
        (Scalar::F64, Le) => (Lane::M64, 0x4B),
        (Scalar::F64, Ge) => (Lane::M64, 0x4C),
        (Scalar::I32 | Scalar::U32, Add) => (Lane::I32, 0xAE),
        (Scalar::I32 | Scalar::U32, Sub) => (Lane::I32, 0xB1),
        (Scalar::I32 | Scalar::U32, Mul) => (Lane::I32, 0xB5),
        (Scalar::I32 | Scalar::U32, And) => (Lane::I32, 0x4E),
        (Scalar::I32 | Scalar::U32, Or) => (Lane::I32, 0x50),
        (Scalar::I32 | Scalar::U32, Xor) => (Lane::I32, 0x51),
        (Scalar::I32 | Scalar::U32, Eq) => (Lane::M32, 0x37),
        (Scalar::I32 | Scalar::U32, Ne) => (Lane::M32, 0x38),
        (Scalar::I32, Lt) => (Lane::M32, 0x39),
        (Scalar::U32, Lt) => (Lane::M32, 0x3A),
        (Scalar::I32, Gt) => (Lane::M32, 0x3B),
        (Scalar::U32, Gt) => (Lane::M32, 0x3C),
        (Scalar::I32, Le) => (Lane::M32, 0x3D),
        (Scalar::U32, Le) => (Lane::M32, 0x3E),
        (Scalar::I32, Ge) => (Lane::M32, 0x3F),
        (Scalar::U32, Ge) => (Lane::M32, 0x40),
        // The lesser and the greater, as the one-row instructions give them: a
        // not-a-number if either is one, and -0 below 0.
        (Scalar::F32, Min) => (Lane::F32, 0xE8),
        (Scalar::F32, Max) => (Lane::F32, 0xE9),
        (Scalar::F64, Min) => (Lane::F64, 0xF4),
        (Scalar::F64, Max) => (Lane::F64, 0xF5),
        (Scalar::I32, Min) => (Lane::I32, 0xB6),
        (Scalar::U32, Min) => (Lane::I32, 0xB7),
        (Scalar::I32, Max) => (Lane::I32, 0xB8),
        (Scalar::U32, Max) => (Lane::I32, 0xB9),
        _ => return None,
    })
}
