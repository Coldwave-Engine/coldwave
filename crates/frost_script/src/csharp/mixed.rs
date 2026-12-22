//! Mixed games, by script: a game whose marked scripts Fusion compiled and whose others
//! .NET compiled, stepped by this one host in the order the project lists them, with the
//! one [`Calls`](super::calls::Calls) answering both. Nothing crosses between two scripts
//! but the world: each one's step returns, what it asked of the world is done
//! ([`super::done`]), and the next one steps.
//!
//! An export writes a description in place of each script Fusion compiled (`fusion/
//! game.rs`), so the two kinds are told apart by what the file says: `compiled N` is
//! Fusion's, C# is .NET's. A script is one kind whole; a method of one kind calling a
//! method of the other is not here (docs/fusion-native.md, "Mixed games").

#[cfg(feature = "fusion")]
use frost_core::World;

use super::CsharpHost;
#[cfg(feature = "fusion")]
use crate::{
    fusion_host::{FusionHost, Way},
    ScriptError,
};

/// Whose turn it is in a step: a script of .NET's by its place among them, or one of
/// Fusion's by its place among those.
#[derive(Clone, Copy)]
pub(super) enum Turn {
    Dotnet(usize),
    #[cfg(feature = "fusion")]
    Fused(usize),
}

/// The scripts Fusion compiled, and every C# script of the game by name in the order the
/// project lists them.
#[cfg(feature = "fusion")]
#[derive(Default)]
pub(super) struct Fused {
    host: Option<FusionHost>,
    pub(super) listed: Vec<String>,
    /// For each of Fusion's scripts, its place in [`CsharpHost::versions`]: what a write it
    /// asked for is told with.
    versions: Vec<u32>,
    /// Whose turn each is, in the order listed: worked out when the scripts last changed.
    order: Vec<Turn>,
}

impl CsharpHost {
    /// How many scripts step, and whose turn the one at `at` is: in the project's order.
    pub(super) fn turns(&self) -> usize {
        #[cfg(feature = "fusion")]
        if self.fused.host.is_some() {
            return self.fused.order.len();
        }
        self.scripts.len()
    }

    pub(super) fn turn(&self, at: usize) -> Turn {
        #[cfg(feature = "fusion")]
        if self.fused.host.is_some() {
            return self.fused.order[at];
        }
        Turn::Dotnet(at)
    }
}

#[cfg(feature = "fusion")]
impl CsharpHost {
    /// Gives the host what runs the scripts Fusion compiled: the page's door beside a web
    /// player, the game's own library on a desktop or a phone.
    pub fn fuse(&mut self, host: FusionHost) {
        self.fused.host = Some(host);
        // Its sites are its own: what another module's resolved and lent is let go of.
        self.calls.forget_sites();
    }

    /// Says where the game's own files are, for the library of what Fusion compiled.
    #[cfg(feature = "fusion-native")]
    pub fn fused_at(&mut self, folder: &std::path::Path) {
        if let Some(fused) = &mut self.fused.host {
            fused.at(folder);
        }
    }

    /// The scripts that run as Fusion compiled them, by name.
    pub fn fused(&self) -> Vec<&str> {
        self.fused.host.as_ref().map_or_else(Vec::new, FusionHost::names)
    }

    pub(super) fn load_fused(&mut self, name: &str, description: &str) -> Result<(), ScriptError> {
        let fused = self.fused.host.as_mut().ok_or_else(|| ScriptError::Csharp {
            script: name.to_owned(),
            line: None,
            column: None,
            message: "this program has nothing to run a script Fusion compiled with".to_owned(),
        })?;
        fused.load(name, description)?;
        self.fused.listed.push(name.to_owned());
        self.fused.versions.push(self.versions.len() as u32);
        self.versions.push((name.to_owned(), std::rc::Rc::from(description), 0));
        Ok(())
    }

    pub(super) fn settle_fused(&mut self, world: &mut World) -> Result<(), ScriptError> {
        match &mut self.fused.host {
            Some(fused) => fused.settle(world),
            None => Ok(()),
        }
    }

    /// Works the order out again when a script was loaded since it last was.
    pub(super) fn order_fused(&mut self) {
        let Some(fused) = &self.fused.host else { return };
        if self.fused.order.len() == self.fused.listed.len() {
            return;
        }
        let names = fused.names();
        let turn = |name: &String| match names.iter().position(|fused| fused == name) {
            Some(at) => Some(Turn::Fused(at)),
            None => self.scripts.iter().position(|script| script.name == *name).map(Turn::Dotnet),
        };
        self.fused.order = self.fused.listed.iter().filter_map(turn).collect();
    }

    /// One step of the script Fusion compiled at `at`, or its `OnScene`, with what it asked
    /// of the world done after it, as after a script of .NET's.
    pub(super) fn run_fused(&mut self, at: usize, world: &mut World, way: Way) -> Result<(), ScriptError> {
        let Some(fused) = &mut self.fused.host else { return Ok(()) };
        let version = self.fused.versions.get(at).copied().unwrap_or(0);
        fused.run(at, world, &mut self.calls, way, version)?;
        let work = std::mem::take(&mut self.calls.work);
        if work > 0 && frost_profile::keeping() {
            frost_profile::count("csharp_work", work);
        }
        Ok(())
    }
}
