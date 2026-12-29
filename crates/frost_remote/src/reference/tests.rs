use super::*;

#[test]
fn every_old_byte_and_entry_has_exactly_one_page() {
    let old = include_str!("../../../../docs/scripting.md");
    assert_eq!(all(), old);
    let entries = entries::split(old);
    assert_eq!(entries.iter().map(|e| e.text.as_str()).collect::<String>(), old);
    for entry in &entries {
        assert_eq!(PAGES.iter().filter(|(p, _)| *p == entry.page).count(), 1);
        assert!(page_for(entry.page, &entries).unwrap().contains(entry.text.trim()));
    }
    let mut owners = std::collections::BTreeMap::new();
    for entry in entries.iter().filter(|e| e.text.starts_with("| `")) {
        for name in &entry.names {
            if let Some(was) = owners.insert(name, entry.page) {
                assert_eq!(was, entry.page, "{name}");
            }
        }
    }
}

#[test]
fn adding_a_call_only_changes_its_page_and_one_index_line() {
    let source = all();
    let before = entries::split(&source);
    let marker = "| `sound.volume(level)`";
    let changed =
        source.replacen(marker, "| `sound.future()` | An example future call |\n| `sound.volume(level)`", 1);
    let mut after = entries::split(&changed);
    assert_eq!(index_for(&before).lines().zip(index_for(&after).lines()).filter(|(a, b)| a != b).count(), 1);
    for (page, _) in PAGES {
        assert_eq!(page_for(page, &before) == page_for(page, &after), *page != "sound");
    }
    let index = index_for(&after);
    after
        .iter_mut()
        .find(|entry| entry.names.iter().any(|name| name == "sound.future"))
        .unwrap()
        .text
        .push_str("Changed wording.\n");
    assert_eq!(index_for(&after), index);
}

#[test]
fn no_three_d_page_is_needed_for_two_d_calls() {
    for name in ["get", "set", "placed", "frame.size", "physics.ray", "input.get", "sound.play"] {
        assert!(!read(name).unwrap().contains("Page: 3d"), "{name}");
    }
    assert!(!read("drawing").unwrap().contains("### Meshes"));
}

#[test]
fn token_measurements_use_the_budget_counter() {
    println!(
        "core {}\nindex {}\ndefault {}\nall {}",
        tokens(CORE),
        tokens(&index()),
        tokens(&core()),
        tokens(&all())
    );
    for (page, _) in PAGES {
        println!("{page} {}", tokens(&read(page).unwrap()));
    }
}

#[test]
fn every_call_has_an_example_and_one_owner_in_the_index() {
    let entries = entries();
    for (call, _) in examples() {
        let owners: BTreeSet<_> =
            entries.iter().filter(|e| e.names.iter().any(|n| n == call)).map(|e| e.page).collect();
        assert_eq!(owners.len(), 1, "{call}: {owners:?}");
        if call != "state" {
            assert!(read(call).unwrap().contains("```lua"), "{call}");
        }
    }
    for entry in entries
        .iter()
        .filter(|e| e.text.starts_with("| `") && e.text.lines().next().unwrap().split('|').count() < 7)
    {
        for name in &entry.names {
            assert!(examples().any(|(call, _)| call == name), "missing example: {name}");
        }
    }
}

#[cfg(feature = "script")]
#[test]
fn call_examples_compile_and_search_results_can_be_fetched() {
    for (name, example) in examples() {
        let mut host = frost_script::ScriptHost::new();
        host.load(name, &format!("function step(dt)\n{example}\nend")).unwrap();
    }
    assert!(search("").is_empty());
    // A search that matches nothing says so, with the closest topics: never empty.
    assert!(search("there_is_no_such_reference_entry")
        .starts_with("Nothing matches \"there_is_no_such_reference_entry\". The closest topics: "));
    assert!(read("there_is_no_such_reference_entry").is_none());
    for query in ["camera follow", "physics.ray", "fonts", "SDK", "pointer", "state", "é"] {
        let found = search(query);
        assert_eq!(found, search(query));
        // Every line but a first that says what did not match names an entry.
        let said = |line: &&str| {
            line.starts_with("No entry has every word")
                || line.starts_with("Nothing matches")
                || line.starts_with("And ")
        };
        for line in found.lines().filter(|line| !said(line)) {
            let name = line.split_whitespace().next().unwrap();
            assert!(read(name).is_some(), "{line}");
        }
    }
    assert!(search("physics.ray").starts_with("physics.ray [physics]"));
}

