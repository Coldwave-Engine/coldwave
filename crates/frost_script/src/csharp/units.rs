//! The C of a game's module in units by owner, each compiled on its own, at once, and kept
//! by its content (docs/fusion-native.md, "Units of C").
//!
//! wasm2c writes a module as one file of C, and a C compiler compiles one file on one core:
//! a game of fifty scripts was 72 MB of C, 53 s of one core, and all of it again after a
//! line of one script changed. Here wasm2c's file (as `machine.rs` leaves it) is cut by a
//! rule of ours, never by wasm2c's own `--num-outputs` (its files come from the functions'
//! sorted names and move when one function is added):
//!
//! - a function every method of which is one script's (`methods.rs`, `owners`) is in that
//!   script's unit, `s` and a hash of the script's file, and is named by the script and its
//!   method;
//! - a script of much C is several units: each large function is one of its own, with the
//!   smaller ones only it calls, so that a line changed in one method compiles that one
//!   again ([`apart`]);
//! - a function of several scripts (twins folded, `fusion/emit/twins.rs`), or of none of
//!   them (`#collect`, the routines of two lanes), is in one of [`SHARED`] units by its
//!   name, and is named by its content: its code with every callee left out, and the same
//!   of each function it calls;
//! - what has no method (the door, the allocators, the beginning) and the rest of wasm2c's
//!   file (the instance, the exports, the data) is the unit `rt`, its functions named by
//!   their content too.
//!
//! So a function's name, and the unit it is in, follow from what it is and whose it is,
//! not from its place in the module: a line changed in one script changes that script's
//! unit (of a long one, that method's) and nothing else, and only it is compiled again. Every unit includes `split.h`, the
//! top of wasm2c's file (its macros and helpers, the instance's types), and declares the
//! functions it defines and calls in the order of their names.
//!
//! The door (`door.c`) is one more unit. Each unit's object is kept under a key of its C,
//! that of every header it includes, the compiler's own words
//! for its version and every argument (`objects/KEY/unit.o`), made beside its place and
//! renamed in whole (`frost_platform::beside`, `put_whole`), never written again; the
//! [`MOST`] used last are kept. The objects are linked with the door as before.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// How many units the functions of several scripts or of none are spread over.
const SHARED: u64 = 8;

/// A shared function of fewer bytes of C than this is copied into each unit that calls it
/// (the engine's maths routines are): one in a unit of its own cost a kernel that calls it
/// 24% more instructions a step, inlined no longer.
const SMALL: usize = 16_384;

/// A script of this many bytes of C or more is more than one unit ([`apart`]): the C
/// compiler takes some 0.35 s for it. Cut in two, a smaller one's edit gains 0.1 s and the
/// game's first compile pays a fifth more of every core.
const LONG: usize = 524_288;

/// A function of such a script of this many bytes of C or more is a unit of its own: at this
/// size the C compiler folds none into its caller, not even where it has one, so that
/// nothing is made otherwise for being apart.
const LARGE: usize = 49_152;

/// How many objects the cache keeps, the used last: a game of a thousand scripts has about
/// as many units, and two such games fit.
const MOST: usize = 2_500;

/// What wasm2c calls a function of the module that has no name of its own: `w2c_game_f`
/// and its index.
const UNNAMED: &str = "w2c_game_f";

/// The C of a module in units: the header every unit includes, and each unit by its name.
pub(super) struct Split {
    pub header: String,
    pub units: BTreeMap<String, String>,
}

fn fnv(bytes: &[u8], seed: u64) -> u64 {
    bytes.iter().fold(seed ^ 0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

/// The index of the unnamed function a line declares or begins (`w2c_game_fN(`), if it does.
fn named_at(line: &str) -> Option<u32> {
    let at = line.find(UNNAMED)? + UNNAMED.len();
    let digits = line[at..].bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && line[at + digits..].starts_with('(')).then(|| line[at..at + digits].parse().ok()).flatten()
}

/// Each unnamed function `text` names, in order, with where its index starts and ends.
fn mentions(text: &str) -> Vec<(usize, usize, u32)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(UNNAMED) {
        let start = from + at + UNNAMED.len();
        let digits = text[start..].bytes().take_while(u8::is_ascii_digit).count();
        let after = text[start + digits..].bytes().next();
        let whole = !after.is_some_and(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if digits > 0 && whole {
            if let Ok(index) = text[start..start + digits].parse() {
                found.push((start, start + digits, index));
            }
        }
        from = start + digits.max(1);
    }
    found
}

/// `text` with every unnamed function by its name in `names`.
fn renamed(text: &str, names: &HashMap<u32, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (start, end, index) in mentions(text) {
        let Some(name) = names.get(&index) else { continue };
        out.push_str(&text[from..start - UNNAMED.len()]);
        out.push_str("w2c_");
        out.push_str(name);
        from = end;
    }
    out.push_str(&text[from..]);
    out
}

/// Letters, digits and `_` of a method's name, for a C name.
fn plain(method: &str) -> String {
    method.chars().map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '_' }).collect()
}

