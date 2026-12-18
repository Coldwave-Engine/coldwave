//! What a C# script reads of a save or a data file and writes to a save, and how it
//! crosses: Luau's tables, as C#'s `Coldwave.Table`, a flat map from a path to a value. A path
//! is the keys on the way, with a `.` between (`waves.1.count`: key `waves`, then the
//! number 1, then `count`), so a table of tables crosses whole and comes back the same.
//! It crosses as text: an entry each, `path` `kind` `value` between unit separators
//! (U+001F) and entries between record separators (U+001E); the kind is `n`, `b` or `t`,
//! and a number is written so it reads back to the same bits.
//!
//! An empty table holds no path, so it does not cross; and a key that is text with a `.`
//! in it, or text that reads as a number, comes back as other keys. Saves and data files
//! made by Luau scripts and by hand rarely have either, and a C# script that writes one
//! gets what it wrote back.

use frost_core::{Data, DataKey};

const ENTRY: char = '\u{1e}';
const PART: char = '\u{1f}';

fn key(key: &DataKey) -> String {
    match key {
        DataKey::Number(number) if number.fract() == 0.0 && number.abs() < 9.0e15 => {
            format!("{}", *number as i64)
        }
        DataKey::Number(number) => format!("{number:?}"),
        DataKey::Text(text) => text.clone(),
    }
}

fn walk(path: &str, data: &Data, into: &mut String) {
    let mut entry = |kind: char, value: String| {
        if !into.is_empty() {
            into.push(ENTRY);
        }
        into.push_str(path);
        into.push(PART);
        into.push(kind);
        into.push(PART);
        into.push_str(&value);
    };
    match data {
        Data::Number(number) => entry('n', format!("{number:?}")),
        Data::Bool(on) => entry('b', if *on { "1" } else { "0" }.to_owned()),
        Data::Text(text) => entry('t', text.clone()),
        Data::Numbers(_) => entry('t', data.text().unwrap_or_default().into_owned()),
        Data::Table(entries) => {
            for (at, value) in entries {
                let path = if path.is_empty() { key(at) } else { format!("{path}.{}", key(at)) };
                walk(&path, value, into);
            }
        }
    }
}

/// A table as it crosses to C#. A value that is not a table crosses under the path "".
pub(crate) fn flat(data: &Data) -> String {
    let mut text = String::new();
    walk("", data, &mut text);
    text
}

/// Puts `value` into `table` at the keys of `path`.
fn put(table: &mut Vec<(DataKey, Data)>, path: &[&str], value: Data) {
    let Some((first, rest)) = path.split_first() else { return };
    let at = match first.parse::<f64>() {
        Ok(number) if number.is_finite() => DataKey::Number(number),
        _ => DataKey::Text((*first).to_owned()),
    };
    let found = table.iter().position(|(key, _)| *key == at);
    if rest.is_empty() {
        match found {
            Some(found) => table[found].1 = value,
            None => table.push((at, value)),
        }
        return;
    }
    let found = found.unwrap_or_else(|| {
        table.push((at, Data::Table(Vec::new())));
        table.len() - 1
    });
    if !matches!(table[found].1, Data::Table(_)) {
        table[found].1 = Data::Table(Vec::new());
    }
    if let Data::Table(inner) = &mut table[found].1 {
        put(inner, rest, value);
    }
}

/// Puts every table's keys in the order `Data` keeps them: numbers first, smallest
/// first, then text in byte order.
fn order(data: &mut Data) {
    if let Data::Table(entries) = data {
        entries.sort_by(|(a, _), (b, _)| match (a, b) {
            (DataKey::Number(a), DataKey::Number(b)) => a.total_cmp(b),
            (DataKey::Number(_), DataKey::Text(_)) => std::cmp::Ordering::Less,
            (DataKey::Text(_), DataKey::Number(_)) => std::cmp::Ordering::Greater,
            (DataKey::Text(a), DataKey::Text(b)) => a.as_bytes().cmp(b.as_bytes()),
        });
        for (_, value) in entries {
            order(value);
        }
    }
}

/// A table from the text C# sends: refused when an entry is not one.
pub(crate) fn table(text: &str) -> Result<Data, String> {
    let mut entries = Vec::new();
    for entry in text.split(ENTRY).filter(|entry| !entry.is_empty()) {
        let mut parts = entry.splitn(3, PART);
        let (path, kind, value) = (parts.next(), parts.next(), parts.next());
        let (Some(path), Some(kind), Some(value)) = (path, kind, value) else {
            return Err("a `Table` that did not cross whole".to_owned());
        };
        let value = match kind {
            "n" => Data::Number(value.parse().map_err(|_| format!("`{value}` is not a number"))?),
            "b" => Data::Bool(value == "1"),
            _ => Data::Text(value.to_owned()),
        };
        let path: Vec<&str> = path.split('.').collect();
        put(&mut entries, &path, value);
    }
    let mut data = Data::Table(entries);
    order(&mut data);
    Ok(data)
}

