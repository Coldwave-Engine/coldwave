//! .NET's tools that compile a game's C# ahead of time for a browser (`web.rs`): Mono's
//! compiler for WebAssembly and .NET's own Emscripten, which Microsoft calls the SDK's
//! `wasm-tools` workload. No SDK carries them. They are found in one of three places:
//!
//! - the SDK's own `packs`, where `dotnet workload install wasm-tools` puts them;
//! - a folder laid out as a workload's that `FROST_CSHARP_AOT_PACKS` names;
//! - frost's cache, where `frost export web --fetch` puts them.
//!
//! With them an export compiles the scripts ahead of time, and that is what it does when
//! they are here ([`Ahead::chosen`]). They also link .NET's runtime for the one game
//! (only what it calls of the runtime, no time zones, no SIMD), which is a third smaller
//! than the runtime as Microsoft publishes it: so the interpreter too is made with them
//! when they are here. Without them the page gets the published runtime and interprets.
//!
//! The third asks nothing of the SDK's folder, which a person may not be allowed to write:
//! the packs the SDK's own workload manifests name for this machine are fetched from
//! nuget.org as the packages they are, by the SDK's own restore, and laid out in the cache
//! as a workload's (`packs/NAME/VERSION`), which .NET reads when
//! `DOTNETSDK_WORKLOAD_PACK_ROOTS` names the folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::sdk::version;
use super::ship::rid;
use super::slashed;

/// About what the tools are to fetch, and to keep: said before anything is fetched.
pub(super) const SIZE: &str = "about 390 MB to fetch, 1.5 GB kept";

/// The workload whose packs the tools are.
const WORKLOAD: &str = "wasm-tools";

/// The two manifests of the SDK that name the workload's packs, by their folders.
const MANIFESTS: [&str; 2] =
    ["microsoft.net.workload.mono.toolchain.current", "microsoft.net.workload.emscripten.current"];

/// A pack of the workload that compiling ahead of time for Mono does not read: the other
/// runtime for a browser (CoreCLR's).
const UNREAD: [&str; 1] = ["Microsoft.NETCore.App.Runtime.browser-wasm"];

/// What compiling the scripts ahead of time to WebAssembly reads.
pub(super) enum Ahead {
    /// The workload in the SDK's own `packs`: .NET finds everything itself.
    Installed,
    /// A folder laid out as a workload's (`FROST_CSHARP_AOT_PACKS`), with the Node and the
    /// Python that .NET's Emscripten runs on named beside it.
    Named { packs: PathBuf, node: PathBuf, python: PathBuf },
    /// The folder of frost's cache the packs were fetched into, whole: .NET's own Node and
    /// Python are among them, where Microsoft has them for this machine.
    Kept { packs: PathBuf },
}

/// What `FROST_CSHARP_AOT` says, when it says `0` or `1`.
pub(super) fn said() -> Option<bool> {
    let said = std::env::var_os("FROST_CSHARP_AOT")?;
    Some(said == "1").filter(|on| *on || said == "0")
}

/// Whether the .NET SDK at `root` has the workload that compiles for a browser ahead of
/// time: its build targets and its Emscripten, in `packs`.
fn installed(root: &Path) -> bool {
    let packs = root.join("packs");
    let emscripten = fs::read_dir(&packs).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        name.starts_with("Microsoft.NET.Runtime.Emscripten.") && name.contains(".Sdk.")
    });
    emscripten && packs.join("Microsoft.NET.Runtime.WebAssembly.Sdk").is_dir()
}

/// A JSON value, as far as a workload manifest is read: its texts, lists and tables.
#[derive(Debug)]
enum Json {
    Text(String),
    List(Vec<Json>),
    Table(Vec<(String, Json)>),
    Other,
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Table(rows) => rows.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Json::Text(text) => Some(text),
            _ => None,
        }
    }

    fn texts(&self) -> Vec<&str> {
        match self {
            Json::List(items) => items.iter().filter_map(Json::text).collect(),
            _ => Vec::new(),
        }
    }
}

