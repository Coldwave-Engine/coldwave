//! Export-time walk -> typed trees -> the engine's Wasm emitter. No native compiler or
//! runtime accompanies the resulting game.
use std::{fs, process::Command};

use super::{kept, renamed, sdk, slashed, CsharpHost, RUNTIME};
use crate::{fusion, ScriptError};

const DRIVER: &str = include_str!("../../dotnet/Fusion.Export.cs");

/// Each script's walk by name: its trees, or why it is not whole.
type Walked<'a> = Vec<(&'a str, Result<String, String>)>;

impl CsharpHost {
    /// The scripts marked for Fusion, by name in load order: those with `[FusionCompile]` on
    /// a class, which a mixed game asked to be (`csharp/mixed.rs`) makes Fusion's.
    pub fn fusion_marked(&self) -> Vec<&str> {
        let marked = |(_, version): &(&str, u32)| renamed::marked(&self.versions[*version as usize].1);
        self.loaded().into_iter().filter(marked).map(|(name, _)| name).collect()
    }

    /// Whether Fusion compiles each C# script whole, by name in load order: `None` when
    /// every method of it and of the libraries it is compiled with compiles, or why not
    /// (how many of how many, and the first that did not). The one rule for every route:
    /// a game whose every script is whole is exported as Fusion's code, with no .NET.
    pub fn fusion_verdicts(&self) -> Result<Vec<(&str, Option<String>)>, ScriptError> {
        let walked = self.walked(false)?;
        Ok(walked.into_iter().map(|(name, trees)| (name, trees.err())).collect())
    }

    /// Whether Fusion compiles all of the game's C#: there is some, and every script of it
    /// is whole ([`CsharpHost::fusion_verdicts`]). A game the walk cannot be run for is not.
    pub fn fusion_whole(&self) -> bool {
        !self.loaded().is_empty()
            && self.fusion_verdicts().is_ok_and(|verdicts| verdicts.iter().all(|(_, why)| why.is_none()))
    }

    /// Compiles every loaded C# script to one Fusion module, with descriptions in load
    /// order. Refuses a game a script of which is not whole, saying why. The SDK is needed
    /// only here.
    pub fn fusion(&self) -> Result<fusion::Game, ScriptError> {
        self.fusion_for(false, false)
    }

    /// The same of the marked scripts alone ([`CsharpHost::fusion_marked`]), for a mixed
    /// game: their descriptions in load order, the others left to .NET.
    pub fn fusion_mixed(&self) -> Result<fusion::Game, ScriptError> {
        self.fusion_for(true, false)
    }

    /// The module of all the scripts or of the `marked` alone, for a page or, `native`, for
    /// machine code (`fusion::game_for`): a page's module carries nothing only machine code
    /// can use, and is byte for byte the one without it.
    pub fn fusion_for(&self, marked: bool, native: bool) -> Result<fusion::Game, ScriptError> {
        let error = |message: String| ScriptError::Csharp {
            script: "Fusion export".to_owned(),
            line: None,
            column: None,
            message,
        };
        let walked_all = self.walked(marked)?;
        let mut trees = Vec::new();
        for (name, walked) in walked_all {
            trees.push((name, walked.map_err(|why| error(format!("{name}: {why}")))?));
        }
        let trees: Vec<_> = trees.iter().map(|(name, tree)| (*name, tree.as_str())).collect();
        // Emitted once for the same trees, schema and program (`emitted.rs`).
        let emit = || fusion::game_for(&self.schema, &trees, native);
        let mut game = super::emitted::kept(&self.schema, &trees, native, emit).map_err(error)?;
        // Describe the schema used to compile the module: a changed field order must
        // never silently lend it another column. The player compares before calling.
        for description in &mut game.descriptions {
            for line in self.schema.lines() {
                description.push_str(&format!("schema {line}\n"));
            }
        }
        Ok(game)
    }

