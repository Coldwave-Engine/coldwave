//! `frost update`: this frost, and the parts it has, brought to the newest release.
//!
//! ```text
//! $ frost update --check
//! this frost is 0.5.0-r575, and the newest is 0.5.1-r590: `frost update` takes it
//! $ frost update
//! this frost is 0.5.0-r575, and the newest is 0.5.1-r590
//! fetching coldwave-0.5.1-r590-macos-arm64.tar.gz from https://coldwave.sh/releases/0.5.1-r590
//! frost is 0.5.1-r590 now, in /Users/me/.coldwave; 0.5.0-r575 is kept in /Users/me/.coldwave.before (`frost update --undo` puts it back)
//! 15 changes since revision 575, newest first:
//! ...
//! ```
//!
//! The newest release is where the one-line installer reads it (`releases/latest.txt` of
//! `https://coldwave.sh`, or of `COLDWAVE_FROM`, `file://` too), and its files are under
//! `releases/NAME/`, which the site sends on to the release on GitHub. Each file is
//! fetched, held to its `.sha256` and unpacked as `frost install` does a part
//! ([`parts::unpacked`]): the download and each part installed (each held to the
//! download's source number) into a folder beside this frost's, and only when all are
//! whole is the folder switched in: the old one renamed `NAME.before` (one is kept, the
//! last), the new one given its name. Anything that differs or fails before that changes
//! nothing. A part kept inside the folder (`~/.coldwave/parts` of `~/.coldwave`) goes with
//! it, so `--undo` puts the parts back too; a part kept elsewhere (`FROST_PARTS`) is
//! replaced.
//!
//! Only a frost in a folder a download unpacked (one with its `SHA256SUMS`, as the
//! installer holds a folder to) is updated: a checkout's build says so and changes nothing.

use std::path::{Path, PathBuf};

use frost_platform::slashed;

use crate::parts::{self, Get};

const USAGE: &str = "Usage: frost update [--check | --undo]";

/// Where the installer reads the newest release, when `COLDWAVE_FROM` names no other place.
const SITE: &str = "https://coldwave.sh";

/// The places an update reads and writes.
struct Place {
    /// The folder of this frost, as a download unpacked it.
    home: PathBuf,
    /// Where the parts are kept.
    parts: Option<PathBuf>,
    /// Where `releases/latest.txt` and `releases/NAME/` are.
    from: String,
    /// What a download's name ends in: `-csharp` for the download with C#.
    suffix: &'static str,
}

impl Place {
    /// The earlier folder, kept once.
    fn before(&self) -> PathBuf {
        let mut name = self.home.file_name().unwrap_or_default().to_owned();
        name.push(".before");
        self.home.with_file_name(name)
    }

    /// A folder of work beside the home, on its disk, so it can be renamed into place.
    fn work(&self) -> PathBuf {
        self.home.with_file_name(format!(".frost-update-{}", std::process::id()))
    }

    /// The parts of ours that are installed, by name.
    fn installed(&self) -> Vec<&'static str> {
        let Some(parts) = &self.parts else { return Vec::new() };
        let ours = parts::PARTS.iter().filter(|part| matches!(part.get, Get::Release(_)));
        ours.filter(|part| parts.join(part.name).is_dir()).map(|part| part.name).collect()
    }
}

/// What an update did, said as `frost update` says it.
#[derive(Debug, PartialEq)]
enum Done {
    /// This frost is the newest, or newer.
    Newest(String),
    /// `--check`: there is a newer one.
    Newer(String),
    /// Updated: what to say, and the entries of CHANGES.md since this one's revision.
    Updated(String, String),
}

