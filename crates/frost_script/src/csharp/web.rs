//! A game's C# scripts for a web player, for `frost export web`. The scripts
//! are compiled as `ship.rs` compiles them for a desktop, each a project of its own with
//! the engine's generator, and published with .NET's own WebAssembly SDK: the runtime, the
//! part of the framework the scripts reach, and the scripts, as files the page loads
//! beside the player (`dotnet/_framework/`). `dotnet/Web.cs` is the engine's side there.
//!
//! The scripts are compiled with `FROST_WEB` defined, which makes the routines a script is
//! handed managed functions (`Generator.cs`): the runtime interprets, and has no way to
//! call a function of the player's by its address.
//!
//! What a desktop's SDK does not carry is three packages of Microsoft's (the WebAssembly
//! SDK's pack, the runtime for `browser-wasm`, the linker's tasks; a source-built SDK has
//! the last). They are read from folders, each a NuGet source: the one
//! `FROST_CSHARP_WEB_PACKAGES` names, or else the one that came with `frost` (a download's
//! `csharp-web/`), then the SDK's own `library-packs` and the folder NuGet keeps a person's
//! packages in; what an earlier export fetched is in frost's cache. Nothing is fetched unless the person says so (`frost export web --fetch`,
//! which adds nuget.org): without, a package no folder has is named (`E0311`).
//!
//! The scripts are compiled ahead of time when .NET's tools for WebAssembly are on the
//! machine (`ahead.rs`), and interpreted when they are not, or when `FROST_CSHARP_AOT=0` or
//! the project's `[csharp] web = "interpreted"` says so.
//!
//! Which way a game in C# goes to the web is [`CsharpHost::web_beside`]: this one, unless
//! Fusion compiles every script of it whole or `FROST_CSHARP_WEB=0` says Fusion only.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::ahead::Ahead;
use super::kept;
use super::sdk::{alone, start, work};
use super::ship::{
    compile_order, own, read_packages, script_project, scripts, version_in, warnings, Shipped, COMMON,
};
use super::{slashed, stamp, CsharpHost, RUNTIME};
use crate::ScriptError;

/// The engine's side of a game's scripts beside a web player.
const WEB: &str = include_str!("../../dotnet/Web.cs");

/// Where the published files go, from the exported folder.
pub const WEB_FOLDER: &str = "dotnet/_framework";

/// The package the runtime is, whose licence and notices go beside what was published
/// from it (`dotnet/LICENSE.TXT`, `dotnet/THIRD-PARTY-NOTICES.TXT`).
const RUNTIME_PACKAGE: &str = "microsoft.netcore.app.runtime.mono.browser-wasm";
const NOTICES: [&str; 2] = ["LICENSE.TXT", "THIRD-PARTY-NOTICES.TXT"];

/// What a browser gives no game: a part of .NET, the types of it that reach for what a
/// page has not, and what to do in their place. A script that names the part and one of
/// the types is warned of; the rest of the part is plain arithmetic on what the script
/// already holds (`System.IO.Path` joining names, a `MemoryStream`, `Interlocked`) and
/// works in a page as anywhere.
const ABSENT: [(&str, &[&str], &str); 2] = [
    (
        "System.IO",
        &["File", "Directory", "FileStream", "FileInfo", "DirectoryInfo", "DriveInfo", "FileSystemWatcher"],
        "a page has no files: keep what must last with `Save`",
    ),
    (
        "System.Net",
        &[
            "Socket",
            "TcpClient",
            "TcpListener",
            "UdpClient",
            "HttpClient",
            "ClientWebSocket",
            "Dns",
            "WebClient",
        ],
        "a page opens no socket: the game's network is `Net`",
    ),
];

/// What `FROST_CSHARP_WEB` says, when it says `0` or `1`.
fn said() -> Option<bool> {
    let said = std::env::var_os("FROST_CSHARP_WEB")?;
    Some(said == "1").filter(|on| *on || said == "0")
}