    /// Each script's walk, in load order (the marked alone, with `marked`): its trees, or
    /// why it is not whole. Each is kept by what it was made from (`kept.rs`), so asking
    /// again runs nothing.
    pub(super) fn walked(&self, marked: bool) -> Result<Walked<'_>, ScriptError> {
        self.walking(marked).map(|(walked, _)| walked)
    }

    /// [`CsharpHost::walked`], and the process of the walker the scripts not kept were
    /// walked by: none when every walk was kept. Asked again with the same scripts'
    /// versions, libraries and schema, the host answers the walk it made ([`Walk`]): an
    /// export asks four times (its route, its module, its player's and its libraries'
    /// features), and each ask wrote every script's sources again and hashed them.
    fn walking(&self, marked: bool) -> Result<(Walked<'_>, Option<u32>), ScriptError> {
        let made = Walk::of(self, marked, Vec::new(), Vec::new());
        if let Some(kept) = self.walks.borrow().iter().find(|walk| walk.same(&made)) {
            let names = self.loaded().into_iter().map(|(name, _)| name);
            let names = names.filter(|name| kept.scripts.iter().any(|(kept, _)| kept == name));
            return Ok((names.zip(kept.walked.iter().cloned()).collect(), None));
        }
        let (walked, walker, folders) = self.walking_now(marked)?;
        let mut walks = self.walks.borrow_mut();
        walks.retain(|walk| walk.marked != marked);
        let trees = walked.iter().map(|(_, trees)| trees.clone()).collect();
        walks.push(Walk::of(self, marked, trees, folders));
        Ok((walked, walker))
    }

    /// [`CsharpHost::walking`] done now: each script's walk kept or made, and the folder
    /// of the cache each is kept in (what a kept load names: `recall.rs`).
    #[allow(clippy::type_complexity)]
    fn walking_now(
        &self,
        marked: bool,
    ) -> Result<(Walked<'_>, Option<u32>, Vec<std::path::PathBuf>), ScriptError> {
        let error = |message: String| ScriptError::Csharp {
            script: "Fusion export".to_owned(),
            line: None,
            column: None,
            message,
        };
        // A host that holds its scripts as text answers only the walks its record names.
        if self.recall.deferred {
            return Err(error(super::recall::UNRECORDED.to_owned()));
        }
        let _span = frost_profile::span("compile.walk");
        let started = RUNTIME.get_or_init(sdk::start).as_ref().map_err(|e| error(e.clone()))?;
        let folder = started.generator.parent().expect("generator folder").join("fusion");
        fs::create_dir_all(&folder).map_err(|e| error(e.to_string()))?;
        let driver = driver(started, &folder).map_err(error)?;
        // Each script's walk is kept by what a folder of its own would hold (`kept.rs`), with
        // the driver and the generator it is run with. Only one not kept has the folder
        // written, in the batch, and the batch is walked at once by one walker ([`Walker`]),
        // each script as if in the folder `run` (a name, no folder): the same bytes. No lock is
        // taken: what is kept is found whole or not at all, and the batch is this walk's own.
        let run = folder.join("run");
        let batch = frost_platform::beside(&folder.join("making/batch"));
        let mut walked: Vec<(&str, Option<Result<String, String>>)> = Vec::new();
        let looking = frost_profile::span("compile.walk.look");
        let (mut pending, mut folders) = (Vec::new(), Vec::new());
        // A script of the version the host walked before is that walk, whatever else changed
        // but the libraries and the schema.
        let walks = self.walks.borrow();
        let before = |name: &str, version: u32| {
            let same = |walk: &&Walk| walk.libraries == self.libraries && walk.schema == self.schema;
            walks.iter().filter(same).find_map(|walk| {
                let at = walk.scripts.iter().position(|(had, of)| had == name && *of == version)?;
                Some((walk.walked.get(at)?.clone(), walk.folders.get(at)?.clone()))
            })
        };
        for (name, version) in self.loaded() {
            let (_, code, _) = &self.versions[version as usize];
            if marked && !renamed::marked(code) {
                continue;
            }
            if let Some((trees, kept)) = before(name, version) {
                walked.push((name, Some(trees)));
                folders.push(kept);
                continue;
            }
            let mut files = vec![("schema.txt".to_owned(), self.schema.as_str())];
            for (at, (name, code)) in std::iter::once((name, code.as_ref()))
                .chain(self.libraries.iter().map(|(n, c)| (n.as_str(), c.as_str())))
                .enumerate()
            {
                let name = std::path::Path::new(name).file_name().unwrap_or_default();
                files.push((format!("source-{at}-{}", name.to_string_lossy()), code));
            }
            let sources: Vec<String> = files[1..].iter().map(|(name, _)| slashed(&run.join(name))).collect();
            let sources = sources.join("\n");
            files.push(("sources.txt".to_owned(), &sources));
            // The one-script walk this batch stands for: what the result is kept by.
            let mut walk = Command::new(&started.dotnet);
            walk.arg(&driver)
                .arg(started.compiler.parent().expect("compiler folder"))
                .args([&started.references, &started.generator])
                .args(["schema.txt", "sources.txt", "trees.ir"].map(|name| run.join(name)))
                .arg(sdk::defined(started.major));
            let asked = files.iter().map(|(name, text)| (name.as_str(), text.as_bytes()));
            let key = kept::key(asked, &run, &[walk]);
            if let Some(kept) = kept::found(&folder, &key) {
                walked.push((name, Some(read(&kept, name)?)));
                folders.push(kept);
                continue;
            }
            folders.push(folder.join("kept").join(&key));
            let job = batch.join(pending.len().to_string());
            fs::create_dir_all(&job).map_err(|e| error(e.to_string()))?;
            for (name, text) in &files {
                fs::write(job.join(name), text).map_err(|e| error(e.to_string()))?;
            }
            pending.push((walked.len(), job, key));
            walked.push((name, None));
        }
        drop(walks);
        drop(looking);
        let mut walker = None;
        if !pending.is_empty() {
            let jobs: Vec<&std::path::Path> = pending.iter().map(|(_, job, _)| job.as_path()).collect();
            walker = Some(Walker::walk(started, &driver, &run, &jobs).map_err(error)?);
            let _span = frost_profile::span("compile.walk.keep");
            for (at, job, key) in &pending {
                kept::store_up_to(kept::SCRIPTS, &folder, job, key, &job.join("verdict.txt"), KEEP);
                walked[*at].1 = Some(read(job, walked[*at].0)?);
            }
            let _ = fs::remove_dir_all(&batch);
        }
        let mut done = Vec::new();
        for (name, trees) in walked {
            done.push((name, trees.expect("every script walked")));
        }
        Ok((done, walker, folders))
    }
}