/// Gives each [`LARGE`] function of a [`LONG`] script a unit of its own, with every smaller one of the
/// script's that only it calls, however far round (the C compiler folds those into it). What
/// is left, called from two of them or from `outside` the script, stays the script's unit; a
/// script all of whose functions are with one large one is not cut. Answers which of those
/// left only the script itself calls.
fn apart(
    unit_of: &mut HashMap<u32, String>,
    names: &HashMap<u32, String>,
    callees: &HashMap<u32, Vec<u32>>,
    outside: &[u32],
    size: impl Fn(u32) -> usize,
) -> HashSet<u32> {
    let mut long: HashMap<String, usize> = HashMap::new();
    for (index, unit) in unit_of.iter().filter(|(_, unit)| unit.starts_with('s')) {
        *long.entry(unit.clone()).or_default() += size(*index);
    }
    let mut own: Vec<u32> = unit_of.keys().copied().collect();
    own.retain(|index| long.get(&unit_of[index]).is_some_and(|size| *size >= LONG));
    own.sort_unstable();
    let owned: HashSet<u32> = own.iter().copied().collect();
    // Which large function's unit each is in, or none for the script's own.
    let mut placed: HashMap<u32, Option<u32>> = HashMap::new();
    let mut callers: HashMap<u32, Vec<u32>> = HashMap::new();
    placed.extend(outside.iter().map(|index| (*index, None)));
    for (caller, called) in callees {
        match owned.contains(caller) {
            false => placed.extend(called.iter().map(|index| (*index, None))),
            true => called.iter().for_each(|index| callers.entry(*index).or_default().push(*caller)),
        }
    }
    placed.extend(own.iter().filter(|index| size(**index) >= LARGE).map(|index| (*index, Some(*index))));
    let settled: HashSet<u32> = placed.keys().copied().collect();
    let rest: Vec<u32> = own.iter().copied().filter(|index| !settled.contains(index)).collect();
    // From no answer to a large function's to the script's own, never back: it ends.
    let mut changed = true;
    while changed {
        changed = false;
        for index in &rest {
            let of = callers.get(index).into_iter().flatten().filter(|caller| *caller != index);
            let of = of.filter_map(|caller| placed.get(caller)).copied();
            let of = of.reduce(|one, other| if one == other { one } else { None });
            if let Some(of) = of.filter(|of| placed.get(index) != Some(of)) {
                placed.insert(*index, of);
                changed = true;
            }
        }
    }
    let mut places: HashMap<String, HashSet<Option<u32>>> = HashMap::new();
    for index in &own {
        places.entry(unit_of[index].clone()).or_default().insert(placed.get(index).copied().flatten());
    }
    own.retain(|index| places[&unit_of[index]].len() > 1);
    for index in &own {
        if let Some(Some(root)) = placed.get(index) {
            unit_of.insert(*index, names[root].trim_start_matches("game_").to_owned());
        }
    }
    own.retain(|index| placed.get(index) == Some(&None) && !settled.contains(index));
    own.into_iter().collect()
}