/// Reads JSON, with the comments a manifest may have.
struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        loop {
            let rest = &self.text[self.at.min(self.text.len())..];
            if rest.first().is_some_and(u8::is_ascii_whitespace) {
                self.at += 1;
            } else if rest.starts_with(b"//") {
                self.at += rest.iter().position(|byte| *byte == b'\n').unwrap_or(rest.len());
            } else if rest.starts_with(b"/*") {
                self.at += rest.windows(2).position(|pair| pair == b"*/").map_or(rest.len(), |end| end + 2);
            } else {
                return;
            }
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.skip();
        let found = self.text.get(self.at) == Some(&byte);
        self.at += usize::from(found);
        found
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut bytes = Vec::new();
        loop {
            match *self.text.get(self.at)? {
                b'"' => break,
                b'\\' => {
                    bytes.push(*self.text.get(self.at + 1)?);
                    self.at += 2;
                }
                byte => {
                    bytes.push(byte);
                    self.at += 1;
                }
            }
        }
        self.at += 1;
        String::from_utf8(bytes).ok()
    }

    fn value(&mut self) -> Option<Json> {
        self.skip();
        match *self.text.get(self.at)? {
            b'"' => self.string().map(Json::Text),
            b'{' => {
                self.at += 1;
                let mut rows = Vec::new();
                while !self.eat(b'}') {
                    let key = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    rows.push((key, self.value()?));
                    self.eat(b',');
                }
                Some(Json::Table(rows))
            }
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                while !self.eat(b']') {
                    items.push(self.value()?);
                    self.eat(b',');
                }
                Some(Json::List(items))
            }
            _ => {
                let ends = |byte: &u8| byte.is_ascii_whitespace() || matches!(byte, b',' | b'}' | b']');
                let rest = &self.text[self.at..];
                self.at += rest.iter().position(ends).unwrap_or(rest.len()).max(1);
                Some(Json::Other)
            }
        }
    }
}

/// The packs of the workload for the machine .NET names `rid`, each `(name, version)` as
/// nuget.org and a workload's folder have it, from the texts of the SDK's manifests: the
/// workload's own and those of what it extends, each under the name it has for the
/// machine (`alias-to`), without those Microsoft has not for it (no Python for Linux,
/// where the system's is used) and without [`UNREAD`].
fn packs_in(manifests: &[String], rid: &str) -> Vec<Pack> {
    let read: Vec<Json> =
        (manifests.iter()).filter_map(|text| Reader { text: text.as_bytes(), at: 0 }.value()).collect();
    let find = |table: &str, key: &str| read.iter().find_map(|manifest| manifest.get(table)?.get(key));
    let (mut waiting, mut seen, mut packs) = (vec![WORKLOAD.to_owned()], Vec::new(), Vec::new());
    while let Some(workload) = waiting.pop() {
        let Some(found) = find("workloads", &workload).filter(|_| !seen.contains(&workload)) else {
            continue;
        };
        seen.push(workload);
        waiting
            .extend(found.get("extends").map(Json::texts).unwrap_or_default().into_iter().map(str::to_owned));
        for key in found.get("packs").map(Json::texts).unwrap_or_default() {
            let Some(pack) = find("packs", key) else { continue };
            let name = match pack.get("alias-to") {
                Some(alias) => alias.get(rid).or_else(|| alias.get("any")).and_then(Json::text),
                None => Some(key),
            };
            let version = pack.get("version").and_then(Json::text);
            if let (Some(name), Some(version)) = (name, version) {
                let pack = (name.to_owned(), version.to_owned());
                if !UNREAD.contains(&name) && !packs.contains(&pack) {
                    packs.push(pack);
                }
            }
        }
    }
    packs.sort();
    packs
}

