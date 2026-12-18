//! Fusion's module of a game kept by what it is emitted from (`kept.rs`, the one mechanism):
//! the trees of each script by its name, in the game's order, the schema, whether it is for
//! machine code, and the program that emits it, by the bytes of this `frost`. An export of a
//! game whose scripts did not change emits nothing: the module and all that is said of it
//! are read back (at 50 scripts emitting took 2 to 4 s).

use std::fs;
use std::sync::OnceLock;

use super::{kept, sdk};
use crate::fusion::{Call, Game, Loop, Method};

/// What a kept module is: one file, each of the game's fields in turn (`Writing`).
const KEEP: &[&str] = &["game.kept"];

/// The game `emit` makes of `trees`, or the one it made of the same before.
pub(super) fn kept(
    schema: &str,
    trees: &[(&str, &str)],
    native: bool,
    emit: impl FnOnce() -> Result<Game, String>,
) -> Result<Game, String> {
    let cache = sdk::work().join("fusion-emit");
    let folder = frost_platform::beside(&cache.join("asked"));
    let asked = (|| {
        fs::create_dir_all(folder.join("trees"))?;
        fs::write(folder.join("engine.txt"), engine())?;
        fs::write(folder.join("schema.txt"), schema)?;
        fs::write(folder.join("native.txt"), if native { "machine code" } else { "page" })?;
        for (at, (name, tree)) in trees.iter().enumerate() {
            fs::write(folder.join("trees").join(format!("{at:05}.ir")), format!("{name}\n{tree}"))?;
        }
        std::io::Result::Ok(())
    })();
    let key = match asked.map(|()| kept::kept_or_key(&cache, &folder, &[], KEEP)) {
        Ok(Ok(_)) => match fs::read(folder.join(KEEP[0])).ok().and_then(|bytes| read(&bytes)) {
            Some(game) => {
                let _ = fs::remove_dir_all(&folder);
                return Ok(game);
            }
            None => None,
        },
        Ok(Err(key)) => Some(key),
        Err(_) => None,
    };
    let made = emit();
    if let (Ok(game), Some(key)) = (&made, key) {
        if fs::write(folder.join(KEEP[0]), write(game)).is_ok() {
            kept::store(&cache, &folder, &key, &folder.join(KEEP[0]), KEEP);
        }
    }
    let _ = fs::remove_dir_all(&folder);
    made
}

/// This program, by its bytes: what emits a module is in it (read once).
pub(super) fn engine() -> &'static str {
    static ENGINE: OnceLock<String> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let bytes = std::env::current_exe().and_then(fs::read).unwrap_or_default();
        let (mut a, mut b) = (0xCBF2_9CE4_8422_2325_u64, 0x6C62_272E_07BB_0142_u64);
        for word in bytes.chunks(8) {
            let mut eight = [0u8; 8];
            eight[..word.len()].copy_from_slice(word);
            let word = u64::from_le_bytes(eight);
            a = (a ^ word).wrapping_mul(0x0100_0000_01B3);
            b = (b ^ word.rotate_left(29)).wrapping_mul(0x0000_0100_0000_01B3 | 0x2_0000);
        }
        format!("{:016x}{:016x} {}\n", a, b, bytes.len())
    })
}

/// A game's fields in turn, each text as its length in bytes, a colon and its bytes.
struct Writing(Vec<u8>);

impl Writing {
    fn text(&mut self, text: &str) {
        self.0.extend_from_slice(format!("{}:", text.len()).as_bytes());
        self.0.extend_from_slice(text.as_bytes());
    }
    fn number(&mut self, number: u64) {
        self.text(&number.to_string());
    }
}

fn write(game: &Game) -> Vec<u8> {
    let mut out = Writing(Vec::new());
    out.0.extend_from_slice(format!("{}:", game.bytes.len()).as_bytes());
    out.0.extend_from_slice(&game.bytes);
    out.number(game.widened as u64);
    out.number(game.loops.len() as u64);
    for one in &game.loops {
        out.text(&one.script);
        out.text(&one.method);
        out.number(u64::from(one.line));
        out.text(one.why.as_deref().map_or("", |_| "1"));
        out.text(one.why.as_deref().unwrap_or_default());
        out.number(u64::from(one.hand));
        out.number(u64::from(one.threads));
        out.text(one.looks.as_deref().map_or("", |_| "1"));
        out.text(one.looks.as_deref().unwrap_or_default());
    }
    out.number(game.calls.len() as u64);
    for one in &game.calls {
        out.text(&one.script);
        out.text(&one.method);
        out.number(u64::from(one.line));
        out.number(u64::from(one.op));
        out.text(one.how);
    }
    out.number(game.functions.len() as u64);
    for one in &game.functions {
        out.text(&one.script);
        out.text(&one.method);
        out.number(u64::from(one.function));
        out.number(u64::from(one.lines.0));
        out.number(u64::from(one.lines.1));
        out.number(u64::from(one.caught));
    }
    out.text(&game.owners);
    out.number(game.descriptions.len() as u64);
    for one in &game.descriptions {
        out.text(one);
    }
    for truth in [game.random, game.sorts, game.maths, game.engine] {
        out.number(u64::from(truth));
    }
    out.0
}

