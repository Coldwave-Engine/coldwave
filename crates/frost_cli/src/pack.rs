//! `frost pack list FILE.pack`: what a sealed pack holds, for size work and support. Each
//! file's name and size, never what is in it; the pack is checked whole first, as a player
//! checks it, and one that is not as it was exported is refused (`E0803`).
//!
//! ```text
//! $ frost pack list out/game/game.pack
//! game.toml                       1,210
//! main.toml                       3,377
//! ...
//! 14 files, 412,330 bytes as the game reads them; the pack is 398,051 bytes
//! ```

use std::path::Path;

use crate::export::grouped;
use crate::run::RunError;

const USAGE: &str = "Usage: frost pack list FILE.pack";

/// Reads the arguments and lists the pack.
pub(crate) fn pack(args: &[String]) -> Result<(), String> {
    let wrong = |problem: &str| RunError::Usage(problem.to_owned(), USAGE).to_string();
    let file = match args {
        [verb, file] if verb == "list" => file,
        [verb, ..] if verb != "list" => {
            return Err(wrong(&format!(
                "`{verb}` is not something to do with a pack: `list` names what is in one."
            )))
        }
        _ => return Err(wrong("which pack? Add the file: `frost pack list out/game/game.pack`.")),
    };
    print!("{}", list(Path::new(file))?);
    Ok(())
}

/// The lines `frost pack list` prints for the pack at `file`.
fn list(file: &Path) -> Result<String, String> {
    let pack = frost_remote::Pack::open(file).map_err(|error| error.to_string())?;
    let size = std::fs::metadata(file).map_err(|error| error.to_string())?.len();
    let mut text = String::new();
    let (mut count, mut total) = (0, 0);
    for (name, bytes) in pack.list() {
        text += &format!("{name:<32} {:>11}\n", grouped(bytes));
        count += 1;
        total += bytes;
    }
    text += &format!(
        "{count} file{}, {} bytes as the game reads them; the pack is {} bytes\n",
        if count == 1 { "" } else { "s" },
        grouped(total),
        grouped(size)
    );
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_is_listed_by_name_and_size_and_a_changed_one_is_refused() {
        let folder = frost_platform::test_folder().join(format!("frost_pack_list_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("game.pack");
        let files = vec![
            ("game.toml".to_owned(), b"scene = \"main.toml\"\n".to_vec()),
            ("art/hero.png".to_owned(), vec![0x89; 1500]),
        ];
        let packed = frost_assets::pack::write(&files);
        std::fs::write(&file, &packed).unwrap();
        let said = list(&file).unwrap();
        assert!(said.starts_with("game.toml "), "{said}");
        assert!(said.contains("art/hero.png") && said.contains("1,500"), "{said}");
        assert!(
            said.ends_with(&format!(
                "2 files, 1,520 bytes as the game reads them; the pack is {} bytes\n",
                grouped(packed.len() as u64)
            )),
            "{said}"
        );
        assert!(!said.contains("main.toml"), "nothing of what is in a file: {said}");
        let mut changed = packed;
        changed[60] ^= 1;
        std::fs::write(&file, &changed).unwrap();
        assert!(list(&file).unwrap_err().starts_with("E0803: "));
        let usage = pack(&["show".to_owned(), "x".to_owned()]).unwrap_err();
        assert!(usage.starts_with("E0501: ") && usage.contains(USAGE), "{usage}");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
