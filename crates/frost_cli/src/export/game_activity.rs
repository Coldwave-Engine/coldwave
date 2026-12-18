//! An Android player is played by GameActivity: androidx's activity for games, an
//! AppCompatActivity whose C glue `android-activity` builds into the player, so the apk has
//! Java of its own. What that Java is made of is no part of the SDK: games-activity 4.4.0,
//! AppCompat 1.7.0 and androidx.core 1.13.1 and what they need at run time, 42 libraries
//! that `game_activity.lock` beside this file pins, each by its SHA-256.
//!
//! An export reaches the network only when asked, as for .NET's phone runtime: `frost export
//! android --fetch` fetches each library once (`curl`, from Google's Maven repository, else
//! Maven Central) into frost's cache, keeps none whose SHA-256 is not the lock's, and makes
//! of them, once for the lock and the SDK's build-tools, what an export takes:
//!
//! ```text
//! CACHE/gameactivity/artifacts/   the 42 files as fetched (aar and jar)
//! CACHE/gameactivity/KEY/jars/    each library's classes
//! CACHE/gameactivity/KEY/flat/    each aar's resources, compiled by the SDK's aapt2
//! CACHE/gameactivity/KEY/packages.txt  their resource packages, for `aapt2 link`
//! CACHE/gameactivity/KEY/consumer.pro  the aars' own rules for R8, and keep.pro ours
//! CACHE/gameactivity/KEY/parts.lock    the lock they were made from, written last
//! ```
//!
//! Without them and without `--fetch` the export stops and says so (`E0556`); nothing is
//! fetched unasked. Each export then links their resources over its own (`link`), compiles
//! the `R` classes that link wrote, shrinks the libraries with R8 to what GameActivity
//! reaches and makes `classes.dex` (`dex`), which goes into the apk compressed. Their
//! licence is the Apache License 2.0, listed with the player's libraries in the apk's
//! `licences.txt` (`libraries`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_platform::slashed;

use super::licences::Library;
use super::mobile::run;
use crate::run::RunError;

/// The activity the manifest names and `adb` starts.
pub(crate) const ACTIVITY: &str = "com.google.androidgamesdk.GameActivity";
/// The libraries, a line each: `GROUP:NAME:VERSION KIND SHA256 LICENCE`.
const LOCK: &str = include_str!("game_activity.lock");
/// Their licence's text, as androidx's repository has it (`scripts/licences/androidx`).
const LICENCE: &str = include_str!("../../../../scripts/licences/androidx/LICENSE.txt");
/// Where they are fetched from, in this order.
const REPOSITORIES: [&str; 2] = ["https://dl.google.com/android/maven2", "https://repo1.maven.org/maven2"];
/// What R8 keeps whole: GameActivity, whose methods the C glue calls by name.
const KEEP: &str = "-keep class com.google.androidgamesdk.** { *; }\n-dontwarn **\n-dontobfuscate\n";

/// One library of the lock.
#[derive(Debug, PartialEq)]
struct Artifact<'a> {
    group: &'a str,
    name: &'a str,
    version: &'a str,
    /// `aar` or `jar`.
    kind: &'a str,
    sum: &'a str,
    licence: &'a str,
}

impl Artifact<'_> {
    /// Its file, in the cache and in the folders made of it.
    fn file(&self) -> String {
        format!("{}__{}-{}.{}", self.group, self.name, self.version, self.kind)
    }

    /// Its path in a Maven repository.
    fn path(&self) -> String {
        let (group, name, version) = (self.group.replace('.', "/"), self.name, self.version);
        format!("{group}/{name}/{version}/{name}-{version}.{}", self.kind)
    }
}

/// The lock's libraries, in its order.
fn artifacts() -> Vec<Artifact<'static>> {
    let lines = LOCK.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let mut named = words.next()?.split(':');
            Some(Artifact {
                group: named.next()?,
                name: named.next()?,
                version: named.next()?,
                kind: words.next()?,
                sum: words.next()?,
                licence: words.next()?,
            })
        })
        .collect()
}

/// The parts made, in their folder of the cache.
pub(super) struct Parts {
    folder: PathBuf,
}

/// Where the parts are kept: in frost's cache, when there is one.
fn cache() -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if env("FROST_CACHE").is_some_and(|chosen| chosen.as_os_str() == "off") {
        return None;
    }
    Some(frost_assets::Cache::folder_for(std::env::consts::OS, env)?.join("gameactivity"))
}