#[test]
fn newer_main_reference_blocks_keep_one_owner() {
    for (marker, owner) in [
        ("| `bone(entity,", "animation"),
        ("| `screen.project(camera,", "3d"),
        ("| `screen.ray(camera,", "3d"),
        ("The `screen` calls use y down", "3d"),
        ("| `Bone` | `joint`", "animation"),
        ("| `Parent` | `joint`", "animation"),
        ("Things with overrides or joint attachments", "animation"),
        ("# \"aces\": exposure", "render"),
        ("- **Outlines.** `Outline", "render"),
        ("`{ f64 = 0.0 }` keeps every double bit", "scripts"),
        ("the lowest entity spot requesting shadows", "3d"),
        ("The winning spot's `cookie", "3d"),
        ("without Sky, the lowest entity's Fog", "3d"),
    ] {
        assert!(all().contains(marker), "{marker}");
        let owners: Vec<_> = PAGES
            .iter()
            .filter(|(page, _)| read(page).unwrap().contains(marker))
            .map(|(page, _)| *page)
            .collect();
        assert_eq!(owners, [owner], "{marker}");
    }
}

/// The calls `text` writes that the engine has not: `family.member(` where the family is
/// one of the engine's (`sound`, `physics`, ...) and the whole is no call with an entry.
fn lacking(text: &str) -> Vec<String> {
    let families: BTreeSet<&str> = examples()
        .filter_map(|(call, _)| call.split_once('.').map(|(family, _)| family))
        .filter(|family| !["math", "bit32"].contains(family))
        .collect();
    let mut found = Vec::new();
    for family in families {
        for (at, _) in text.match_indices(&format!("{family}.")) {
            let apart = |c: char| !(c.is_alphanumeric() || ['.', ':', '_'].contains(&c));
            let rest = &text[at + family.len() + 1..];
            let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'));
            let member = &rest[..end.unwrap_or(rest.len())];
            let called = rest[member.len()..].starts_with('(');
            let name = format!("{family}.{member}");
            let known = calls::is_call(&name) || pages::PILOT.contains(&name.as_str());
            if text[..at].chars().next_back().is_none_or(apart) && called && !known {
                found.push(name);
            }
        }
    }
    found
}

/// A skill is text an agent acts on with nothing else read: one that writes a call the
/// engine has not fails here, in the skills made from the reference and in the ones
/// that port another engine's game.
#[test]
fn no_skill_names_a_call_the_engine_lacks() {
    assert_eq!(
        lacking("Use sound.play(x), then `sound.blast(1)`; my_sound.go() and h:set()."),
        ["sound.blast"]
    );
    assert_eq!(lacking("input.get(\"move\") and physics.raycast_async(a)"), ["physics.raycast_async"]);
    let mut files = 0;
    for skill in skill_catalog(false).into_iter().chain(skill_catalog(true)) {
        for (path, text) in skill.files.iter().filter(|(path, _)| path.ends_with(".md")) {
            files += 1;
            assert_eq!(lacking(text), [] as [&str; 0], "{path} writes calls the engine has not");
        }
    }
    assert!(files > PAGES.len(), "{files} skill files read");
}

