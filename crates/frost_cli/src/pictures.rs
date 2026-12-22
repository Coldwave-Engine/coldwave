//! What `frost export` and `frost check --costs` say of a game's pictures: one line with how
//! many a graphics device holds in blocks (KTX2) and the memory with and without them
//! (`frost_remote`'s `pictured.rs`, which measures it from the files), and, for a game
//! with none in blocks that would gain much from them, one more line that says so.
//!
//! ```text
//! pictures: 2 of 3 pictures in blocks (KTX2): 12,952 bytes of graphics memory, 35,480 with plain pictures
//! ```
//!
//! An export says the second line once: what it said is kept in the cache's folder, by the
//! game's project file, and it is said again only when its numbers have changed. `frost
//! check --costs` is asked, and says it every time.

use std::path::{Path, PathBuf};

use frost_assets::Cache;
use frost_remote::{Pictured, Session};

/// The lines for `frost check --costs`: the one line, and the hint whenever there is one.
pub(crate) fn asked(session: &Session) -> String {
    let sum = Pictured::of(session.pictures());
    let hint =
        sum.hint().into_iter().chain(sum.sizes_hint()).map(|hint| format!("  {hint}\n")).collect::<String>();
    format!("{}\n{hint}", sum.line())
}

/// The lines for the end of `frost export` of the game at `game`: the one line, and the
/// hint when it was not said of this game with these numbers before.
pub(crate) fn exported(session: &Session, game: &Path) -> String {
    let sum = Pictured::of(session.pictures());
    let said = said_file(game);
    let hint = sum.hint().filter(|hint| !said_before(said.as_deref(), hint));
    format!("{}\n{}", sum.line(), hint.map(|hint| format!("  {hint}\n")).unwrap_or_default())
}

/// Where what was said of the game at `game` is kept: a file in the cache's folder named
/// by the project file's whole path. None with no cache (`FROST_CACHE=off`, or no folder
/// for one): nothing is remembered then, and nothing is said twice in one run.
fn said_file(game: &Path) -> Option<PathBuf> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if env("FROST_CACHE").is_some_and(|chosen| chosen.as_os_str() == "off") {
        return None;
    }
    let folder = Cache::folder_for(std::env::consts::OS, env)?;
    let whole = game.canonicalize().unwrap_or_else(|_| game.to_owned());
    let hash = frost_assets::sha256::sha256(whole.to_string_lossy().as_bytes());
    Some(folder.join("said").join(hash.trim_start_matches("sha256:")))
}

