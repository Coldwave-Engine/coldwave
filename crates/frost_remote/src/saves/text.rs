//! A save as text: TOML, the same on a desktop and in a browser.
//!
//! What a script hands to `save.set` is plain data ([`Data`]), and TOML has what that
//! has. A Luau table with keys 1 to n is a list. Any other table is a TOML table, and
//! a number key in it is written as a bare key (`3 = 41.5`), where a name that looks
//! like a number is written in quotes (`"3" = 41.5`): that is how the two are told
//! apart when the text is read. So a table with gaps (`{ [3] = 41.5, [7] = 60 }`: a
//! best time for each stage played) and one with numbers and names at once are kept
//! as they are. Only a number key that is not whole is refused, with its place.
//!
//! | Data | TOML |
//! | --- | --- |
//! | true, false | `true`, `false` |
//! | a number | whole and below 2^53: an integer; any other: a float (`0.5`, `inf`, `nan`) |
//! | text | a string in quotes |
//! | a table with keys 1 to n | a list |
//! | any other table | a table; inside another value, `{ a = 1, 3 = true }` |
//! | a table with nothing in it | `{}` |
//!
//! A number is written with the fewest digits that read back as the same number, bit
//! for bit: what `save.get` returns is what was set. A number a script read from a
//! component's field is a 32-bit float widened, and shows as one: a slider at 0.4 is
//! saved as `0.4000000059604645`. An author who wants `0.4` rounds before saving.
//!
//! A slot is one TOML document: a line for each of the table's keys. Read back, a TOML
//! integer or float is a number, a list is a table with keys 1 to n, and a date is
//! refused. The workspace's `toml` crate reads; the writer is here, because that crate
//! is built without one.

use frost_core::{Data, DataKey};
use toml::de::{DeTable, DeValue};

/// Why data cannot be a save's text: where the trouble is, as a script would name it,
/// and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unfit {
    pub(crate) path: String,
    pub(crate) problem: String,
}

/// Whether a table is a list: keys 1 to n and nothing else.
fn listed(entries: &[(DataKey, Data)]) -> bool {
    let in_place = |(at, (key, _)): (usize, &(DataKey, Data))| matches!(key, DataKey::Number(key) if *key == (at + 1) as f64);
    !entries.is_empty() && entries.iter().enumerate().all(in_place)
}

/// Whether a bare TOML key is a number key: a whole number as [`key`] writes one.
fn numbered(bare: &str) -> Option<f64> {
    let digits = bare.strip_prefix('-').unwrap_or(bare);
    let whole = !digits.is_empty() && digits.len() <= 16 && digits.bytes().all(|byte| byte.is_ascii_digit());
    whole.then(|| bare.parse().ok()).flatten().filter(|_| digits == "0" || !digits.starts_with('0'))
}

/// Refuses a table that has a number key and the same number as a name: TOML has one
/// key for the two.
fn told_apart(entries: &[(DataKey, Data)], path: &str) -> Result<(), Unfit> {
    let twice = entries.iter().find_map(|(key, _)| match key {
        DataKey::Text(name) => numbered(name).filter(|number| {
            entries.iter().any(|(other, _)| matches!(other, DataKey::Number(other) if other == number))
        }),
        DataKey::Number(_) => None,
    });
    match twice {
        Some(number) => Err(Unfit {
            path: path.to_owned(),
            problem: format!("has the number key {number} and the name \"{number}\" at once, which a save cannot tell apart. Keep one of them"),
        }),
        None => Ok(()),
    }
}

/// One key of a table, appended to `out`, and the path of what it holds under `path`.
fn key(key: &DataKey, path: &str, out: &mut String) -> Result<String, Unfit> {
    match key {
        DataKey::Text(text) => {
            let bare = !text.is_empty()
                && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
            // A name that would read back as a number key is told apart by its quotes.
            match bare && numbered(text).is_none() {
                true => out.push_str(text),
                false => quoted(text, out),
            }
            Ok(format!("{path}.{text}"))
        }
        DataKey::Number(number) => {
            let written = (*number as i64).to_string();
            if number.fract() != 0.0 || numbered(&written) != Some(*number) {
                return Err(Unfit {
                    path: path.to_owned(),
                    problem: format!("has the number key {number}, and a number key in a save is a whole number below 10^16. Use a whole number, or a name: [\"{number}\"]"),
                });
            }
            out.push_str(&written);
            Ok(format!("{path}[{written}]"))
        }
    }
}