impl super::calls::Calls {
    fn keeper(&self, call: &str) -> Result<std::rc::Rc<dyn frost_core::Saves>, String> {
        self.saves.clone().ok_or_else(|| {
            format!("`{call}` needs somewhere to keep saves, and this program gave the scripts none")
        })
    }

    /// Answers calls 46 to 50: `Save.Get`, `Save.Set`, `Save.Delete`, `Save.Slots` and
    /// `Data.Get`. A save is input and output of the game, not the world: these change
    /// nothing a step holds, and are done at once, as Luau's are.
    pub(crate) fn tables(&mut self, op: i32, numbers: &mut [f64], texts: &[String]) -> super::calls::Asked {
        use super::calls::Answer;
        let text = |at: usize| texts.get(at).map_or("", String::as_str);
        match op {
            46 => {
                let kept = self.keeper("Save.Get")?.get(text(0))?;
                numbers[0] = f64::from(u8::from(kept.is_some()));
                Ok(Answer::Text(kept.as_ref().map(flat).unwrap_or_default()))
            }
            47 => {
                let data = table(text(1))?;
                let keeper = self.keeper("Save.Set")?;
                self.keep_save(text(0));
                keeper.set(text(0), data)?;
                Ok(Answer::Numbers)
            }
            48 => {
                let keeper = self.keeper("Save.Delete")?;
                self.keep_save(text(0));
                keeper.delete(text(0))?;
                Ok(Answer::Numbers)
            }
            49 => Ok(Answer::Text(self.keeper("Save.Slots")?.slots().join("\u{1e}"))),
            50 => {
                let found = self.data.iter().find(|(name, _)| name == text(0));
                let (_, values) = found.ok_or_else(|| {
                    let names: Vec<&str> = self.data.iter().map(|(name, _)| name.as_str()).collect();
                    format!(
                        "the project has no data file \"{}\": its `data` lists {}",
                        text(0),
                        if names.is_empty() { "none".to_owned() } else { names.join(", ") }
                    )
                })?;
                Ok(Answer::Text(flat(values)))
            }
            _ => Err(format!("the engine has no call number {op}")),
        }
    }
}

impl super::calls::Calls {
    /// Keeps what a save slot holds before this attempt first writes it, when a step that
    /// may run again is running (`saves_kept`).
    pub(crate) fn keep_save(&mut self, slot: &str) {
        let (Some(kept), Some(saves)) = (&mut self.saves_kept, &self.saves) else { return };
        if !kept.iter().any(|(name, _)| name == slot) {
            let before: Option<frost_core::Data> = saves.get(slot).ok().flatten();
            kept.push((slot.to_owned(), before));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_of_tables_crosses_whole_and_comes_back_the_same() {
        let data = Data::Table(vec![
            (DataKey::Text("best".to_owned()), Data::Number(120.5)),
            (
                DataKey::Text("waves".to_owned()),
                Data::Table(vec![
                    (
                        DataKey::Number(1.0),
                        Data::Table(vec![(DataKey::Text("count".to_owned()), Data::Number(3.0))]),
                    ),
                    (DataKey::Number(2.0), Data::Bool(true)),
                ]),
            ),
            (DataKey::Text("who".to_owned()), Data::Text("Ada".to_owned())),
        ]);
        let text = flat(&data);
        assert!(text.contains("waves.1.count\u{1f}n\u{1f}3.0"), "{text:?}");
        assert_eq!(table(&text).unwrap(), data);
        let tenth = Data::Table(vec![(DataKey::Text("x".to_owned()), Data::Number(0.1))]);
        assert_eq!(table(&flat(&tenth)).unwrap(), tenth, "to the bit");
    }

    /// Fusion's oracle of data tables answers `Data.Get` from a file of its own
    /// (`tests/fusion_oracle/tables.txt`). The numbers of its `data/numbers.toml` are held
    /// here to what a table that crosses says of each: the path names a number's bits and
    /// the value is that number as `flat` writes it. And an infinity crosses as `inf`,
    /// which is what that oracle hands .NET and Fusion to refuse.
    #[test]
    fn the_numbers_the_oracle_reads_are_the_engine_s_own_text_of_each() {
        let one =
            |number: f64| flat(&Data::Table(vec![(DataKey::Text("v".to_owned()), Data::Number(number))]));
        let all = include_str!("../../tests/fusion_oracle/tables.txt");
        let numbers = all.split("== data/numbers.toml\n").nth(1).unwrap();
        let mut held = 0;
        for line in numbers.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            let bits = u64::from_str_radix(parts[0].strip_prefix("n.").unwrap(), 16).unwrap();
            assert_eq!((parts[1], one(f64::from_bits(bits))), ("n", format!("v\u{1f}n\u{1f}{}", parts[2])));
            held += 1;
        }
        assert_eq!(held, 399);
        assert_eq!(one(f64::INFINITY), "v\u{1f}n\u{1f}inf");
        assert_eq!(one(f64::NEG_INFINITY), "v\u{1f}n\u{1f}-inf");
        assert_eq!(one(f64::NAN), "v\u{1f}n\u{1f}NaN");
    }
}
