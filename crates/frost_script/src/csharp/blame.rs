//! Blame for what a step writes through the columns it is lent: a span names no line, so
//! the columns are read before the step and after it, and each value that changed is
//! the script's, at its `Step`.

use frost_core::{FieldType, World};

use crate::lent::Lending;

/// The number and true-or-false columns a step is lent, as they are: what blame tells a
/// write of the step's spans from, when the world keeps its writers.
pub(super) fn columns(world: &World, components: &[Lending]) -> Vec<Vec<Vec<frost_core::Value>>> {
    use frost_core::Value;
    let column = |component, name: &str, kind: &FieldType| -> Vec<Value> {
        match kind {
            FieldType::F32 => world
                .column_f32(component, name)
                .map_or(Vec::new(), |c| c.iter().map(|x| Value::F32(*x)).collect()),
            FieldType::F64 => world
                .column_f64(component, name)
                .map_or(Vec::new(), |c| c.iter().map(|x| Value::F64(*x)).collect()),
            FieldType::I32 => world
                .column_i32(component, name)
                .map_or(Vec::new(), |c| c.iter().map(|x| Value::I32(*x)).collect()),
            FieldType::U32 => world
                .column_u32(component, name)
                .map_or(Vec::new(), |c| c.iter().map(|x| Value::U32(*x)).collect()),
            FieldType::Bool => world
                .column_bool(component, name)
                .map_or(Vec::new(), |c| c.iter().map(|x| Value::Bool(*x)).collect()),
            FieldType::Str => Vec::new(),
        }
    };
    let fields = |(component, fields): &Lending| {
        fields.iter().map(|(name, kind)| column(*component, name, kind)).collect()
    };
    components.iter().map(fields).collect()
}

/// Keeps, for each value of a lent column that is not what it was `before` the step, that
/// the writer of now (the script, at its `Step`) wrote it: a span names no line.
pub(super) fn blame_spans(
    world: &mut World,
    components: &[Lending],
    before: Vec<Vec<Vec<frost_core::Value>>>,
) {
    let now = columns(world, components);
    for (((component, fields), was), is) in components.iter().zip(before).zip(now) {
        let slots = world.slots(*component).to_vec();
        for ((name, _), (was, is)) in fields.iter().zip(was.into_iter().zip(is)) {
            for ((old, new), slot) in was.into_iter().zip(is).zip(&slots) {
                let bits = |value: &frost_core::Value| match value {
                    frost_core::Value::F32(x) => u64::from(x.to_bits()),
                    frost_core::Value::I32(x) => *x as u64,
                    frost_core::Value::F64(x) => x.to_bits(),
                    frost_core::Value::U32(x) => u64::from(*x),
                    frost_core::Value::Bool(on) => u64::from(*on),
                    frost_core::Value::Str(_) => 0,
                };
                if bits(&old) != bits(&new) {
                    if let Some(entity) = world.entity_at(*slot) {
                        world.wrote_through(entity, *component, name, old);
                    }
                }
            }
        }
    }
}