/// Cuts wasm2c's C of a module into units by `owners` (`methods.rs`).
pub(super) fn split(c: &str, owners: &str) -> Result<Split, String> {
    let fault = |what: &str| {
        format!(
            "the C of the game's module could not be cut into units: {what}; this is a fault of the engine's"
        )
    };
    let lines: Vec<&str> = c.split_inclusive('\n').collect();
    let declares = |line: &str| {
        line.starts_with("static ") && line.trim_end().ends_with(");") && named_at(line).is_some()
    };
    // A module with no function of its own (a mixed game none of whose classes Fusion
    // compiles: the door alone) is one unit, `rt`, and an empty header.
    let Some(first) = lines.iter().position(|line| declares(line)) else {
        let unit =
            format!("/* The unit `rt` of the game's C (csharp/units.rs). */\n#include \"split.h\"\n{c}");
        return Ok(Split { header: String::new(), units: BTreeMap::from([("rt".to_owned(), unit)]) });
    };
    let mut header: String = lines[..first].concat();
    let mut declared: HashMap<u32, String> = HashMap::new();
    let mut defined: BTreeMap<u32, String> = BTreeMap::new();
    let mut rest = String::new();
    let mut at = first;
    while at < lines.len() {
        let line = lines[at];
        if declares(line) {
            let index = named_at(line).ok_or_else(|| fault("a declaration"))?;
            declared.insert(index, line.trim_start_matches("static ").to_owned());
            at += 1;
        } else if let Some(data) = line.strip_prefix("static const u8 data_segment_data_") {
            // A data segment: in `rt`, which every unit that copies from it names.
            let end =
                (at..lines.len()).find(|&end| lines[end].starts_with("};")).ok_or_else(|| fault("data"))?;
            let name = data.split('[').next().unwrap_or_default();
            header.push_str(&format!("extern const u8 data_segment_data_{name}[];\n"));
            rest.push_str(lines[at].trim_start_matches("static "));
            rest.push_str(&lines[at + 1..=end].concat());
            at = end + 1;
        } else if line.starts_with("#ifndef wasm_multi_") {
            let end = (at..lines.len())
                .find(|&end| lines[end].starts_with("#endif"))
                .ok_or_else(|| fault("a struct"))?;
            header.push_str(&lines[at..=end].concat());
            at = end + 1;
        } else if !line.starts_with([' ', '#', '}'])
            && line.contains("(w2c_game* instance")
            && named_at(line).is_some()
        {
            let index = named_at(line).ok_or_else(|| fault("a function"))?;
            let end = (at..lines.len())
                .find(|&end| lines[end] == "}\n" || lines[end] == "}")
                .ok_or_else(|| fault("a function's end"))?;
            defined.insert(index, lines[at..=end].concat());
            at = end + 1;
        } else {
            rest.push_str(line);
            at += 1;
        }
    }
    // Whose each function is.
    let mut whose: HashMap<u32, Vec<(&str, &str)>> = HashMap::new();
    for line in owners.lines() {
        let mut words = line.splitn(3, '\t');
        let (Some(index), Some(file), Some(method)) = (words.next(), words.next(), words.next()) else {
            continue;
        };
        let index = index.parse().map_err(|_| fault("the owners' map"))?;
        whose.entry(index).or_default().push((file, method));
    }
    // A function's content: its code with every callee left out, then that of its callees.
    let callees: HashMap<u32, Vec<u32>> = defined
        .iter()
        .map(|(index, text)| (*index, mentions(text).into_iter().map(|(_, _, at)| at).collect()))
        .collect();
    let alone: HashMap<u32, u64> = defined
        .iter()
        .map(|(index, text)| {
            let mut masked = String::with_capacity(text.len());
            let mut from = 0;
            for (start, end, _) in mentions(text) {
                masked.push_str(&text[from..start]);
                from = end;
            }
            masked.push_str(&text[from..]);
            (*index, fnv(masked.as_bytes(), 0))
        })
        .collect();
    let content = |index: u32| {
        let called = callees[&index].iter().flat_map(|at| alone.get(at).copied().unwrap_or(0).to_le_bytes());
        fnv(&called.collect::<Vec<u8>>(), alone[&index])
    };
    let mut names: HashMap<u32, String> = HashMap::new();
    let mut unit_of: HashMap<u32, String> = HashMap::new();
    let mut taken: HashMap<String, u32> = HashMap::new();
    for &index in defined.keys() {
        let members = whose.get(&index).map(Vec::as_slice).unwrap_or_default();
        let files: Vec<&str> = members.iter().map(|(file, _)| *file).collect();
        let (name, unit) = match files.first() {
            Some(file) if !file.is_empty() && files.iter().all(|other| other == file) => {
                let script = fnv(file.as_bytes(), 0) as u32;
                let method = members.iter().map(|(_, method)| *method).min().unwrap_or_default();
                (format!("s{script:08x}_{}", plain(method)), format!("s{script:08x}"))
            }
            Some(_) => {
                let hash = content(index);
                (format!("h{hash:016x}"), format!("h{}", hash % SHARED))
            }
            None => (format!("r{:016x}", content(index)), "rt".to_owned()),
        };
        let count = taken.entry(name.clone()).or_insert(0);
        *count += 1;
        let name = if *count == 1 { name } else { format!("{name}_{count}") };
        names.insert(index, format!("game_{name}"));
        unit_of.insert(index, unit);
    }
    let rest_calls: Vec<u32> = mentions(&rest).into_iter().map(|(_, _, index)| index).collect();
    let between = apart(&mut unit_of, &names, &callees, &rest_calls, |index| defined[&index].len());
    // A function of several scripts or of none (`rt`'s too: the allocators), or of several
    // units of one script, of under
    // [`SMALL`] bytes of C is copied into each unit that calls it, as `static`, so the C compiler inlines it as it did in one file.
    let small = |index: &u32| {
        (!unit_of[index].starts_with('s') || between.contains(index)) && defined[index].len() < SMALL
    };
    let mut defines: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (index, unit) in unit_of.iter().filter(|(index, _)| !small(index)) {
        defines.entry(unit.clone()).or_default().push(*index);
    }
    defines.entry("rt".to_owned()).or_default();
    let calls_of = |index: &u32| callees.get(index).map(Vec::as_slice).unwrap_or_default();
    let mut members: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for (unit, own) in &defines {
        let mut all = own.clone();
        let mut seen: HashSet<u32> = all.iter().copied().collect();
        let mut look: Vec<u32> = if unit == "rt" { rest_calls.clone() } else { Vec::new() };
        look.extend(own.iter().flat_map(|index| calls_of(index).iter().copied()));
        while let Some(index) = look.pop() {
            if defined.contains_key(&index) && small(&index) && seen.insert(index) {
                all.push(index);
                look.extend(calls_of(&index).iter().copied());
            }
        }
        members.insert(unit.clone(), all);
    }
    // A function no other unit names is `static` in its own, as every function was in one
    // file: the C compiler may then inline it wholly and drop it.
    let mut named_in: HashMap<u32, HashSet<String>> = HashMap::new();
    for (unit, all) in &members {
        let called = all.iter().flat_map(|index| calls_of(index).iter());
        for index in called.chain(if unit == "rt" { rest_calls.iter() } else { [].iter() }) {
            named_in.entry(*index).or_default().insert(unit.clone());
        }
    }
    let local = |index: &u32, unit: &str| {
        small(index) || named_in.get(index).is_none_or(|units| units.iter().all(|named| named == unit))
    };
    let mut units = BTreeMap::new();
    for (unit, mut all) in members {
        all.sort_by(|a, b| names[a].cmp(&names[b]));
        let staticky = |index: &u32| if local(index, &unit) { "static " } else { "" };
        let mut body: String =
            all.iter().map(|index| format!("{}{}", staticky(index), defined[index])).collect();
        if unit == "rt" {
            body.insert_str(0, &rest);
        }
        let mut wanted: Vec<u32> = mentions(&body).into_iter().map(|(_, _, index)| index).collect();
        wanted.sort_by(|a, b| names.get(a).cmp(&names.get(b)));
        wanted.dedup();
        let mut text =
            format!("/* The unit `{unit}` of the game's C (csharp/units.rs). */\n#include \"split.h\"\n");
        for index in &wanted {
            text.push_str(staticky(index));
            text.push_str(declared.get(index).ok_or_else(|| fault("a function it calls is not declared"))?);
        }
        text.push_str(&body);
        units.insert(unit, renamed(&text, &names));
    }
    Ok(Split { header, units })
}

