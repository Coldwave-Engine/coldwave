//! Parts: what a machine can have beyond the one program, each a row of [`PARTS`]: its
//! name, what it gives, what it needs from outside, how it is found here, and how it is
//! got. `frost doctor` lists them, `frost install PART` gets one and `frost remove PART`
//! takes it away. Luau, the desktop and the web are in the program and are no parts.
//!
//! A part of ours is a file of this program's own release ([`Get::Release`]): fetched
//! over HTTPS, held to the sha256 published beside it, and unpacked under [`folder`]
//! (`~/.coldwave/parts`, or what `FROST_PARTS` names). A part of someone else's
//! ([`Get::Theirs`]) is looked for and named with the command or link that gets it;
//! frost installs none of those.
//!
//! `csharp` is the download with C#, whole: a `frost` that compiles `.cs`, with its
//! players, `csharp-web/` and `fusion/` beside it, where it finds them as it always
//! did. So a plain `frost` that has the part hands every command to that one
//! ([`hand_over`]) and nothing else in the engine asks where the part is.
//! `FROST_CSHARP_WEB_PACKAGES` and `FROST_WASM2C` still name other folders, as before.
//!
//! The workspace has no HTTP client and no reader of tar archives, and takes on none
//! for this: a file is fetched by the system's `curl` and unpacked by its `tar`, as
//! the one-line installer does. The sha256 is frost's own.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use frost_platform::slashed;

use crate::doctor::Env;

const USAGE: &str = "Usage: frost install PART | frost remove PART   (`frost doctor` lists the parts)";

/// The variable that names the `frost` a person started, set when it hands a command
/// over: what `PATH` and a game's `.mcp.json` name is that one.
const STARTED: &str = "FROST_STARTED";

