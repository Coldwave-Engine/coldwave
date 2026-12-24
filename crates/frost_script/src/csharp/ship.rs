//! A game's C# scripts compiled ahead of time, for `frost export desktop`: all of them into
//! one native library (`csharp::native_name`), with one runtime and no .NET under it, which
//! the exported player opens (`dotnet.rs`, [`Runtime::native`](crate::dotnet::Runtime)).
//!
//! It is .NET's own Native AOT, run by `dotnet publish` on projects of the engine's
//! writing. Each script is a project of its own, as `frost` compiles it: the script, the
//! project's C# libraries and the engine's generator as the compiler's analyzer, so it
//! gets the same bindings, the same refusals and statics of its own, and two scripts may
//! name a class alike. One more project, the library, has them all as references, each
//! under an alias, and `dotnet/Aot.cs`, the engine's side, with `Scripts.cs`, which names
//! each script's entries with the stamp of what it was compiled from. The projects are
//! named `Scripts` and `Script0`, `Script1`…, and nothing in them names the game or its
//! maker.
//!
//! Every project is held to .NET's analyzers of what trimming and Native AOT cannot keep
//! (`IsAotCompatible`, which turns on the trim and AOT analyzers): a warning of theirs, or
//! of the compiler's, is said with the library ([`Shipped::warnings`]). The packages are
//! restored first, from the sources `NuGet.config` lists alone, and then compiled with
//! `--no-restore`, so nothing after the restore can ask the network.
//!
//! Native AOT needs the ILCompiler package for this machine. A .NET SDK that has it beside
//! itself (in its `library-packs` and `packs` folders, as a source-built SDK has) is all
//! that is read: the package source is that folder alone, and nothing is fetched. One that
//! has it not is refused (`E0311`) with the package named, unless the person said it may
//! be fetched, once, from nuget.org (`frost export desktop --fetch`); what was fetched is
//! said, and kept in the engine's cache.
//!
//! The library links only the system's own libraries. A source-built SDK links the
//! machine's OpenSSL, Brotli and zstd into every program it compiles ahead of time, which
//! another machine may not have; a script reaches none of them (no network, no
//! compression), so they are left out of the link, and any library no code reaches is
//! dropped (`-dead_strip_dylibs`). Code that did reach one would not link: the export
//! fails rather than ship a player that needs them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::kept;
use super::phone::{self, Phone};
use super::sdk::{alone, start, version, work};
use super::{native_name, slashed, stamp, CsharpHost, RUNTIME};
use crate::ScriptError;

/// The engine's side of a game's scripts compiled ahead of time.
const AOT: &str = include_str!("../../dotnet/Aot.cs");

/// What [`CsharpHost::ship`] made and read.
#[derive(Debug, Default)]
pub struct Shipped {
    /// Each library written, as `native_name` names it from the game's folder (for a phone,
    /// each file put into the app, by its path there), with its size.
    pub files: Vec<(String, u64)>,
    /// The packages compiling read, each `(name, version, where it is kept)`.
    pub packages: Vec<(String, String, PathBuf)>,
    /// Whether any of them was fetched from nuget.org.
    pub fetched: bool,
    /// What the compiler and the analyzers of trimming and Native AOT warned of, each once.
    pub warnings: Vec<String>,
    /// What was done on the way that the person is told: each a sentence.
    pub said: Vec<String>,
    /// Whether the scripts were compiled ahead of time for a browser, where the other way
    /// is .NET's interpreter (`web.rs`).
    pub ahead: bool,
    /// Whether the runtime in the page was linked for this game with .NET's tools for
    /// WebAssembly, where the other is the runtime as Microsoft publishes it (`web.rs`).
    pub linked: bool,
}

