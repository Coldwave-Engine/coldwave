//! Fur: a `Fur` beside a `Mesh` grows hair on the thing's model, thousands of strands that
//! follow the body as it moves, drawn by the renderer (its `fur.rs`). It is numbers alone:
//! nothing steps here, so a game that has it plays as it did without.

use crate::{Schema, Value};

/// The component's name.
pub const FUR: &str = "Fur";

/// The `Fur` component: declared in a 3D game whose texts name it.
pub fn fur_schema() -> Schema {
    Schema::new(FUR)
        .field("length", Value::F32(0.02))
        .field("density", Value::F32(1.0))
        .field("thick", Value::F32(1.0))
        .field("lie", Value::F32(0.6))
        .field("comb", Value::Str(String::new()))
        .field("curl", Value::F32(0.1))
        .field("clump", Value::F32(0.4))
        .field("wet", Value::F32(0.0))
}