/// Writes `split` into `folder` (`split.h`, `units/NAME.c`) and gives each unit's file.
pub(super) fn write(split: &Split, folder: &Path) -> Result<Vec<PathBuf>, String> {
    let wrote =
        |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", super::slashed(at));
    fs::create_dir_all(folder.join("units")).map_err(|error| wrote(folder, error))?;
    fs::write(folder.join("split.h"), &split.header).map_err(|error| wrote(folder, error))?;
    let mut files = Vec::new();
    for (name, text) in &split.units {
        let file = PathBuf::from("units").join(format!("{name}.c"));
        fs::write(folder.join(&file), text).map_err(|error| wrote(&folder.join(&file), error))?;
        files.push(file);
    }
    Ok(files)
}

/// Compiles each unit of `units` (files under `folder`, with their C) with `compiler` (the
/// program and its arguments, every flag), on every core at once, each object kept under
/// `cache`'s `objects/` by its key (`same`: what is the same for every unit); answers each
/// object, linked into `folder/objects/` in the units' order, and how many were compiled.
fn compile(
    compiler: &[String],
    folder: &Path,
    same: &[&[u8]],
    units: &[(PathBuf, &str)],
    cache: &Path,
) -> Result<(Vec<PathBuf>, usize), String> {
    let objects = cache.join("objects");
    let wrote =
        |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", super::slashed(at));
    fs::create_dir_all(&objects).map_err(|error| wrote(&objects, error))?;
    fs::create_dir_all(folder.join("objects")).map_err(|error| wrote(folder, error))?;
    let keyed: Vec<(PathBuf, PathBuf)> = units
        .iter()
        .map(|(unit, text)| (unit.clone(), objects.join(keyed(compiler, same, text.as_bytes()))))
        .collect();
    // A unit's object in the folder, and it linked there from its place in the cache.
    let object =
        |unit: &Path| PathBuf::from("objects").join(unit.with_extension("o").file_name().unwrap_or_default());
    let link = |place: &Path, unit: &Path| {
        let to = folder.join(object(unit));
        let _ = fs::remove_file(&to);
        fs::hard_link(place.join("unit.o"), &to).or_else(|_| fs::copy(place.join("unit.o"), &to).map(|_| ()))
    };
    let next = AtomicUsize::new(0);
    let compiled = AtomicUsize::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let cores = std::thread::available_parallelism().map_or(4, std::num::NonZero::get);
    std::thread::scope(|scope| {
        for _ in 0..cores.min(keyed.len()) {
            scope.spawn(|| {
                while let Some((unit, place)) = keyed.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let used = place.join("used");
                    if place.join("unit.o").is_file() {
                        // Used now: the last to go.
                        let _ = fs::File::options()
                            .write(true)
                            .open(&used)
                            .and_then(|file| file.set_modified(std::time::SystemTime::now()));
                        // Linked into the folder at once; one another program took away
                        // meanwhile is compiled again.
                        if link(place, unit).is_ok() {
                            continue;
                        }
                    }
                    let making = frost_platform::beside(place);
                    let made =
                        fs::create_dir_all(&making).map_err(|error| error.to_string()).and_then(|()| {
                            Command::new(&compiler[0])
                                .args(&compiler[1..])
                                .args(["-I.", "-c"])
                                .arg(unit)
                                .arg("-o")
                                .arg(making.join("unit.o"))
                                .current_dir(folder)
                                .output()
                                .map_err(|error| format!("the C compiler did not start: {error}"))
                        });
                    match made {
                        Ok(output) if output.status.success() => {
                            compiled.fetch_add(1, Ordering::Relaxed);
                            let _ = fs::write(making.join("used"), "");
                            let _ = link(&making, unit);
                            let _ = frost_platform::put_whole(&making, place);
                        }
                        made => {
                            let _ = fs::remove_dir_all(&making);
                            let said = match made {
                                Ok(output) => format!(
                                    "`{}`: {}{}",
                                    super::slashed(unit),
                                    String::from_utf8_lossy(&output.stdout),
                                    String::from_utf8_lossy(&output.stderr)
                                ),
                                Err(why) => why,
                            };
                            failed
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .get_or_insert(said);
                        }
                    }
                }
            });
        }
    });
    if let Some(said) = failed.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner) {
        return Err(said);
    }
    // Each object was linked into the folder as it was found or made: the link reads it
    // there, whatever is let go of in the cache meanwhile.
    let mut linked = Vec::new();
    for (unit, _) in &keyed {
        let name = object(unit);
        if !folder.join(&name).is_file() {
            return Err(format!("`{}` was not made", super::slashed(&folder.join(&name))));
        }
        linked.push(name);
    }
    super::kept::prune(&objects, MOST);
    Ok((linked, compiled.into_inner()))
}