/// The runtime identifier .NET names this machine by: `osx-arm64`.
pub(super) fn rid() -> String {
    let os = match std::env::consts::OS {
        "macos" => "osx",
        "windows" => "win",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    format!("{os}-{arch}")
}

/// The newest folder of versions in `folder` whose name starts with `major.`.
pub(super) fn version_in(folder: &Path, major: u32) -> Option<String> {
    let found = fs::read_dir(folder).ok()?.filter_map(|entry| {
        let entry = entry.ok()?;
        entry.path().is_dir().then(|| entry.file_name().into_string().ok()).flatten()
    });
    found
        .filter(|name| name.starts_with(&format!("{major}.")))
        .max_by(|a, b| version(a).cmp(&version(b)).then_with(|| a.cmp(b)))
}

/// Whether the .NET SDK at `root` has beside it what Native AOT needs for `rid`: the
/// ILCompiler package in its `library-packs` folder, and the one for this machine's runtime
/// identifier in its `packs` folder, both of the major version `major`.
fn beside(root: &Path, rid: &str, major: u32) -> bool {
    let meta = fs::read_dir(root.join("library-packs")).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        name.starts_with(&format!("microsoft.dotnet.ilcompiler.{major}."))
    });
    meta && version_in(&root.join("packs").join(format!("runtime.{rid}.Microsoft.DotNet.ILCompiler")), major)
        .is_some()
}

/// The order every route compiles a script's files in: the game's libraries in the order
/// the project file lists them, then the script. Classes are numbered and the static fields
/// the world keeps are ordered by the compilation's files (`Classes`, `KeptFields` in
/// `dotnet/`), so this order is the kept form, the same under `frost`'s .NET (`compiled.rs`),
/// in every project an export builds ([`script_project`]) and in Fusion's walk
/// (`Fusion.Export.cs`, which is handed the script first and compiles it last).
pub(super) fn compile_order<T>(script: T, libraries: impl IntoIterator<Item = T>) -> Vec<T> {
    libraries.into_iter().chain([script]).collect()
}

/// The project of one script, `Script{number}`: a library of managed code, as `frost`
/// compiles a script. `more` is further properties: what a web export defines. `sources`
/// are its files from the project's folder in [`compile_order`]; none, every file under it
/// in the order the folder lists them.
pub(super) fn script_project(major: u32, generator: &Path, more: &str, sources: &[String]) -> String {
    let (more, items) = match sources {
        [] => (more.to_owned(), String::new()),
        _ => (
            format!("{more}    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n"),
            sources.iter().map(|source| format!("    <Compile Include=\"{source}\" />\n")).collect(),
        ),
    };
    format!(
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <!-- Written by frost export: one of a game's C# scripts. -->
  <PropertyGroup>
    <OutputType>Library</OutputType>
    <TargetFramework>net{major}.0</TargetFramework>
    <!-- A script may say `string?` with nothing said of nullable code, as `frost` takes it. -->
    <Nullable>annotations</Nullable>
{common}{more}  </PropertyGroup>
  <ItemGroup>
    <Analyzer Include="{generator}" />
    <AdditionalFiles Include="schema.txt" />
    <AdditionalFiles Include="libraries.txt" />
{items}  </ItemGroup>
</Project>
"#,
        common = COMMON,
        generator = slashed(generator)
    )
}

/// What a script compiled for a phone defines: its field reads go through the routines the
/// engine hands the library (`dotnet/lib/FieldSite.cs`), never a symbol of the player's.
const PHONE_DEFINED: &str = "    <DefineConstants>$(DefineConstants);FROST_PHONE</DefineConstants>\n";

/// What every project of the engine's writing sets: no warning hidden, the analyzers of what
/// trimming and Native AOT cannot keep, and, for a script, what `frost` compiles it with.
pub(super) const COMMON: &str = r#"    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>
    <InvariantGlobalization>true</InvariantGlobalization>
    <ImplicitUsings>disable</ImplicitUsings>
    <LangVersion>latest</LangVersion>
    <InterceptorsNamespaces>$(InterceptorsNamespaces);Coldwave.Generated</InterceptorsNamespaces>
    <GenerateDocumentationFile>false</GenerateDocumentationFile>
    <SatelliteResourceLanguages>en</SatelliteResourceLanguages>
    <Deterministic>true</Deterministic>
    <IsAotCompatible>true</IsAotCompatible>
    <EnableTrimAnalyzer>true</EnableTrimAnalyzer>
    <EnableAotAnalyzer>true</EnableAotAnalyzer>