fn failed(why: String) -> RunError {
    RunError::GameActivity { why: Some(why) }
}

/// The parts for the build-tools `tools` (whose aapt2 compiles their resources), made in
/// the cache before when they are there, else made now from the libraries fetched before
/// or, with `fetch`, fetched now. `jar` is the JDK's, which unpacks an aar.
pub(super) fn parts(tools: &Path, jar: &Path, fetch: bool) -> Result<Parts, RunError> {
    let root = cache().ok_or_else(|| {
        failed(
            "frost has no cache folder to keep them in (FROST_CACHE is `off`, or there is no home folder)"
                .into(),
        )
    })?;
    // Made again for another lock, or for build-tools whose aapt2 compiles to another form.
    let made_by = tools.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let key = frost_assets::sha256::sha256(format!("{LOCK}{KEEP}{made_by}").as_bytes());
    let folder = root.join(&key.trim_start_matches("sha256:")[..16]);
    if fs::read_to_string(folder.join("parts.lock")).is_ok_and(|kept| kept == LOCK) {
        return Ok(Parts { folder });
    }
    let fetched = root.join("artifacts");
    let all = artifacts();
    let held = |artifact: &Artifact| {
        fs::read(fetched.join(artifact.file())).is_ok_and(|bytes| {
            frost_assets::sha256::sha256(&bytes).trim_start_matches("sha256:") == artifact.sum
        })
    };
    let lacking: Vec<&Artifact> = all.iter().filter(|artifact| !held(artifact)).collect();
    if !lacking.is_empty() && !fetch {
        return Err(RunError::GameActivity { why: None });
    }
    for artifact in &lacking {
        fetch_one(artifact, &fetched).map_err(failed)?;
    }
    if !lacking.is_empty() {
        eprintln!(
            "fetched {} of GameActivity's Java libraries into frost's cache, {}: every later export finds them there",
            lacking.len(),
            slashed(&fetched)
        );
    }
    let work = frost_platform::beside(&folder);
    let made = make(&all, &fetched, &work, tools, jar);
    let kept = made.and_then(|()| {
        let _ = fs::remove_dir_all(&folder);
        fs::rename(&work, &folder)
            .map_err(|error| format!("could not keep them at {}: {error}", slashed(&folder)))
    });
    // Whatever came of it, the working folder goes.
    let _ = fs::remove_dir_all(&work);
    kept.map(|()| Parts { folder }).map_err(failed)
}

/// Fetches `artifact` into `fetched`, kept only when its SHA-256 is the lock's.
fn fetch_one(artifact: &Artifact, fetched: &Path) -> Result<(), String> {
    fs::create_dir_all(fetched).map_err(|error| format!("could not make {}: {error}", slashed(fetched)))?;
    let to = fetched.join(artifact.file());
    let part = fetched.join(format!("{}.part", artifact.file()));
    let mut said = Vec::new();
    for repository in REPOSITORIES {
        let address = format!("{repository}/{}", artifact.path());
        let got =
            Command::new("curl").args(["-fsSL", "--retry", "2", "-o"]).arg(&part).arg(&address).output();
        match got {
            Ok(done) if done.status.success() => {}
            Ok(done) => {
                said.push(format!("{address}: {}", String::from_utf8_lossy(&done.stderr).trim()));
                continue;
            }
            Err(error) => return Err(format!("`curl` did not start ({error}); it is how they are fetched")),
        }
        let bytes = fs::read(&part).map_err(|error| format!("could not read {}: {error}", slashed(&part)))?;
        let sum = frost_assets::sha256::sha256(&bytes);
        let sum = sum.trim_start_matches("sha256:");
        if sum != artifact.sum {
            let _ = fs::remove_file(&part);
            return Err(format!(
                "{address} is not the file this frost is pinned to (its SHA-256 is {sum}, not {})",
                artifact.sum
            ));
        }
        return fs::rename(&part, &to).map_err(|error| format!("could not keep {}: {error}", slashed(&to)));
    }
    Err(format!(
        "{}:{}:{} was not fetched: {}",
        artifact.group,
        artifact.name,
        artifact.version,
        said.join("; ")
    ))
}