/// The key of `text` compiled by `compiler` with `same` beside it.
fn keyed(compiler: &[String], same: &[&[u8]], text: &[u8]) -> String {
    let mut key = super::kept::Key::new();
    for part in compiler.iter().map(String::as_bytes).chain(same.iter().copied()).chain([text]) {
        key.add(part);
    }
    key.text()
}

/// Compiles the C `machine.rs` wrote in `work` (`c`, its `game.c`) into `work/made` with `compiler` (the
/// program, its arguments and every flag), unless a library of the same key is kept in
/// `cache` (`kept.rs`): as one unit, `game.c` with the door, when `owners` is none; else cut
/// by them ([`split`]), each unit compiled at once on every core or its object kept, and
/// linked with the door. Answers the kept folder of the key, how many units there were and
/// how many were compiled.
pub(super) fn made(
    compiler: &[String],
    version: &[u8],
    c: &str,
    work: &Path,
    cache: &Path,
    owners: Option<&str>,
    log: &fs::File,
) -> Result<(PathBuf, usize, usize), String> {
    let wrote =
        |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", super::slashed(at));
    let command = |files: &[PathBuf]| -> Result<Command, String> {
        let mut command = Command::new(&compiler[0]);
        command.args(&compiler[1..]).arg("-I.").args(files).args(["-o", "made"]).current_dir(work);
        command
            .stdout(log.try_clone().map_err(|error| wrote(work, error))?)
            .stderr(log.try_clone().map_err(|error| wrote(work, error))?);
        Ok(command)
    };
    let Some(owners) = owners else {
        let kept = super::kept::run(
            cache,
            work,
            vec![command(&["door.c", "game.c"].map(PathBuf::from))?],
            &work.join("made"),
            &["made"],
        )?;
        return Ok((kept, 1, 1));
    };
    let splitting = frost_profile::span("compile.c.split");
    let split = split(c, owners)?;
    let files = write(&split, work)?;
    // The door includes the headers the units do: it is one more.
    let mut units = vec![(PathBuf::from("door.c"), super::machine::DOOR)];
    units.extend(files.into_iter().zip(split.units.values().map(String::as_str)));
    let types = fs::read(work.join("game.h")).map_err(|error| wrote(work, error))?;
    let [runtime, lanes] = super::machine::HEADERS.map(|(_, text)| text.as_bytes());
    let same = [version, split.header.as_bytes(), &types, runtime, lanes];
    // The library is kept by its units, in their order.
    let texts: Vec<&[u8]> = units.iter().map(|(_, text)| text.as_bytes()).collect();
    let key = keyed(compiler, &[&same[..], &texts[..]].concat(), b"linked");
    if let Some(kept) = super::kept::found(cache, &key) {
        if fs::copy(kept.join("made"), work.join("made")).is_ok() {
            return Ok((kept, units.len(), 0));
        }
    }
    drop(splitting);
    let compiling = frost_profile::span("compile.c.clang");
    let (objects, compiled) = compile(compiler, work, &same, &units, cache)?;
    drop(compiling);
    frost_profile::count("compile.units", compiled as u64);
    let linking = frost_profile::span("compile.c.link");
    command(&objects)?.status().map_err(|error| format!("the C compiler did not start: {error}"))?;
    drop(linking);
    super::kept::store(cache, work, &key, &work.join("made"), &["made"]);
    Ok((cache.join("kept").join(key), units.len(), compiled))
}

