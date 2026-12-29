//! Keeps only component names and their revisions in a player, never the change log.

use std::fmt::Write;
use std::path::PathBuf;

fn main() {
    // Examples loading native scripts export the same typed ABI as the player.
    if std::env::var_os("CARGO_FEATURE_CSHARP").is_some() {
        let arguments = std::env::var("DEP_FROST_PLATFORM_CSHARP_LINK_ARGS").unwrap_or_default();
        for argument in arguments.split_whitespace() {
            println!("cargo:rustc-link-arg-examples={argument}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../CHANGES.md");
    let changes = std::fs::read_to_string("../../CHANGES.md").expect("read CHANGES.md");
    let entries: Vec<&str> = changes.split("\n- **").skip(1).collect();
    let mut table = String::from("&[\n");
    // The engine's names with revision entries. The owned tests compare every engine
    // component with the original lookup, so a new entry cannot silently be left out.
    for name in [
        "Acts",
        "Backdrop",
        "Blades",
        "Bone",
        "Border",
        "Burst",
        "Corners",
        "Emission",
        "Emitter",
        "Flowers",
        "Fog",
        "Follow",
        "Foot",
        "For",
        "Gait",
        "Gaze",
        "Gradient",
        "Grass",
        "Ground",
        "Halo",
        "Hand",
        "Layer",
        "Mask",
        "Mesh",
        "Order",
        "Outline",
        "Pass",
        "Pose",
        "Reach",
        "Scatter",
        "Scroll",
        "Shake",
        "Skin",
        "Sky",
        "Swing",
        "Tags",
        "Tints",
        "ViewModel",
        "Wind",
    ] {
        let named = format!("`{name}`");
        let revision = entries
            .iter()
            .rev()
            .enumerate()
            .find(|(_, entry)| {
                entry.contains(&named) && (entry.contains("declared in every") || entry.contains("rename"))
            })
            .map(|(at, _)| at + 1);
        if let Some(revision) = revision {
            writeln!(table, "    ({name:?}, {revision}),").expect("write revision");
        }
    }
    table.push_str("]\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out.join("owned.rs"), table).expect("write owned revisions");
}
