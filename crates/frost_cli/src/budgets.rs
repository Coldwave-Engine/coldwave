//! `frost budgets`: measure what can be measured today and compare it to `budgets.toml`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

/// Parses the small subset of TOML that `budgets.toml` uses: `[section]` headers and
/// `key = number` lines. Returns `section.key -> value`.
pub(crate) fn parse(text: &str) -> Result<BTreeMap<String, f64>, String> {
    let mut out = BTreeMap::new();
    let mut section = String::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.trim().to_owned();
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("line {}: expected `key = number`, found `{line}`", n + 1))?;
        let value: f64 = value
            .trim()
            .parse()
            .map_err(|_| format!("line {}: `{}` is not a number", n + 1, value.trim()))?;
        out.insert(format!("{section}.{}", key.trim()), value);
    }
    Ok(out)
}

/// Walks up from `start` to the directory that holds `budgets.toml`.
fn find_root(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|dir| dir.join("budgets.toml").is_file()).map(Path::to_path_buf)
}

/// The budgets of the checkout the current folder is in, as `section.key -> value`.
pub(crate) fn here() -> Result<BTreeMap<String, f64>, String> {
    let start = std::env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?;
    let root = find_root(&start).ok_or_else(|| {
        format!("no budgets.toml in {} or any parent. Run this inside a Coldwave checkout.", slashed(&start))
    })?;
    let text = fs::read_to_string(root.join("budgets.toml"))
        .map_err(|e| format!("cannot read budgets.toml: {e}"))?;
    parse(&text)
}

/// Counts the crates in `crates/`.
pub(crate) fn count_crates(root: &Path) -> usize {
    let Ok(entries) = fs::read_dir(root.join("crates")) else { return 0 };
    entries.flatten().filter(|e| e.path().join("Cargo.toml").is_file()).count()
}

/// Finds the longest source file under `dir`, skipping build output and hidden folders.
pub(crate) fn longest_file(dir: &Path, best: &mut (usize, PathBuf)) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            longest_file(&path, best);
        } else if matches!(path.extension().and_then(|e| e.to_str()), Some("rs" | "luau" | "ts" | "tsx")) {
            let lines = fs::read_to_string(&path).map(|t| t.lines().count()).unwrap_or(0);
            if lines > best.0 {
                *best = (lines, path);
            }
        }
    }
}