/// A module's key, for the folder of C it was compiled from before (`machine.rs`'s `c/`):
/// its bytes, whose each function is, the compiler with every argument and its own words
/// for its version, whether the C is the oracle's, and this program (its bytes: wasm2c's
/// one version, the door, the headers and every rule that writes and cuts the C are in it).
/// The C and its library are a function of these alone, so a module compiled before is not
/// written as C, cut or compiled again: its library is the one made then.
pub(super) struct Before {
    modules: PathBuf,
    key: String,
}

impl Before {
    pub(super) fn of(
        cache: &Path,
        module: &[u8],
        owners: Option<&str>,
        compiler: &[String],
        version: &[u8],
        held: bool,
    ) -> Self {
        let engine = super::emitted::engine().as_bytes();
        let held: &[u8] = if held { b"held" } else { b"" };
        let same = [engine, owners.unwrap_or("\0").as_bytes(), version, held];
        let key = keyed(compiler, &same, module);
        Self { modules: cache.join("modules"), key }
    }

    /// The folder of C under `folders` the module was compiled from, when it is there with
    /// its library; used now, both are the last to go.
    pub(super) fn found(&self, folders: &Path) -> Option<PathBuf> {
        let at = self.modules.join(&self.key);
        let place = folders.join(fs::read_to_string(at.join("c.txt")).ok()?.trim());
        if !place.join("made").is_file() {
            return None;
        }
        for used in [at.join("used"), place.join("used")] {
            let _ = fs::File::options()
                .write(true)
                .open(used)
                .and_then(|file| file.set_modified(std::time::SystemTime::now()));
        }
        Some(place)
    }