/// The workload's packs for this machine, as the SDK at `root` names them: from its newest
/// manifests (`sdk-manifests/BAND/NAME/VERSION/WorkloadManifest.json`).
fn packs(root: &Path) -> Result<Vec<Pack>, String> {
    let newest = |parent: &Path, holds: &dyn Fn(&Path) -> bool| {
        let named = |folder: &PathBuf| folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let folders = fs::read_dir(parent).ok()?.filter_map(|entry| Some(entry.ok()?.path()));
        folders.filter(|folder| holds(folder)).max_by(|a, b| version(&named(a)).cmp(&version(&named(b))))
    };
    let manifests = root.join("sdk-manifests");
    let texts = newest(&manifests, &|band| MANIFESTS.iter().all(|name| band.join(name).is_dir()))
        .and_then(|band| {
            let text = |name: &&str| {
                let folder =
                    newest(&band.join(name), &|folder| folder.join("WorkloadManifest.json").is_file())?;
                fs::read_to_string(folder.join("WorkloadManifest.json")).ok()
            };
            MANIFESTS.iter().map(text).collect::<Option<Vec<String>>>()
        })
        .unwrap_or_default();
    let packs = packs_in(&texts, &rid());
    if packs.is_empty() {
        return Err(format!(
            "the .NET SDK in `{}` does not name the packs of its `{WORKLOAD}` workload for {} (its `sdk-manifests`), so frost cannot fetch .NET's tools for WebAssembly: install them with `dotnet workload install {WORKLOAD}`, or export with FROST_CSHARP_AOT=0, and the same page runs the scripts interpreted",
            slashed(root),
            rid()
        ));
    }
    Ok(packs)
}

/// The list a folder of fetched packs keeps of itself, written last: whole when it is there.
fn listed(packs: &[Pack]) -> String {
    packs.iter().map(|(name, version)| format!("{name} {version}\n")).collect()
}

/// A pack of the workload: its name and its version.
type Pack = (String, String);

/// The folder of frost's cache for the packs the SDK at `root` names, under `cache`; the
/// packs; and whether they are all there.
fn kept(root: &Path, cache: &Path) -> Result<(PathBuf, Vec<Pack>, bool), String> {
    let packs = packs(root)?;
    let newest = packs.iter().map(|(_, version)| version.as_str()).max_by_key(|name| version(name));
    let folder = cache.join("tools").join(format!("{}-{}", newest.unwrap_or_default(), rid()));
    let whole = fs::read_to_string(folder.join("packs.txt")).is_ok_and(|text| text == listed(&packs))
        && packs.iter().all(|(name, version)| folder.join("packs").join(name).join(version).is_dir());
    Ok((folder, packs, whole))
}

/// Fetches `packs` from nuget.org into `folder`, laid out as a workload's: the SDK's own
/// restore downloads and unpacks each (a `PackageDownload`), and each is then moved under
/// the name .NET looks for it by.
fn fetch_into(dotnet: &Path, root: &Path, major: u32, folder: &Path, packs: &[Pack]) -> Result<(), String> {
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(folder));
    let (project, fetched) = (folder.join("fetch"), folder.join("fetched"));
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(&project).map_err(wrote)?;
    let downloads: String = (packs.iter())
        .map(|(name, version)| {
            format!("    <PackageDownload Include=\"{name}\" Version=\"[{version}]\" />\n")
        })
        .collect();
    let text = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <!-- Written by frost export: .NET's tools for WebAssembly, as packages. -->\n  <PropertyGroup>\n    <TargetFramework>net{major}.0</TargetFramework>\n    <EnableDefaultItems>false</EnableDefaultItems>\n    <DisableImplicitFrameworkReferences>true</DisableImplicitFrameworkReferences>\n  </PropertyGroup>\n  <ItemGroup>\n{downloads}  </ItemGroup>\n</Project>\n"
    );
    let sources = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <packageSources>\n    <clear />\n    <add key=\"nuget.org\" value=\"https://api.nuget.org/v3/index.json\" />\n  </packageSources>\n</configuration>\n";
    fs::write(project.join("Tools.csproj"), text)
        .and_then(|()| fs::write(project.join("NuGet.config"), sources))
        .map_err(wrote)?;
    let said = project.join("restore.txt");
    let log = fs::File::create(&said).map_err(wrote)?;
    let status = Command::new(dotnet)
        .current_dir(&project)
        .args(["restore", "Tools.csproj", "--nologo", "--disable-build-servers"])
        .env("DOTNET_ROOT", root)
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1")
        .env("NUGET_PACKAGES", &fetched)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(wrote)?)
        .stderr(log)
        .status()
        .map_err(|error| format!("`{}`: {error}", slashed(dotnet)))?;
    let moved = |(name, version): &Pack| {
        let to = folder.join("packs").join(name);
        fs::create_dir_all(&to)?;
        fs::rename(fetched.join(name.to_lowercase()).join(version), to.join(version))
    };
    if !status.success() || packs.iter().any(|pack| moved(pack).is_err()) {
        let output = fs::read_to_string(&said).unwrap_or_default();
        let errors: Vec<&str> = output.lines().filter(|line| line.contains("error")).take(6).collect();
        return Err(format!(
            ".NET's tools for WebAssembly were not fetched from nuget.org ({}):\n{}",
            slashed(&said),
            errors.join("\n")
        ));
    }
    let _ = fs::remove_dir_all(&fetched);
    fs::write(folder.join("packs.txt"), listed(packs)).map_err(wrote)
}