"#;

/// The project `dotnet publish` compiles: the library, of `Aot.cs` and `Scripts.cs`, with
/// the game's `count` scripts as references, each under its alias `script{number}`. Each
/// script's assembly is a root of the trimming, so every field of its types keeps what
/// reflection reads: the world keeps a static field's value of a type the generated code
/// cannot name by walking its fields (`Kept.Dyn`), which found none of a struct trimmed of
/// them, and an exported game's world was another than `frost`'s from step 0.
fn project(rid: &str, major: u32, count: usize, phone: Option<&Phone>) -> String {
    let references: String = (0..count)
        .map(|number| {
            format!("    <ProjectReference Include=\"s{number}/Script{number}.csproj\" Aliases=\"script{number}\" />\n    <TrimmerRootAssembly Include=\"Script{number}\" />\n")
        })
        .collect();
    format!(
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <!-- Written by frost export: a game's C# scripts compiled ahead of time, into one library. -->
  <PropertyGroup>
    <OutputType>Library</OutputType>
    <TargetFramework>net{major}.0</TargetFramework>
    <RuntimeIdentifier>{rid}</RuntimeIdentifier>
    <PublishAot>true</PublishAot>
{native}    <EnableDefaultItems>false</EnableDefaultItems>
    <Nullable>enable</Nullable>
{COMMON}  </PropertyGroup>
  <ItemGroup>
    <Compile Include="Aot.cs;Scripts.cs" />
    <DirectPInvoke Include="coldwave" />
    <LinkerArg Include="-Wl,-undefined,dynamic_lookup" Condition="$(RuntimeIdentifier.StartsWith('osx')) Or $(RuntimeIdentifier.StartsWith('ios'))" />
{references}    <LinkerArg Include="-Wl,-dead_strip_dylibs" Condition="$(RuntimeIdentifier.StartsWith('osx'))" />
{linking}  </ItemGroup>
  <!-- What a source-built SDK links that a script never reaches: see `ship.rs`. -->
  <Target Name="ColdwaveSystemOnly" AfterTargets="SetupOSSpecificProps">
    <ItemGroup>
      <NativeSystemLibrary Remove="ssl;crypto;brotlienc;brotlidec;brotlicommon;zstd" />
      <LinkerArg Remove="-lssl;-lcrypto;-lbrotlienc;-lbrotlidec;-lbrotlicommon;-lzstd" />
    </ItemGroup>
  </Target>
</Project>
"#,
        // The library is `libScripts`: .NET 11 names it so, and .NET 10 only when asked.
        native = phone.map_or_else(
            || "    <NativeLib>Shared</NativeLib>\n    <NativeBinaryPrefix>lib</NativeBinaryPrefix>\n"
                .to_owned(),
            Phone::properties
        ),
        linking = phone.map_or("", Phone::linking),
    )
}

/// `Scripts.cs`: each script by its name, its stamp and its entries, through its alias.
pub(super) fn scripts(named: &[(String, String)]) -> String {
    let quoted = |text: &str| text.replace('\\', "\\\\").replace('"', "\\\"");
    let mut code = String::from(
        "// Written by frost export: the game's scripts, in the order the engine numbers them.\n",
    );
    for number in 0..named.len() {
        code.push_str(&format!("extern alias script{number};\n"));
    }
    code.push_str("\nnamespace Coldwave.Shipped;\n\npublic static unsafe partial class Exports\n{\n    static readonly Script[] Scripts =\n    [\n");
    for (number, (name, stamp)) in named.iter().enumerate() {
        let entry = format!("script{number}::Coldwave.Entry");
        code.push_str(&format!(
            "        new Script(\"{}\", \"{stamp}\", {entry}.Wants, {entry}.Keeps, {entry}.In, {entry}.Scenes, {entry}.Restores,\n            &script{number}::Coldwave.EngineRoutines.Set, &{entry}.Fresh, &{entry}.Step, &{entry}.Scene, &{entry}.Restore, &{entry}.Drain),\n",
            quoted(name)
        ));
    }
    code.push_str("    ];\n}\n");
    code
}

