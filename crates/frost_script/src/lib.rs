//! `frost_script` is layer 2 of Coldwave: gameplay written in Luau, run against a world.
//!
//! A [`ScriptHost`] loads scripts from text, calls each script's `step(dt)` once per fixed
//! step, and can swap a script's code while the game runs. Scripts are sandboxed and
//! deterministic: the same scripts, world and inputs give the same `World::checksum`.
//! Everything a script can remember or draw at random is in the world: its `state` and
//! the seeded random source, so a clone of the world is a complete snapshot.
//!
//! A script cannot hang or exhaust the host: one run of a script is stopped after a million
//! loop turns and function calls ([`ScriptError::StepBudget`]), and all scripts together
//! may hold 64 MiB ([`ScriptError::Memory`]). Both limits are counted, not timed, so they
//! fall at the same point on every machine.
//!
//! # The reference
//!
//! What follows is [`REFERENCE`]: the script API as a game's author reads it. It is one
//! file, `reference.md`, and `frost reference` prints it.
//!
#![doc = include_str!("../reference.md")]
//!
//! # The host
//!
//! [`ScriptHost::take_sounds`] and [`ScriptHost::take_scene`] hand over what the scripts
//! asked for in a step; libraries are given with [`ScriptHost::add_library`] and what
//! keeps the saves with [`ScriptHost::set_saves`]; a script's
//! `state` is kept in [`World::state`](frost_core::World::state); and
//! [`ScriptHost::warnings`] lists the warnings.
//!
//! ```
//! use frost_core::{InputFrame, InputMap, Schema, Value, World};
//! use frost_script::ScriptHost;
//!
//! let mut world = World::new();
//! let position = world.declare(Schema::new("Position").field("x", Value::F32(0.0))).unwrap();
//! let ball = world.spawn();
//! world.insert(ball, position).unwrap();
//!
//! let mut host = ScriptHost::new();
//! host.load(
//!     "roll",
//!     r#"
//!     state.speed = state.speed or 2
//!     function step(dt)
//!         for _, e in each("Position") do
//!             set(e, "Position", "x", get(e, "Position", "x") + state.speed * dt)
//!         end
//!     end
//!     "#,
//! )
//! .unwrap();
//!
//! let map = InputMap::new();
//! host.step(&mut world, &InputFrame::new(1, &map), &map, 0.5).unwrap();
//! assert_eq!(world.get(ball, position, "x"), Ok(Value::F32(1.0)));
//! ```

#[cfg(feature = "luau")]
mod access;
#[cfg(feature = "luau")]
mod api;
mod at_once;
#[cfg(feature = "luau")]
mod bones;
#[cfg(feature = "luau")]
mod budget;
#[cfg(feature = "luau")]
mod capture;
mod checksum;
#[cfg(feature = "csharp")]
mod csharp;
#[cfg(feature = "debug")]
mod debug;
#[cfg(feature = "csharp")]
mod dotnet;
#[cfg(all(feature = "csharp", not(feature = "csweb")))]
pub use csharp::{script_threads, MOST_SCRIPT_THREADS};
#[cfg(feature = "luau")]
mod emit;
mod error;
mod fault;
pub mod fusion;
#[cfg(feature = "fusion")]
mod fusion_again;
#[cfg(feature = "fusion")]
mod fusion_host;
#[cfg(feature = "fusion-native")]
mod fusion_native;
#[cfg(feature = "fusion-native")]
mod fusion_room;
#[cfg(feature = "luau")]
mod ground;
pub mod guesses;
#[cfg(feature = "luau")]
mod haptic;
#[cfg(feature = "luau")]
mod helpers;
#[cfg(feature = "luau")]
mod host;
#[cfg(feature = "luau")]
mod input;
mod kept;
#[cfg(any(feature = "csharp", feature = "fusion"))]
mod lent;
#[cfg(feature = "luau")]
mod library;
#[cfg(feature = "fusion")]
#[doc(hidden)]
pub use fusion_again::{first_heap, most_room};
#[cfg(feature = "fusion")]
pub use fusion_host::FusionHost;
#[cfg(feature = "fusion-native")]
pub use fusion_room::{fusion_native_name, FUSION_PHONE};
#[cfg(feature = "luau")]
mod math;
#[cfg(feature = "luau")]
mod mesh;
#[cfg(feature = "luau")]
mod names;
#[cfg(feature = "luau")]
mod nav;
#[cfg(feature = "luau")]
mod net;
#[cfg(feature = "page")]
mod page;
#[cfg(feature = "luau")]
mod physics;
#[cfg(feature = "luau")]
mod place;
mod prints;
#[cfg(feature = "luau")]
mod raycast;
#[cfg(feature = "luau")]
mod renamed;
// With neither language the rules both share have no caller: `frost_remote`'s `script`
// always comes with one of them.
#[cfg_attr(not(any(feature = "luau", feature = "csharp")), allow(dead_code))]
mod rules;
#[cfg(feature = "luau")]
mod said;
#[cfg(feature = "luau")]
mod save;
#[cfg(feature = "luau")]
mod site;
#[cfg(feature = "luau")]
mod sound;
#[cfg(feature = "luau")]
mod state;
pub mod syntax;
#[cfg(feature = "luau")]
mod tuning;
#[cfg(feature = "luau")]
mod tween;
#[cfg(feature = "luau")]
mod types;
#[cfg(feature = "luau")]
mod ui;

