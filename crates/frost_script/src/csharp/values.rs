//! C# call values converted to the schema's numeric type.

use frost_core::Value;

/// A value as it crosses: a kind (0 a number, 1 true or false, 2 text) and a number, or
/// the text.
pub(super) fn value(kind: f64, number: f64, text: Option<&String>) -> Result<Value, String> {
    match kind as i32 {
        1 => Ok(Value::Bool(number != 0.0)),
        2 => Ok(Value::Str(text.cloned().unwrap_or_default())),
        _ => Ok(Value::F32(number as f32)),
    }
}

/// A value for a field whose value is now `now`, from what was given: a number becomes the
/// field's kind of number, as Luau's `set` makes it.
/// `number` is the number as it was given, before `given` made it a 32-bit float: a
/// whole-number field takes it from there, so a whole number past 2^24 is not rounded.
pub(super) fn fitted(given: Value, number: f64, now: &Value, field: &str) -> Result<Value, String> {
    match (given, now) {
        (Value::F32(_), Value::F64(_)) => Ok(Value::F64(number)),
        (Value::F32(_), Value::U32(_)) => {
            if number.fract() != 0.0 || !(0.0..=f64::from(u32::MAX)).contains(&number) {
                return Err(format!(
                    "field \"{field}\" holds a whole number from 0 to 4294967295, but was given {number}"
                ));
            }
            Ok(Value::U32(number as u32))
        }
        (Value::F32(_), Value::I32(_)) => {
            let whole = number;
            if !whole.is_finite()
                || whole.fract() != 0.0
                || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&whole)
            {
                return Err(format!(
                    "field \"{field}\" holds a whole number that fits 32 bits, but was given {number}"
                ));
            }
            Ok(Value::I32(whole as i32))
        }
        (given, now) if given.field_type() == now.field_type() => Ok(given),
        (given, now) => {
            Err(format!("field \"{field}\" holds {}, but was given {}", words(now), words(&given)))
        }
    }
}

fn words(value: &Value) -> &'static str {
    match value {
        Value::F32(_) | Value::F64(_) => "a number",
        Value::U32(_) => "a whole number from 0 to 4294967295",
        Value::I32(_) => "a whole number that fits 32 bits",
        Value::Bool(_) => "true or false",
        Value::Str(_) => "text",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_calls_take_exactly_the_unsigned_range() {
        for number in [0.0, 2147483648.0, 4294967295.0] {
            let given = value(0.0, number, None).unwrap();
            assert_eq!(fitted(given, number, &Value::U32(0), "word"), Ok(Value::U32(number as u32)));
        }
        for number in [-1.0, 4294967296.0, 1.5, f64::NAN, f64::INFINITY] {
            let given = value(0.0, number, None).unwrap();
            assert!(fitted(given, number, &Value::U32(0), "word").unwrap_err().contains("0 to 4294967295"));
        }
    }
}