/// Makes the parts in `work` from the libraries in `fetched`: each one's classes, its
/// compiled resources and its package, its rules for R8, and the lock, written last.
fn make(all: &[Artifact], fetched: &Path, work: &Path, tools: &Path, jar: &Path) -> Result<(), String> {
    let wrote = |path: &Path| {
        let path = slashed(path);
        move |error: std::io::Error| format!("could not write {path}: {error}")
    };
    let _ = fs::remove_dir_all(work);
    for folder in ["jars", "flat", "unpacked"] {
        fs::create_dir_all(work.join(folder)).map_err(wrote(&work.join(folder)))?;
    }
    let (mut packages, mut consumer) = (Vec::new(), String::new());
    for artifact in all {
        let file = fetched.join(artifact.file());
        let stem = artifact.file().trim_end_matches(&format!(".{}", artifact.kind)).to_owned();
        if artifact.kind == "jar" {
            fs::copy(&file, work.join("jars").join(format!("{stem}.jar")))
                .map_err(wrote(&work.join("jars")))?;
            continue;
        }
        let unpacked = work.join("unpacked").join(&stem);
        fs::create_dir_all(&unpacked).map_err(wrote(&unpacked))?;
        let file = fs::canonicalize(&file).map_err(|error| format!("{}: {error}", slashed(&file)))?;
        ran(Command::new(jar).arg("xf").arg(&file).current_dir(&unpacked), "jar")?;
        let classes = unpacked.join("classes.jar");
        if classes.is_file() {
            fs::copy(&classes, work.join("jars").join(format!("{stem}.jar")))
                .map_err(wrote(&work.join("jars")))?;
        }
        if let Ok(rules) = fs::read_to_string(unpacked.join("proguard.txt")) {
            consumer.push_str(&rules);
            consumer.push('\n');
        }
        if has_files(&unpacked.join("res")) {
            let flat = work.join("flat").join(format!("{stem}.zip"));
            let mut compile = Command::new(tools.join("aapt2"));
            ran(
                compile.args(["compile", "--dir"]).arg(unpacked.join("res")).arg("-o").arg(&flat),
                "aapt2 compile",
            )?;
            let manifest = fs::read_to_string(unpacked.join("AndroidManifest.xml")).unwrap_or_default();
            let package = manifest.split("package=\"").nth(1).and_then(|rest| rest.split('"').next());
            packages.push(package.ok_or_else(|| format!("{stem}'s manifest names no package"))?.to_owned());
        }
    }
    let _ = fs::remove_dir_all(work.join("unpacked"));
    packages.sort();
    packages.dedup();
    let files = [
        ("packages.txt", packages.join(":") + "\n"),
        ("consumer.pro", consumer),
        ("keep.pro", KEEP.to_owned()),
        ("parts.lock", LOCK.to_owned()),
    ];
    for (name, text) in files {
        fs::write(work.join(name), text).map_err(wrote(&work.join(name)))?;
    }
    Ok(())
}

/// Whether `folder` holds a file, at any depth.
fn has_files(folder: &Path) -> bool {
    fs::read_dir(folder).into_iter().flatten().flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            has_files(&path)
        } else {
            true
        }
    })
}

/// Runs a program, and says what it said when it fails or is not there.
fn ran(command: &mut Command, name: &str) -> Result<(), String> {
    match command.output() {
        Ok(done) if done.status.success() => Ok(()),
        Ok(done) => Err(format!(
            "`{name}` said: {}{}",
            String::from_utf8_lossy(&done.stderr).trim(),
            String::from_utf8_lossy(&done.stdout).trim()
        )),
        Err(error) => Err(format!("`{name}` did not start ({error})")),
    }
}

impl Parts {
    /// What `aapt2 link` adds for them: their resources over the export's, and the `R`
    /// classes and the rules that keep what the resources name, written into `gen/` and
    /// `resources.pro` of the apk's folder `work`.
    pub(super) fn link(&self, link: &mut Command, work: &Path) -> Result<(), RunError> {
        link.arg("--auto-add-overlay");
        for flat in listed(&self.folder.join("flat"))? {
            link.arg("-R").arg(flat);
        }
        let packages = self.folder.join("packages.txt");
        let packages = fs::read_to_string(&packages).map_err(unread(&packages))?;
        let _ = fs::remove_dir_all(work.join("gen"));
        link.args(["--java", "gen", "--proguard", "resources.pro", "--extra-packages", packages.trim()]);
        Ok(())
    }