/// What an export for the web reads the three packages from, beyond the SDK's own folders
/// and frost's cache.
#[derive(Clone, Debug, Default)]
pub struct Web {
    /// The folder of them that came with this `frost`, when one did.
    pub packages: Option<PathBuf>,
    /// Whether what no folder has may be fetched from nuget.org.
    pub fetch: bool,
    /// How the project says its scripts are made for the page (`[csharp] web`): `Some(true)`
    /// compiled ahead of time, `Some(false)` interpreted, `None` when it says nothing, which
    /// is ahead of time when .NET's tools for it are here. `FROST_CSHARP_AOT` says over it.
    pub ahead: Option<bool>,
    /// Whether the runtime keeps the framework's code for WebAssembly's SIMD (`[csharp] web
    /// = "simd"`): 0.3 MB more to download with gzip, for a game whose own C# is written
    /// with `System.Runtime.Intrinsics` or leans on `System.Numerics`.
    pub simd: bool,
    /// Whether the page is `frost dev --web`'s, which loads each saved script as it plays:
    /// nothing of .NET is trimmed away (saved code may reach what the game's did not) and
    /// `Web.cs` has what loads one (`FROST_DEV`). A page that is never shipped; an export's
    /// is as it was.
    pub dev: bool,
}

/// The packages a restore said no source has, each with its version (`fallback` where the
/// restore names none), each once: `NU1101` and `NU1102` name one as `Unable to find package
/// NAME`, with `with version (= 1.2.3)` when another version was found, and `NU1100` as
/// `Unable to resolve 'NAME (= 1.2.3)'`.
fn lacking(said: &str, fallback: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in said.lines().filter(|line| line.contains("error NU11")) {
        let named = line.split_once("Unable to find package ").map(|(_, rest)| {
            let name = rest.split(' ').next().unwrap_or_default().trim_end_matches('.');
            let version = rest.split_once("with version (").and_then(|(_, rest)| rest.split(')').next());
            (name, version.map(|version| version.trim_start_matches(['>', '=', ' '])))
        });
        let resolved = line.split_once("Unable to resolve '").map(|(_, rest)| {
            let whole = rest.split('\'').next().unwrap_or_default();
            let (name, version) = whole.split_once(" (").unwrap_or((whole, ""));
            (name, Some(version.trim_end_matches(')').trim_start_matches(['>', '=', ' '])))
        });
        if let Some((name, version)) = named.or(resolved).filter(|(name, _)| !name.is_empty()) {
            let version = version.filter(|version| !version.is_empty()).unwrap_or(fallback);
            let package = format!("{name} {version}");
            if !found.contains(&package) {
                found.push(package);
            }
        }
    }
    found
}

fn word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_'
}

/// A line without its `//` comment.
fn code(line: &str) -> &str {
    line.split("//").next().unwrap_or_default()
}

/// Where in `code` the whole name `name` is: not a part of a longer word, and, when it
/// is a member of something (`a.b.Name`), only of .NET's own `System`. A game's own
/// `Thing.File` or `MySystem.Net` is not .NET's.
fn named(code: &str, name: &str) -> bool {
    code.match_indices(name).any(|(at, _)| {
        let (before, after) = (&code[..at], &code[at + name.len()..]);
        if after.starts_with(word) || before.ends_with(word) {
            return false;
        }
        let chain = before.trim_end_matches(|letter| word(letter) || letter == '.' || letter == ':');
        let chain = before[chain.len()..].trim_start_matches("global::");
        chain.is_empty() || chain.starts_with("System.")
    })
}

/// The first line of `source`, from 1, that uses one of `types` of the part of .NET
/// `space`, with the type: none when the source does not name the part at all.
fn uses(source: &str, space: &str, types: &[&str]) -> Option<(usize, &'static str)> {
    source.lines().map(code).find(|line| named(line, space))?;
    source.lines().map(code).enumerate().find_map(|(at, line)| {
        let found = types.iter().find(|name| named(line, name))?;
        ABSENT
            .iter()
            .flat_map(|(_, types, _)| types.iter())
            .find(|known| *known == found)
            .map(|name| (at + 1, *name))
    })
}

