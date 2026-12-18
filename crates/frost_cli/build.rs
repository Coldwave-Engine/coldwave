//! Tells the `frost` binary which commit of the engine it was built from, as `FROST_COMMIT`.
//!
//! `frost --version` prints it, so two builds are told apart. It is the commit checked
//! out when this script last ran, 12 hex digits, with `+` after it when a file git
//! tracks differed from that commit: a build of changes not yet committed is never
//! taken for the commit's own. A build with no git to ask (a source archive) is of
//! commit `unknown`, unless whoever builds it sets `FROST_COMMIT`.
//!
//! The script runs again when a file the engine is built from changes (below), and not
//! when a commit is made of the files as they are: `cargo` builds `frost` and every one of
//! its fifty test programs again whenever this script runs, and a commit of what was just
//! built and tested cost each push that. So in a checkout the commit named is the one
//! the engine's source was last changed on top of (`abc+` stays `abc+` once those changes
//! are committed), and the source number beside it is what tells two builds apart to the
//! byte. A build made to be given away (`FROST_RELEASE`) asks again when another commit
//! is checked out, and names the very commit it is of.
//!
//! And what its source was, as `FROST_SOURCE`: one number for every file a player is built
//! from (`src/engine_source.rs`). `frost export` builds players from the checkout this
//! binary was built in, and refuses when that source is no longer this number's.

//!
//! And where that checkout is, as `FROST_CHECKOUT`: the folder `frost export` builds players
//! in and `frost new` reads templates from when nothing came beside the program. A build
//! made to be given away (`scripts/release` sets `FROST_RELEASE`) has it empty: the
//! program is not to carry the name of a folder on the machine that built it, and
//! whoever downloads it has no such folder.

use std::path::PathBuf;
use std::process::Command;

include!("src/engine_source.rs");

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok().filter(|output| output.status.success())?;
    let text = String::from_utf8(output.stdout).ok()?;
    Some(text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn main() {
    if std::env::var_os("CARGO_FEATURE_CSHARP").is_some() {
        let arguments = std::env::var("DEP_FROST_PLATFORM_CSHARP_LINK_ARGS").unwrap_or_default();
        for argument in arguments.split_whitespace() {
            println!("cargo:rustc-link-arg={argument}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=FROST_COMMIT");
    println!("cargo:rerun-if-env-changed=FROST_RELEASE");
    let given_away = std::env::var("FROST_RELEASE").is_ok_and(|set| !set.is_empty());
    // A build to be given away is built again when another commit is checked out: `HEAD`
    // moves, or the branch it names does, loose or packed. A worktree has a `HEAD` of its
    // own. A checkout's own builds are not (the top of this file says why).
    let absolute = |arg: &str| git(&["rev-parse", "--path-format=absolute", arg]).map(PathBuf::from);
    if let (true, Some(own), Some(common)) = (given_away, absolute("--git-dir"), absolute("--git-common-dir"))
    {
        println!("cargo:rerun-if-changed={}", own.join("HEAD").to_string_lossy());
        println!("cargo:rerun-if-changed={}", own.join("index").to_string_lossy());
        println!("cargo:rerun-if-changed={}", common.join("packed-refs").to_string_lossy());
        if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
            println!("cargo:rerun-if-changed={}", common.join(branch).to_string_lossy());
        }
    }
    // Asked again when the source changes, or a build of an edited tree would keep the
    // number of the one before it: exactly the files `engine_source` folds, so a changed
    // test builds nothing again here. (The change log is read by `changes.rs`, which the
    // compiler watches itself.)
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("../..");
    for path in source_watch(&root, ENGINE) {
        println!("cargo:rerun-if-changed={}", path.to_string_lossy());
    }
    // `status` prints a line for each tracked file that differs, and nothing for none.
    let dirty = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=no"])
        .output()
        .is_ok_and(|output| output.status.success() && !output.stdout.is_empty());
    let commit = std::env::var("FROST_COMMIT")
        .ok()
        .filter(|given| !given.is_empty())
        .or_else(|| {
            git(&["rev-parse", "--short=12", "HEAD"]).map(|commit| commit + if dirty { "+" } else { "" })
        })
        .unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=FROST_COMMIT={commit}");
    let source = engine_source(&root).map_or_else(|| "unknown".to_owned(), |sum| format!("{sum:016x}"));
    println!("cargo:rustc-env=FROST_SOURCE={source}");
    let checkout = if given_away { String::new() } else { root.to_string_lossy().into_owned() };
    println!("cargo:rustc-env=FROST_CHECKOUT={checkout}");
}