/// What an export without the tools says, in one sentence: how the scripts run, and the
/// command that gets the tools.
fn without(why: &str) -> String {
    format!(
        "the scripts run interpreted in this export: {why}. `frost export web GAME.toml --out DIR --fetch` fetches them once from nuget.org into frost's cache ({SIZE}), and an export after it compiles the scripts ahead of time: 2.4 to 3.5 times as fast, and a smaller download"
    )
}

impl Ahead {
    /// The tools where they are on this machine, with nothing fetched: `None` when no place
    /// has them.
    fn found(root: &Path, cache: &Path) -> Result<Option<Self>, String> {
        let named = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|folder| folder.is_dir());
        if let Some(packs) = named("FROST_CSHARP_AOT_PACKS") {
            let beside = |name: &str, what: &str| {
                named(name).ok_or_else(|| {
                    format!("compiling C# ahead of time for the web with FROST_CSHARP_AOT_PACKS needs {name} too: {what}")
                })
            };
            let node = beside("FROST_CSHARP_AOT_NODE", "a folder whose `bin` has `node`")?;
            let python = beside("FROST_CSHARP_AOT_PYTHON", "a folder with `python3`, 3.10 or later")?;
            return Ok(Some(Self::Named { packs, node, python }));
        }
        if installed(root) {
            return Ok(Some(Self::Installed));
        }
        Ok(match kept(root, cache)? {
            (packs, _, true) => Some(Self::Kept { packs }),
            _ => None,
        })
    }

    /// How an export makes the scripts for the page: the tools when they are used, whether
    /// the scripts are compiled ahead of time with them, and a sentence for the person when
    /// there is something to say (the tools were fetched; or there are none, and how to get
    /// them). `wanted` is what the person said (`FROST_CSHARP_AOT`, or else the project's
    /// `[csharp] web`): `Some(true)` asks for ahead of time and is an error without the
    /// tools, `Some(false)` keeps the interpreter, and `None` compiles ahead of time when
    /// the tools are here or `fetch` lets frost fetch them, and interprets otherwise: a
    /// first export works on a machine that has never fetched anything. `cache` is frost's
    /// folder for a web export's C# (held alone by the caller).
    pub(super) fn chosen(
        dotnet: &Path,
        root: &Path,
        major: u32,
        cache: &Path,
        fetch: bool,
        wanted: Option<bool>,
    ) -> Result<(Option<Self>, bool, Option<String>), String> {
        let found = match (Self::found(root, cache), wanted) {
            (Ok(found), _) => found,
            (Err(why), Some(true)) => return Err(why),
            // Not asked for, the tools not being nameable is no error: the page interprets.
            (Err(why), Some(false)) => return Ok((None, false, Some(why))),
            (Err(why), None) => return Ok((None, false, Some(without(&why)))),
        };
        match (found, wanted) {
            // The interpreter, linked for this game when the tools are here.
            (found, Some(false)) => Ok((found, false, None)),
            (Some(found), _) => Ok((Some(found), true, None)),
            (None, _) if fetch => {
                let (folder, packs, _) = kept(root, cache)?;
                fetch_into(dotnet, root, major, &folder, &packs)?;
                let names: Vec<String> = packs.iter().map(|(name, version)| format!("{name} {version}")).collect();
                let said = format!(
                    "fetched .NET's tools for WebAssembly from nuget.org, once, and kept them in {}: {}",
                    slashed(&folder),
                    names.join(", ")
                );
                Ok((Some(Self::Kept { packs: folder }), true, Some(said)))
            }
            (None, Some(true)) => Err(format!(
                "compiling C# ahead of time for the web (FROST_CSHARP_AOT=1) needs .NET's tools for WebAssembly, which neither the .NET SDK in `{}` nor frost's cache has: `frost export web GAME.toml --out DIR --fetch` fetches them once from nuget.org into frost's cache ({SIZE}), and `dotnet workload install {WORKLOAD}` installs them into the SDK. Or export without FROST_CSHARP_AOT, and the same page runs the scripts interpreted. Nothing was fetched.",
                slashed(root)
            )),
            (None, _) => Ok((
                None,
                false,
                Some(without(&format!(
                    ".NET's tools that compile them ahead of time are neither in the .NET SDK in `{}` nor in frost's cache",
                    slashed(root)
                ))),
            )),
        }
    }

    /// The properties of a runtime linked for the one game, in place of the published
    /// runtime's two: the scripts compiled ahead of time with `ahead`, interpreted without.
    /// Linked, the runtime has only what the game's C# calls of it, no time zones (a script
    /// is refused the machine's, `CW105`) and, unless `simd` asks, none of the framework's
    /// code for WebAssembly's SIMD, which no game of the engine's ran faster with. And it
    /// is linked without the debugger's symbols (`WasmNativeDebugSymbols`), which .NET
    /// asks for by default and strips from the file afterwards: asked for, they left the
    /// linked code 0.17 MB larger and the runtime's JavaScript not minified, 52 kB of a
    /// small game's download with gzip that held nothing. The runtime's own C (`driver.c`
    /// and its kin, compiled with it) is named from the tools' folder (`dotnet/…`):
    /// its asserts keep their file's path, and the folder is in the cache of whoever
    /// exported the game, under their home folder.
    pub(super) fn properties(&self, cache: &Path, ahead: bool, simd: bool) -> String {
        let mut properties = format!(
            "    <WasmBuildNative>true</WasmBuildNative>\n    <RunAOTCompilation>{ahead}</RunAOTCompilation>\n    <InvariantTimezone>true</InvariantTimezone>\n    <WasmEnableSIMD>{simd}</WasmEnableSIMD>\n    <WasmNativeDebugSymbols>false</WasmNativeDebugSymbols>\n    <EmccExtraCFlags>-ffile-prefix-map={}=dotnet</EmccExtraCFlags>\n",
            // The folder laid out as a workload's, or the SDK's own (`NetCoreRoot` is set
            // before the project's properties are read; the runtime pack's folder is not).
            self.folder().map_or_else(|| "$(NetCoreRoot)".to_owned(), slashed)
        );
        if let Self::Named { node, python, .. } = self {
            properties.push_str(&format!(
                "    <EmscriptenNodeToolsPath>{}/</EmscriptenNodeToolsPath>\n    <EmscriptenPythonToolsPath>{}/</EmscriptenPythonToolsPath>\n    <WasmCachePath>{}/</WasmCachePath>\n",
                slashed(node),
                slashed(python),
                slashed(cache)
            ));
        }
        properties
    }

    /// .NET's Emscripten is another than the player's: none of the player's is left for it
    /// to find, and its own Python comes first.
    pub(super) fn environment(&self, command: &mut Command) {
        for name in ["EMSDK", "EMSDK_NODE", "EMSDK_PYTHON", "EM_CONFIG", "EM_CACHE", "EMCC_CFLAGS"] {
            command.env_remove(name);
        }
        let others = std::env::var_os("PATH").unwrap_or_default();
        let others = std::env::split_paths(&others).filter(|folder| !folder.join("emcc").is_file());
        let own = match self {
            Self::Named { python, .. } => Some(python.clone()),
            Self::Installed | Self::Kept { .. } => None,
        };
        if let Ok(path) = std::env::join_paths(own.into_iter().chain(others)) {
            command.env("PATH", path);
        }
        match self {
            Self::Named { packs, python, .. } => {
                command
                    .env("EMSDK_PYTHON", python.join("python3"))
                    .env("DOTNETSDK_WORKLOAD_PACK_ROOTS", packs);
            }
            Self::Kept { packs } => {
                command.env("DOTNETSDK_WORKLOAD_PACK_ROOTS", packs);
            }
            Self::Installed => {}
        }
    }

    /// The folder laid out as a workload's that the tools are in, when it is not the SDK's.
    pub(super) fn folder(&self) -> Option<&Path> {
        match self {
            Self::Named { packs, .. } | Self::Kept { packs } => Some(packs),
            Self::Installed => None,
        }
    }
}