    /// Notes that the module was compiled from the folder of C called `c` (in `folders`).
    pub(super) fn made(&self, c: &Path) {
        let at = self.modules.join(&self.key);
        let making = frost_platform::beside(&at);
        let named = c.file_name().unwrap_or_default().to_string_lossy();
        let written = fs::create_dir_all(&making)
            .and_then(|()| fs::write(making.join("c.txt"), named.as_bytes()))
            .and_then(|()| fs::write(making.join("used"), ""));
        match written {
            Ok(()) => {
                let _ = frost_platform::put_whole(&making, &at);
            }
            Err(_) => {
                let _ = fs::remove_dir_all(&making);
            }
        }
        super::kept::prune(&self.modules, MOST);
    }
}

#[cfg(test)]
mod tests {
    use super::{keyed, split};

    /// What every unit includes is part of each object's key, the engine's headers too: an
    /// engine that brings another of them never takes a unit the one before compiled.
    #[test]
    fn a_unit_compiled_with_another_header_or_compiler_is_another_unit() {
        let compiler = ["cc", "-O2"].map(str::to_owned);
        let same: [&[u8]; 5] = [b"version", b"split.h", b"game.h", b"wasm-rt.h", b"simd128.h"];
        let key = keyed(&compiler, &same, b"unit");
        assert_eq!(key, keyed(&compiler, &same, b"unit"));
        assert_ne!(key, keyed(&compiler, &same, b"unit "));
        assert_ne!(key, keyed(&["cc", "-O1"].map(str::to_owned), &same, b"unit"));
        for at in 0..same.len() {
            let mut other = same;
            other[at] = b"another";
            assert_ne!(key, keyed(&compiler, &other, b"unit"), "header {at}");
        }
        // Nor do two parts meet where one ends sooner.
        assert_ne!(keyed(&compiler, &[b"ab", b"c"], b""), keyed(&compiler, &[b"a", b"bc"], b""));
    }

    /// wasm2c's shape, in small: the top, the declarations, a struct, a data segment, the
    /// rest, then the functions.
    fn c(functions: &[(u32, &str)]) -> String {
        let mut c = String::from("/* top */\n#include \"game.h\"\n#define TOP 1\n");
        for (index, _) in functions {
            c += &format!("static u32 w2c_game_f{index}(w2c_game*, u32);\n");
        }
        c += "#ifndef wasm_multi_ii\nstruct wasm_multi_ii { u32 i0; u32 i1; };\n#endif\n";
        c += "static const u8 data_segment_data_w2c_game_d0[] = {\n  0x61, 0x00,\n};\n";
        c += "void wasm2c_game_instantiate(w2c_game* instance) {\n  w2c_game_f2(instance, 0);\n}\n";
        for (index, body) in functions {
            c += &format!("u32 w2c_game_f{index}(w2c_game* instance, u32 var_p0) {{\n  {body}\n}}\n");
        }
        c
    }

