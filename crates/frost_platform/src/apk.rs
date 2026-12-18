//! What an Android app is started with, the parts that ask nothing of the system
//! (`android.rs` asks): read here so that they are tested on any machine.

use std::path::{Path, PathBuf};

/// The system property that holds an app's arguments after `game.toml`:
/// `debug.frost.args.` and the app's id, which is the name of the folder the system keeps
/// the app's files under (`home` is `/data/user/0/ID/files`). A property of its own for
/// each app, so that what a test asks of one game no other game on the phone reads. An
/// app's id is letters, digits, `_` and `.`, all of which a property's name may hold,
/// and a name's length has no limit on the Androids an apk is made for (8.0 and later;
/// before it a name ended at 31 bytes). A folder with any other name gives no property,
/// and so no arguments.
pub(crate) fn property(home: &Path) -> Option<String> {
    let id = home.parent()?.file_name()?.to_str()?;
    let named =
        !id.is_empty() && id.chars().all(|letter| letter.is_ascii_alphanumeric() || "._".contains(letter));
    named.then(|| format!("debug.frost.args.{id}"))
}

/// Where `--out NAME` writes on Android: `pictures/NAME` in the app's own folder, and
/// nowhere else. The arguments there come from a property anyone with `adb` can set, of
/// a shipped game too, so a path is not taken: `--out` with the path of the game's save
/// would have written a picture over it. `said` must be a file's name and no more.
pub(crate) fn picture_file(home: &Path, said: &str) -> Result<PathBuf, String> {
    let name = Path::new(said).file_name().and_then(|name| name.to_str());
    match name {
        Some(name) if name == said && !said.starts_with('.') => Ok(home.join("pictures").join(name)),
        _ => Err(format!(
            "`--out {said}` is not a file's name. On Android a picture is written into the app's own folder, as pictures/NAME: write `--out picture.png`."
        )),
    }
}

/// The program's arguments: the game, `game` (`game.pack` when the apk has the sealed pack,
/// else `game.toml`), then the words of the app's system property ([`property`]), whose
/// value is `value` up to its first zero byte (all of it when it has none), as the system
/// wrote it into the room it was given.
pub(crate) fn arguments(game: &str, value: &[u8]) -> Vec<String> {
    let said = value.split(|byte| *byte == 0).next().unwrap_or_default();
    let said = String::from_utf8_lossy(said);
    std::iter::once(game.to_owned()).chain(said.split_whitespace().map(str::to_owned)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_app_has_a_property_of_its_own_and_a_picture_goes_into_its_own_folder() {
        let home = Path::new("/data/user/0/dev.coldwave.embers/files");
        assert_eq!(property(home).as_deref(), Some("debug.frost.args.dev.coldwave.embers"));
        let long = format!("com.{}.game_2", "studio".repeat(30));
        let named = property(&Path::new("/data/user/0").join(&long).join("files")).unwrap();
        assert_eq!(named, format!("debug.frost.args.{long}"));
        // No folder to name it by, or a name a property cannot have: no property.
        for odd in ["files", "/", "/data/user/0/a b/files", "/data/user/0/a=b/files"] {
            assert_eq!(property(Path::new(odd)), None, "{odd}");
        }
        assert_eq!(picture_file(home, "p.png"), Ok(home.join("pictures/p.png")));
        // A path is not taken, whatever it leads to: the save beside the pictures, a
        // file above them, a folder, nothing.
        for refused in [
            "/data/user/0/dev.coldwave.embers/files/.local/share/embers/saves/profile.toml",
            "../.local/share/embers/saves/profile.toml",
            "saves/profile.toml",
            "./p.png",
            "..",
            ".",
            ".hidden",
            "p.png/",
            "/",
            "",
        ] {
            let said = picture_file(home, refused).unwrap_err();
            assert!(said.contains("is not a file's name"), "{refused}: {said}");
        }
    }

    #[test]
    fn the_arguments_are_game_toml_and_the_property_s_words() {
        let room = |said: &[u8]| {
            let mut value = [0_u8; 92];
            value[..said.len()].copy_from_slice(said);
            value
        };
        // Unset, the system writes an empty string; a test's "no arguments" is a space.
        assert_eq!(arguments("game.toml", &room(b"")), ["game.toml"]);
        assert_eq!(arguments("game.toml", &room(b" ")), ["game.toml"]);
        assert_eq!(arguments("game.toml", &room(b"--hold 360")), ["game.toml", "--hold", "360"]);
        assert_eq!(
            arguments("game.toml", &room(b"  --picture-at\t30 --out /data/p.png ")),
            ["game.toml", "--picture-at", "30", "--out", "/data/p.png"]
        );
        // What is after the first zero is not the value: the room is not emptied first.
        assert_eq!(arguments("game.toml", b"--hold 3\0old words\0"), ["game.toml", "--hold", "3"]);
        assert_eq!(arguments("game.toml", &[]), ["game.toml"]);
        assert_eq!(arguments("game.pack", &room(b"--hold 360")), ["game.pack", "--hold", "360"]);
        // A value that fills the room with no zero is read whole and no further.
        assert_eq!(arguments("game.toml", &[b'a'; 92]), ["game.toml".to_owned(), "a".repeat(92)]);
        // Bytes that are no text do not stop the program.
        assert_eq!(arguments("game.toml", b"--hold \xff\0"), ["game.toml", "--hold", "\u{fffd}"]);
    }
}
