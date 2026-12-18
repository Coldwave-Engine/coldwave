//! JPEG pictures at the command line: `frost cook` reads one alone or inside a model, a
//! game with one that cannot be read is told which file and what to do (`E0534`) by
//! `frost check` and `frost run`, and no player links the reader.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn art(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jpeg/art").join(name)
}

fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("jpeg").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).env("FROST_CACHE", "off").output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The model `crate.glb` with its picture's frame header marked as a lossless JPEG's.
fn lossless_inside() -> Vec<u8> {
    let mut glb = fs::read(art("crate.glb")).unwrap();
    let start = glb.windows(3).position(|bytes| bytes == [0xff, 0xd8, 0xff]).unwrap();
    let frame = start + glb[start..].windows(2).position(|bytes| bytes == [0xff, 0xc2]).unwrap();
    glb[frame + 1] = 0xc3;
    glb
}

#[test]
fn a_jpeg_cooks_alone_and_inside_a_model_and_a_bad_one_is_refused_by_name() {
    let folder = scratch("cook");
    let cache = folder.join("cache");
    let cache = cache.to_str().unwrap();
    let cook = |file: &Path| frost(&["cook", file.to_str().unwrap(), "--cache", cache]);

    let done = cook(&art("boards.jpg"));
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(
        text(&done.stdout).contains("\n  a texture of 64 by 64 pixels, one level\n"),
        "{}",
        text(&done.stdout)
    );
    let done = cook(&art("crate.glb"));
    assert!(done.status.success(), "{}", text(&done.stderr));
    assert!(!text(&done.stdout).contains("not cooked"), "{}", text(&done.stdout));
    assert!(text(&done.stdout).contains("64 by 64"), "{}", text(&done.stdout));

    let whole = fs::read(art("boards.jpg")).unwrap();
    let cut = folder.join("cut.jpg");
    fs::write(&cut, &whole[..whole.len() - 100]).unwrap();
    let done = cook(&cut);
    assert_eq!(done.status.code(), Some(2), "{}", text(&done.stdout));
    let said = text(&done.stderr);
    assert!(
        said.contains("E0534: ")
            && said.contains("cut.jpg cannot be cooked: it is a JPEG file that ends before its pixels do: ")
            && said.contains("Export it again from the program that made it"),
        "{said}"
    );
    let model = folder.join("old.glb");
    fs::write(&model, lossless_inside()).unwrap();
    let done = cook(&model);
    assert_eq!(done.status.code(), Some(2), "{}", text(&done.stdout));
    let said = text(&done.stderr);
    assert!(
        said.contains("E0534: ")
            && said.contains("old.glb cannot be cooked: its picture 0 inside it is a JPEG file of a kind this engine does not read (lossless JPEG): save it again as an ordinary JPEG (baseline or progressive, 8 bits a channel) or as a PNG file"),
        "{said}"
    );
}

#[test]
fn a_game_with_a_jpeg_that_cannot_be_read_is_told_which_and_what_to_do() {
    let folder = scratch("game");
    let whole = fs::read(art("sign.jpeg")).unwrap();
    fs::write(folder.join("sign.jpg"), &whole[..whole.len() / 2]).unwrap();
    fs::write(folder.join("scene.toml"), "[a]\nTransform = {}\nSprite = { image = \"sign.jpg\" }\n").unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"scene.toml\"\n").unwrap();
    let at = folder.join("sign.jpg").display().to_string();
    let sentence = format!(
        "E0534: {at} cannot be shown as a picture: it is a JPEG file that ends before its pixels do: the file is cut short or damaged. Export it again from the program that made it."
    );
    let run = frost(&["run", "--headless", "--steps", "1", game.to_str().unwrap()]);
    assert!(!run.status.success());
    assert!(text(&run.stderr).contains(&sentence), "{}", text(&run.stderr));
    let check = frost(&["check", game.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(1));
    assert!(text(&check.stdout).contains(&format!("{at}: {sentence}")), "{}", text(&check.stdout));

    // A model with such a picture inside it: the model's file is named, and the picture.
    fs::write(folder.join("old.glb"), lossless_inside()).unwrap();
    fs::write(folder.join("room.toml"), "[a]\nTransform = {}\nMesh = { file = \"old.glb\" }\n").unwrap();
    let game = folder.join("room-game.toml");
    fs::write(&game, "space = \"3d\"\nscene = \"room.toml\"\n").unwrap();
    let check = frost(&["check", game.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(1));
    let at = folder.join("old.glb").display().to_string();
    assert!(
        text(&check.stdout).contains(&format!(
            "E0534: {at} cannot be drawn as a model: its picture 0 inside it is a JPEG file of a kind this engine does not read (lossless JPEG): save it again as an ordinary JPEG (baseline or progressive, 8 bits a channel) or as a PNG file."
        )),
        "{}",
        text(&check.stdout)
    );
}