    #[test]
    fn a_change_to_one_script_changes_its_unit_alone_and_every_function_is_defined_once() {
        let owners = "2\ta.cs\tstep\n3\tb.cs\tstep\n4\ta.cs\thelp\n4\tb.cs\thelp\n5\t\t#collect\n";
        let before = c(&[
            (2, "return w2c_game_f4(instance, 1);"),
            (3, "return w2c_game_f4(instance, 2);"),
            (4, "return var_p0 + 1;"),
            (5, "return 0;"),
            (6, "return w2c_game_f5(instance, var_p0);"),
        ]);
        // a.cs gains a function before every other: each index after it is one more.
        let after = c(&[
            (2, "return w2c_game_f5(instance, 7);"),
            (3, "return var_p0;"),
            (4, "return w2c_game_f5(instance, 2);"),
            (5, "return var_p0 + 1;"),
            (6, "return 0;"),
            (7, "return w2c_game_f6(instance, var_p0);"),
        ]);
        let after_owners =
            "2\ta.cs\tstep\n3\ta.cs\tnew\n4\tb.cs\tstep\n5\ta.cs\thelp\n5\tb.cs\thelp\n6\t\t#collect\n";
        let (one, two) = (split(&before, owners).unwrap(), split(&after, after_owners).unwrap());
        let names: Vec<&String> = one.units.keys().collect();
        assert!(names.len() >= 3, "{names:?}: a.cs, b.cs, rt (the small shared copied into them)");
        let a = one
            .units
            .keys()
            .find(|name| {
                one.units[*name].contains("_step(w2c_game* instance")
                    && one.units[*name].contains("(instance, 1)")
            })
            .unwrap();
        for (name, text) in &one.units {
            assert!(text.starts_with("/* The unit"), "{name}");
            assert!(!text.contains("w2c_game_f"), "{name} names a function by its index: {text}");
            if name != a {
                assert_eq!(Some(text), two.units.get(name), "{name} changed");
            }
        }
        assert_ne!(one.units.get(a), two.units.get(a));
        assert_eq!(one.header, two.header);
        assert!(one.header.contains("extern const u8 data_segment_data_w2c_game_d0[];"));
        assert!(one.header.contains("struct wasm_multi_ii"));
        // Every function defined: once where other units call it, else `static` in each
        // unit that has it.
        let defined: Vec<&str> = two
            .units
            .values()
            .flat_map(|text| text.lines())
            .filter(|line| line.ends_with("u32 var_p0) {"))
            .collect();
        let outside: Vec<&&str> = defined.iter().filter(|line| !line.starts_with("static ")).collect();
        let once: std::collections::HashSet<&&&str> = outside.iter().collect();
        assert_eq!(once.len(), outside.len(), "{outside:?}");
        // f7 is called by nothing: a small function no unit reaches is in none.
        assert!(defined.len() >= 5, "{defined:?}");
    }

    /// A script of much C: each large function a unit, with what only it calls; what two of
    /// them call in both, `static`; what is called from outside in the script's own.
    #[test]
    fn a_change_to_one_method_of_a_long_script_changes_that_method_s_unit_alone() {
        let owners = "2\ta.cs\tcctor\n3\ta.cs\tstep\n4\ta.cs\tdraw\n5\ta.cs\tenter\n6\ta.cs\tsort\n7\ta.cs\tboth\n8\ta.cs\tdeep\n";
        let much = "var_p0 += 1u;\n  ".repeat(20_000);
        let of = |draw: &str| {
            let step = format!("{much}w2c_game_f6(instance, 1); return w2c_game_f7(instance, 2);");
            let draw = format!("{much}{draw} return w2c_game_f7(instance, w2c_game_f5(instance, 3));");
            let functions = [
                (2, "return 1;"),
                (3, step.as_str()),
                (4, draw.as_str()),
                (5, much.as_str()),
                (6, "return w2c_game_f8(instance, w2c_game_f6(instance, 4));"),
                (7, "return var_p0 + 2;"),
                (8, "return var_p0 + 3;"),
            ];
            split(&c(&functions), owners).unwrap().units
        };
        let one = of("");
        let names: Vec<&str> =
            one.keys().map(|name| name.split_once('_').map_or("own", |(_, of)| of)).collect();
        assert_eq!(names, ["own", "own", "draw", "enter", "step"], "{:?}", one.keys());
        let has = |unit: &str, what: &str| {
            let (_, text) = one.iter().find(|(name, _)| name.ends_with(unit)).unwrap();
            text.lines().any(|line| line.ends_with("u32 var_p0) {") && line.contains(what))
        };
        assert!(has("_step", "_sort(") && has("_step", "_deep(") && !has("_draw", "_sort("));
        assert!(has("_step", "_both(") && has("_draw", "_both(") && !has("_enter", "_both("));
        let two = of("var_p0 += 7u;");
        let changed: Vec<&String> = one.keys().filter(|name| one.get(*name) != two.get(*name)).collect();
        assert!(matches!(&changed[..], [name] if name.ends_with("_draw")), "{changed:?}");
    }

    /// A module with no function of its own, the door's alone (a mixed game none of whose
    /// classes Fusion compiles), is one unit of the whole C: it was refused ("it declares no
    /// function"), and so was the game's export.
    #[test]
    fn a_module_with_no_function_of_its_own_is_one_unit_of_the_whole_c() {
        let c = c(&[]).replace("  w2c_game_f2(instance, 0);\n", "");
        let split = split(&c, "").unwrap();
        assert_eq!(split.header, "");
        assert_eq!(split.units.keys().collect::<Vec<_>>(), ["rt"]);
        assert!(split.units["rt"].ends_with(&c) && split.units["rt"].contains("#include \"split.h\"\n"));
    }
}