/// Where .NET's tools for WebAssembly are for the SDK at `root`, in a few words, or `None`
/// when they are nowhere: for `frost doctor`. `cache` is what `FROST_CACHE` names and
/// `named` what `FROST_CSHARP_AOT_PACKS` does, when they name folders.
pub fn web_tools(root: &Path, cache: Option<&Path>, named: Option<&Path>) -> Option<String> {
    if named.is_some_and(Path::is_dir) {
        return Some("the folder FROST_CSHARP_AOT_PACKS names".to_owned());
    }
    if installed(root) {
        return Some(format!("the SDK's `{WORKLOAD}` workload"));
    }
    let cache = cache.map_or_else(std::env::temp_dir, Path::to_owned).join("frost-csharp").join("web");
    match kept(root, &cache) {
        Ok((folder, _, true)) => Some(format!("frost's cache, `{}`", slashed(&folder))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::packs_in;

    const MONO: &str = r#"{
  "version": "11.0.100",
  // What a manifest may have.
  "workloads": {
    "wasm-tools": {
      "description": ".NET WebAssembly build tools for net11.0",
      "packs": ["Sdk.net11", "Runtime.net11.browser-wasm", "Cross.net11.browser-wasm", "Templates.net11"],
      "extends": [ "mono-tooling", "microsoft-net-sdk-emscripten" ],
      "platforms": [ "win-x64", "osx-arm64" ]
    },
    "mono-tooling": { "abstract": true, "packs": [ "Task.net11" ] },
    "wasi-experimental": { "packs": [ "Wasi.net11" ] }
  },
  "packs": {
    "Sdk.net11": { "kind": "Sdk", "version": "11.0.0", "alias-to": { "any": "Microsoft.NET.Runtime.WebAssembly.Sdk" } },
    "Runtime.net11.browser-wasm": { "kind": "framework", "version": "11.0.0", "alias-to": { "any": "Microsoft.NETCore.App.Runtime.browser-wasm" } },
    "Cross.net11.browser-wasm": { "kind": "Sdk", "version": "11.0.1", "alias-to": { "win-x64": "Cross.win-x64", "osx-arm64": "Cross.osx-arm64" } },
    "Task.net11": { "kind": "Sdk", "version": "11.0.0" },
    "Wasi.net11": { "kind": "Sdk", "version": "11.0.0" }
  }
}"#;
    const EMSCRIPTEN: &str = r#"{
  "version": "11.0.100",
  "workloads": { "microsoft-net-sdk-emscripten": { "abstract": true, "packs": [ "Python.net11", "Emsdk.net11" ] } },
  "packs": {
    "Python.net11": { "kind": "Sdk", "version": "11.0.0", "alias-to": { "win-x64": "Python.win-x64", "osx-arm64": "Python.osx-arm64" } },
    "Emsdk.net11": { "kind": "Sdk", "version": "11.0.0", "alias-to": { "linux-x64": "Emsdk.linux-x64", "osx-arm64": "Emsdk.osx-arm64" } }
  }
}"#;

    #[test]
    fn a_workloads_packs_are_named_for_the_machine_from_the_sdks_manifests() {
        let manifests = [MONO.to_owned(), EMSCRIPTEN.to_owned()];
        let named = |rid: &str| -> Vec<String> {
            packs_in(&manifests, rid).into_iter().map(|(name, version)| format!("{name} {version}")).collect()
        };
        // What the workload and what it extends name, under the machine's own names; not the
        // other runtime, a pack with no entry, or another workload's.
        assert_eq!(
            named("osx-arm64"),
            [
                "Cross.osx-arm64 11.0.1",
                "Emsdk.osx-arm64 11.0.0",
                "Microsoft.NET.Runtime.WebAssembly.Sdk 11.0.0",
                "Python.osx-arm64 11.0.0",
                "Task.net11 11.0.0"
            ]
        );
        // Microsoft has no Python for Linux and no Emscripten here for Windows: left out.
        assert_eq!(
            named("linux-x64"),
            ["Emsdk.linux-x64 11.0.0", "Microsoft.NET.Runtime.WebAssembly.Sdk 11.0.0", "Task.net11 11.0.0"]
        );
        assert!(packs_in(&["not a manifest".to_owned()], "osx-arm64").is_empty());
    }
}
