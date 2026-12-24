//! Data files: TOML a game's scripts read as plain tables with `data(name)`. A level, a
//! table of waves, a course: numbers and words a designer edits without touching a
//! script. Read once, when the game loads, and handed to the scripts as values, so what
//! a run does depends on them as it depends on its scripts: a changed data file starts
//! the game again, and a replay recorded against other data gives another checksum.

use frost_core::{Data, DataKey};
use toml::de::{DeTable, DeValue};
use toml::Spanned;

use crate::project::{line_at, ProjectError};

/// The largest whole number a data file may hold: past it a script's numbers, which are
/// 64-bit floats, cannot tell one whole number from the next.
const WHOLE: i64 = 1 << 53;

/// Reads a data file's text as the table a script is handed: a TOML table becomes a table
/// with text keys, an array a list (keys 1, 2, 3...), a string text, a number a number
/// and a boolean true or false. A date has no value a script could read and is refused,
/// as is a whole number too large for a script's numbers.
pub(crate) fn read(text: &str) -> Result<Data, ProjectError> {
    let root = DeTable::parse(text).map_err(|error| ProjectError::Syntax {
        message: error.message().to_owned(),
        line: error.span().map(|span| line_at(text, span.start)),
    })?;
    table(text, "", root.get_ref())
}

fn table(text: &str, path: &str, table: &DeTable<'_>) -> Result<Data, ProjectError> {
    let mut entries = Vec::with_capacity(table.len());
    for (key, value) in table {
        let key = key.get_ref().to_string();
        let inner = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
        entries.push((DataKey::Text(key.into()), self::value(text, &inner, value)?));
    }
    Ok(Data::table(entries))
}

fn value(text: &str, path: &str, item: &Spanned<DeValue<'_>>) -> Result<Data, ProjectError> {
    let bad = |problem: String| ProjectError::BadValue {
        path: path.to_owned(),
        problem,
        line: Some(line_at(text, item.span().start)),
    };
    Ok(match item.get_ref() {
        DeValue::String(value) => Data::Text(value.to_string()),
        DeValue::Boolean(value) => Data::Bool(*value),
        DeValue::Integer(value) => {
            let digits = value.as_str().replace('_', "");
            let whole = i64::from_str_radix(&digits, value.radix()).ok().filter(|whole| whole.abs() <= WHOLE);
            let whole = whole.ok_or_else(|| {
                bad(format!("is {}, past what a script's numbers hold exactly (2^53, 9007199254740992). Write it as a string and read it with tonumber, or as a float.", value.as_str()))
            })?;
            #[expect(
                clippy::cast_precision_loss,
                reason = "checked to be within 2^53, where every whole number is exact"
            )]
            Data::Number(whole as f64)
        }
        DeValue::Float(value) => {
            let digits = value.as_str().replace('_', "");
            let number: f64 =
                digits.parse().map_err(|_| bad(format!("is {}, which is not a number", value.as_str())))?;
            Data::Number(number)
        }
        DeValue::Datetime(value) => {
            return Err(bad(format!(
                "is a date ({value}), which a script has no value for. Write it as a string: \"{value}\"."
            )));
        }
        DeValue::Array(items) => {
            let mut entries = Vec::with_capacity(items.len());
            for (at, inner) in items.iter().enumerate() {
                let entry = self::value(text, &format!("{path}[{at}]"), inner)?;
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a list in a text file is far shorter than 2^53"
                )]
                entries.push((DataKey::Number((at + 1) as f64), entry));
            }
            Data::Table(entries.into())
        }
        DeValue::Table(inner) => table(text, path, inner)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(data: &Data) -> String {
        format!("{data:?}")
    }

    #[test]
    fn a_data_file_is_tables_lists_numbers_words_and_truths() {
        let read = read("name = \"The Pack\"\nlength = 35\nrivals = [\"Vex\", \"Bram\"]\n[wave]\nspeed = 1.5\nwet = true\n").unwrap();
        let Data::Table(entries) = &read else { panic!("{read:?}") };
        let keys: Vec<_> = entries.iter().map(|(key, _)| format!("{key:?}")).collect();
        assert_eq!(
            keys,
            ["Text(\"length\")", "Text(\"name\")", "Text(\"rivals\")", "Text(\"wave\")"],
            "in key order"
        );
        assert!(text(&read).contains("Number(35.0)"));
        assert!(
            text(&read).contains("(Number(1.0), Text(\"Vex\")), (Number(2.0), Text(\"Bram\"))"),
            "{read:?}"
        );
        assert!(text(&read).contains("Number(1.5)") && text(&read).contains("Bool(true)"));
        // The order written does not matter: the same values are the same data.
        let reordered = super::read("rivals = [\"Vex\", \"Bram\"]\nname = \"The Pack\"\nlength = 35.0\n[wave]\nwet = true\nspeed = 1.5\n");
        assert_eq!(reordered.unwrap(), read);
    }

    #[test]
    fn a_date_a_huge_whole_number_and_bad_toml_are_refused_with_their_line() {
        let date = read("a = 1\nwhen = 2026-11-24\n").unwrap_err();
        assert_eq!((date.code(), date.line()), ("E0408", Some(2)));
        assert!(date.to_string().contains("`when` is a date (2026-11-24)"), "{date}");
        let huge = read("[seeds]\nlist = [1, 9007199254740993]\n").unwrap_err();
        assert!(huge.to_string().contains("`seeds.list[1]` is 9007199254740993, past what"), "{huge}");
        assert_eq!(read("big = 9_007_199_254_740_992\nhex = 0xff\n").unwrap(), {
            Data::table(vec![
                (DataKey::Text("big".into()), Data::Number(9_007_199_254_740_992.0)),
                (DataKey::Text("hex".into()), Data::Number(255.0)),
            ])
        });
        let broken = read("a = \n").unwrap_err();
        assert_eq!((broken.code(), broken.line()), ("E0402", Some(1)));
    }
}