/// How a part is got.
pub(crate) enum Get {
    /// Ours: the file `coldwave-VERSION-SYSTEM{0}.tar.gz` of this version's release.
    Release(&'static str),
    /// Someone else's: the command or link that gets it.
    Theirs(&'static str),
}

/// One part.
pub(crate) struct Part {
    pub(crate) name: &'static str,
    /// What having it lets a person do.
    pub(crate) gives: &'static str,
    /// What it needs from outside, or nothing.
    pub(crate) needs: &'static str,
    /// Where it is on this machine, when it is here.
    pub(crate) found: fn(&Env) -> Option<String>,
    pub(crate) get: Get,
}

/// Every part, in the order `frost doctor` lists them.
pub(crate) static PARTS: &[Part] = &[
    Part {
        name: "csharp",
        gives: "scripts in C#, played, tested and exported",
        needs: "the .NET SDK 10 or later (the part dotnet)",
        found: |env| match cfg!(feature = "dotnet") {
            true => Some("this frost".to_owned()),
            false => installed(&folder(env)?, "csharp", "-csharp").map(|frost| slashed(&frost)),
        },
        get: Get::Release("-csharp"),
    },
    Part {
        name: "dotnet",
        gives: "the compiler of a game's C# scripts, for the part csharp",
        needs: "",
        found: |env| {
            let version = env.run("dotnet", &["--version"]).said()?.to_owned();
            let major = version.split('.').next()?.parse::<u32>().ok()?;
            (major >= 10).then(|| format!(".NET SDK {version}"))
        },
        get: Get::Theirs("install the .NET SDK 10 or later from https://dot.net"),
    },
    Part {
        name: "debugger",
        gives: "breakpoints in C# scripts with `frost dap`",
        needs: "",
        found: |env| {
            let named = env.folder("FROST_NETCOREDBG").filter(|named| named.is_file());
            named.or_else(|| env.find("netcoredbg")).map(|found| slashed(&found))
        },
        get: Get::Theirs(
            "get netcoredbg from https://github.com/Samsung/netcoredbg/releases and put it on PATH, or name it with FROST_NETCOREDBG",
        ),
    },
    Part {
        name: "ffmpeg",
        gives: "`frost film`'s MP4 files (without it `frost film --frames` writes PNG files)",
        needs: "",
        found: |env| {
            let named = env.folder("FROST_FFMPEG").filter(|named| named.is_file());
            named.or_else(|| env.find("ffmpeg")).map(|found| slashed(&found))
        },
        get: Get::Theirs(
            "install ffmpeg (macOS: `brew install ffmpeg`; Debian and Ubuntu: `sudo apt install ffmpeg`; others: https://ffmpeg.org/download.html) and put it on PATH, or name it with FROST_FFMPEG",
        ),
    },
    Part {
        name: "ios",
        gives: "`frost export ios`",
        needs: "a Mac",
        found: |env| {
            let developer = crate::doctor::developer(env).ok().filter(|_| env.os == "macos")?;
            let whole = developer.is_dir() && !developer.to_string_lossy().contains("CommandLineTools");
            whole.then(|| slashed(&developer))
        },
        get: Get::Theirs(
            "install Xcode from the App Store (https://apps.apple.com/app/xcode/id497799835); `frost doctor --ios` checks the rest",
        ),
    },
    Part {
        name: "android",
        gives: "`frost export android`",
        needs: "",
        found: |env| {
            let sdk = crate::doctor::android_sdk(env)?;
            let named = env.folder("ANDROID_NDK_HOME").filter(|folder| folder.is_dir());
            let has_tools = |folder: &Path| folder.join("toolchains").is_dir();
            let ndk = named.or_else(|| crate::export::newest(&sdk.join("ndk"), has_tools))?;
            Some(format!("SDK {}, NDK {}", slashed(&sdk), slashed(&ndk)))
        },
        get: Get::Theirs(
            "install Android Studio (https://developer.android.com/studio), then its SDK Manager's NDK (Side by side); `frost doctor --android` checks the rest",
        ),
    },
];

/// The part named `name`.
pub(crate) fn named(name: &str) -> Option<&'static Part> {
    PARTS.iter().find(|part| part.name == name)
}

/// One part as the doctor lists it.
#[derive(Debug)]
pub(crate) struct Listed {
    pub(crate) name: &'static str,
    /// Where it is, when it is here.
    pub(crate) found: Option<String>,
    /// When it is not: what it gives, and the command or link that gets it.
    pub(crate) gives: &'static str,
    pub(crate) next: String,
}

/// Every part on this machine. They are asked at once: two of them ask a program.
pub(crate) fn listed(env: &Env) -> Vec<Listed> {
    let found: Vec<Option<String>> = std::thread::scope(|scope| {
        let asked: Vec<_> = PARTS.iter().map(|part| scope.spawn(|| (part.found)(env))).collect();
        asked.into_iter().map(|asked| asked.join().ok().flatten()).collect()
    });
    let listed = PARTS.iter().zip(found);
    listed
        .map(|(part, found)| Listed { name: part.name, found, gives: part.gives, next: next(part) })
        .collect()
}

/// The command or link that gets a part.
fn next(part: &Part) -> String {
    match part.get {
        Get::Release(_) => format!("frost install {}", part.name),
        Get::Theirs(how) => how.to_owned(),
    }
}

/// Where parts are kept: the folder `FROST_PARTS` names, or `.coldwave/parts` at home.
pub(crate) fn folder(env: &Env) -> Option<PathBuf> {
    folder_in(|name| env.folder(name))
}

/// [`folder`], the variables read with `var`.
fn folder_in(var: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    let home = || var("HOME").or_else(|| var("USERPROFILE"));
    var("FROST_PARTS").or_else(|| Some(home()?.join(".coldwave").join("parts")))
}

/// This system as a download's name says it, when downloads are named for it.
pub(crate) fn system() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("macos-arm64"),
        ("macos", "x86_64") => Some("macos-x64"),
        ("linux", "x86_64") => Some("linux-x64"),
        ("linux", "aarch64") => Some("linux-arm64"),
        _ => None,
    }
}

/// The name of this version's download with `suffix`, as `scripts/release` names it and
/// as it unpacks: `coldwave-0.5.0-r575-macos-arm64-csharp`.
fn stem(suffix: &str) -> Option<String> {
    stem_of(&release_name(), suffix)
}

/// This frost's release as a download's name and `releases/latest.txt` say it: `0.5.0-r575`.
pub(crate) fn release_name() -> String {
    format!("{}-r{}", env!("CARGO_PKG_VERSION"), crate::changes::revision())
}

/// The name of the download of the release `name` (`0.5.0-r575`) with `suffix`.
pub(crate) fn stem_of(name: &str, suffix: &str) -> Option<String> {
    Some(format!("coldwave-{name}-{}{suffix}", system()?))
}

