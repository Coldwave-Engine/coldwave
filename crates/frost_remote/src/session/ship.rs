//! A game's C# compiled ahead of time for an export: the desktop's library, or a phone's.

use std::path::{Path, PathBuf};

use crate::{RemoteError, Session};

impl Session {
    /// Compiles the game's C# scripts ahead of time into `into`, the exported game's
    /// folder, for a player with no .NET (`frost export desktop`). `fetch` lets the one
    /// package Native AOT needs be fetched when the SDK has it not. For a `phone`, `into` is
    /// the app, and the library goes where the phone's player opens it from.
    pub fn ship_csharp(
        &self,
        into: &Path,
        fetch: bool,
        phone: Option<&frost_script::CsharpPhone>,
        fused: &[String],
    ) -> Result<frost_script::CsharpShipped, RemoteError> {
        self.game.scripts.ship(into, fetch, phone, fused)
    }
}

impl Session {
    /// The C# script `name`, saved as `source` and taken in already, compiled for the .NET
    /// a page of `frost dev --web` runs: the stamp the page's engine finds it by and the
    /// assembly, which the page loads as it plays (`dotnet/Web.cs`'s `Load`).
    pub fn csharp_for_page(&self, name: &str, source: &str) -> Result<(String, Vec<u8>), RemoteError> {
        self.game.scripts.web_compiled(name, source)
    }

    /// From now on each C# script this session compiles is compiled for a page's .NET too,
    /// at once, so [`Session::csharp_for_page`] finds it made: `frost dev --web`.
    pub fn csharp_for_pages(&mut self) {
        self.game.scripts.compile_for_page(true);
    }

    /// Publishes the game's C# scripts for a web player into `into`, the exported folder:
    /// the .NET runtime and the scripts, as files the page loads beside the player
    /// (`frost_script`'s `csharp/web.rs`). `web` is where .NET's packages for it may come from.
    pub fn ship_csharp_web(
        &self,
        into: &Path,
        web: &frost_script::CsharpWeb,
        fused: &[String],
    ) -> Result<frost_script::CsharpShipped, RemoteError> {
        self.game.scripts.ship_web(into, web, fused)
    }

    /// Whether the game's C# goes to the web with a .NET runtime beside the player, which
    /// runs any C#: so unless Fusion compiles all of it whole and the export takes such a
    /// game to Fusion (`fusion`), or `FROST_CSHARP_WEB` says which (`0` Fusion only, `1` the
    /// runtime). False of a game with no C#.
    pub fn csharp_beside_web(&self, fusion: bool) -> bool {
        self.game.scripts.web_beside(fusion)
    }

    /// Whether Fusion compiles each C# script of the game whole, by name in the project's
    /// order: `None` when it does, or why not. A game whose every script is whole is
    /// exported as Fusion's code; any other as .NET's (docs/fusion-native.md).
    pub fn csharp_fusion_verdicts(&self) -> Result<Vec<(String, Option<String>)>, RemoteError> {
        self.game.scripts.fusion_verdicts()
    }

    /// The C# scripts marked `[FusionCompile]`, by name in the project's order, whose
    /// descriptions [`Session::fusion_mixed`] gives in this order: in a mixed game asked
    /// for, Fusion's, the others .NET's.
    pub fn csharp_fusion_marked(&self) -> Vec<String> {
        self.game.scripts.fusion_marked().into_iter().map(str::to_owned).collect()
    }

    /// Compiles the marked C# scripts alone to one Fusion module and their descriptions,
    /// for a mixed game: the part that is Fusion's.
    pub fn fusion_mixed(&self) -> Result<frost_script::fusion::Game, RemoteError> {
        self.game.scripts.fusion_mixed()
    }

    /// The module for machine code (a desktop's or a phone's), of every script when `whole`
    /// and else of the marked alone: the page's, with what only machine code can use (the
    /// reads that let it drop a check, the loops cut into chunks of rows to run on threads).
    pub fn fusion_native(&self, whole: bool) -> Result<frost_script::fusion::Game, RemoteError> {
        self.game.scripts.fusion_native(!whole)
    }

    /// Which compiler the project says an export takes its C# to: `[csharp] fusion =
    /// "dotnet"` (`Some(false)`), `"native"` (`Some(true)`), or nothing said (`None`):
    /// Fusion when it compiles the game whole.
    pub fn csharp_fusion(&self) -> Option<bool> {
        self.game.csharp.fusion
    }

    /// How the project says its C# is made for a web page (`[csharp] web`): compiled ahead
    /// of time (`Some(true)`), interpreted (`Some(false)`), or nothing said, and whether the
    /// runtime keeps its code for WebAssembly's SIMD (`web = "simd"`). `FROST_CSHARP_AOT`
    /// says over the first at export.
    pub fn csharp_web(&self) -> (Option<bool>, bool) {
        (self.game.csharp.web, self.game.csharp.simd)
    }
}

/// The game of the project file `project` copied into `to` as a desktop export with Fusion's
/// machine code has it: each script of `module` (those marked `[FusionCompile]`, or every
/// one of a game with none marked, which Fusion compiles whole) replaced by its description,
/// and the module made by `machine` into the library the player opens. A C# script Fusion
/// did not take stays, for .NET to compile as the copy loads; the game's `tests` and what
/// a tool keeps (a name that starts with a dot) are not copied. Returns the copy's project
/// file. The engine's oracle holds such a copy to .NET step by step (`session/fusion.rs`),
/// and `frost serve --fusion` serves one.
#[cfg(feature = "fusion-native")]
pub fn fused_copy(
    project: &Path,
    to: &Path,
    module: &frost_script::fusion::Game,
    machine: &frost_script::fusion_machine::Machine,
) -> Result<PathBuf, String> {
    use std::fs;
    let from = project.parent().filter(|folder| !folder.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let failed = |at: &Path, error: std::io::Error| format!("`{}`: {error}", frost_platform::slashed(at));
    fn copy(from: &Path, to: &Path, top: bool) -> Result<(), (PathBuf, std::io::Error)> {
        fs::create_dir_all(to).map_err(|error| (to.to_owned(), error))?;
        for entry in fs::read_dir(from).map_err(|error| (from.to_owned(), error))?.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') || (top && name == "tests") {
                continue;
            }
            match entry.path().is_dir() {
                true => copy(&entry.path(), &to.join(&name), false)?,
                false => drop(fs::copy(entry.path(), to.join(&name)).map_err(|error| (entry.path(), error))?),
            }
        }
        Ok(())
    }
    let _ = fs::remove_dir_all(to);
    copy(from, to, true).map_err(|(at, error)| failed(&at, error))?;
    let session = Session::load(project).map_err(|error| error.to_string())?;
    let mut fused = session.csharp_fusion_marked();
    if fused.is_empty() {
        fused = session.scripts().iter().filter(|script| script.ends_with(".cs")).cloned().collect();
    }
    for (script, description) in fused.iter().zip(&module.descriptions) {
        fs::write(to.join(script), description).map_err(|error| failed(&to.join(script), error))?;
    }
    machine.build(&module.bytes, Some(&module.owners), to)?;
    Ok(to.join(project.file_name().unwrap_or_default()))
}