/// The walker's program, compiled once for its text and the engine's own C#, in a folder of
/// `folder` named by them: what is there is whole and never written again, so finding it
/// takes no lock.
fn driver(started: &sdk::Started, folder: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let named = kept::Key::new().add(DRIVER.as_bytes()).add(WALKER_HAS.as_bytes()).text();
    let folder = folder.join(format!("driver-{named}"));
    let (source, driver) = (folder.join("Export.cs"), folder.join("Export.dll"));
    // Written last: its presence says the folder is whole.
    let settings = driver.with_extension("runtimeconfig.json");
    let whole = || settings.is_file() && driver.is_file();
    if whole() {
        return Ok(driver);
    }
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
    fs::create_dir_all(&folder).map_err(wrote)?;
    let _alone = sdk::alone(&folder, "what reads a game's C# for Fusion")?;
    if whole() {
        return Ok(driver);
    }
    fs::write(&source, DRIVER).map_err(wrote)?;
    let compiler = started.compiler.parent().expect("compiler folder");
    let extra = [
        "-target:exe".to_owned(),
        format!("-r:{}", slashed(&started.generator)),
        format!("-r:{}", slashed(&compiler.join("Microsoft.CodeAnalysis.dll"))),
        format!("-r:{}", slashed(&compiler.join("Microsoft.CodeAnalysis.CSharp.dll"))),
    ];
    sdk::compile(&started.dotnet, &started.compiler, &started.references, &driver, &source, &extra)?;
    let making = frost_platform::beside(&settings);
    fs::copy(&started.generator, folder.join("Coldwave.Generator.dll"))
        .and_then(|_| fs::write(&making, sdk::settings(started.major, WALKER_HAS)))
        .and_then(|()| frost_platform::put_whole(&making, &settings))
        .map_err(wrote)?;
    Ok(driver)
}