/// The project `dotnet publish` makes the page's files from: `Web.cs` and `Scripts.cs`,
/// with the game's `count` scripts as references, each under its alias. Trimmed to what
/// is reached. `native` says which runtime: Microsoft's own file as published, or one linked
/// for this game with .NET's tools (`ahead.rs`). Nothing in a page makes code as it runs,
/// as nothing does in a desktop's or a phone's export (`DynamicCodeSupport`). Every field of
/// every type of the scripts is kept by the trimming ([`kept_fields`]).
fn project(major: u32, count: usize, native: &str, dev: bool) -> String {
    let trimmed = match dev {
        false => "    <PublishTrimmed>true</PublishTrimmed>\n    <TrimMode>full</TrimMode>\n",
        true => "    <PublishTrimmed>false</PublishTrimmed>\n    <DefineConstants>$(DefineConstants);FROST_DEV</DefineConstants>\n",
    };
    let references: String = (0..count)
        .map(|number| {
            format!("    <ProjectReference Include=\"s{number}/Script{number}.csproj\" Aliases=\"script{number}\" />\n")
        })
        .collect();
    format!(
        r#"<Project Sdk="Microsoft.NET.Sdk.WebAssembly">
  <!-- Written by frost export: a game's C# scripts for a web player. -->
  <PropertyGroup>
    <OutputType>Exe</OutputType>
    <TargetFramework>net{major}.0</TargetFramework>
    <RuntimeIdentifier>browser-wasm</RuntimeIdentifier>
    <EnableDefaultItems>false</EnableDefaultItems>
    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>
    <Nullable>enable</Nullable>
{trimmed}    <DebuggerSupport>false</DebuggerSupport>
    <UseSystemResourceKeys>true</UseSystemResourceKeys>
    <EventSourceSupport>false</EventSourceSupport>
    <MetricsSupport>false</MetricsSupport>
    <DynamicCodeSupport>false</DynamicCodeSupport>
    <DebugType>none</DebugType>
{native}    <UseSharedCompilation>false</UseSharedCompilation>
    <CompressionEnabled>false</CompressionEnabled>
{COMMON}  </PropertyGroup>
  <ItemGroup>
    <Compile Include="Web.cs;Scripts.cs" />
    <TrimmerRootDescriptor Include="Kept.xml" />
{references}  </ItemGroup>
</Project>
"#
    )
}

/// What the trimming keeps of the game's `count` scripts beyond what is called: every field
/// of every type, no method. The world keeps a static field's value of a type the generated
/// code cannot name by walking its fields, and a struct trimmed of them was another world from
/// step 0 (`fixtures/csharp/tables`). A desktop's export roots each script whole
/// (`ship.rs`); in a page that kept 0.16 MB more of .NET with gzip, and this 4 KB.
fn kept_fields(count: usize) -> String {
    let assemblies: String = (0..count)
        .map(|number| {
            format!("  <assembly fullname=\"Script{number}\">\n    <type fullname=\"*\" preserve=\"fields\" />\n  </assembly>\n")
        })
        .collect();
    format!("<linker>\n{assemblies}</linker>\n")
}

impl CsharpHost {
    /// Whether the game's C# goes to the web with a .NET runtime beside the player, which
    /// runs any C#, and not as a Fusion module, which has no .NET and compiles a part of
    /// C#. It does, but for a game Fusion compiles whole ([`CsharpHost::fusion_whole`])
    /// that the export takes to Fusion (`fusion`: asked, or the default's rule).
    /// `FROST_CSHARP_WEB` decides for every game: `0` is Fusion only, `1` the runtime.
    pub fn web_beside(&self, fusion: bool) -> bool {
        !self.loaded().is_empty() && said().unwrap_or_else(|| !(fusion && self.fusion_whole()))
    }

    /// What the game's C# names that a browser does not give it (`W0316`), one line for
    /// each script or library and part of .NET, for `frost check`: nothing unless the game
    /// is said to be for the web (`FROST_CSHARP_WEB=1`), since a game for a desktop may
    /// read a file. An export for the web says them always.
    pub fn web_warnings(&self) -> Vec<String> {
        if said() == Some(true) {
            self.absent()
        } else {
            Vec::new()
        }
    }

    pub(super) fn absent(&self) -> Vec<String> {
        let scripts = self.loaded().into_iter().map(|(name, version)| {
            let (_, source, _) = &self.versions[version as usize];
            (name, &**source)
        });
        let mut warnings = Vec::new();
        for (name, source) in
            scripts.chain(self.libraries.iter().map(|(name, text)| (name.as_str(), text.as_str())))
        {
            for (space, types, why) in ABSENT {
                if let Some((line, used)) = uses(source, space, types) {
                    warnings.push(format!(
                        "W0316 {name}: line {line} uses `{used}` of `{space}`, which is not there for a game in a browser: {why}."
                    ));
                }
            }
        }
        warnings
    }