/// Whether the download unpacked at `folder` was built from the source `source`, by the
/// number its players carry (`players/source.txt`): a version's name alone does not say
/// so of a frost built from a checkout.
fn ours(folder: &Path, source: &str) -> bool {
    let shipped = crate::players::Shipped::read(&folder.join("players"));
    shipped.is_some_and(|shipped| shipped.of(source))
}

/// The source number the download unpacked at `folder` was built from.
pub(crate) fn source_of(folder: &Path) -> Option<String> {
    crate::players::Shipped::read(&folder.join("players")).map(|shipped| shipped.source().to_owned())
}

/// The `frost` of the part `name` under `parts`, when this version's is there.
fn installed(parts: &Path, name: &str, suffix: &str) -> Option<PathBuf> {
    let folder = parts.join(name).join(stem(suffix)?);
    let frost = folder.join(format!("frost{}", std::env::consts::EXE_SUFFIX));
    (frost.is_file() && ours(&folder, env!("FROST_SOURCE"))).then_some(frost)
}

/// The `frost` a person started: the one that handed this command over, or this one.
pub(crate) fn started() -> Option<PathBuf> {
    let handed = std::env::var_os(STARTED).filter(|named| !named.is_empty()).map(PathBuf::from);
    let program = handed.or_else(|| std::env::current_exe().ok())?;
    Some(program.canonicalize().unwrap_or(program))
}

/// A plain `frost` with the part `csharp` gives the whole command to that part's `frost`
/// and ends as it ends. `None`: this frost runs the command itself (it compiles C#, the
/// part is not here, or the command is `install` or `remove` of a part, or `update`, which
/// updates the frost a person started and its parts together).
pub(crate) fn hand_over(args: &[String]) -> Option<ExitCode> {
    if cfg!(feature = "dotnet") {
        return None;
    }
    let verb = args.first().map(String::as_str);
    let part = args.get(1).is_some_and(|name| named(name).is_some());
    if matches!(verb, Some("install" | "update")) || (verb == Some("remove") && part) {
        return None;
    }
    // Asked at every start of a plain frost: two variables and two files, no more.
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let frost = installed(&folder_in(var)?, "csharp", "-csharp")?;
    // Never to itself: a part that held a plain frost would hand over for ever.
    let this = std::env::current_exe().and_then(|this| this.canonicalize()).ok()?;
    if frost.canonicalize().is_ok_and(|real| real == this) {
        return None;
    }
    let mut command = Command::new(&frost);
    command.args(args).env(STARTED, started()?);
    // On Unix the part's frost takes this process's place: one program, its signals and
    // its exit status its own.
    #[cfg(unix)]
    let failed = std::os::unix::process::CommandExt::exec(&mut command).to_string();
    #[cfg(not(unix))]
    let failed = match command.status() {
        Ok(status) => return Some(ExitCode::from(status.code().unwrap_or(1) as u8)),
        Err(error) => error.to_string(),
    };
    eprintln!(
        "frost: the part csharp at {} could not be started ({failed}): `frost remove csharp`, then `frost install csharp`",
        slashed(&frost)
    );
    Some(ExitCode::from(2))
}

/// Where this version's downloads are: its release on GitHub.
fn release() -> String {
    format!("{}/releases/download/v{}", env!("CARGO_PKG_REPOSITORY"), env!("CARGO_PKG_VERSION"))
}

/// Runs a system program to its end, or says why it failed.
pub(crate) fn ran(command: &mut Command, what: &str) -> Result<(), String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output().map_err(|error| format!("{what} needs `{name}` on PATH ({error})"))?;
    match output.status.success() {
        true => Ok(()),
        false => Err(format!("{what}: {name} said: {}", String::from_utf8_lossy(&output.stderr).trim())),
    }
}

/// Fetches the file `stem.tar.gz` from `from` (an `https://` address, or `file://` for a
/// folder on this machine), holds it to the sha256 in `stem.tar.gz.sha256` beside it, and
/// unpacks it as `parts/name/stem`, in place of whatever version of the part was there.
/// Nothing is left under `parts` when it fails.
fn fetch(from: &str, stem: &str, parts: &Path, name: &str) -> Result<PathBuf, String> {
    let work = parts.join(format!(".fetch-{}", std::process::id()));
    let done = fetch_into(from, stem, &work, &parts.join(name));
    let _ = std::fs::remove_dir_all(&work);
    done
}