fn sources(local: Option<&Path>, fetch: bool) -> String {
    let mut listed = String::new();
    if let Some(local) = local {
        listed.push_str(&format!("    <add key=\"sdk\" value=\"{}\" />\n", slashed(local)));
    }
    if fetch {
        listed.push_str("    <add key=\"nuget.org\" value=\"https://api.nuget.org/v3/index.json\" />\n");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <packageSources>\n    <clear />\n{listed}  </packageSources>\n</configuration>\n"
    )
}

/// The script and the libraries are the game's own writing, whatever a first line of
/// theirs says (as `frost` compiles them): held to a script's rules. What the engine's
/// generator writes is not, here as there: here its files are on disk, and a section for
/// every `.cs` file would take them in.
pub(super) fn own() -> String {
    "root = true\n[game/**.cs]\ngenerated_code = false\n".to_owned()
}

/// The warnings in what `dotnet` said, each once.
pub(super) fn warnings(said: &str) -> Vec<String> {
    let mut found: Vec<String> = said
        .lines()
        .filter(|line| line.contains(": warning "))
        .map(|line| line.trim().split(" [/").next().unwrap_or(line).to_owned())
        .collect();
    found.sort();
    found.dedup();
    found
}

impl CsharpHost {
    /// Compiles every C# script of the game ahead of time into one library in `into` (the
    /// exported game's folder), as `native_name` names it. `fetch` lets the one package
    /// Native AOT needs be fetched from nuget.org when the SDK has it not. For a `phone`,
    /// `into` is the app, the library goes where the phone loads it from, and the phone's
    /// runtime is a package fetched once (`phone.rs`). The scripts named in `fused` are left
    /// out: Fusion compiled them, and the game has them in a library of their own.
    pub fn ship(
        &self,
        into: &Path,
        fetch: bool,
        phone: Option<&Phone>,
        fused: &[String],
    ) -> Result<Shipped, ScriptError> {
        let failed =
            |script: &str, message: String| ScriptError::Dotnet { script: script.to_owned(), message };
        let mut shipped = Shipped::default();
        // By name and text alone: a host that holds its scripts as text compiles them too.
        let ahead: Vec<super::recall::Loaded> =
            self.loaded_by_name().into_iter().filter(|script| !fused.contains(&script.name)).collect();
        let Some(first) = ahead.first() else { return Ok(shipped) };
        let started =
            RUNTIME.get_or_init(start).as_ref().map_err(|message| failed(&first.name, message.clone()))?;
        let root = started.dotnet.parent().unwrap_or(Path::new("")).to_owned();
        let rid = rid();
        let wanted = format!("runtime.{rid}.Microsoft.DotNet.ILCompiler");
        let local = root.join("library-packs");
        let beside = beside(&root, &rid, started.major);
        let version = version_in(&root.join("packs").join("Microsoft.NETCore.App.Ref"), started.major)
            .unwrap_or_else(|| format!("{}.0.0", started.major));
        if let Some(phone) = phone {
            phone.pinned(&version).map_err(|message| failed(&first.name, message))?;
        }
        let cache = work().join("ship");
        let packages = cache.join("packages");
        // What is neither beside the SDK nor kept from an earlier fetch.
        let lacking = match phone.map(Phone::runtime_pack) {
            _ if !beside => Some(wanted),
            Some(pack) if !phone::cached(&packages, &pack, &version) => Some(pack),
            _ => None,
        };
        if let Some(package) = lacking.clone().filter(|_| !fetch) {
            return Err(ScriptError::Fetch { script: first.name.clone(), package, version });
        }
        let target = phone.map_or_else(|| rid.clone(), |phone| phone.rid.clone());
        let folder = cache.join("scripts");
        // One export at a time writes the projects: held until the library is copied out.
        let _alone = fs::create_dir_all(&cache)
            .map_err(|error| error.to_string())
            .and_then(|()| alone(&cache, "an export's scripts"))
            .map_err(|message| failed(&first.name, message))?;
        let _ = fs::remove_dir_all(&folder);
        let wrote = |error: std::io::Error| {
            failed(&first.name, format!("`{}` could not be written: {error}", slashed(&folder)))
        };
        let written = |at: PathBuf, text: &str| {
            fs::create_dir_all(at.parent().unwrap_or(&folder)).and_then(|()| fs::write(at, text))
        };
        let mut named = Vec::new();
        for (number, script) in ahead.iter().enumerate() {
            let (_, source, _) = &self.versions[script.version as usize];
            let project = folder.join(format!("s{number}"));
            // The game's files under `game/`, each at its name in the project, so that where a
            // call was compiled from (`World.Print`'s file) names it as the project does.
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
                        script_project(
                            started.major,
                            &started.generator,
                            phone.map_or("", |_| PHONE_DEFINED),
                            &sources,
                        ),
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
        fs::write(folder.join("Aot.cs"), AOT)
            .and_then(|()| fs::write(folder.join("Scripts.cs"), scripts(&named)))
            .and_then(|()| fs::write(folder.join(".editorconfig"), "root = true\n"))
            .and_then(|()| {
                fs::write(folder.join("Scripts.csproj"), project(&target, started.major, named.len(), phone))
            })
            .and_then(|()| {
                fs::write(
                    folder.join("NuGet.config"),
                    sources(local.is_dir().then_some(local.as_path()), lacking.is_some()),
                )
            })
            .map_err(wrote)?;
        let said = folder.join("publish.txt");
        // Restored, from the listed sources alone, and then compiled with nothing restored. A
        // phone's runtime is a package only a publish asks for: its publish restores, from the
        // same sources alone.
        let restore = ["restore", "Scripts.csproj", "--nologo", "--disable-build-servers"];
        let publish = [
            "publish",
            "Scripts.csproj",
            "-c",
            "Release",
            "-o",
            "out",
            "--nologo",
            "--disable-build-servers",
        ];
        let steps: Vec<Vec<&str>> = match phone {
            Some(_) => vec![publish.to_vec()],
            None => vec![restore.to_vec(), [&publish[..2], &["--no-restore"], &publish[2..]].concat()],
        };
        let log = fs::File::create(&said).map_err(wrote)?;
        let mut commands = Vec::new();
        for args in steps {
            let mut command = Command::new(&started.dotnet);
            command
                .current_dir(&folder)
                .args(args)
                .env("DOTNET_ROOT", &root)
                .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
                .env("DOTNET_NOLOGO", "1")
                .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1")
                .env("NUGET_PACKAGES", &packages)
                .envs(phone.and_then(Phone::path).map(|path| ("PATH", path)))
                .stdin(Stdio::null())
                .stdout(log.try_clone().map_err(wrote)?)
                .stderr(log.try_clone().map_err(wrote)?);
            commands.push(command);
        }
        let built = match phone {
            Some(phone) => folder.join("out").join(phone.built()),
            None => folder.join("out").join(format!("libScripts.{}", std::env::consts::DLL_EXTENSION)),
        };
        // Not compiled again from the same projects (`kept.rs`).
        kept::run(&cache, &folder, commands, &built, &["publish.txt", "out", "obj/project.assets.json"])
            .map_err(|message| failed(&first.name, message))?;
        let output = fs::read_to_string(&said).unwrap_or_default();
        if !built.is_file() {
            let mut errors: Vec<&str> =
                output.lines().filter(|line| line.contains("error")).take(6).collect();
            // `dotnet` said no error and wrote another file: name what was looked for.
            let missing = format!("dotnet wrote no {}", slashed(&built));
            if errors.is_empty() {
                errors.push(&missing);
            }
            // The script an error is in, by its project's folder.
            let script = (0..named.len())
                .find(|number| errors.iter().any(|line| line.contains(&format!("/s{number}/"))))
                .map_or(&first.name, |number| &named[number].0);
            return Err(failed(
                script,
                format!(
                    "the scripts did not compile ahead of time ({}):\n{}",
                    slashed(&said),
                    errors.join("\n")
                ),
            ));
        }
        shipped.warnings = warnings(&output);
        let assets = fs::read_to_string(folder.join("obj/project.assets.json")).unwrap_or_default();
        if let Some(phone) = phone {
            shipped.files =
                phone::keep(phone, &built, into).map_err(|message| failed(&first.name, message))?;
            read_packages(&mut shipped, &packages, &assets);
            return Ok(shipped);
        }
        let name = native_name();
        let to = into.join(&name);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(wrote)?;
        }
        fs::copy(&built, &to).map_err(wrote)?;
        shipped.files.push((name, fs::metadata(&to).map_or(0, |meta| meta.len())));
        // What was read to compile: each package of the cache the restore named (the cache
        // keeps others, for other machines), and whether any came from the network (a
        // package fetched has its `.nupkg.metadata` say nuget.org).
        read_packages(&mut shipped, &packages, &assets);
        Ok(shipped)
    }
}

