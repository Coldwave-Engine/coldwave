//! What no exported file may hold: the home folder, the name of whoever is logged in, the
//! checkout's folder, and cargo's and rustup's (a player built with them compiled in, as
//! the file names of panics and of C's asserts, publishes them to everyone who plays the
//! game; `frost export` builds its players with them written short, `export/build.rs`'s
//! `remapped`). `scripts/nameless.py` is the same for `scripts/release` and `scripts/site`.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

/// A user name this short, or a word this common, is found where no folder put it.
const COMMON: [&str; 10] =
    ["admin", "build", "builder", "runner", "ubuntu", "users", "guest", "player", "frost", "engine"];

/// Fails naming each file under `out` that holds one of those, and what it holds; prints why
/// the user name was not looked for, when it was not.
pub(crate) fn nameless(out: &Path) {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    let home = PathBuf::from(home.expect("a home folder"));
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let named =
        |variable: &str, or: &str| std::env::var_os(variable).map_or_else(|| home.join(or), PathBuf::from);
    let mut looked = vec![
        // As the compiler is given it: Windows' `canonicalize` writes `\\?\` before it.
        ("the checkout", checkout.to_string_lossy().trim_start_matches(r"\\?\").to_owned()),
        ("cargo's folder", named("CARGO_HOME", ".cargo").to_string_lossy().into_owned()),
        ("rustup's folder", named("RUSTUP_HOME", ".rustup").to_string_lossy().into_owned()),
        ("the home folder", home.to_string_lossy().into_owned()),
    ];
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    match user.len() < 5 || COMMON.contains(&user.to_lowercase().as_str()) {
        true => println!(
            "{}: the user name is not looked for: it is shorter than 5 letters or a common word",
            out.display()
        ),
        false => looked.push(("the user name", user)),
    }
    let mut found = Vec::new();
    let mut files = vec![out.to_owned()];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().flatten().map(|entry| entry.path()));
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        for (what, text) in &looked {
            let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let at = |needle: &[u8]| bytes.windows(needle.len()).position(|window| window == needle);
            if let Some(at) = at(text.as_bytes()).or_else(|| at(&wide)) {
                let around = String::from_utf8_lossy(
                    &bytes[at.saturating_sub(40)..(at + text.len() + 60).min(bytes.len())],
                );
                found.push(format!("{} holds {what}: ...{}...", path.display(), around.trim()));
                break;
            }
        }
    }
    assert!(found.is_empty(), "an export holds this machine's folders:\n{}", found.join("\n"));
}
