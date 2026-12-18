//! When the engine took a component's name: the revision of CHANGES.md whose entry says a
//! game that declared one of that name must rename it, for `E0528` to say.

/// The engine's names with revisions, worked out at build time from its changes
/// (oldest last). The change log itself is never linked into a player.
const TAKEN: &[(&str, usize)] = include!(concat!(env!("OUT_DIR"), "/owned.rs"));

/// The revision (the count of entries up to and including it, oldest first) of the
/// oldest entry that names `` `name` `` and says it is declared in every game or that a
/// game's own must be renamed; None when no entry does (a name the engine had from its
/// first changes counted).
pub(crate) fn taken_in(name: &str) -> Option<usize> {
    TAKEN.iter().find(|(owned, _)| *owned == name).map(|(_, revision)| *revision)
}

#[cfg(test)]
mod tests {
    #[test]
    fn owned_revisions_ship_no_change_log() {
        let rendered = format!("{:?}", super::TAKEN);
        assert!(rendered.len() < 2048, "owned revisions hold {} bytes", rendered.len());
        assert!(!rendered.contains("without"));
    }

    #[test]
    fn owned_revisions_match_the_original_lookup_for_every_engine_component() {
        // Read at test time: even the test binary need not carry the change log.
        let changes = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CHANGES.md"),
        )
        .unwrap();
        let entries: Vec<&str> = changes.split("\n- **").skip(1).collect();
        for space in ["2d", "3d"] {
            let mut project = format!("space = {space:?}\nscene = \"s.toml\"\n");
            if cfg!(feature = "ui") {
                project.push_str("[ui]\n");
            }
            if (space == "2d" && cfg!(feature = "physics")) || (space == "3d" && cfg!(feature = "physics3d"))
            {
                project.push_str("[physics]\n");
            }
            let files = [
                ("game.toml".to_owned(), project),
                ("s.toml".to_owned(), "[a]\nTransform = {}\n".to_owned()),
            ];
            let session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
            for schema in session.components() {
                let name = schema.name();
                let named = format!("`{name}`");
                let expected = entries
                    .iter()
                    .rev()
                    .enumerate()
                    .find(|(_, entry)| {
                        entry.contains(&named)
                            && (entry.contains("declared in every") || entry.contains("rename"))
                    })
                    .map(|(at, _)| at + 1);
                assert_eq!(super::taken_in(name), expected, "{space} {name}");
            }
        }
        assert_eq!(super::taken_in("Pose"), Some(211));
        assert_eq!(super::taken_in("Tint"), None);
        assert_eq!(super::taken_in("NotAnEngineComponent"), None);
    }
}