/// Whether `hint` is what the file at `said` holds; when it is not, it is written there.
/// A file that cannot be written only costs the line being said again.
fn said_before(said: Option<&Path>, hint: &str) -> bool {
    let Some(said) = said else { return false };
    if std::fs::read_to_string(said).is_ok_and(|before| before == hint) {
        return true;
    }
    let _ = said.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(said, hint);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_is_said_once_and_again_only_when_it_changes() {
        let folder = frost_platform::test_folder().join(format!("frost-said-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let said = folder.join("said").join("game");
        assert!(!said_before(Some(&said), "6 pictures would take less"), "the first time it is said");
        assert!(said_before(Some(&said), "6 pictures would take less"), "and not the second");
        assert!(!said_before(Some(&said), "7 pictures would take less"), "another number is news");
        assert!(said_before(Some(&said), "7 pictures would take less"));
        assert!(!said_before(None, "anything"), "with no cache nothing is remembered");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_packed_fixture_s_pictures_are_counted_from_its_files() {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/packed/game.toml");
        let session = Session::load(&game).unwrap();
        let said = asked(&session);
        assert!(said.starts_with("pictures: "), "{said}");
        let pictures = session.pictures();
        assert!(pictures.iter().all(|picture| picture.model), "{pictures:?}");
        assert!(pictures.iter().filter(|picture| picture.in_blocks()).count() >= 2, "{pictures:?}");
        let sum = Pictured::of(pictures);
        assert!(sum.gpu_bytes < sum.gpu_bytes_plain, "{sum:?}");
        // A sprite's KTX2 picture is held as its blocks: the reader is needed, and a quarter
        // of its pixels' memory.
        let sprite = Session::load(&game.with_file_name("sprite.toml")).unwrap();
        assert!(sprite.basis());
        let sum = Pictured::of(sprite.pictures());
        assert_eq!((sum.count, sum.in_blocks, sum.gpu_bytes), (1, 1, sum.gpu_bytes_plain / 4));
    }

    /// A copy of fixtures/packed whose project files end in `more`, to load another way.
    fn packed(name: &str, more: &str) -> PathBuf {
        let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/packed");
        let to = frost_platform::test_folder().join(format!("frost-pictures-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        std::fs::create_dir_all(to.join("art")).unwrap();
        for file in std::fs::read_dir(&from).unwrap().chain(std::fs::read_dir(from.join("art")).unwrap()) {
            let file = file.unwrap().path();
            if file.is_file() {
                let text = std::fs::read(&file).unwrap();
                // By its own name: the checkout's path may hold "scene" too.
                let scene = file.file_name().is_some_and(|name| name.to_string_lossy().contains("scene"));
                let project = file.parent() == Some(&*from) && !scene;
                let text = if project { [&text[..], more.as_bytes()].concat() } else { text };
                std::fs::write(to.join(file.strip_prefix(&from).unwrap()), text).unwrap();
            }
        }
        to
    }

    fn named(session: &Session, end: &str) -> bool {
        session.files().iter().any(|file| file.to_string_lossy().ends_with(end))
    }

    #[test]
    fn a_texture_that_names_two_pictures_shows_the_ktx2_one_unless_the_project_asks_for_the_plain_one() {
        // Left to itself, as before there was a choice: the KTX2 picture, and its reader.
        let folder = packed("default", "");
        let both = "scene = \"plain-scene.toml\"\nspace = \"3d\"\n";
        std::fs::write(folder.join("both.toml"), both).unwrap();
        let session = Session::load(&folder.join("both.toml")).unwrap();
        assert!(session.basis() && named(&session, "crate.ktx2") && !named(&session, "crate.png"));
        assert_eq!(Pictured::of(session.pictures()).in_blocks, 1);
        // For the game, and for one file of it: the PNG, no KTX2 file and no reader.
        for asked in ["[pictures]\nuse = \"plain\"\n", "[pictures]\nplain = [\"art/both.gltf\"]\n"] {
            std::fs::write(folder.join("both.toml"), format!("{both}{asked}")).unwrap();
            let session = Session::load(&folder.join("both.toml")).unwrap();
            assert!(
                !session.basis() && !named(&session, "crate.ktx2") && named(&session, "crate.png"),
                "{asked}"
            );
            let sum = Pictured::of(session.pictures());
            assert_eq!((sum.count, sum.in_blocks, sum.gpu_bytes), (1, 0, 64 * 64 * 4), "{asked}");
        }
        // And back for one file of a game that asks for plain ones.
        let back = format!("{both}[pictures]\nuse = \"plain\"\nktx2 = [\"art/both.gltf\"]\n");
        std::fs::write(folder.join("both.toml"), back).unwrap();
        assert!(Session::load(&folder.join("both.toml")).unwrap().basis());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_picture_with_no_plain_one_is_refused_by_name_with_both_ways_on() {
        let folder = packed("only", "\n[pictures]\nuse = \"plain\"\n");
        // A model whose texture names a KTX2 file alone, beside it and inside it.
        let refused = Session::load(&folder.join("game.toml")).err().unwrap();
        let said = refused.to_string();
        assert_eq!(refused.code(), "E0539", "{said}");
        // Whichever of its two models is read first: one beside it, one inside it.
        let model = if said.contains("art/box.gltf cannot") { "art/box.gltf" } else { "art/crate.glb" };
        assert!(said.contains(&format!("{model} cannot be drawn as a model: its picture ")), "{said}");
        assert!(said.contains(" is a KTX2 file only, and the game asks for plain pictures"), "{said}");
        assert!(said.contains("without KTX2: gltfpack without `-tc`"), "the first way: {said}");
        assert!(
            said.contains(&format!("add \"{model}\" to `ktx2` under `[pictures]`")),
            "the second: {said}"
        );
        // A sprite's.
        let said = Session::load(&folder.join("sprite.toml")).err().unwrap().to_string();
        assert!(
            said.starts_with("E0539: ") && said.contains("art/crate.ktx2 cannot be shown as a picture"),
            "{said}"
        );
        assert!(said.contains("name a PNG or a JPEG of it in its place"), "{said}");
        assert!(said.contains("add \"art/crate.ktx2\" to `ktx2` under `[pictures]`"), "{said}");
        // Each let be by name: the game loads as it did.
        let let_be = "ktx2 = [\"art/crate.glb\", \"art/box.gltf\", \"art/crate.ktx2\"]\n";
        for project in ["game.toml", "sprite.toml"] {
            let text = std::fs::read_to_string(folder.join(project)).unwrap();
            std::fs::write(folder.join(project), text + let_be).unwrap();
            assert!(Session::load(&folder.join(project)).unwrap().basis(), "{project}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