fn fetch_into(from: &str, stem: &str, work: &Path, place: &Path) -> Result<PathBuf, String> {
    let unpacked = unpacked(from, stem, work, Some(env!("FROST_SOURCE")))?;
    let _ = std::fs::remove_dir_all(place);
    std::fs::rename(unpacked.parent().unwrap_or(work), place).map_err(|error| wrote(place, error))?;
    Ok(place.join(stem))
}

pub(crate) fn wrote(path: &Path, error: std::io::Error) -> String {
    format!("could not write {}: {error}", slashed(path))
}

/// Fetches the file `stem.tar.gz` from `from`, holds it to the sha256 in
/// `stem.tar.gz.sha256` beside it and unpacks it into `work/new`, where it is the folder
/// `stem`, whole, and built from the source `source` when one is given: that folder, or why not. `work` is
/// made anew; what is in it is the caller's to remove.
pub(crate) fn unpacked(from: &str, stem: &str, work: &Path, source: Option<&str>) -> Result<PathBuf, String> {
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work.join("new")).map_err(|error| wrote(work, error))?;
    let archive = format!("{stem}.tar.gz");
    let address = format!("{}/{archive}", from.trim_end_matches('/'));
    let (file, sum) = (work.join(&archive), work.join("sum"));
    for (address, into) in [(format!("{address}.sha256"), &sum), (address.clone(), &file)] {
        ran(curl(&address).arg("-o").arg(into), &format!("could not fetch {address}"))?;
    }
    let said = std::fs::read_to_string(&sum).unwrap_or_default();
    let said = said.split_whitespace().next().unwrap_or_default();
    let bytes = std::fs::read(&file).map_err(|error| format!("could not read what was fetched: {error}"))?;
    let have = frost_assets::sha256::sha256(&bytes);
    let have = have.trim_start_matches("sha256:");
    if said.is_empty() || !said.eq_ignore_ascii_case(have) {
        return Err(format!(
            "the file fetched is not the one released (its sha256 is {have}, and {address}.sha256 says {said}): nothing was installed"
        ));
    }
    let mut tar = Command::new("tar");
    ran(tar.arg("-xzf").arg(&file).arg("-C").arg(work.join("new")), &format!("could not unpack {archive}"))?;
    let folder = work.join("new").join(stem);
    if !folder.is_dir() {
        return Err(format!("{archive} does not unpack to the folder {stem}: nothing was installed"));
    }
    if let Some(source) = source.filter(|source| !ours(&folder, source)) {
        return Err(format!("{archive} was built from another source than {source}: nothing was installed"));
    }
    Ok(folder)
}

/// `curl` as frost fetches with it: failing on an HTTP error, quiet but for errors, over
/// HTTPS or from a folder (`file://`), and redirected only to HTTPS.
pub(crate) fn curl(address: &str) -> Command {
    let mut curl = Command::new("curl");
    curl.args(["-fsSL", "--retry", "2", "--proto", "=https,file", "--proto-redir", "=https", address]);
    curl
}

/// The one part a command names.
fn asked(verb: &str, args: &[String]) -> Result<&'static Part, String> {
    let names = || PARTS.iter().map(|part| part.name).collect::<Vec<_>>().join(", ");
    let [name] = args else { return Err(format!("`frost {verb}` takes one part: {}.\n{USAGE}", names())) };
    named(name).ok_or_else(|| {
        let meant = frost_core::meant::did_you_mean(name, PARTS.iter().map(|part| part.name));
        format!("there is no part named `{name}`.{meant} The parts: {}.\n{USAGE}", names())
    })
}