/// A walk the host made ([`CsharpHost::walking`]) and what it was made from: the scripts
/// walked by name and version (a version's code never changes: `csharp.rs` keeps each it
/// built), the libraries and the schema.
pub(super) struct Walk {
    marked: bool,
    pub(super) scripts: Vec<(String, u32)>,
    libraries: Vec<(String, String)>,
    schema: String,
    pub(super) walked: Vec<Result<String, String>>,
    /// The folder of the cache each script's walk is kept in, in the same order.
    pub(super) folders: Vec<std::path::PathBuf>,
}

impl Walk {
    pub(super) fn of(
        host: &CsharpHost,
        marked: bool,
        walked: Vec<Result<String, String>>,
        folders: Vec<std::path::PathBuf>,
    ) -> Self {
        let walks =
            |(_, version): &(&str, u32)| !marked || renamed::marked(&host.versions[*version as usize].1);
        Walk {
            marked,
            scripts: host
                .loaded()
                .into_iter()
                .filter(walks)
                .map(|(name, version)| (name.to_owned(), version))
                .collect(),
            libraries: host.libraries.clone(),
            schema: host.schema.clone(),
            walked,
            folders,
        }
    }

    /// Whether the walk was of the marked scripts alone.
    pub(super) fn marked(&self) -> bool {
        self.marked
    }

    fn same(&self, other: &Walk) -> bool {
        self.marked == other.marked
            && self.scripts == other.scripts
            && self.libraries == other.libraries
            && self.schema == other.schema
    }
}

/// What a walk keeps (`kept.rs`).
const KEEP: &[&str] = &["trees.ir", "verdict.txt"];

/// A script's walk as its folder holds it: the trees, or why it is not whole; an error
/// when the walk made no verdict (the compiler refused the script: what it said).
pub(super) fn read(run: &std::path::Path, script: &str) -> Result<Result<String, String>, ScriptError> {
    let error = |message: String| ScriptError::Csharp {
        script: "Fusion export".to_owned(),
        line: None,
        column: None,
        message,
    };
    let Ok(verdict) = fs::read_to_string(run.join("verdict.txt")) else {
        let said = fs::read_to_string(run.join("said.txt")).unwrap_or_default();
        return Err(error(format!("{script}: {said}")));
    };
    Ok(match verdict.trim() {
        "whole" => Ok(fs::read_to_string(run.join("trees.ir")).map_err(|e| error(e.to_string()))?),
        why => Err(why.to_owned()),
    })
}

/// The walker: the export's driver run once for the program (`Fusion.Export.cs`, `Serve`),
/// which reads the references, the generator and the libraries once and walks each batch
/// of scripts at once. It is this program's child, reads its batches on its standard
/// input and ends when that closes, which it does when this program ends.
struct Walker {
    child: std::process::Child,
    asks: std::process::ChildStdin,
    answers: std::io::BufReader<std::process::ChildStdout>,
    said: fs::File,
}

static WALKER: std::sync::Mutex<Option<Walker>> = std::sync::Mutex::new(None);