/// A table as a TOML document: a line for each key.
pub(crate) fn document(data: &Data) -> Result<String, Unfit> {
    let entries = match data {
        Data::Table(entries) => entries,
        _ => &Vec::new(),
    };
    let mut out = String::new();
    told_apart(entries, "data")?;
    for (name, value) in entries {
        let path = key(name, "data", &mut out)?;
        out.push_str(" = ");
        inline(value, &path, &mut out)?;
        out.push('\n');
    }
    Ok(out)
}

/// One value as TOML that fits on a line, appended to `out`. `path` names it.
pub(crate) fn inline(data: &Data, path: &str, out: &mut String) -> Result<(), Unfit> {
    match data {
        Data::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Data::Number(value) => number(*value, out),
        Data::Text(value) => quoted(value, out),
        Data::Numbers(_) => quoted(&data.text().unwrap_or_default(), out),
        Data::Table(entries) if entries.is_empty() => out.push_str("{}"),
        Data::Table(entries) if listed(entries) => {
            out.push('[');
            for (at, (_, value)) in entries.iter().enumerate() {
                out.push_str(if at == 0 { "" } else { ", " });
                inline(value, &format!("{path}[{}]", at + 1), out)?;
            }
            out.push(']');
        }
        Data::Table(entries) => {
            told_apart(entries, path)?;
            out.push_str("{ ");
            for (at, (name, value)) in entries.iter().enumerate() {
                out.push_str(if at == 0 { "" } else { ", " });
                let path = key(name, path, out)?;
                out.push_str(" = ");
                inline(value, &path, out)?;
            }
            out.push_str(" }");
        }
    }
    Ok(())
}

/// A whole number that a 64-bit float holds exactly is written as an integer, so a
/// counter reads `3`; anything else as a float, which TOML tells apart by its point.
fn number(value: f64, out: &mut String) {
    if value.is_nan() {
        out.push_str("nan");
    } else if value.is_infinite() {
        out.push_str(if value > 0.0 { "inf" } else { "-inf" });
    } else if value.fract() == 0.0
        && value.abs() < 9_007_199_254_740_992.0
        && !(value == 0.0 && value.is_sign_negative())
    {
        out.push_str(&(value as i64).to_string());
    } else {
        // Rust writes the shortest digits that read back as the same number, and never
        // an exponent.
        let digits = value.to_string();
        out.push_str(&digits);
        if !digits.contains('.') {
            out.push_str(".0");
        }
    }
}

/// Text as a TOML basic string.
pub(crate) fn quoted(text: &str, out: &mut String) {
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            letter if letter < ' ' || letter == '\u{7f}' => {
                out.push_str(&format!("\\u{:04X}", u32::from(letter)))
            }
            letter => out.push(letter),
        }
    }
    out.push('"');
}

/// Reads a slot's text. The error is a sentence's end: what is wrong with the text.
pub(crate) fn read(text: &str) -> Result<Data, String> {
    let root = DeTable::parse(text).map_err(|error| format!("is not valid TOML: {}", error.message()))?;
    table(root.get_ref(), text, "data")
        .map_err(|unfit| format!("has `{}`, which {}", unfit.path, unfit.problem))
}

/// A TOML table as data. `source` is the text it was read from, which says whether a
/// key was written bare; `path` names the table.
pub(crate) fn table(table: &DeTable<'_>, source: &str, path: &str) -> Result<Data, Unfit> {
    let mut entries = Vec::new();
    for (key, value) in table.iter() {
        let bare = !source[key.span().start..].starts_with(['"', '\'']);
        let key = key.get_ref().to_string();
        let (key, path) = match numbered(&key).filter(|_| bare) {
            Some(number) => (DataKey::Number(number), format!("{path}[{key}]")),
            None => (DataKey::Text(key.as_str().into()), format!("{path}.{key}")),
        };
        entries.push((key, data(value.get_ref(), source, &path)?));
    }
    Ok(Data::table(entries))
}

