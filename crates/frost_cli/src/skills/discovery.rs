//! CLI discovery and selected installation, using the installer's equality rules.
use super::*;
use frost_remote::reference::{skill_catalog, skill_search, skill_version, Skill};
use serde_json::{json, Value};

#[derive(Default)]
pub(super) struct Outcome {
    pub(super) removed: usize,
    pub(super) written: Vec<String>,
    pub(super) kept: Vec<String>,
}

pub(super) fn handles(args: &[String]) -> bool {
    args.iter().any(|a| matches!(a.as_str(), "--list" | "--index"))
        || args.first().is_some_and(|a| matches!(a.as_str(), "search" | "add" | "remove"))
}
fn usage(problem: &str) -> RunError {
    RunError::Usage(problem.into(), HELP)
}

pub(super) fn run(args: &[String]) -> Result<(), RunError> {
    if args.first().is_some_and(|a| a == "search") {
        if args.len() < 2 || args[1..].iter().any(|s| s.starts_with('-')) {
            return Err(usage("Give words to search."));
        }
        for skill in skill_search(&args[1..].join(" ")) {
            println!("{}: {}", skill.name, skill.description);
        }
        return Ok(());
    }
    let mut port = false;
    let mut json = false;
    let mut out = None;
    let mut index = None;
    let mut list = false;
    let mut action = None;
    let mut name = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" if !port => port = true,
            "--json" if !json => json = true,
            "--list" if !list => list = true,
            "--out" | "--index" => {
                let slot = if args[i] == "--out" { &mut out } else { &mut index };
                i += 1;
                if slot.is_some() || i >= args.len() || args[i].starts_with('-') {
                    return Err(usage("Give one output folder."));
                }
                *slot = Some(args[i].as_str());
            }
            "add" | "remove" if i == 0 => {
                action = Some(args[i].as_str());
                i += 1;
                if i >= args.len() || args[i].starts_with('-') {
                    return Err(usage("Give a skill name; use skills search to find it."));
                }
                name = Some(args[i].as_str());
            }
            _ => return Err(usage("Unknown or repeated skills option.")),
        }
        i += 1;
    }
    if usize::from(list) + usize::from(index.is_some()) + usize::from(action.is_some()) != 1 {
        return Err(usage("Choose list, add, remove or index."));
    }
    if let Some(dir) = index {
        if out.is_some() || port || json {
            return Err(usage("--index DIR publishes both families; give no other options."));
        }
        return publish(Path::new(dir));
    }
    let record = if port { PORT_MANIFEST } else { MANIFEST };
    // New games keep a root record with each harness's skills folder (.claude/skills and
    // others); honor that record by default. An explicit --out always addresses that
    // folder's own record.
    let here = out.is_none() && !port && Path::new(MANIFEST).exists();
    let root = Path::new(out.unwrap_or(if here { "." } else { ".claude/skills" }));
    let prefixes: Vec<String> = match here {
        true => agents_of(root, None).iter().map(|agent| format!("{}/", agent.skills)).collect(),
        false => vec![String::new()],
    };
    let prefix = prefixes[0].as_str();
    let previous = manifest::read(root, record)?;
    let catalog = skill_catalog(port);
    if list {
        let rows: Vec<_> = catalog
            .iter()
            .map(|skill| {
                let files = located(skill, prefix);
                json!({"name": skill.name, "description": skill.description,
                "files": files.keys().collect::<Vec<_>>(), "status": status(root, &files, &previous)})
            })
            .collect();
        if json {
            println!("{}", serde_json::to_string(&rows).unwrap());
        } else {
            for row in rows {
                println!(
                    "{} [{}]: {}",
                    row["name"].as_str().unwrap(),
                    row["status"].as_str().unwrap(),
                    row["description"].as_str().unwrap()
                );
            }
        }
        return Ok(());
    }
    let name = name.unwrap();
    let skill = catalog.iter().find(|s| s.name == name);
    let unknown = || usage("Unknown skill; use skills search and --port for port skills.");
    let plain = !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    let had = |prefix: &str| previous.keys().any(|path| path.starts_with(&format!("{prefix}{name}/")));
    if action == Some("remove") && (!plain || (skill.is_none() && !prefixes.iter().any(|p| had(p)))) {
        return Err(unknown());
    }
    // Each harness's folder in turn, one record: the same skill added to or removed from all.
    let mut result = Outcome::default();
    for prefix in &prefixes {
        let wanted = match action {
            Some("remove") => Files::new(),
            _ => located(skill.ok_or_else(unknown)?, prefix),
        };
        let done = apply(root, wanted, record, !json, json, Some(&format!("{prefix}{name}/")))?;
        result.written.extend(done.written);
        result.kept.extend(done.kept);
    }
    if json {
        println!("{}", json!({"written": result.written, "kept": result.kept}));
    }
    Ok(())
}
fn located(skill: &Skill, prefix: &str) -> Files {
    skill.files.iter().map(|(name, text)| (format!("{prefix}{name}"), text.clone())).collect()
}
fn status(root: &Path, wanted: &Files, previous: &Files) -> &'static str {
    let mut same = true;
    let mut installed = false;
    for (name, text) in wanted {
        if !regular(root, name) {
            return "edited";
        }
        let existing = match fs::read(root.join(name)) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return "edited",
        };
        installed |= existing.is_some() || previous.contains_key(name);
        if existing.as_deref() == Some(text.as_bytes()) {
            continue;
        }
        same = false;
        match (existing.as_deref(), previous.get(name)) {
            (None, None) => (),
            (Some(bytes), Some(old)) if bytes == old.as_bytes() => (),
            _ => return "edited",
        }
    }
    let scope = wanted.keys().next().unwrap().rsplit_once('/').unwrap().0;
    for (name, old) in
        previous.iter().filter(|(n, _)| n.starts_with(&format!("{scope}/")) && !wanted.contains_key(*n))
    {
        if !regular(root, name) || !fs::read(root.join(name)).is_ok_and(|bytes| bytes == old.as_bytes()) {
            return "edited";
        }
        same = false;
        installed = true;
    }
    if same {
        "same"
    } else if installed {
        "newer"
    } else {
        "new"
    }
}
fn publish(root: &Path) -> Result<(), RunError> {
    let skills: Vec<_> = skill_catalog(false).into_iter().chain(skill_catalog(true)).collect();
    let mut files = Files::new();
    let rows: Vec<Value> = skills
        .into_iter()
        .map(|skill| {
            let path = format!("{}/SKILL.md", skill.name);
            let sha256 = frost_assets::sha256::sha256(skill.files[&path].as_bytes());
            files.extend(skill.files);
            json!({"name": skill.name, "description": skill.description, "version": skill_version(),
            "sha256": sha256, "url": format!("https://coldwave.sh/skills/{path}")})
        })
        .collect();
    files.insert("index.json".into(), serde_json::to_string_pretty(&rows).unwrap() + "\n");
    if fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(failed(root, "output is a link; choose a real folder"));
    }
    // Refuse differing files before writing any; publication never discards edits.
    for (name, text) in &files {
        if !regular(root, name) || fs::read(root.join(name)).is_ok_and(|bytes| bytes != text.as_bytes()) {
            return Err(failed(
                &root.join(name),
                "output differs or is not a regular file; choose an empty folder",
            ));
        }
    }
    for (name, text) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| failed(&path, e))?;
        fs::write(&path, text).map_err(|e| failed(&path, e))?;
    }
    println!("wrote {}", slashed(&root.join("index.json")));
    Ok(())
}
