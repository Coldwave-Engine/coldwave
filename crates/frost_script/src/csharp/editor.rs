//! The project an editor hands a C# language server for a game, written by the engine so
//! that the editor writes none and knows nothing of where the engine keeps its things.
//!
//! A language server reads a project file. The game has none and should have none: what a
//! script is compiled with is the engine's business (its generator, the assemblies of the
//! .NET it runs scripts on, the game's parts as the generator reads them), and it changes
//! with the engine and the SDK. So whenever a game with a C# script is loaded, to be played
//! or only to be checked, two files are written outside the game's folder, in the cache:
//! `script.csproj`, which names the game's own `.cs` files where they are and those three
//! things of the engine's, and `game.slnx`, the one file a server is started on (and two
//! the project names: the game's parts, and a setting for each script). Where
//! they are, and which .NET and which compiler the engine uses, is said as fields
//! ([`Project`]): `game.info` and `game.check` carry them, and so `frost check --json`.
//!
//! The project asks for nothing from the network: every reference is a file on this
//! machine, named by its path.

use std::fs;
use std::path::{Path, PathBuf};

use super::sdk::{work, Started};
use super::slashed;

/// Where a game's project for a language server is, and what the engine compiles with.
pub struct Project {
    /// The file a language server is started on: `game.slnx`.
    pub solution: PathBuf,
    /// The major version of the .NET the engine runs scripts on.
    pub dotnet: u32,
    /// The version of the engine's C# compiler: `5.12.0`. A server whose own is older
    /// accepts less than the engine does.
    pub compiler: String,
}

/// The folder of the cache that is `game`'s: its folder's name, and a number of its whole
/// path, so that two games in folders of one name have each their own.
fn folder(game: &Path) -> PathBuf {
    let path = slashed(game);
    let number = path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
    });
    let name = game.file_name().unwrap_or_default().to_string_lossy();
    let name: String =
        name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    work().join("editor").join(format!("{name}-{:08x}", number as u32))
}

/// Text as XML holds it inside an attribute.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Writes the two files for the game in `game`, whose C# scripts are `scripts` and C#
/// libraries `libraries` (names relative to that folder) and whose parts are `schema`. A file that already says what
/// it would say is left alone, so a server that watches it is not woken for nothing.
pub(super) fn write(
    started: &Started,
    game: &Path,
    (scripts, libraries): (&[&str], &[&str]),
    schema: &str,
) -> Result<(), String> {
    let folder = folder(game);
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
    fs::create_dir_all(&folder).map_err(wrote)?;
    let (parts, own) = (folder.join("schema.txt"), folder.join("scripts.globalconfig"));
    // Which files are libraries: a `Step` of one is no script's (`Generator.cs`).
    let brought: Vec<String> = libraries.iter().map(|library| slashed(&game.join(library))).collect();
    let brought = brought.join("\n");
    // Each script is the game's own writing whatever its first line says of it, as it is
    // when the engine compiles it: a server then shows what the engine would refuse.
    let (mut items, mut owned) = (String::new(), "is_global = true\n".to_owned());
    // The project's C# libraries are compiled into every script, so they are the project's too.
    for script in scripts.iter().chain(libraries) {
        let file = slashed(&game.join(script));
        items.push_str(&format!("    <Compile Include=\"{}\" />\n", xml(&file)));
        owned.push_str(&format!("[{file}]\ngenerated_code = false\n"));
    }
    items.push_str(&format!("    <GlobalAnalyzerConfigFiles Include=\"{}\" />\n", xml(&slashed(&own))));
    items.push_str(&format!("    <Analyzer Include=\"{}\" />\n", xml(&slashed(&started.generator))));
    items.push_str(&format!("    <AdditionalFiles Include=\"{}\" />\n", xml(&slashed(&parts))));
    let listed = slashed(&folder.join("libraries.txt"));
    items.push_str(&format!("    <AdditionalFiles Include=\"{}\" />\n", xml(&listed)));
    items.push_str(&format!("    <Reference Include=\"{}/*.dll\" />\n", xml(&slashed(&started.framework))));
    // `InvariantGlobalization` as every project of an export has it (`ship.rs`) and as the
    // engine starts .NET (`sdk.rs`): whatever a server makes of the project runs by that rule.
    // What `frost` compiles a script with (`sdk::defined`): `RELEASE` in whichever
    // configuration a server reads it in, never `DEBUG`, and the SDK's own for the framework.
    // Nothing is left to the SDK to find: with its own references a project of another
    // major version than the SDK's asks the network for them (measured).
    let project = format!(
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net{}.0</TargetFramework>\n    <OutputType>Library</OutputType>\n    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>\n    <InvariantGlobalization>true</InvariantGlobalization>\n    <DisableImplicitConfigurationDefines>true</DisableImplicitConfigurationDefines>\n    <DefineConstants>TRACE;RELEASE;FROST_JIT</DefineConstants>\n    <InterceptorsNamespaces>$(InterceptorsNamespaces);Coldwave.Generated</InterceptorsNamespaces>\n    <ImplicitUsings>disable</ImplicitUsings>\n    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>\n    <GenerateAssemblyInfo>false</GenerateAssemblyInfo>\n    <GenerateTargetFrameworkAttribute>false</GenerateTargetFrameworkAttribute>\n    <NuGetAudit>false</NuGetAudit>\n    <EnableNETAnalyzers>false</EnableNETAnalyzers>\n    <DisableImplicitFrameworkReferences>true</DisableImplicitFrameworkReferences>\n  </PropertyGroup>\n  <ItemGroup>\n{items}  </ItemGroup>\n</Project>\n",
        started.major
    );
    let solution = "<Solution>\n  <Project Path=\"script.csproj\" />\n</Solution>\n";
    let files = [
        ("schema.txt", schema),
        ("libraries.txt", &brought),
        ("scripts.globalconfig", &owned),
        ("script.csproj", &project),
        ("game.slnx", solution),
    ];
    for (file, text) in files {
        let file = folder.join(file);
        if fs::read_to_string(&file).is_ok_and(|there| there == text) {
            continue;
        }
        fs::write(&file, text).map_err(wrote)?;
    }
    Ok(())
}

/// The project of the game in `game`, when one was written.
pub(super) fn written(started: &Started, game: &Path) -> Option<Project> {
    let solution = folder(game).join("game.slnx");
    solution.is_file().then(|| Project { solution, dotnet: started.major, compiler: started.version.clone() })
}