/// `frost install PART`: gets a part of ours; of someone else's, says what gets it.
pub(crate) fn install(args: &[String]) -> Result<(), String> {
    let part = asked("install", args)?;
    let env = Env::real();
    let suffix = match part.get {
        Get::Release(suffix) => suffix,
        Get::Theirs(how) => {
            match (part.found)(&env) {
                Some(found) => println!("{} is here already: {found}", part.name),
                None => println!("{} ({}) is not frost's to install: {how}", part.name, part.gives),
            }
            return Ok(());
        }
    };
    if let Some(found) = (part.found)(&env) {
        println!("{} is here already: {found}", part.name);
        return Ok(());
    }
    let stem = stem(suffix)
        .ok_or("there are no downloads for this system: build frost from source with `--features dotnet`")?;
    let parts = folder(&env).ok_or("there is no home folder to keep parts in: name one with FROST_PARTS")?;
    // `FROST_PARTS_FROM`: another place that holds the release's files (a mirror, a folder).
    let from = std::env::var("FROST_PARTS_FROM").ok().filter(|from| !from.is_empty()).unwrap_or_else(release);
    println!("fetching {stem}.tar.gz from {from}");
    let at = fetch(&from, &stem, &parts, part.name).map_err(|problem| {
        format!("{problem}\nThis frost is {}. Downloads are published for a release, for macOS on Apple silicon; a frost built from source gets C# with `cargo build --release -p frost_cli --features dotnet`.", crate::changes::engine())
    })?;
    println!(
        "installed {} in {}, its sha256 as released: frost hands every command to it from now on",
        part.name,
        slashed(&at)
    );
    if !part.needs.is_empty() {
        println!("it needs {}; `frost doctor` says whether that is here", part.needs);
    }
    Ok(())
}