impl Walker {
    /// Walks every folder of `jobs` as if it were `run`, in the walker, started now if this
    /// program has none or the one it had has ended. Its process.
    fn walk(
        started: &sdk::Started,
        driver: &std::path::Path,
        run: &std::path::Path,
        jobs: &[&std::path::Path],
    ) -> Result<u32, String> {
        use std::io::{BufRead, Read, Seek, Write};
        let _span = frost_profile::span("compile.walk.run");
        let mut walker = WALKER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if walker.as_mut().is_none_or(|walker| !matches!(walker.child.try_wait(), Ok(None))) {
            // Why it ended, for the error to say: a file only this program and its walker have.
            let named = frost_platform::beside(&driver.with_file_name("walker.txt"));
            let said = fs::File::options().read(true).write(true).create_new(true).open(&named);
            let said = said.map_err(|e| e.to_string())?;
            let log = said.try_clone().map_err(|e| e.to_string())?;
            let mut child = Command::new(&started.dotnet)
                .arg(driver)
                .arg(started.compiler.parent().expect("compiler folder"))
                .arg("--serve")
                .args([&started.references, &started.generator])
                .arg(sdk::defined(started.major))
                .arg(slashed(run))
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(log)
                .spawn()
                .map_err(|e| format!("`{}`: {e}", slashed(&started.dotnet)))?;
            let _ = fs::remove_file(&named);
            let asks = child.stdin.take().expect("piped");
            let answers = std::io::BufReader::new(child.stdout.take().expect("piped"));
            *walker = Some(Walker { child, asks, answers, said });
        }
        let at = walker.as_mut().expect("started");
        let line: Vec<String> = jobs.iter().map(|job| slashed(job)).collect();
        let mut answer = String::new();
        let asked = writeln!(at.asks, "{}", line.join("\t")).and_then(|()| at.asks.flush());
        let answered = asked.and_then(|()| at.answers.read_line(&mut answer));
        if !matches!(answered, Ok(n) if n > 0) || !answer.starts_with("done") {
            let mut said = String::new();
            let _ = at.said.rewind().and_then(|()| at.said.read_to_string(&mut said));
            *walker = None;
            return Err(format!("the walker of the scripts ended: {}", said.trim()));
        }
        // What each part of the walk took, added up over the scripts, in microseconds.
        for (word, name) in answer.split_whitespace().skip(1).zip(WALKED) {
            frost_profile::count(name, word.parse().unwrap_or(0));
        }
        Ok(at.child.id())
    }
}

/// What the walker's .NET is told beside how it treats text. A walk is code run a few times
/// over: counting its calls to compile it better by them (`TieredPGO`) took more than it
/// gave back for the first dozen edits. And the scripts of a game are walked on every core
/// at once, each making and dropping whole trees: one heap for them all had the cores wait
/// for each other (50 scripts: 18.9 s with neither, 4.2 s with both).
const WALKER_HAS: &str = r#","System.Runtime.TieredPGO":false,"System.GC.Server":true"#;

/// The counters of a walk's parts, in the order the walker answers them (`Fusion.Export.cs`).
const WALKED: [&str; 7] = [
    "compile.walk.read_us",
    "compile.walk.generate_us",
    "compile.walk.check_us",
    "compile.walk.bind_us",
    "compile.walk.finish_us",
    "compile.walk.write_us",
    "compile.walk.cpu_us",
];

#[cfg(all(test, feature = "dotnet"))]
mod tests {
    use super::*;

    /// A host of `count` scripts, each made new by `nonce` so that none is kept from before.
    fn game(nonce: &str, count: usize) -> CsharpHost {
        let mut world = frost_core::World::new();
        let schema = frost_core::Schema::new("Transform").field("x", frost_core::Value::F32(0.0));
        let transform = world.declare(schema.field("y", frost_core::Value::F32(0.0))).unwrap();
        let thing = world.spawn();
        world.insert(thing, transform).unwrap();
        let mut host = CsharpHost::new();
        for at in 0..count {
            let source = format!(
                "// {nonce}\nusing Coldwave;\npublic static class Go{at} {{ static int turns; public static void Step(float dt, TransformColumns transform) {{ turns++; for (int i = 0; i < transform.Rows; i++) transform.X[i] += turns * {at}; World.Print(\"turned\"); }} }}\n"
            );
            host.load(&format!("go{at}.cs"), &source).unwrap_or_else(|error| panic!("{error}"));
        }
        host.settle(&mut world).unwrap_or_else(|error| panic!("{error}"));
        host
    }