/// Every component the engine has, in a 2D game and in a 3D one, with its fields: a second scene
/// writes those only a game that names them has.
#[cfg(all(feature = "protocol", feature = "3d"))]
fn components() -> std::collections::BTreeMap<String, Vec<String>> {
    let both = ["Light", "Look", "Node", "Emitter", "Burst", "AtOnce", "Backdrop"];
    let flat = ["Occluder"];
    let solid = ["Ribbon", "Decal", "Fur", "Swing", "MouseLook", "Hand", "Gaze", "Vehicle"];
    let game = |space: &str, own: &[&str]| {
        let parts = both.iter().chain(own).map(|part| format!("{part} = {{}}\n"));
        let named = format!("[one]\n{}", parts.collect::<String>());
        let project =
            format!("space = \"{space}\"\nscene = \"scene.toml\"\nscenes = [\"named.toml\"]\n[physics]\n");
        let files = [
            ("game.toml".to_owned(), &*project),
            ("scene.toml".to_owned(), ""),
            ("named.toml".to_owned(), &*named),
        ];
        let session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        let named = |field: &frost_core::Field| field.name.clone();
        let all = session.components();
        all.map(|c| (c.name().to_owned(), c.fields().iter().map(named).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    // One of a name in both (`Light`) has the fields of each.
    let mut found = std::collections::BTreeMap::<String, Vec<String>>::new();
    for (name, fields) in game("2d", &flat).into_iter().chain(game("3d", &solid)) {
        let had = found.entry(name).or_default();
        let new: Vec<_> = fields.into_iter().filter(|field| !had.contains(field)).collect();
        had.extend(new);
    }
    found
}

/// What an agent asks for first is a name it has read: a component, its field, a key of the
/// project file, an effect. Each has an answer, and the answer writes the name.
#[cfg(all(feature = "protocol", feature = "3d"))]
#[test]
fn every_component_field_key_and_effect_is_read_by_its_name() {
    let mut names: Vec<String> = Vec::new();
    for (component, fields) in components() {
        names.extend(fields.iter().map(|field| format!("{component}.{field}")));
        names.push(component);
    }
    assert!(names.len() > 400, "{}", names.len());
    for name in [
        "Occluder.shape",
        "Light.from",
        "Look.text_focus",
        "Fur.wet",
        "Gaze.to",
        "Hand.mark",
        "Swing.hold",
        "Ribbon",
        "Decal",
        "Emitter",
        "Burst",
        "MouseLook",
        "AtOnce",
    ] {
        assert!(names.iter().any(|known| known == name), "{name} is declared here, so it is asked for");
    }
    // `made_from` an export writes into what it ships: no author does.
    for key in crate::project::keys::ROOT.iter().filter(|key| key.name != "made_from") {
        names.push(key.name.to_owned());
        if let crate::project::keys::Kind::Table(keys) = &key.kind {
            names.extend(keys.iter().map(|key| key.name.to_owned()));
        }
    }
    // The three no graph of a game's names: the engine places them itself.
    let own = ["ao_blur", "glass_down", "glass_up"];
    let effects = frost_gfx::graph::EFFECTS.iter().map(|(name, _)| *name);
    names.extend(effects.filter(|name| !own.contains(name)).map(str::to_owned));

    let answered = |name: &str| {
        let last = name.rsplit('.').next().unwrap_or(name);
        // `p3` is said as one of `p0..p7`.
        let one_of = format!("{}0..", last.trim_end_matches(|c: char| c.is_ascii_digit()));
        read(name).is_some_and(|text| {
            let said = text.split_once("Page: ").map_or(&*text, |(_, said)| said);
            said.contains(last) || said.contains(&one_of)
        })
    };
    let silent: Vec<_> = names.iter().filter(|name| !answered(name)).collect();
    assert!(silent.is_empty(), "the reference has no answer for {silent:?}");
    assert!(read("Fur").unwrap().contains("grows\n  hair on its model"));
    assert!(read("Fur.wet").unwrap().starts_with("# Fur.wet\n\nPage: hair\n\n- `Fur = {"));
    let ao = read("ao").unwrap();
    assert!(ao.starts_with("# ao\n\nPage: render\n\n```toml\n# `ao = {") && !ao.contains("`taa = {"), "{ao}");
}
