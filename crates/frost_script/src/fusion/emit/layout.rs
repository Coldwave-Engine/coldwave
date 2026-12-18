//! Sizes, alignment and leaves of values in memory.
use super::*;
pub(super) fn kind(of: Scalar) -> u8 {
    match of {
        Scalar::I32 | Scalar::U32 | Scalar::Bool | Scalar::Char => I32,
        Scalar::F32 => F32,
        Scalar::F64 => F64,
        Scalar::I64 | Scalar::U64 => I64,
        vectors!() => V128,
    }
}

/// How many bytes a scalar takes in memory, as a power of two.
pub(super) fn shift(of: Scalar) -> u32 {
    match of {
        Scalar::Bool => 0,
        Scalar::Char => 1,
        Scalar::I32 | Scalar::U32 | Scalar::F32 => 2,
        Scalar::F64 | Scalar::I64 | Scalar::U64 => 3,
        vectors!() => 4,
    }
}

/// A struct in memory is laid out as C lays it out: each field at the next place its
/// own size divides.
pub(super) fn size_align(module: &Module, of: &Type) -> Result<(u32, u32), String> {
    match of {
        Type::Scalar(scalar) => Ok((1 << shift(*scalar), 1 << shift(*scalar))),
        // An address into the step's arena; a span is two numbers.
        Type::Object(_) | Type::Array(_) | Type::List(_) | Type::Ref(_) | Type::Str => Ok((4, 4)),
        Type::Span(_) => Ok((8, 4)),
        Type::Struct(name) => {
            let (mut size, mut align) = (0u32, 1u32);
            for (_, field) in &structure(module, name)?.fields {
                let (s, a) = size_align(module, field)?;
                size = size.div_ceil(a) * a + s;
                align = align.max(a);
            }
            Ok((size.div_ceil(align) * align, align))
        }
    }
}

pub(super) fn structure<'a>(
    module: &'a Module,
    name: &str,
) -> Result<&'a crate::fusion::tree::Struct, String> {
    module.structure(name).ok_or_else(|| format!("no struct is called `{name}`"))
}

/// The numbers a value is made of, in order, each with its place from the value's start.
pub(super) fn leaves(module: &Module, of: &Type) -> Result<Vec<(u32, Scalar)>, String> {
    match of {
        Type::Scalar(scalar) => Ok(vec![(0, *scalar)]),
        Type::Object(_) | Type::Array(_) | Type::List(_) | Type::Ref(_) | Type::Str => {
            Ok(vec![(0, Scalar::I32)])
        }
        Type::Span(_) => Ok(vec![(0, Scalar::I32), (4, Scalar::I32)]),
        Type::Struct(name) => {
            let mut all = Vec::new();
            let mut at = 0u32;
            for (_, field) in &structure(module, name)?.fields {
                let (size, align) = size_align(module, field)?;
                at = at.div_ceil(align) * align;
                all.extend(leaves(module, field)?.into_iter().map(|(offset, scalar)| (at + offset, scalar)));
                at += size;
            }
            Ok(all)
        }
    }
}

/// A field of a struct: how many numbers come before it, its place in memory, its type.
pub(super) fn field(module: &Module, of: &str, name: &str) -> Result<(u32, u32, Type), String> {
    let (mut before, mut at) = (0u32, 0u32);
    for (field, kind) in &structure(module, of)?.fields {
        let (size, align) = size_align(module, kind)?;
        at = at.div_ceil(align) * align;
        if field == name {
            return Ok((before, at, kind.clone()));
        }
        before += leaves(module, kind)?.len() as u32;
        at += size;
    }
    Err(format!("`{of}` has no field `{name}`"))
}

/// How many bytes an element of an array, a span or a list takes: its size, a multiple of
/// its alignment.
pub(super) fn stride(module: &Module, of: &Type) -> Result<u32, String> {
    Ok(size_align(module, of)?.0.max(1))
}

/// What an object of a class takes in the step's arena: its fields as a struct of them.
pub(super) fn object_size(module: &Module, name: &str) -> Result<u32, String> {
    size_align(module, &Type::Struct(name.to_owned())).map(|(size, _)| size)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_layout_has_c_alignment_and_flat_leaves() {
        let m = crate::fusion::read::read(
            &crate::fusion::text::parse(
                "(struct Pair (B bool) (N i32) (D f64)) (struct Outer (A bool) (P Pair) (F f32))",
            )
            .unwrap(),
        )
        .unwrap();
        for (ty, size) in
            [(Scalar::Bool, 1), (Scalar::I32, 4), (Scalar::U32, 4), (Scalar::F32, 4), (Scalar::F64, 8)]
        {
            assert_eq!(size_align(&m, &Type::Scalar(ty)).unwrap(), (size, size));
        }
        let outer = Type::Struct("Outer".into());
        assert_eq!(size_align(&m, &outer).unwrap(), (32, 8));
        assert_eq!(field(&m, "Outer", "P").unwrap(), (1, 8, Type::Struct("Pair".into())));
        assert_eq!(field(&m, "Outer", "F").unwrap(), (4, 24, Type::Scalar(Scalar::F32)));
        assert_eq!(
            leaves(&m, &outer).unwrap(),
            [(0, Scalar::Bool), (8, Scalar::Bool), (12, Scalar::I32), (16, Scalar::F64), (24, Scalar::F32)]
        );
    }
}