    /// The libraries and the `R` classes `link` wrote, compiled (`javac`), shrunk to what
    /// GameActivity reaches and made into `classes.dex` (R8, which the build-tools `tools`
    /// carry in `d8.jar`), whose bytes it gives. `java` is the JDK's `bin`.
    pub(super) fn dex(
        &self,
        work: &Path,
        android_jar: &Path,
        java: &Path,
        tools: &Path,
        api: &str,
    ) -> Result<Vec<u8>, RunError> {
        let mut sources = Vec::new();
        let mut folders = vec![work.join("gen")];
        while let Some(folder) = folders.pop() {
            for path in listed(&folder)? {
                match path.is_dir() {
                    true => folders.push(path),
                    false => sources.push(path),
                }
            }
        }
        for folder in ["classes", "dex"] {
            let _ = fs::remove_dir_all(work.join(folder));
            fs::create_dir_all(work.join(folder)).map_err(super::written(&work.join(folder)))?;
        }
        let mut javac = Command::new(java.join("javac"));
        javac.args(["-nowarn", "-source", "8", "-target", "8", "-bootclasspath"]).arg(android_jar);
        run(javac.args(["-d", "classes"]).args(&sources).current_dir(work), "javac")?;
        run(
            Command::new(java.join("jar")).args(["cf", "r.jar", "-C", "classes", "."]).current_dir(work),
            "jar",
        )?;
        let mut r8 = Command::new(java.join("java"));
        r8.arg("-cp").arg(tools.join("lib/d8.jar"));
        r8.args(["com.android.tools.r8.R8", "--release", "--min-api", api, "--output", "dex", "--lib"])
            .arg(android_jar);
        for rules in ["keep.pro", "consumer.pro"] {
            r8.arg("--pg-conf").arg(self.folder.join(rules));
        }
        r8.args(["--pg-conf", "resources.pro"]).args(listed(&self.folder.join("jars"))?).arg("r.jar");
        run(r8.current_dir(work), "R8")?;
        let dex = work.join("dex/classes.dex");
        fs::read(&dex).map_err(unread(&dex))
    }
}

/// The libraries for the apk's `licences.txt`: each with its licence and where it is from.
pub(super) fn libraries() -> Vec<Library> {
    artifacts()
        .iter()
        .map(|artifact| Library {
            name: format!("{}:{} {}", artifact.group, artifact.name, artifact.version),
            about: vec![
                format!("licence: {}", artifact.licence),
                "source: Maven (Google's Maven repository or Maven Central)".to_owned(),
                "Java: in the apk's classes.dex, which GameActivity, the activity that plays the game, is compiled into"
                    .to_owned(),
            ],
            texts: vec![("LICENSE.txt".to_owned(), LICENCE.to_owned())],
        })
        .collect()
}

/// The entries of a folder, in the order of their names.
fn listed(folder: &Path) -> Result<Vec<PathBuf>, RunError> {
    let entries = fs::read_dir(folder).map_err(unread(folder))?;
    let mut paths = entries.map(|entry| entry.map(|entry| entry.path())).collect::<Result<Vec<_>, _>>();
    if let Ok(paths) = &mut paths {
        paths.sort();
    }
    paths.map_err(unread(folder))
}

/// Why a file of the parts could not be read.
fn unread(path: &Path) -> impl FnOnce(std::io::Error) -> RunError {
    let said = format!("{}: ", slashed(path));
    move |error| RunError::Packing {
        tool: "GameActivity's Java parts".into(),
        said: said + &error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_pins_every_library_by_its_sum_under_a_licence_a_runtime_may_carry() {
        let all = artifacts();
        assert_eq!(all.len(), 42, "every line of the lock reads");
        let games = all.iter().find(|artifact| artifact.name == "games-activity").unwrap();
        assert_eq!(games.path(), "androidx/games/games-activity/4.4.0/games-activity-4.4.0.aar");
        assert_eq!(games.file(), "androidx.games__games-activity-4.4.0.aar");
        for artifact in &all {
            assert!(artifact.sum.len() == 64 && artifact.sum.bytes().all(|byte| byte.is_ascii_hexdigit()));
            assert!(matches!(artifact.kind, "aar" | "jar"), "{artifact:?}");
            // DISCIPLINE: no copyleft in the runtime.
            assert_eq!(artifact.licence, "Apache-2.0", "{artifact:?}");
        }
        assert!(LICENCE.contains("Apache License") && LICENCE.contains("Version 2.0, January 2004"));
        // The table of what is built in names the folder the text is kept in.
        let table = include_str!("../../../../scripts/licences/libraries.txt");
        assert!(table.lines().any(|line| line.trim() == "java androidx"), "libraries.txt");
        assert_eq!(libraries().len(), 42);
    }
}