    /// Publishes every C# script of the game for a web player into `into` (the exported
    /// folder), under [`WEB_FOLDER`]: each file written, with its size. `web` is where the
    /// packages may come from. The scripts named in `fused` are left out: Fusion compiled
    /// them, and the page runs them as its module beside this runtime.
    pub fn ship_web(&self, into: &Path, web: &Web, fused: &[String]) -> Result<Shipped, ScriptError> {
        let failed =
            |script: &str, message: String| ScriptError::Dotnet { script: script.to_owned(), message };
        let mut shipped = Shipped::default();
        // By name and text alone: a host that holds its scripts as text compiles them too.
        let beside: Vec<super::recall::Loaded> =
            self.loaded_by_name().into_iter().filter(|script| !fused.contains(&script.name)).collect();
        let Some(first) = beside.first() else { return Ok(shipped) };
        let started =
            RUNTIME.get_or_init(start).as_ref().map_err(|message| failed(&first.name, message.clone()))?;
        let root = started.dotnet.parent().unwrap_or(Path::new("")).to_owned();
        // The folders the packages are read from: the one named, or else the one that came
        // with `frost`; then the SDK's own, and what NuGet keeps for this person (another
        // project of theirs may have fetched them).
        let named = std::env::var_os("FROST_CSHARP_WEB_PACKAGES").map(PathBuf::from);
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let kept = std::env::var_os("NUGET_PACKAGES")
            .map(PathBuf::from)
            .or_else(|| home.map(|home| PathBuf::from(home).join(".nuget").join("packages")));
        let folders: Vec<PathBuf> = (named.or_else(|| web.packages.clone()).into_iter())
            .chain(std::iter::once(root.join("library-packs")))
            .chain(kept)
            .filter(|folder| folder.is_dir())
            .collect();
        let cache = work().join("web");
        let packages = cache.join("packages");
        let folder = cache.join("scripts");
        // One export at a time writes the projects (another `frost`, a test beside this one):
        // held until the published files are copied out.
        let _alone = fs::create_dir_all(&cache)
            .map_err(|error| error.to_string())
            .and_then(|()| alone(&cache, "an export's scripts"))
            .map_err(|message| failed(&first.name, message))?;
        let wanted = super::ahead::said().or(web.ahead);
        let (tools, ahead, said) =
            Ahead::chosen(&started.dotnet, &root, started.major, &cache, web.fetch, wanted)
                .map_err(|message| failed(&first.name, message))?;
        shipped.said.extend(said);
        shipped.ahead = ahead;
        shipped.linked = tools.is_some();
        let native = match &tools {
            Some(tools) => tools.properties(&cache.join("emscripten"), ahead, web.simd),
            None => "    <WasmBuildNative>false</WasmBuildNative>\n    <RunAOTCompilation>false</RunAOTCompilation>\n".to_owned(),
        };
        let ahead = tools;
        let _ = fs::remove_dir_all(&folder);
        let wrote = |error: std::io::Error| {
            failed(&first.name, format!("`{}` could not be written: {error}", slashed(&folder)))
        };
        let written = |at: PathBuf, text: &str| {
            fs::create_dir_all(at.parent().unwrap_or(&folder)).and_then(|()| fs::write(at, text))
        };
        // And no debug information, as the page's own project (`project`): a page ships no
        // symbols, and a script's assembly would carry the path of its symbols' file, in
        // the cache of whoever exported it (their home folder).
        let defined = "    <DefineConstants>$(DefineConstants);FROST_WEB</DefineConstants>\n    <DebugType>none</DebugType>\n";
        let mut named = Vec::new();
        for (number, script) in beside.iter().enumerate() {
            let (_, source, _) = &self.versions[script.version as usize];
            let project = folder.join(format!("s{number}"));
            let game = project.join("game");
            let within = |name: &str| {
                game.join(name.replace(':', "_").trim_start_matches(['/', '\\']).replace("..", "_"))
            };
            let under =
                |library: &str| within(library).strip_prefix(&project).map(slashed).unwrap_or_default();
            let sources = compile_order(&script.name, self.libraries.iter().map(|(library, _)| library))
                .into_iter()
                .map(|file| under(file))
                .collect::<Vec<_>>();
            written(within(&script.name), source)
                .and_then(|()| fs::write(project.join("schema.txt"), &self.schema))
                .and_then(|()| fs::write(project.join(".editorconfig"), own()))
                .and_then(|()| {
                    fs::write(
                        project.join(format!("Script{number}.csproj")),
                        script_project(started.major, &started.generator, defined, &sources),
                    )
                })
                .map_err(wrote)?;
            for (library, text) in &self.libraries {
                written(within(library), text).map_err(wrote)?;
            }
            // Which of them are libraries, from the project's own folder: a `Step` of one is not
            // the script's (`Generator.cs`).
            let brought: Vec<String> = self.libraries.iter().map(|(library, _)| under(library)).collect();
            fs::write(project.join("libraries.txt"), brought.join("\n")).map_err(wrote)?;
            named.push((script.name.clone(), stamp(&script.name, source, &self.libraries, &self.schema)));
        }
        let mut listed: String = (folders.iter().enumerate())
            .map(|(number, folder)| {
                format!("    <add key=\"folder{number}\" value=\"{}\" />\n", slashed(folder))
            })
            .collect();
        if web.fetch {
            listed.push_str("    <add key=\"nuget.org\" value=\"https://api.nuget.org/v3/index.json\" />\n");
        }
        let sources = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <packageSources>\n    <clear />\n{listed}  </packageSources>\n</configuration>\n"
        );
        fs::write(folder.join("Web.cs"), WEB)
            .and_then(|()| fs::write(folder.join("Scripts.cs"), scripts(&named)))
            .and_then(|()| fs::write(folder.join(".editorconfig"), "root = true\n"))
            .and_then(|()| {
                fs::write(
                    folder.join("Scripts.csproj"),
                    project(started.major, named.len(), &native, web.dev),
                )
            })
            .and_then(|()| fs::write(folder.join("Kept.xml"), kept_fields(named.len())))
            .and_then(|()| fs::write(folder.join("NuGet.config"), sources))
            .map_err(wrote)?;
        let said = folder.join("publish.txt");
        let log = fs::File::create(&said).map_err(wrote)?;
        let mut commands = Vec::new();
        for args in [
            &["restore", "Scripts.csproj", "--nologo", "--disable-build-servers"][..],
            &[
                "publish",
                "Scripts.csproj",
                "--no-restore",
                "-c",
                "Release",
                "-o",
                "out",
                "--nologo",
                "--disable-build-servers",
            ],
        ] {
            let mut command = Command::new(&started.dotnet);
            if let Some(ahead) = &ahead {
                ahead.environment(&mut command);
            }
            command
                .current_dir(&folder)
                .args(args)
                .env("DOTNET_ROOT", &root)
                .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
                .env("DOTNET_NOLOGO", "1")
                .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1")
                .env("NUGET_PACKAGES", &packages)
                .stdin(Stdio::null())
                .stdout(log.try_clone().map_err(wrote)?)
                .stderr(log.try_clone().map_err(wrote)?);
            commands.push(command);
        }
        let built = folder.join("out/wwwroot/_framework");
        // Not published again from the same projects (`kept.rs`).
        kept::run(
            &cache,
            &folder,
            commands,
            &built.join("dotnet.js"),
            &["publish.txt", "out/wwwroot/_framework", "obj/project.assets.json"],
        )
        .map_err(|message| failed(&first.name, message))?;
        let output = fs::read_to_string(&said).unwrap_or_default();
        if !built.join("dotnet.js").is_file() {
            // What no folder has, and nobody said to fetch.
            let version = version_in(&root.join("packs").join("Microsoft.NETCore.App.Ref"), started.major)
                .unwrap_or_else(|| format!("{}.0.0", started.major));
            let packages = lacking(&output, &version);
            if !packages.is_empty() && !web.fetch {
                return Err(ScriptError::FetchWeb { script: first.name.clone(), packages });
            }
            let errors: Vec<&str> = output.lines().filter(|line| line.contains("error")).take(6).collect();
            return Err(failed(
                &first.name,
                format!(
                    "the scripts were not published for the web ({}):\n{}",
                    slashed(&said),
                    errors.join("\n")
                ),
            ));
        }
        shipped.warnings = warnings(&output);
        // What the restore read of the three, and whether any of it came over the network.
        let assets = fs::read_to_string(folder.join("obj/project.assets.json")).unwrap_or_default();
        read_packages(&mut shipped, &packages, &assets);
        shipped.warnings.extend(self.absent());
        let to = into.join(WEB_FOLDER);
        let _ = fs::remove_dir_all(&to);
        fs::create_dir_all(&to).map_err(wrote)?;
        let mut files: Vec<PathBuf> =
            fs::read_dir(&built).map_err(wrote)?.flatten().map(|entry| entry.path()).collect();
        files.sort();
        for file in files {
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // The SDK may write each file compressed beside itself: a host compresses its own.
            if !file.is_file() || name.ends_with(".br") || name.ends_with(".gz") {
                continue;
            }
            let bytes = fs::copy(&file, to.join(&name)).map_err(wrote)?;
            shipped.files.push((format!("{WEB_FOLDER}/{name}"), bytes));
        }
        // The runtime is Microsoft's, under the MIT licence: its text and the notices of
        // what it is made with go with every copy.
        // It is the package the restore read; compiled ahead of time, a pack of the folder
        // named for that, or of the SDK's own with the workload installed.
        const PACK: &str = "Microsoft.NETCore.App.Runtime.Mono.browser-wasm";
        let named = ahead.as_ref().and_then(Ahead::folder).map(|packs| packs.join("packs").join(PACK));
        let pack = (std::iter::once(packages.join(RUNTIME_PACKAGE)).chain(named))
            .find(|pack| pack.is_dir())
            .unwrap_or_else(|| root.join("packs").join(PACK));
        let version = fs::read_dir(&pack).ok().and_then(|mut versions| versions.find_map(Result::ok));
        for notice in NOTICES {
            let from = version.as_ref().map(|version| version.path().join(notice));
            let copied = from.as_ref().map(|from| fs::copy(from, into.join("dotnet").join(notice)));
            if !matches!(copied, Some(Ok(_))) {
                return Err(failed(
                    &first.name,
                    format!(
                        "`{notice}` of the .NET runtime was not found in `{}`: the runtime is not exported without its licence",
                        slashed(&pack)
                    ),
                ));
            }
        }
        Ok(shipped)
    }
}

