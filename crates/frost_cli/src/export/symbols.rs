//! A phone player's debug symbols, kept beside the app: the player is built with its
//! symbol table (`build_player`, [`ENV`]), and the export keeps it beside the app before it
//! strips the player as rustc's `strip = true` would, so a crash report from a phone or a
//! store can be turned into function names. iOS: `NAME.app.dSYM` by `dsymutil`, then
//! `strip`. Android: `NAME-symbols.zip` with the library as Play takes it
//! (`arm64-v8a/...`), then the NDK's `llvm-strip --strip-all`. Each export says the
//! player's UUID or build id, which a crash report names too. Not line numbers: kept, they
//! change the player's code (see [`ENV`]).

use std::fs;
use std::path::Path;
use std::process::Command;

use super::mobile::run;
use super::pages::add_stored;
use crate::run::RunError;

/// What the `ship` profile is told for a phone's player: strip its debug information and
/// keep its symbol table, which names every function. Measured on Android with fat LTO,
/// any strip setting changes the code a little (`.text` of the 2D fixture's player:
/// 0x414408 bytes stripped whole, 0x414110 with `debuginfo`, 0x415520 with nothing
/// stripped, 0x417208 with line tables kept); `debuginfo` gives the smallest player of
/// the three that keep names (448 bytes smaller than stripped whole), and the symbols
/// kept are those of the very file the export strips, so they match it.
pub(crate) const ENV: [(&str, &str); 1] = [("CARGO_PROFILE_SHIP_STRIP", "debuginfo")];

/// A zip file with nothing in it: the end of its directory alone.
const EMPTY_ZIP: [u8; 22] = *b"PK\x05\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";

/// Writes `out/APP.dSYM` from the player at `player` (inside `out/APP`), strips the player
/// and gives the dSYM's path from `out` (its DWARF file) and its UUID.
pub(crate) fn ios(player: &Path, out: &Path, app: &str) -> Result<(String, String), RunError> {
    let dsym = out.join(format!("{app}.dSYM"));
    if dsym.exists() {
        fs::remove_dir_all(&dsym).map_err(|error| packing("removing the old dSYM", error))?;
    }
    // Run in `out` with the player named from there: the dSYM keeps the path it was given
    // for the player (`Relocations/`), and a path from the top would name the folders of
    // whoever exported it.
    let from_out = player.strip_prefix(out).unwrap_or(player);
    let mut dsymutil = Command::new("xcrun");
    dsymutil.current_dir(out).arg("dsymutil").arg(from_out).arg("-o").arg(format!("{app}.dSYM"));
    run(&mut dsymutil, "dsymutil")?;
    // As rustc strips an executable on Apple's systems (`-x` is for a dylib).
    run(Command::new("xcrun").arg("strip").arg(player), "strip")?;
    let said = Command::new("xcrun").args(["dwarfdump", "--uuid"]).arg(&dsym).output();
    let said = said.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    let uuid = uuid_in(&said).unwrap_or_else(|| "unknown".to_owned());
    let name = player.file_name().unwrap_or_default().to_string_lossy();
    Ok((format!("{app}.dSYM/Contents/Resources/DWARF/{name}"), uuid))
}

/// Writes `out/NAME-symbols.zip` with each library of `libraries` (in `folder`) as it was
/// built, strips each in place with the NDK's tools in `ndk`, and gives the zip's name and
/// the player's build id.
pub(crate) fn android(
    folder: &Path,
    libraries: &[&str],
    out: &Path,
    name: &str,
    ndk: &Path,
) -> Result<(String, String), RunError> {
    let mut kept = Vec::new();
    for library in libraries {
        let bytes = fs::read(folder.join(library)).map_err(|error| packing("reading the library", error))?;
        kept.push((format!("arm64-v8a/{library}"), bytes));
    }
    let zip = add_stored(&EMPTY_ZIP, &kept)
        .map_err(|said| RunError::Packing { tool: "keeping the symbols".into(), said })?;
    let file = format!("{name}-symbols.zip");
    fs::create_dir_all(out).map_err(|error| packing("writing the symbols", error))?;
    fs::write(out.join(&file), zip).map_err(|error| packing("writing the symbols", error))?;
    let player = folder.join(libraries[0]);
    let notes = Command::new(ndk.join("llvm-readelf")).arg("--notes").arg(&player).output();
    let notes = notes.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    let id = build_id_in(&notes).unwrap_or_else(|| "unknown".to_owned());
    for library in libraries {
        run(Command::new(ndk.join("llvm-strip")).arg("--strip-all").arg(folder.join(library)), "llvm-strip")?;
    }
    Ok((file, id))
}

fn packing(tool: &str, error: std::io::Error) -> RunError {
    RunError::Packing { tool: tool.to_owned(), said: error.to_string() }
}

/// The UUID in what `dwarfdump --uuid` prints: `UUID: 1234-... (arm64) path`.
fn uuid_in(said: &str) -> Option<String> {
    let rest = said.lines().find_map(|line| line.strip_prefix("UUID: "))?;
    rest.split_whitespace().next().map(str::to_owned)
}

/// The build id in what `llvm-readelf --notes` prints: `Build ID: 0123abcd...`.
fn build_id_in(said: &str) -> Option<String> {
    let rest = said.lines().find_map(|line| line.trim().strip_prefix("Build ID: "))?;
    Some(rest.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_and_its_symbols_are_matched_by_the_ids_the_tools_print() {
        let uuid = "UUID: 1C2B3A4D-0000-1111-2222-333344445555 (arm64) /out/Hi.app.dSYM/Contents/Resources/DWARF/Hi\n";
        assert_eq!(uuid_in(uuid).as_deref(), Some("1C2B3A4D-0000-1111-2222-333344445555"));
        assert_eq!(uuid_in("no such file\n"), None);
        let notes = "Displaying notes found in: .note.gnu.build-id\n  Owner                Data size \tDescription\n  GNU                  0x00000014\tNT_GNU_BUILD_ID (unique build ID bitstring)\n    Build ID: 6c0a5f2bd0e4\n";
        assert_eq!(build_id_in(notes).as_deref(), Some("6c0a5f2bd0e4"));
        assert_eq!(build_id_in(""), None);
        // The symbols zip holds each library where Play looks for it.
        let zip =
            add_stored(&EMPTY_ZIP, &[("arm64-v8a/libfrost_player.so".to_owned(), b"elf".to_vec())]).unwrap();
        assert!(zip.windows(28).any(|bytes| bytes == b"arm64-v8a/libfrost_player.so"));
        assert_eq!(&zip[zip.len() - 22..zip.len() - 18], b"PK\x05\x06");
    }
}