    #[test]
    fn a_game_s_scripts_are_walked_by_one_walker_that_stays_and_then_are_kept() {
        let nonce = format!("{} {:?}", std::process::id(), std::time::SystemTime::now());
        let first = game(&format!("{nonce} one"), 5);
        let (walked, by) = first.walking(false).unwrap();
        assert_eq!(walked.len(), 5);
        assert!(walked.iter().all(|(_, trees)| trees.is_ok()), "{walked:?}");
        // The file a print names is the game's file by its name, never the walk's copy in
        // the cache: a module is the same bytes whatever folder the cache is in.
        let text =
            |said: &str| said.encode_utf16().map(|unit| format!("{unit:04x}")).collect::<Vec<_>>().join(" ");
        let cache = slashed(&sdk::work());
        for (name, trees) in &walked {
            let trees = trees.as_ref().unwrap();
            assert!(trees.contains(&format!("(text {})", text(name))), "{name}: {trees}");
            assert!(!trees.contains(&text(&cache)), "{name}: {trees}");
        }
        let by = by.expect("walked now");
        // Asked again by another host of the same scripts, every walk is kept: no walker is asked.
        let same = game(&format!("{nonce} one"), 5);
        let (again, none) = same.walking(false).unwrap();
        assert_eq!(none, None);
        assert_eq!(walked, again);
        // Another game in the same program is walked by the same walker.
        let second = game(&format!("{nonce} two"), 3);
        let (_, other) = second.walking(false).unwrap();
        assert_eq!(other, Some(by));
    }

    #[test]
    fn a_walk_asked_again_is_the_host_s_own_until_a_script_changes() {
        let nonce = format!("{} {:?}", std::process::id(), std::time::SystemTime::now());
        let mut host = game(&format!("{nonce} again"), 2);
        let (walked, by) = host.walking(false).unwrap();
        assert!(by.is_some(), "walked now");
        let walked: Vec<_> = walked.into_iter().map(|(name, trees)| (name.to_owned(), trees)).collect();
        let (again, none) = host.walking(false).unwrap();
        assert_eq!(none, None, "the host's own walk");
        let again: Vec<_> = again.into_iter().map(|(name, trees)| (name.to_owned(), trees)).collect();
        assert_eq!(walked, again);
        // A script saved anew is walked anew, and its trees say so.
        let source = format!(
            "// {nonce} changed\nusing Coldwave;\npublic static class Go0 {{ public static void Step(float dt, TransformColumns transform) {{ for (int i = 0; i < transform.Rows; i++) transform.X[i] += 7; }} }}\n"
        );
        host.reload("go0.cs", &source).unwrap_or_else(|error| panic!("{error}"));
        let (changed, by) = host.walking(false).unwrap();
        assert!(by.is_some(), "walked again after the save");
        assert_ne!(changed[0].1, walked[0].1);
        assert_eq!(changed[1].1, walked[1].1);
    }

    #[test]
    fn a_game_of_more_scripts_than_a_route_keeps_is_walked_once_and_then_not_at_all() {
        // 200 scripts, more than a route keeps results of (`kept::MOST`): each walk this
        // program used is kept for it, so an export asked again walks none (it was every
        // one, each time, while the oldest were let go as the newest were kept).
        let nonce = format!("{} {:?}", std::process::id(), std::time::SystemTime::now());
        let host = game(&format!("{nonce} many"), 200);
        let (walked, by) = host.walking(false).unwrap();
        assert_eq!(walked.len(), 200);
        assert!(walked.iter().all(|(_, trees)| trees.is_ok()), "{walked:?}");
        assert!(by.is_some(), "walked now");
        let same = game(&format!("{nonce} many"), 200);
        let (again, none) = same.walking(false).unwrap();
        assert_eq!(none, None, "asked again, no script is walked");
        assert_eq!(walked, again);
    }
}