#[cfg(test)]
mod tests {
    use super::{lacking, uses, ABSENT};

    #[test]
    fn the_packages_a_restore_did_not_find_are_named_each_once_with_a_version() {
        let said = "\
/w/Scripts.csproj : error NU1101: Unable to find package Microsoft.NET.Sdk.WebAssembly.Pack. No packages exist with this id in source(s): folder0 [/w/Scripts.csproj]
/w/Scripts.csproj : error NU1102: Unable to find package Microsoft.NETCore.App.Runtime.Mono.browser-wasm with version (= 11.0.1)
/w/Scripts.csproj : error NU1100: Unable to resolve 'Microsoft.NET.ILLink.Tasks (>= 11.0.2)' for 'net11.0'.
/w/Scripts.csproj : error NU1101: Unable to find package Microsoft.NET.Sdk.WebAssembly.Pack. No packages exist with this id in source(s): folder0
/w/main.cs(3,1): error CS1002: ; expected";
        assert_eq!(
            lacking(said, "11.0.0"),
            [
                "Microsoft.NET.Sdk.WebAssembly.Pack 11.0.0",
                "Microsoft.NETCore.App.Runtime.Mono.browser-wasm 11.0.1",
                "Microsoft.NET.ILLink.Tasks 11.0.2"
            ]
        );
        assert!(lacking("main.cs(3,1): error CS1002: ; expected", "11.0.0").is_empty());
    }