/// Runs the command. `Ok(true)` means every measured budget holds.
///
/// `native` is a folder written by `frost export desktop`. When it is given, the native
/// size budget is measured from it: every file in the folder, the player and the game,
/// in megabytes of a million bytes. The folder to give is an export of `fixtures/empty`.
///
/// `web` is a folder written by `frost export web`. When it is given, the web download
/// budget is measured from it: the larger of what the two kinds of browser download,
/// with gzip, in megabytes of a million bytes. The budget is for an empty game, so the
/// folder to give is an export of `fixtures/empty`.
///
/// `scripted` is the same pair of folders for a game with a script (`fixtures/2d`). Its
/// sizes are printed after the budgets and held to none: the empty game's player has no
/// Luau in it, so a change to what every real game ships shows here and nowhere else.
/// `csharp` is a web export of a small game in C# (`fixtures/csharp/again`): what each kind
/// of browser downloads of it with gzip, the player, .NET's runtime and the scripts, is held
/// to `size.web_csharp_game_gzip_mb` (the larger of the two, which is WebGL2's), the
/// maintainers' 4.0 MB of 7 Dec 2026.
pub(crate) fn run(
    root: Option<PathBuf>,
    native: Option<PathBuf>,
    web: Option<PathBuf>,
    scripted: (Option<PathBuf>, Option<PathBuf>),
    csharp: Option<PathBuf>,
) -> Result<bool, String> {
    let start = match root {
        Some(dir) => dir,
        None => std::env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?,
    };
    let root = find_root(&start).ok_or_else(|| {
        format!("no budgets.toml in {} or any parent. Run this inside a Coldwave checkout.", slashed(&start))
    })?;
    let text = fs::read_to_string(root.join("budgets.toml"))
        .map_err(|e| format!("cannot read budgets.toml: {e}"))?;
    let budgets = parse(&text)?;

    let crates = count_crates(&root);
    let mut longest = (0, PathBuf::new());
    longest_file(&root, &mut longest);
    let mut measured: BTreeMap<String, (f64, String)> = BTreeMap::from([
        ("structure.crates_max".to_owned(), (crates as f64, format!("{crates} crates"))),
        (
            "structure.file_lines_max".to_owned(),
            (
                longest.0 as f64,
                format!(
                    "{} lines in {}",
                    longest.0,
                    slashed(longest.1.strip_prefix(&root).unwrap_or(&longest.1))
                ),
            ),
        ),
    ]);
    let core = crate::reference::tokens(&frost_remote::reference::core());
    measured.insert(
        "api.script_reference_core_tokens".to_owned(),
        (core as f64, format!("{core} tokens in the core plus index `frost reference` prints")),
    );
    let mut largest = (0, "");
    for (name, _) in frost_remote::reference::PAGES {
        let count = crate::reference::tokens(&frost_remote::reference::read(name).unwrap());
        if count > largest.0 {
            largest = (count, name);
        }
        if let Some(limit) = budgets.get("api.script_reference_page_tokens") {
            let status = if count as f64 <= *limit { "ok" } else { "FAIL" };
            println!("{status:5} reference page `{name}` has {count} tokens; the limit is {limit}.");
        }
    }
    measured.insert(
        "api.script_reference_page_tokens".to_owned(),
        (largest.0 as f64, format!("page `{}` has {} tokens (the largest page)", largest.1, largest.0)),
    );
    if let Some(folder) = native {
        let bytes =
            folder_bytes(&folder).map_err(|error| format!("cannot read {}: {error}", slashed(&folder)))?;
        if bytes == 0 {
            return Err(format!(
                "{} holds no files. Give the folder `frost export desktop` wrote.",
                slashed(&folder)
            ));
        }
        let detail = format!("{:.3} MB, the player and the game in {}", bytes as f64 / 1e6, slashed(&folder));
        measured.insert("size.native_empty_game_mb".to_owned(), (bytes as f64 / 1e6, detail));
    }
    if let Some(folder) = web {
        let (largest, sizes) = web_sizes(&folder)?;
        measured.insert("size.web_empty_game_gzip_mb".to_owned(), (largest as f64 / 1e6, sizes));
    }
    if let Some(folder) = csharp {
        let (largest, sizes) = web_sizes(&folder)?;
        let detail = format!("a small game in C#: {sizes}");
        measured.insert("size.web_csharp_game_gzip_mb".to_owned(), (largest as f64 / 1e6, detail));
    }

    let mut ok = true;
    let mut unmeasured = 0;
    for (key, limit) in &budgets {
        match measured.get(key.as_str()) {
            Some((value, detail)) if value <= limit => println!("ok    {key} <= {limit}: {detail}"),
            Some((_, detail)) => {
                ok = false;
                println!("FAIL  {key} <= {limit}: {detail}");
            }
            None => {
                unmeasured += 1;
                println!("--    {key} <= {limit}: not measured yet");
            }
        }
    }
    if let Some(line) = scripted_sizes(scripted)? {
        println!("--    {line}");
    }
    println!(
        "{}: {} measured, {unmeasured} not measured yet",
        if ok { "budgets hold" } else { "budgets broken" },
        measured.len()
    );
    Ok(ok)
}

/// The sizes of a game with a script, as one line, when either folder is given.
fn scripted_sizes((native, web): (Option<PathBuf>, Option<PathBuf>)) -> Result<Option<String>, String> {
    let mut parts = Vec::new();
    if let Some(folder) = native {
        let bytes =
            folder_bytes(&folder).map_err(|error| format!("cannot read {}: {error}", slashed(&folder)))?;
        parts.push(format!("native {:.3} MB in {}", bytes as f64 / 1e6, slashed(&folder)));
    }
    if let Some(folder) = web {
        parts.push(format!("web {}", web_sizes(&folder)?.1));
    }
    Ok((!parts.is_empty()).then(|| format!("size of a game with a script, no budget: {}", parts.join("; "))))
}

/// What each kind of browser downloads from an exported folder, with gzip: the largest in
/// bytes, and each as words.
fn web_sizes(folder: &Path) -> Result<(u64, String), String> {
    let downloads = crate::export::measure(folder, true, (&[], &[])).map_err(|error| error.to_string())?;
    let sizes: Vec<_> = downloads
        .iter()
        .map(|download| format!("{} {:.3} MB", download.build, download.total().1 as f64 / 1e6))
        .collect();
    let largest = downloads.iter().map(|download| download.total().1).max().unwrap_or(0);
    Ok((largest, format!("{} with gzip in {}", sizes.join(", "), slashed(folder))))
}

/// The bytes of every file under `folder`.
fn folder_bytes(folder: &Path) -> std::io::Result<u64> {
    let mut bytes = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        bytes += match entry.file_type()?.is_dir() {
            true => folder_bytes(&entry.path())?,
            false => entry.metadata()?.len(),
        };
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_numbers_and_comments() {
        let b = parse("# top\n[structure]\ncrates_max = 16 # cap\n\n[time]\nreload_ms = 200\n").unwrap();
        assert_eq!(b["structure.crates_max"], 16.0);
        assert_eq!(b["time.reload_ms"], 200.0);
        assert_eq!(b.len(), 2);
    }

    #[test]
    fn a_bad_line_names_its_line_number() {
        assert!(parse("[a]\nx = many\n").unwrap_err().contains("line 2"));
        assert!(parse("[a]\njust words\n").unwrap_err().contains("line 2"));
    }
}