/// `frost remove PART`: takes a part of ours away, every version of it.
pub(crate) fn remove(args: &[String]) -> Result<(), String> {
    let part = asked("remove", args)?;
    if let Get::Theirs(_) = part.get {
        println!("{} is not frost's to remove: frost did not install it", part.name);
        return Ok(());
    }
    let place = folder(&Env::real()).map(|parts| parts.join(part.name)).filter(|place| place.is_dir());
    let Some(place) = place else {
        println!("{} is not installed", part.name);
        return Ok(());
    };
    std::fs::remove_dir_all(&place)
        .map_err(|error| format!("could not remove {}: {error}", slashed(&place)))?;
    println!("removed {} ({})", part.name, slashed(&place));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root(name: &str) -> PathBuf {
        let root = frost_platform::test_folder().join(format!("frost-parts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root.canonicalize().unwrap()
    }

    fn machine(root: &Path) -> Env {
        let mut env = Env::fake(root.join("frost"), vec![root.join("bin")], "macos", || Err("none".into()));
        env.vars.insert("HOME".into(), root.join("home").into());
        env
    }

    /// A release's folder with one download in it, packed as `scripts/release` packs,
    /// its players' stamp saying it was built from `source`.
    #[cfg(unix)]
    fn released(root: &Path, stem: &str, source: &str) -> String {
        let (packed, release) = (root.join("packed"), root.join("release"));
        fs::create_dir_all(packed.join(stem)).unwrap();
        fs::create_dir_all(&release).unwrap();
        fs::create_dir_all(packed.join(stem).join("players")).unwrap();
        fs::write(packed.join(stem).join("frost"), "#!/bin/sh\n").unwrap();
        fs::write(packed.join(stem).join("players/source.txt"), format!("{source}\n")).unwrap();
        let archive = release.join(format!("{stem}.tar.gz"));
        let tar = Command::new("tar").arg("-czf").arg(&archive).arg(stem).current_dir(&packed).status();
        assert!(tar.unwrap().success());
        let sum = frost_assets::sha256::sha256(&fs::read(&archive).unwrap()).replace("sha256:", "");
        fs::write(release.join(format!("{stem}.tar.gz.sha256")), format!("{sum}  {stem}.tar.gz\n")).unwrap();
        format!("file://{}", slashed(&release))
    }

    #[cfg(unix)] // There is no download for Windows yet.
    #[test]
    fn a_part_is_fetched_checked_unpacked_and_found() {
        let root = root("fetch");
        let env = machine(&root);
        let stem = stem("-csharp").unwrap();
        let from = released(&root, &stem, env!("FROST_SOURCE"));
        let parts = folder(&env).unwrap();
        assert_eq!(parts, root.join("home/.coldwave/parts"));
        assert!(installed(&parts, "csharp", "-csharp").is_none());
        // An older version of the part is replaced, not kept beside the new one.
        fs::create_dir_all(parts.join("csharp/coldwave-0.0.1-r1-macos-arm64-csharp")).unwrap();
        let at = fetch(&from, &stem, &parts, "csharp").unwrap();
        assert_eq!(at, parts.join("csharp").join(&stem));
        assert_eq!(installed(&parts, "csharp", "-csharp"), Some(at.join("frost")));
        let kept: Vec<_> = fs::read_dir(&parts).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(kept, ["csharp"], "nothing is left of the fetching");
        assert_eq!(fs::read_dir(parts.join("csharp")).unwrap().count(), 1);
        if !cfg!(feature = "dotnet") {
            let csharp = listed(&env).into_iter().find(|part| part.name == "csharp").unwrap();
            assert_eq!(csharp.found, Some(slashed(&at.join("frost"))));
        }
    }

    #[cfg(unix)] // As above.
    #[test]
    fn a_file_that_is_not_the_one_released_is_refused() {
        let root = root("refused");
        let stem = stem("-csharp").unwrap();
        let from = released(&root, &stem, env!("FROST_SOURCE"));
        let parts = root.join("parts");
        fs::write(
            root.join("release").join(format!("{stem}.tar.gz.sha256")),
            format!("{}  x\n", "0".repeat(64)),
        )
        .unwrap();
        let said = fetch(&from, &stem, &parts, "csharp").unwrap_err();
        assert!(said.contains("is not the one released") && said.contains("nothing was installed"), "{said}");
        assert_eq!(fs::read_dir(&parts).unwrap().count(), 0, "nothing is left under parts");
        // The release's own file, built from another source than this frost: refused.
        assert_eq!(released(&root, &stem, "0000"), from);
        let said = fetch(&from, &stem, &parts, "csharp").unwrap_err();
        assert!(said.contains("built from another source"), "{said}");
        assert_eq!(fs::read_dir(&parts).unwrap().count(), 0);
        // No sha256 beside it: refused too, before anything is unpacked.
        fs::remove_file(root.join("release").join(format!("{stem}.tar.gz.sha256"))).unwrap();
        let said = fetch(&from, &stem, &parts, "csharp").unwrap_err();
        assert!(said.contains("could not fetch") && said.contains(".sha256"), "{said}");
        assert_eq!(fs::read_dir(&parts).unwrap().count(), 0);
    }

    #[test]
    fn the_parts_of_others_are_found_and_named_never_installed() {
        let root = root("theirs");
        let mut env = machine(&root);
        let all = listed(&env);
        assert_eq!(
            all.iter().map(|part| part.name).collect::<Vec<_>>(),
            ["csharp", "dotnet", "debugger", "ffmpeg", "ios", "android"]
        );
        for part in all.iter().filter(|part| part.name != "csharp") {
            assert!(part.found.is_none(), "{}", part.name);
            assert!(part.next.contains("https://"), "{}: {}", part.name, part.next);
        }
        assert_eq!(all[0].next, "frost install csharp");
        // netcoredbg named by its variable, the SDK and the NDK by theirs, Xcode by its.
        let debugger = root.join("tools/netcoredbg");
        let sdk = root.join("home/Library/Android/sdk");
        let xcode = root.join("Xcode.app/Contents/Developer");
        for made in [
            sdk.join("platform-tools"),
            sdk.join("ndk/27.2.12479018/toolchains"),
            xcode.clone(),
            root.join("tools"),
        ] {
            fs::create_dir_all(made).unwrap();
        }
        fs::write(&debugger, "").unwrap();
        env.vars.insert("FROST_NETCOREDBG".into(), debugger.clone().into());
        let ffmpeg = root.join("tools/ffmpeg");
        fs::write(&ffmpeg, "").unwrap();
        env.vars.insert("FROST_FFMPEG".into(), ffmpeg.clone().into());
        env.vars.insert("ANDROID_HOME".into(), sdk.into());
        env.vars.insert("DEVELOPER_DIR".into(), xcode.clone().into());
        let found = |name: &str| listed(&env).into_iter().find(|part| part.name == name).unwrap().found;
        assert_eq!(found("debugger"), Some(slashed(&debugger)));
        assert_eq!(found("ffmpeg"), Some(slashed(&ffmpeg)));
        assert_eq!(found("ios"), Some(slashed(&xcode)));
        assert!(found("android").is_some_and(|found| found.contains("ndk/27.2.12479018")));
        assert!(found("dotnet").is_none());
    }
}