pub(crate) fn data(value: &DeValue<'_>, source: &str, path: &str) -> Result<Data, Unfit> {
    let unfit = |problem: &str| Unfit { path: path.to_owned(), problem: problem.to_owned() };
    Ok(match value {
        DeValue::String(text) => Data::Text(text.to_string()),
        DeValue::Boolean(value) => Data::Bool(*value),
        DeValue::Integer(written) => i128::from_str_radix(written.as_str(), written.radix())
            .map(|whole| Data::Number(whole as f64))
            .map_err(|_| unfit("is not a number that can be read"))?,
        DeValue::Float(written) => written
            .as_str()
            .parse()
            .map(Data::Number)
            .map_err(|_| unfit("is not a number that can be read"))?,
        DeValue::Datetime(_) => {
            return Err(unfit(
                "is a date, and a save holds numbers, strings, true or false, lists and tables",
            ))
        }
        DeValue::Array(items) => {
            let mut entries = Vec::with_capacity(items.len());
            for (at, item) in items.iter().enumerate() {
                let value = data(item.get_ref(), source, &format!("{path}[{}]", at + 1))?;
                entries.push((DataKey::Number((at + 1) as f64), value));
            }
            Data::Table(entries.into())
        }
        DeValue::Table(inner) => table(inner, source, path)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(entries: Vec<(&str, Data)>) -> Data {
        let entries: Vec<_> =
            entries.into_iter().map(|(key, value)| (DataKey::Text(key.into()), value)).collect();
        Data::table(entries)
    }

    fn list(items: Vec<Data>) -> Data {
        Data::Table(
            items
                .into_iter()
                .enumerate()
                .map(|(at, item)| (DataKey::Number((at + 1) as f64), item))
                .collect(),
        )
    }

    #[test]
    fn a_save_is_written_as_toml_a_person_can_read_and_reads_back_the_same() {
        let text = |value: &str| Data::Text(value.to_owned());
        let save = named(vec![
            ("launches", Data::Number(3.0)),
            ("best", Data::Number(41.5)),
            ("name", text("Ada \"the\" Great\n\\o/ \u{1}")),
            ("sound", Data::Bool(true)),
            (
                "settings",
                named(vec![("volume", Data::Number(0.8)), ("keys", list(vec![text("A"), text("D")]))]),
            ),
            ("scores", list(vec![Data::Number(120.0), Data::Number(-0.0), Data::Number(1e21)])),
            ("levels", list(vec![named(vec![("stars", Data::Number(2.0))]), named(vec![])])),
            ("odd key", Data::empty()),
            ("1", Data::Number(f64::INFINITY)),
        ]);
        let written = document(&save).unwrap();
        assert_eq!(
            written,
            "\"1\" = inf\nbest = 41.5\nlaunches = 3\nlevels = [{ stars = 2 }, {}]\nname = \"Ada \\\"the\\\" Great\\n\\\\o/ \\u0001\"\n\"odd key\" = {}\nscores = [120, -0.0, 1000000000000000000000.0]\nsettings = { keys = [\"A\", \"D\"], volume = 0.8 }\nsound = true\n"
        );
        assert_eq!(read(&written), Ok(save.clone()));
        assert_eq!(document(&read(&written).unwrap()).unwrap(), written, "and writes the same text again");
        // Every number a script can make comes back as the same bits.
        for value in
            [0.1, 1.0 / 3.0, 9_007_199_254_740_993.0, f64::MIN_POSITIVE, -f64::MAX, 2.5e-9, 0.5, 41.25]
        {
            let written = document(&named(vec![("n", Data::Number(value))])).unwrap();
            assert_eq!(read(&written), Ok(named(vec![("n", Data::Number(value))])), "{written}");
        }
        assert_eq!(document(&Data::empty()).unwrap(), "");
        assert_eq!(read("").unwrap(), Data::empty());
    }

    #[test]
    fn tables_with_gaps_and_with_numbers_beside_names_are_kept_as_they_are() {
        let keyed = |entries: Vec<(DataKey, Data)>| Data::Table(entries.into());
        let number = DataKey::Number;
        // A best time for each stage played, and a table with both kinds of key.
        let times = keyed(vec![(number(3.0), Data::Number(41.5)), (number(7.0), Data::Number(60.0))]);
        let mixed = keyed(vec![
            (number(-2.0), Data::Bool(false)),
            (number(1.0), Data::Bool(true)),
            (DataKey::Text("2".into()), Data::Text("a name".into())),
            (DataKey::Text("a".into()), Data::Bool(true)),
        ]);
        let save = named(vec![("mixed", mixed), ("times", times.clone())]);
        let written = document(&save).unwrap();
        assert_eq!(
            written,
            "mixed = { -2 = false, 1 = true, \"2\" = \"a name\", a = true }\ntimes = { 3 = 41.5, 7 = 60 }\n"
        );
        assert_eq!(read(&written), Ok(save));
        // At the top of a slot too, and a list there is its keys.
        assert_eq!(document(&times).unwrap(), "3 = 41.5\n7 = 60\n");
        assert_eq!(read("3 = 41.5\n7 = 60\n"), Ok(times));
        let top = list(vec![Data::Number(5.0), Data::Number(6.0)]);
        assert_eq!(document(&top).unwrap(), "1 = 5\n2 = 6\n");
        assert_eq!(read("1 = 5\n2 = 6\n"), Ok(top));
        // What only looks like a number stays a name.
        let names = "007 = 1\n'12' = 2\n1e3 = 3\n";
        let read_names = read(names).unwrap();
        assert_eq!(
            read_names,
            named(vec![("007", Data::Number(1.0)), ("12", Data::Number(2.0)), ("1e3", Data::Number(3.0))])
        );
        assert_eq!(document(&read_names).unwrap(), "007 = 1\n\"12\" = 2\n1e3 = 3\n");

        let twice =
            keyed(vec![(number(1.0), Data::Bool(true)), (DataKey::Text("1".into()), Data::Bool(true))]);
        let unfit = document(&named(vec![("t", twice)])).unwrap_err();
        assert_eq!(
            (unfit.path.as_str(), unfit.problem.starts_with("has the number key 1 and the name")),
            ("data.t", true)
        );
        let half = keyed(vec![(number(1.5), Data::Bool(true))]);
        let unfit = document(&named(vec![("items", list(vec![Data::Number(1.0), half]))])).unwrap_err();
        assert_eq!(unfit.path, "data.items[2]");
        assert!(unfit.problem.starts_with("has the number key 1.5, and a number key in a save is a whole"));
    }

    #[test]
    fn a_number_comes_back_bit_for_bit_even_one_a_field_gave() {
        // A slider at 0.4 in a component is this number to a script, and is saved as it.
        let widened = f64::from(0.4f32);
        let written = document(&named(vec![("volume", Data::Number(widened))])).unwrap();
        assert_eq!(written, "volume = 0.4000000059604645\n");
        for value in [widened, 1.0 / 1_048_576.0, 0.1 + 0.2, 0.4] {
            let written = document(&named(vec![("n", Data::Number(value))])).unwrap();
            let Data::Table(entries) = read(&written).unwrap() else { panic!() };
            let Data::Number(back) = entries[0].1 else { panic!() };
            assert_eq!(back.to_bits(), value.to_bits(), "{written}");
        }
    }

    /// A save writes every not-a-number as `nan`, which reads back as one pattern. So a
    /// state that held another (`-(0/0)`, or `0/0` on another machine) and was saved and
    /// loaded must be the same world after: the same data and the same checksum.
    #[test]
    fn a_not_a_number_saved_and_loaded_is_the_same_world() {
        for nan in [f64::NAN, -f64::NAN, f64::from_bits(0x7ff8_0000_0000_0001)] {
            let kept = named(vec![("hp", Data::Number(nan))]);
            let back = read(&document(&kept).unwrap()).unwrap();
            assert_eq!(back, kept, "{:x}", nan.to_bits());
            let checksum = |data: Data| {
                let mut world = frost_core::World::new();
                world.set_state("rules.luau", data);
                world.checksum()
            };
            assert_eq!(checksum(back), checksum(kept), "{:x}", nan.to_bits());
        }
    }

    #[test]
    fn a_text_someone_wrote_by_hand_is_read_or_refused_in_words() {
        let read_by_hand =
            read("# mine\nbest = 0x10\nratio = 5e-1\n[settings]\nvolume = 1_000\nkeys = []\n").unwrap();
        assert_eq!(
            read_by_hand,
            named(vec![
                ("best", Data::Number(16.0)),
                ("ratio", Data::Number(0.5)),
                ("settings", named(vec![("volume", Data::Number(1000.0)), ("keys", Data::empty())])),
            ])
        );
        assert_eq!(
            read("since = 2026-11-23\n").unwrap_err(),
            "has `data.since`, which is a date, and a save holds numbers, strings, true or false, lists and tables"
        );
        assert!(read("best = \n").unwrap_err().starts_with("is not valid TOML: "));
    }
}