    fn found(source: &str, part: usize) -> Option<(usize, &'static str)> {
        let (space, types, _) = ABSENT[part];
        uses(source, space, types)
    }

    #[test]
    fn a_type_that_reaches_out_of_the_page_is_found_where_its_part_of_dotnet_is_named() {
        assert_eq!(found("using System.IO;\nvar text = File.ReadAllText(path);", 0), Some((2, "File")));
        assert_eq!(found("var text = System.IO.File.ReadAllText(path);", 0), Some((1, "File")));
        assert_eq!(found("var client = new System.Net.Http.HttpClient();", 1), Some((1, "HttpClient")));
    }

    #[test]
    fn what_works_in_a_page_and_a_games_own_names_are_left_alone() {
        // Joining names and a stream in memory touch no file.
        assert_eq!(
            found("using System.IO;\nvar name = Path.Combine(a, b);\nvar m = new MemoryStream();", 0),
            None
        );
        // A type of the game's, with no part of .NET named.
        assert_eq!(found("Net.Host(7);\nvar file = new File();\nSocket socket;", 1), None);
        assert_eq!(found("Net.Host(7);\nvar file = new File();\nSocket socket;", 0), None);
        // A member of the game's own, and a longer word, beside a part that is named.
        assert_eq!(found("using System.IO;\nvar t = thing.File;\nint Files = 2; MyFile x;", 0), None);
        assert_eq!(found("using MySystem.Net;\nvar socket = new Socket();", 1), None);
        // A comment names nothing.
        assert_eq!(found("using System.IO;\n// File.Delete would not work here", 0), None);
        assert_eq!(found("using System.Net;\n// new Socket() would not work here", 1), None);
    }
}
