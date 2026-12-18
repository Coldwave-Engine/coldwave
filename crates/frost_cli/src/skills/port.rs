//! Choose the source engine before writing its port guide.
use super::{install_as, port_files, RunError, PORT_MANIFEST, USAGE};
use std::path::Path;

const ENGINES: [&str; 4] = ["unity", "godot", "defold", "unreal"];

fn detected(root: &Path) -> Vec<&'static str> {
    ENGINES
        .into_iter()
        .filter(|engine| match *engine {
            "unity" => root.join("ProjectSettings/ProjectVersion.txt").is_file(),
            "godot" => root.join("project.godot").is_file(),
            "defold" => root.join("game.project").is_file(),
            "unreal" => std::fs::read_dir(root)
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| entry.path().extension().is_some_and(|ext| ext == "uproject")),
            _ => false,
        })
        .collect()
}

pub(super) fn run(args: &[String]) -> Result<(), RunError> {
    let bad = |message: &str| {
        RunError::Usage(
            format!("{message}\nhelp: --engine unity|godot|defold|unreal, or --all for all four."),
            USAGE,
        )
    };
    let (mut out, mut engine, mut all) = (".claude/skills", None, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--all" => all = true,
            "--out" => {
                out =
                    args.next().filter(|s| !s.starts_with('-')).ok_or_else(|| bad("--out needs a folder."))?
            }
            "--engine" => {
                engine = Some(
                    args.next()
                        .filter(|s| ENGINES.contains(&s.as_str()))
                        .ok_or_else(|| bad("Choose a source engine."))?
                        .as_str(),
                )
            }
            _ => return Err(bad("That option is not used by skills --port.")),
        }
    }
    if all && engine.is_some() {
        return Err(bad("Choose --all or one --engine."));
    }
    let found = detected(Path::new("."));
    let engine = if all {
        None
    } else {
        Some(match engine {
            Some(engine) => engine,
            None if found.len() == 1 => found[0],
            None if found.is_empty() => return Err(bad("No source engine was found in this folder.")),
            None => return Err(bad("More than one source engine was found in this folder.")),
        })
    };
    let mut files = port_files();
    if let Some(engine) = engine {
        files.retain(|name, _| name.starts_with(&format!("port-from-{engine}/")));
    }
    let count = files.len();
    let written = install_as(Path::new(out), files, PORT_MANIFEST, false)?;
    let folder = engine.map_or_else(|| out.to_owned(), |engine| format!("{out}/port-from-{engine}"));
    println!("wrote {written} files in {folder} ({count} files in the guide)");
    eprintln!("next: ask your agent \"Port this game to Coldwave\"");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_markers_are_specific_and_ambiguity_is_kept() {
        let root = frost_platform::test_folder().join(format!("frost-port-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("ProjectSettings")).unwrap();
        assert!(detected(&root).is_empty());
        for (marker, engine) in [
            ("ProjectSettings/ProjectVersion.txt", "unity"),
            ("project.godot", "godot"),
            ("game.project", "defold"),
            ("Toy.uproject", "unreal"),
        ] {
            std::fs::write(root.join(marker), "").unwrap();
            assert!(detected(&root).contains(&engine));
        }
        assert_eq!(detected(&root), ENGINES);
        std::fs::remove_dir_all(root).unwrap();
    }
}