/// `frost update [--check | --undo]`.
pub(crate) fn update(args: &[String]) -> Result<(), String> {
    let (check, undo) = match args {
        [] => (false, false),
        [flag] if flag == "--check" => (true, false),
        [flag] if flag == "--undo" => (false, true),
        _ => {
            let given = args.join(" ");
            return Err(format!(
                "E0501: `frost update` takes `--check` or `--undo`, not `{given}`.\n{USAGE}"
            ));
        }
    };
    let place = here()?;
    if undo {
        println!("{}", undone(&place)?);
        return Ok(());
    }
    match updated(&place, &parts::release_name(), check)? {
        Done::Newest(said) | Done::Newer(said) => println!("{said}"),
        Done::Updated(said, changes) => {
            println!("{said}");
            print!("{changes}");
        }
    }
    Ok(())
}

/// The places of this frost, or why it is not one to update.
fn here() -> Result<Place, String> {
    let program = std::env::current_exe().and_then(|program| program.canonicalize());
    let program = program.map_err(|error| {
        format!("E0581: where this frost is cannot be told ({error}). Nothing was changed.")
    })?;
    let home = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let env = crate::doctor::Env::real();
    let from = std::env::var("COLDWAVE_FROM").ok().filter(|from| !from.is_empty());
    let place = Place {
        home,
        parts: parts::folder(&env),
        from: from.unwrap_or_else(|| SITE.to_owned()).trim_end_matches('/').to_owned(),
        suffix: if cfg!(feature = "dotnet") { "-csharp" } else { "" },
    };
    downloaded(&place)?;
    Ok(place)
}

/// Whether the frost at `place` is one a download put there: the folder holds the
/// download's `SHA256SUMS` and is not a part's.
fn downloaded(place: &Place) -> Result<(), String> {
    let home = slashed(&place.home);
    if parts::system().is_none() {
        return Err(format!("E0581: there are no downloads for this system, so this frost ({home}) was built from source: update the checkout and build it again. Nothing was changed."));
    }
    if place.parts.as_ref().is_some_and(|parts| place.home.starts_with(parts)) {
        return Err(format!("E0581: this frost is a part's ({home}): run `frost update` with the frost a person starts, which updates its parts with it. Nothing was changed."));
    }
    if !place.home.join("SHA256SUMS").is_file() {
        return Err(format!("E0581: this frost was not installed from a download ({home} has no SHA256SUMS, as a build from a checkout has none): update the checkout (`git pull`) and build it again (`cargo build --release -p frost_cli`), or install the download, `curl -fsSL https://coldwave.sh/install | sh`. Nothing was changed."));
    }
    Ok(())
}

