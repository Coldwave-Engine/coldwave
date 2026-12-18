//! What a script keeps from one step to the next, as the door carries it: the numbers of
//! its `[State]` struct, each with the name the world keeps it under (`door.rs` reads and
//! writes them; `game.rs` says them in the script's description).

use super::door::KEPT;
use super::{field, structure};
use crate::fusion::tree::{Module, Scalar, Type};

/// One number a script keeps: where it is in the struct, and what it is there.
pub enum Kept {
    Number(u32, Scalar),
    /// A `Thing`: its place and its uses, a whole number each, from here on.
    Thing(u32),
    /// A list of numbers or truths: its number is not the door's to carry. What the list
    /// holds is asked of the engine as a way in begins and handed back as it ends, by the
    /// trees themselves (`fusion/lists.rs`).
    List(Scalar),
}

impl Kept {
    /// The kind a description's `keeps` line says, as .NET's generator names it.
    pub fn word(&self) -> String {
        let number = |scalar: &Scalar| format!("{scalar:?}").to_lowercase();
        match self {
            Kept::Number(_, scalar) => number(scalar),
            Kept::Thing(_) => "thing".to_owned(),
            Kept::List(scalar) => format!("list_{}", number(scalar)),
        }
    }
}

/// What a script keeps as a number: a truth, an `int`, a `uint`, a `float` or a `double`.
fn number(scalar: Scalar) -> bool {
    matches!(scalar, Scalar::Bool | Scalar::I32 | Scalar::U32 | Scalar::F32 | Scalar::F64)
}

/// Whether a struct is the engine's `Thing`, under whatever name its script was given.
fn is_thing(module: &Module, name: &str) -> bool {
    let fields = |found: &crate::fusion::tree::Struct| {
        let int = Type::Scalar(Scalar::I32);
        found.fields == [("Place".to_owned(), int.clone()), ("Uses".to_owned(), int)]
    };
    name.rsplit('.').next() == Some("Thing") && structure(module, name).is_ok_and(fields)
}

/// The numbers a script keeps, in the order they cross, each with the name the world
/// keeps it under: what .NET's generator makes of the same struct (`Generator.cs`). A
/// struct of numbers crosses as its numbers, each named `Field.inner`; the engine's
/// `SoundLoop` as its one number, under the field's own name.
pub fn kept_fields(module: &Module, of: &str) -> Result<Vec<(String, Kept)>, String> {
    let (bytes, _) = super::layout::size_align(module, &Type::Struct(of.to_owned()))?;
    if u64::from(bytes) + KEPT as u64 > 65_536 {
        return Err(format!("the state `{of}` needs {bytes} bytes and does not fit in Fusion's reserved 64 KiB; keep fewer fields"));
    }
    let wrong = |name: &str| {
        format!("what a script keeps is numbers, truths, things, lists of numbers and structs of numbers, and `{name}` of `{of}` is something else")
    };
    let mut kept = Vec::new();
    for (name, _) in &structure(module, of)?.fields {
        match field(module, of, name)? {
            (_, at, Type::Scalar(scalar)) if number(scalar) => {
                kept.push((name.clone(), Kept::Number(at, scalar)))
            }
            (_, at, Type::Struct(thing)) if is_thing(module, &thing) => {
                kept.push((name.clone(), Kept::Thing(at)))
            }
            (_, _, Type::List(element)) => match *element {
                Type::Scalar(scalar) if number(scalar) => kept.push((name.clone(), Kept::List(scalar))),
                _ => return Err(wrong(name)),
            },
            (_, at, Type::Struct(inner)) => {
                let fields = &structure(module, &inner)?.fields;
                let alone = inner.rsplit('.').next() == Some("SoundLoop") && fields.len() == 1;
                for (within, _) in fields {
                    match field(module, &inner, within)? {
                        (_, further, Type::Scalar(scalar)) if number(scalar) => {
                            let named = if alone { name.clone() } else { format!("{name}.{within}") };
                            kept.push((named, Kept::Number(at + further, scalar)));
                        }
                        _ => return Err(wrong(name)),
                    }
                }
                if fields.is_empty() {
                    return Err(wrong(name));
                }
            }
            _ => return Err(wrong(name)),
        }
    }
    Ok(kept)
}
