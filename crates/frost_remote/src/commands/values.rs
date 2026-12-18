//! Field values at the JSON boundary, shared by inspection and edits.

use crate::error::RemoteError;
use frost_core::Value as FieldValue;
use serde_json::{json, Value};

/// A value a client sent, as a field of the type `current` has; `field` names the field,
/// as `Component.field`, for the error. A whole number is a fine value for a float
/// field; each other type takes only its own.
pub(crate) fn field_from(
    current: &FieldValue,
    given: &Value,
    field: &str,
) -> Result<FieldValue, RemoteError> {
    let value = match (current, given) {
        (FieldValue::F32(_), Value::Number(number)) => {
            number.as_f64().map(|value| FieldValue::F32(value as f32))
        }
        (FieldValue::I32(_), Value::Number(number)) => {
            number.as_i64().and_then(|value| i32::try_from(value).ok()).map(FieldValue::I32)
        }
        (FieldValue::F64(_), Value::Number(number)) => number.as_f64().map(FieldValue::F64),
        (FieldValue::U32(_), Value::Number(number)) => {
            number.as_u64().and_then(|value| u32::try_from(value).ok()).map(FieldValue::U32)
        }
        (FieldValue::Bool(_), Value::Bool(value)) => Some(FieldValue::Bool(*value)),
        (FieldValue::Str(_), Value::String(value)) => Some(FieldValue::Str(value.clone())),
        _ => None,
    };
    value.ok_or_else(|| RemoteError::WrongValue {
        field: field.to_owned(),
        expected: match current {
            FieldValue::F32(_) | FieldValue::F64(_) => "a number",
            FieldValue::U32(_) => "a whole number from 0 to 4294967295",
            FieldValue::I32(_) => "a whole number that fits 32 bits",
            FieldValue::Bool(_) => "true or false",
            FieldValue::Str(_) => "a string",
        },
        found: match given {
            Value::Number(number) if number.is_f64() => format!("{number}, which is not a whole number"),
            Value::Number(number) if matches!(current, FieldValue::I32(_)) => {
                format!("{number}, which does not fit 32 bits")
            }
            Value::Number(number) => format!("the number {number}"),
            Value::Bool(value) => format!("{value}"),
            other => format!("the string {other}"),
        },
    })
}

pub(crate) fn field_value(value: &FieldValue) -> Value {
    match value {
        FieldValue::F32(value) => number(*value),
        FieldValue::I32(value) => json!(value),
        FieldValue::U32(value) => json!(value),
        FieldValue::F64(value) => json!(value),
        FieldValue::Bool(value) => json!(value),
        FieldValue::Str(value) => json!(value),
    }
}

/// A 32-bit float as the shortest JSON number that reads back to the same float, so 0.1
/// is written `0.1`. A value that is not finite has no JSON number and becomes null.
pub(super) fn number(value: f32) -> Value {
    value.to_string().parse::<f64>().ok().filter(|value| value.is_finite()).map_or(Value::Null, Value::from)
}