/// The script API as a game's author reads it, in Markdown: every global a script has and
/// what it does. This text is the one source of the scripting reference: this crate's
/// documentation includes it, `frost reference` prints it, and a test checks that every
/// name in its table exists in a script.
pub const REFERENCE: &str = include_str!("../reference.md");

/// The oldest iOS an exported app runs on, one value for everything an export compiles
/// and links: the player and its C (Box2D, stb_vorbis, Luau), a game's C# and the machine
/// code of its Fusion C#, and the app's `Info.plist`. Its own crate's C compiled for a
/// newer iOS than the player is linked for refers to what the older one lacks
/// (`___chkstk_darwin`), and the link fails.
pub const IOS_VERSION: &str = "14.0";

pub use checksum::names_checksum;
#[cfg(feature = "dotnet")]
pub use csharp::calls::ops::call_named as csharp_call_named;
#[cfg(feature = "dotnet")]
pub use csharp::web_tools as csharp_web_tools;
#[cfg(feature = "dotnet")]
pub use csharp::WEB_FOLDER as CSHARP_WEB_FOLDER;
#[cfg(feature = "csharp")]
pub use csharp::{CsharpHost, CSHARP};
#[cfg(feature = "dotnet")]
pub use csharp::{
    Phone as CsharpPhone, Project as CsharpProject, Shipped as CsharpShipped, Web as CsharpWeb,
};
/// Fusion native: a game's Fusion module compiled to machine code at export
/// (`csharp/machine.rs`).
#[cfg(feature = "dotnet")]
pub mod fusion_machine {
    pub use crate::csharp::{
        Machine, MachineBuilt as Built, MachineTarget as Target, MACHINE_CUTS as CUTS,
        MACHINE_FLAGS as FLAGS, SIMDE_LICENCE, WASM2C, WASM2C_LICENCE,
    };
}
#[cfg(feature = "csweb")]
pub use dotnet::page::{door as csharp_door, Door as CsharpDoor};
#[cfg(feature = "csharp")]
pub use error::LibraryError;
pub use error::ScriptError;
pub use fault::{fault, first_column, Fault, Nil, Wrote};
#[cfg(feature = "luau")]
pub use host::{Bytecode, Pilot, ScriptHost};
#[cfg(feature = "debug")]
pub use host::{DebugFrame, DebugVariable, StepKind, Stop, StopReason};
pub use kept::{kept_writes, KeptWrite};
pub use prints::{hold_prints, quietly, Printed};
pub use rules::Written;
#[cfg(feature = "luau")]
pub use types::{check_definitions, Member, TYPES};

#[cfg(feature = "luau")]
mod stream;