/// What [`write`] wrote, or nothing when it is not that.
fn read(bytes: &[u8]) -> Option<Game> {
    let mut at = 0;
    let mut next = || -> Option<&[u8]> {
        let colon = at + bytes.get(at..)?.iter().position(|byte| *byte == b':')?;
        let length: usize = std::str::from_utf8(&bytes[at..colon]).ok()?.parse().ok()?;
        let field = bytes.get(colon + 1..colon + 1 + length)?;
        at = colon + 1 + length;
        Some(field)
    };
    let module = next()?.to_vec();
    let fields = &mut std::iter::from_fn(|| String::from_utf8(next()?.to_vec()).ok());
    let num = |fields: &mut dyn Iterator<Item = String>| fields.next()?.parse::<u64>().ok();
    let widened = num(fields)? as usize;
    let mut loops = Vec::new();
    for _ in 0..num(fields)? {
        let (script, method, line) = (fields.next()?, fields.next()?, num(fields)? as u32);
        let (has, why) = (fields.next()?, fields.next()?);
        let why = (!has.is_empty()).then_some(why);
        let (hand, threads) = (num(fields)? != 0, num(fields)? != 0);
        let (has, looks) = (fields.next()?, fields.next()?);
        let looks = (!has.is_empty()).then_some(looks);
        loops.push(Loop { script, method, line, why, hand, threads, looks });
    }
    let mut calls = Vec::new();
    for _ in 0..num(fields)? {
        let (script, method, line, op) =
            (fields.next()?, fields.next()?, num(fields)? as u32, num(fields)? as u32);
        let said = fields.next()?;
        let how = HOW.iter().find(|how| **how == said)?;
        calls.push(Call { script, method, line, op, how });
    }
    let mut functions = Vec::new();
    for _ in 0..num(fields)? {
        let (script, method, function) = (fields.next()?, fields.next()?, num(fields)? as u32);
        let lines = (num(fields)? as u32, num(fields)? as u32);
        functions.push(Method { script, method, function, lines, caught: num(fields)? != 0 });
    }
    let owners = fields.next()?;
    let descriptions = (0..num(fields)?).map(|_| fields.next()).collect::<Option<Vec<String>>>()?;
    let [random, sorts, maths, engine] =
        [num(fields)?, num(fields)?, num(fields)?, num(fields)?].map(|n| n != 0);
    fields.next().is_none().then_some(Game {
        bytes: module,
        widened,
        loops,
        calls,
        functions,
        owners,
        descriptions,
        random,
        sorts,
        maths,
        engine,
    })
}

/// Each way a call is asked (`Call::how`), by which one is read back.
const HOW: &[&str] = &["maths", "key", "number", "truth", "text", "written", "made"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_is_emitted_once_for_the_same_trees_and_read_back_whole() {
        let schema = format!("a test's {} {:?}", std::process::id(), std::time::SystemTime::now());
        let trees = [("a.cs", "(trees of a)"), ("b.cs", "(trees\tof b\n)")];
        let game = || Game {
            bytes: vec![0, 97, 115, 109, 58, 1],
            widened: 2,
            loops: vec![Loop {
                script: "a.cs".into(),
                method: "A_step".into(),
                line: 7,
                why: Some("a: colon\tand tab".into()),
                hand: false,
                threads: true,
                looks: Some("a: part".into()),
            }],
            calls: vec![Call { script: "a.cs".into(), method: "A_step".into(), line: 9, op: 3, how: "key" }],
            functions: vec![Method {
                script: String::new(),
                method: "n1".into(),
                function: 3,
                lines: (0, 0),
                caught: true,
            }],
            owners: "3\t\tn1\n".into(),
            descriptions: vec!["statics 8\n".into(), String::new()],
            random: true,
            sorts: false,
            maths: true,
            engine: false,
        };
        // The program is read: its bytes are in every key.
        assert!(!engine().ends_with(" 0\n"), "{}", engine());
        let emitted = std::cell::Cell::new(0);
        let emit = || {
            emitted.set(emitted.get() + 1);
            Ok(game())
        };
        let first = kept(&schema, &trees, true, emit).unwrap();
        let again = kept(&schema, &trees, true, emit).unwrap();
        assert_eq!(emitted.get(), 1, "the same trees: emitted once");
        assert_eq!(write(&again), write(&first));
        assert_eq!(read(&write(&first)).map(|game| write(&game)), Some(write(&game())));
        // Another tree, or a page's module in place of machine code's: emitted again.
        kept(&schema, &trees[..1], true, emit).unwrap();
        kept(&schema, &trees, false, emit).unwrap();
        assert_eq!(emitted.get(), 3);
        // What failed is not kept.
        assert!(kept(&format!("{schema} 2"), &trees, true, || Err("no".to_owned())).is_err());
        kept(&format!("{schema} 2"), &trees, true, emit).unwrap();
        assert_eq!(emitted.get(), 4);
    }
}