/// The packages named by the restore, and whether their cached copies came from nuget.org.
pub(super) fn read_packages(shipped: &mut Shipped, packages: &Path, assets: &str) {
    // NuGet names and versions contain no whitespace. Normalise the SDK's JSON
    // formatting once, including spaces within an exact download version range.
    let assets: String = assets.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    for package in fs::read_dir(packages).into_iter().flatten().flatten() {
        let name = package.file_name().to_string_lossy().to_lowercase();
        for version in fs::read_dir(package.path()).into_iter().flatten().flatten() {
            let number = version.file_name().to_string_lossy().to_lowercase();
            if !restored(&assets, &name, &number) {
                continue;
            }
            let metadata = fs::read_to_string(version.path().join(".nupkg.metadata")).unwrap_or_default();
            shipped.fetched |= metadata.contains("nuget.org");
            shipped.packages.push((
                package.file_name().to_string_lossy().into_owned(),
                version.file_name().to_string_lossy().into_owned(),
                version.path(),
            ));
        }
    }
    shipped.packages.sort();
}

/// Resolved libraries/targets use a name/version key. Download-only runtime packs
/// instead have a name and an exact version range in a downloadDependencies array.
/// Read both, never a bare requested dependency or an unrelated cached version.
fn restored(assets: &str, name: &str, number: &str) -> bool {
    if assets.contains(&format!("\"{name}/{number}\":")) {
        return true;
    }
    let named = format!("\"name\":\"{name}\"");
    let version = format!("\"version\":\"[{number},{number}]\"");
    let exact = format!("\"version\":\"[{number}]\"");
    // The SDK writes flat {name, version} records here; a version range's closing
    // bracket is inside the record, so splitting the array at ']' would truncate it.
    for mut array in assets.split("\"downloaddependencies\":[").skip(1) {
        while let Some(object) = array.strip_prefix('{') {
            let Some((object, rest)) = object.split_once('}') else { break };
            if object.contains(&named) && (object.contains(&version) || object.contains(&exact)) {
                return true;
            }
            let Some(rest) = rest.strip_prefix(',') else { break };
            array = rest;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every route compiles a script's libraries in the project file's order and the script
    /// last: an export's project says so file by file, never by what its folder lists, which
    /// is another order on another file system (the class numbers the world keeps follow it).
    #[test]
    fn a_script_s_project_compiles_its_libraries_as_listed_and_the_script_last() {
        assert_eq!(compile_order("s.cs", ["moods.cs", "minds.cs"]), ["moods.cs", "minds.cs", "s.cs"]);
        let sources: Vec<String> = compile_order("game/s.cs", ["game/moods.cs", "game/minds.cs"])
            .into_iter()
            .map(str::to_owned)
            .collect();
        let text = script_project(11, Path::new("/g/Coldwave.Generator.dll"), "", &sources);
        assert!(text.contains("<EnableDefaultCompileItems>false</EnableDefaultCompileItems>"), "{text}");
        let at = |file: &str| text.find(&format!("<Compile Include=\"{file}\" />")).expect(file);
        assert!(at("game/moods.cs") < at("game/minds.cs") && at("game/minds.cs") < at("game/s.cs"), "{text}");
        // With no files named, the SDK's own items, as a project of the editor's has them.
        assert!(!script_project(11, Path::new("/g"), "", &[]).contains("Compile Include"));
    }

    #[test]
    fn a_desktop_library_is_named_lib_scripts_by_every_net() {
        // .NET 10 names it `Scripts.dylib` unless the prefix is asked for, and the export
        // looks for `libScripts` (E0310 with no reason, 6 Dec).
        let desktop = project("osx-arm64", 10, 1, None);
        assert!(desktop.contains("<NativeBinaryPrefix>lib</NativeBinaryPrefix>"), "{desktop}");
    }

    #[test]
    fn download_dependencies_report_the_exact_restored_package_and_source() {
        let cache =
            frost_platform::test_folder().join(format!("frost-download-packages-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        let name = "runtime.osx-arm64.microsoft.dotnet.ilcompiler";
        for version in ["11.0.0", "11.0.1"] {
            let folder = cache.join(name).join(version);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(".nupkg.metadata"), r#"{"source":"https://api.nuget.org/v3/index.json"}"#)
                .unwrap();
        }
        for dependency in [
            r#"{"name":"Runtime.osx-arm64.Microsoft.DotNet.ILCompiler","version":"[11.0.0, 11.0.0]"}"#,
            r#"{ "version" : "[11.0.0,11.0.0]", "name" : "Runtime.osx-arm64.Microsoft.DotNet.ILCompiler" }"#,
        ] {
            let assets = format!(
                r#"{{"project":{{"frameworks":{{"net11.0":{{"downloadDependencies":[{dependency}]}}}}}}}}"#
            );
            let mut shipped = Shipped::default();
            read_packages(&mut shipped, &cache, &assets.to_lowercase());
            assert_eq!(shipped.packages.len(), 1, "{assets}");
            assert_eq!(shipped.packages[0].1, "11.0.0");
            assert!(shipped.fetched);
        }
        for assets in [
            r#"{"project":{"frameworks":{"net11.0":{"downloadDependencies":[{"name":"runtime.osx-arm64.microsoft.dotnet.ilcompiler","version":"[11.0.2,11.0.2]"},{"name":"another.package","version":"[11.0.0,11.0.0]"}]}}}}"#,
            r#"{"dependencies":{"runtime.osx-arm64.microsoft.dotnet.ilcompiler":"11.0.0"}}"#,
        ] {
            let mut unused = Shipped::default();
            read_packages(&mut unused, &cache, assets);
            assert!(unused.packages.is_empty(), "{assets}");
            assert!(!unused.fetched);
        }
        let mut targets = Shipped::default();
        read_packages(
            &mut targets,
            &cache,
            r#"{"targets":{"net11.0":{"runtime.osx-arm64.microsoft.dotnet.ilcompiler/11.0.1":{"type":"package"}}}}"#,
        );
        assert_eq!(targets.packages.len(), 1);
        assert_eq!(targets.packages[0].1, "11.0.1");
        assert!(targets.fetched);
        fs::remove_dir_all(cache).unwrap();
    }

    #[test]
    fn the_sdk_package_version_is_the_newest_number_of_the_requested_major() {
        let root = frost_platform::test_folder().join(format!("frost-ship-versions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for version in ["11.0.9", "11.0.10", "10.0.99", "12.0.0"] {
            fs::create_dir_all(root.join(version)).unwrap();
        }
        let found = version_in(&root, 11);
        fs::write(root.join("11.0.99"), "not a package folder").unwrap();
        let with_file = version_in(&root, 11);
        let absent = version_in(&root, 9);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(found.as_deref(), Some("11.0.10"));
        assert_eq!(with_file, found);
        assert_eq!(absent, None);
        for name in ["11.1.0-rc.9", "11.1.0-rc.10", "11.1.0-rc.2"] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        assert_eq!(version_in(&root, 11).as_deref(), Some("11.1.0-rc.10"));
        fs::create_dir_all(root.join("11.1.0")).unwrap();
        assert_eq!(version_in(&root, 11).as_deref(), Some("11.1.0"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_restore_reports_only_the_version_it_read_not_other_versions_kept_in_the_cache() {
        let cache = frost_platform::test_folder().join(format!("frost-ship-packages-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        let package = "microsoft.dotnet.ilcompiler";
        for (version, source) in [("11.0.0", "sdk"), ("11.0.1", "https://api.nuget.org/v3/index.json")] {
            let folder = cache.join(package).join(version);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(".nupkg.metadata"), format!(r#"{{"source":"{source}"}}"#)).unwrap();
        }
        let assets = r#"{"libraries":{"Microsoft.DotNet.ILCompiler/11.0.0":{"type":"package"}}}"#;
        let mut shipped = Shipped::default();
        read_packages(&mut shipped, &cache, &assets.to_lowercase());
        assert_eq!(
            shipped.packages,
            vec![(package.to_owned(), "11.0.0".to_owned(), cache.join(package).join("11.0.0"))]
        );
        assert!(!shipped.fetched, "an unused fetched version must not mark this export as fetched");
        for assets in [
            r#"{"libraries":{}}"#,
            r#"{"dependencies":{"microsoft.dotnet.ilcompiler":"11.0.0"}}"#,
            r#"{"libraries":{"microsoft.dotnet.ilcompiler/11.0.10":{}}}"#,
        ] {
            let mut unused = Shipped::default();
            read_packages(&mut unused, &cache, assets);
            assert!(unused.packages.is_empty(), "{assets}");
            assert!(!unused.fetched, "{assets}");
        }
        let mut fetched = Shipped::default();
        read_packages(
            &mut fetched,
            &cache,
            r#"{"libraries":{"microsoft.dotnet.ilcompiler/11.0.1":{"type":"package"}}}"#,
        );
        assert_eq!(fetched.packages.len(), 1);
        assert_eq!(fetched.packages[0].1, "11.0.1");
        assert!(fetched.fetched, "the version actually read came from nuget.org");
        let _ = fs::remove_dir_all(&cache);
    }

    #[test]
    fn an_sdk_with_the_ilcompiler_beside_it_needs_nothing_fetched_and_one_without_is_told_what_would_be() {
        let root = frost_platform::test_folder().join(format!("frost-sdk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("library-packs")).unwrap();
        assert!(!beside(&root, "osx-arm64", 11), "an SDK with neither package beside it");
        fs::write(root.join("library-packs/Microsoft.DotNet.ILCompiler.11.0.0.nupkg"), "").unwrap();
        assert!(!beside(&root, "osx-arm64", 11), "nor the runtime's package");
        fs::create_dir_all(root.join("packs/runtime.osx-arm64.Microsoft.DotNet.ILCompiler/11.0.0")).unwrap();
        assert!(beside(&root, "osx-arm64", 11), "a source-built SDK has both");
        assert!(!beside(&root, "osx-arm64", 10), "of its own version");
        assert!(!beside(&root, "linux-x64", 11), "for this machine");
        let _ = fs::remove_dir_all(&root);
        let error = ScriptError::Fetch {
            script: "main.cs".to_owned(),
            package: "runtime.osx-arm64.Microsoft.DotNet.ILCompiler".to_owned(),
            version: "11.0.0".to_owned(),
        };
        assert_eq!(error.code(), "E0311");
        assert!(error.to_string().contains("needs the package runtime.osx-arm64.Microsoft.DotNet.ILCompiler 11.0.0, and this .NET SDK has it not beside it. It is fetched once from nuget.org, over the network"), "{error}");
        assert!(
            error.to_string().ends_with("export again with `--fetch` to allow that. Nothing was fetched."),
            "{error}"
        );
    }
}