/// The newest release's name, as `releases/latest.txt` says it.
fn newest(from: &str) -> Result<String, String> {
    let address = format!("{from}/releases/latest.txt");
    let output = parts::curl(&address).output();
    let output = output.map_err(|error| format!("E0586: could not fetch {address}: `frost update` fetches with `curl`, and it could not be started ({error}). Nothing was changed."))?;
    let said = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let named = !said.is_empty() && said.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
    match (output.status.success(), named) {
        (true, true) => Ok(said),
        (true, false) => Err(format!("E0586: {address} does not name a release: it says `{said}`. Nothing was changed.")),
        (false, _) => Err(format!(
            "E0586: could not fetch {address} (curl said: {}): offline, or no release is published there. Nothing was changed.",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

/// The revision in a release's name: 575 of `0.5.0-r575`.
fn revision_of(name: &str) -> Option<usize> {
    name.rsplit_once("-r")?.1.parse().ok()
}

/// Brings the frost at `place`, which is the release `ours`, to the newest release, or with
/// `check` only says whether there is one.
fn updated(place: &Place, ours: &str, check: bool) -> Result<Done, String> {
    let newest = newest(&place.from)?;
    let said = format!("this frost is {ours}, and the newest is {newest}");
    let newer = match (revision_of(ours), revision_of(&newest)) {
        (Some(ours), Some(newest)) => newest > ours,
        _ => newest != ours,
    };
    if newest == ours || !newer {
        let state = if newest == ours { "the newest" } else { "newer than the newest release" };
        return Ok(Done::Newest(format!(
            "this frost is {ours}, {state} ({newest} at {}): nothing to update",
            place.from
        )));
    }
    if check {
        return Ok(Done::Newer(format!("{said}: `frost update` takes it")));
    }
    let before = place.before();
    if before.exists() && !before.join("SHA256SUMS").is_file() {
        return Err(format!(
            "E0586: {} is where an update keeps the frost it replaces, and what is there is no Coldwave download: move it away. Nothing was changed.",
            slashed(&before)
        ));
    }
    println!("{said}");
    let work = place.work();
    let done = fetched(place, &newest, &work).and_then(|fetched| switched(place, fetched));
    let _ = std::fs::remove_dir_all(&work);
    let mut told = done?;
    told.insert(
        0,
        format!(
            "frost is {newest} now, in {}; {ours} is kept in {} (`frost update --undo` puts it back)",
            slashed(&place.home),
            slashed(&place.before())
        ),
    );
    let changes = std::fs::read_to_string(place.home.join("CHANGES.md")).unwrap_or_default();
    let ours = revision_of(ours).unwrap_or_default();
    let (count, entries) = crate::changes::added(&changes, ours);
    let changes = match count {
        0 => format!("No changes an author notices since revision {ours}.\n"),
        1 => format!("1 change since revision {ours}, newest first:\n\n{entries}"),
        count => format!("{count} changes since revision {ours}, newest first:\n\n{entries}"),
    };
    Ok(Done::Updated(told.join("\n"), changes))
}

/// What was fetched: the download's folder, whole, and each part's unpacked folder.
struct Fetched {
    frost: PathBuf,
    parts: Vec<(&'static str, PathBuf)>,
}

/// Fetches the release `newest` and the parts installed, each held to its sha256, into
/// `work`. Nothing outside `work` is changed.
fn fetched(place: &Place, newest: &str, work: &Path) -> Result<Fetched, String> {
    let from = format!("{}/releases/{newest}", place.from);
    let refused = |problem: String| {
        format!("E0586: {}. Nothing was changed.", problem.trim_end_matches(": nothing was installed"))
    };
    let stem = parts::stem_of(newest, place.suffix).ok_or("E0581: there are no downloads for this system")?;
    println!("fetching {stem}.tar.gz from {from}");
    let wrote = |error| refused(parts::wrote(work, error));
    std::fs::create_dir_all(work).map_err(wrote)?;
    // Which source it was built from is what the download itself says, and its parts are
    // held to that.
    let frost = parts::unpacked(&from, &stem, &work.join("frost"), None);
    let frost = frost.map_err(refused)?;
    let program = format!("frost{}", std::env::consts::EXE_SUFFIX);
    let source = parts::source_of(&frost)
        .filter(|_| frost.join(&program).is_file() && frost.join("SHA256SUMS").is_file());
    let source = source
        .ok_or_else(|| refused(format!("{stem}.tar.gz holds no frost with its players and SHA256SUMS")))?;
    let mut fetched = Fetched { frost, parts: Vec::new() };
    for name in place.installed() {
        let Some(Get::Release(suffix)) = parts::named(name).map(|part| &part.get) else { continue };
        let stem = parts::stem_of(newest, suffix).ok_or("E0581: there are no downloads for this system")?;
        println!("fetching the part {name}: {stem}.tar.gz");
        let unpacked = parts::unpacked(&from, &stem, &work.join(name), Some(&source)).map_err(refused)?;
        fetched.parts.push((name, unpacked.parent().map(Path::to_path_buf).unwrap_or_default()));
    }
    Ok(fetched)
}

/// Switches what was fetched in: the parts kept inside the frost's folder into the new
/// one, the old folder to `.before` and the new one to its place, then the parts kept
/// elsewhere. What it says of the parts.
fn switched(place: &Place, fetched: Fetched) -> Result<Vec<String>, String> {
    let failed = |problem: String| format!("E0586: {problem}. Nothing was changed.");
    let new = fetched.frost;
    let installed = place.home.join(".installed");
    if installed.is_file() {
        let name = format!("{}.tar.gz", new.file_name().unwrap_or_default().to_string_lossy());
        std::fs::write(new.join(".installed"), name + "\n")
            .map_err(|error| failed(parts::wrote(&new, error)))?;
    }
    let mut told = Vec::new();
    let mut outside = Vec::new();
    for (name, unpacked) in fetched.parts {
        let inside = place.parts.as_ref().and_then(|parts| parts.strip_prefix(&place.home).ok());
        match inside {
            Some(within) => {
                let into = new.join(within);
                std::fs::create_dir_all(&into).map_err(|error| failed(parts::wrote(&into, error)))?;
                std::fs::rename(&unpacked, into.join(name))
                    .map_err(|error| failed(parts::wrote(&into, error)))?;
                told.push(format!("the part {name} came with it"));
            }
            None => outside.push((name, unpacked)),
        }
    }
    let before = place.before();
    if before.exists() {
        std::fs::remove_dir_all(&before)
            .map_err(|error| failed(format!("could not remove {}: {error}", slashed(&before))))?;
    }
    std::fs::rename(&place.home, &before)
        .map_err(|error| failed(format!("could not move {} aside: {error}", slashed(&place.home))))?;
    if let Err(error) = std::fs::rename(&new, &place.home) {
        let back = std::fs::rename(&before, &place.home);
        let back = if back.is_ok() {
            "the old one is back in its place"
        } else {
            "the old one is in the folder .before"
        };
        return Err(format!(
            "E0586: could not put the new frost at {} ({error}): {back}",
            slashed(&place.home)
        ));
    }
    for (name, unpacked) in outside {
        let Some(parts) = &place.parts else { continue };
        let at = parts.join(name);
        // The old part is moved aside, and is back in its place when the new one cannot be
        // put there (a folder on another disk).
        let aside = parts.join(format!(".{name}.before"));
        let _ = std::fs::remove_dir_all(&aside);
        let put = std::fs::rename(&at, &aside).and_then(|()| {
            std::fs::rename(&unpacked, &at).inspect_err(|_| {
                let _ = std::fs::rename(&aside, &at);
            })
        });
        match put {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(&aside);
                told.push(format!("the part {name} was updated in {}", slashed(&at)));
            }
            Err(error) => told.push(format!(
                "the part {name} could not be put in {} ({error}), where the old one still is: `frost install {name}` gets it",
                slashed(&at)
            )),
        }
    }
    Ok(told)
}

/// `frost update --undo`: the folder kept before the last update, back in its place.
fn undone(place: &Place) -> Result<String, String> {
    let before = place.before();
    if !before.join("SHA256SUMS").is_file() {
        return Err(format!(
            "E0587: there is no earlier frost to go back to: {} is not there (an update keeps the frost it replaced there, once, and `--undo` takes it back). Nothing was changed.",
            slashed(&before)
        ));
    }
    let gone = place.work();
    let _ = std::fs::remove_dir_all(&gone);
    std::fs::rename(&place.home, &gone).map_err(|error| {
        format!("E0587: could not move {} aside: {error}. Nothing was changed.", slashed(&place.home))
    })?;
    if let Err(error) = std::fs::rename(&before, &place.home) {
        let _ = std::fs::rename(&gone, &place.home);
        return Err(format!(
            "E0587: could not put {} back ({error}). Nothing was changed.",
            slashed(&before)
        ));
    }
    let _ = std::fs::remove_dir_all(&gone);
    let mut said = format!("the frost from before the last update is back in {}", slashed(&place.home));
    let outside = place.parts.as_ref().is_some_and(|parts| !parts.starts_with(&place.home));
    for name in place.installed().into_iter().filter(|_| outside) {
        said.push_str(&format!(
            "; the part {name} is still the newer one's: `frost install {name}` gets this one's"
        ));
    }
    Ok(said)
}

// Not on Windows: there is no download for it yet, so nothing there to update from.
#[cfg(all(test, unix))]
#[path = "update_tests.rs"]
mod tests;
