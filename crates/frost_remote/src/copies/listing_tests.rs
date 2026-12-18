//! Cold lists must not fetch the old text of files whose hashes already agree.

use std::fs;

use serde_json::{json, Value};

use crate::catalogue::{call, Trust};
use crate::session::Session;

fn ask(session: &mut Session, command: &str, params: Value) -> Value {
    call(session, Trust::Trusted, command, params.as_object().unwrap()).unwrap()
}

#[test]
fn cold_lists_read_only_the_base_texts_of_changed_files() {
    let root = frost_platform::test_folder().join(format!("frost_party_cold_list_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("game.toml"), "scene = \"s.toml\"\n").unwrap();
    fs::write(root.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    for n in 0..20 {
        fs::write(root.join(format!("note{n}.txt")), format!("note {n}\n")).unwrap();
    }
    let project = root.join("game.toml");
    let mut session = Session::load(&project).unwrap();
    ask(&mut session, "copy.make", json!({"name": "cold"}));
    ask(&mut session, "copy.park", json!({"copy": "cold"}));
    let folder = root.join(".frost/copies/cold");

    super::files::TEXT_READS.with(|reads| reads.set(0));
    let list = ask(&mut session, "copy.list", json!({}));
    assert_eq!(list["copies"][0]["files"], json!([]));
    assert_eq!(
        super::files::TEXT_READS.with(|reads| reads.get()),
        0,
        "an unchanged parked copy needs hashes, not its 22 old texts"
    );

    // A fresh session has no row cache either. Changes, deletions and additions still
    // have their exact counts, including files whose old text is stored only on disk.
    drop(session);
    fs::write(folder.join("note0.txt"), "new first\nnew second\n").unwrap();
    fs::remove_file(folder.join("note1.txt")).unwrap();
    fs::write(folder.join("added.txt"), "added\n").unwrap();
    let mut session = Session::load(&project).unwrap();
    super::files::TEXT_READS.with(|reads| reads.set(0));
    let list = ask(&mut session, "copy.list", json!({}));
    assert_eq!(
        list["copies"][0]["files"],
        json!([
            {"path": "added.txt", "line": 1, "added": 1, "removed": 0},
            {"path": "note0.txt", "line": 1, "added": 2, "removed": 1},
            {"path": "note1.txt", "line": 1, "added": 0, "removed": 1}
        ])
    );
    assert_eq!(
        super::files::TEXT_READS.with(|reads| reads.get()),
        2,
        "only the changed and deleted files need their old texts"
    );
    let expected_bytes: u64 = fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_type().unwrap().is_file())
        .map(|entry| entry.metadata().unwrap().len())
        .sum();
    assert_eq!(list["copies"][0]["bytes"], expected_bytes);
    ask(&mut session, "copy.drop", json!({"copy": "cold"}));
    drop(session);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cold_lists_keep_inline_records_binary_counts_and_unknown_folders() {
    let root = frost_platform::test_folder().join(format!("frost_party_legacy_list_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("game.toml"), "scene = \"s.toml\"\n").unwrap();
    fs::write(root.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(root.join("binary.bin"), [0, 1, 2]).unwrap();
    let project = root.join("game.toml");
    let mut session = Session::load(&project).unwrap();
    ask(&mut session, "copy.make", json!({"name": "legacy"}));
    drop(session);
    let kept = root.join(".frost/copies");
    let record = kept.join("legacy.json");
    let mut said: Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
    for file in said["base"]["files"].as_array_mut().unwrap() {
        if file["stored"] == true {
            file["text"] =
                json!(fs::read_to_string(kept.join(".texts").join(file["hash"].as_str().unwrap())).unwrap());
            file.as_object_mut().unwrap().remove("stored");
        }
    }
    fs::write(record, said.to_string()).unwrap();
    let folder = kept.join("legacy");
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 123, y = 0 }\n").unwrap();
    fs::write(folder.join("binary.bin"), [0, 4, 5, 6]).unwrap();
    fs::create_dir_all(kept.join("unknown")).unwrap();
    fs::write(kept.join("unknown/unrecorded.txt"), "unknown").unwrap();
    let mut session = Session::load(&project).unwrap();
    super::files::TEXT_READS.with(|reads| reads.set(0));
    let list = ask(&mut session, "copy.list", json!({}));
    assert_eq!(
        list["copies"][0]["files"],
        json!([
            {"path": "binary.bin", "line": null, "added": null, "removed": null},
            {"path": "s.toml", "line": 2, "added": 1, "removed": 1}
        ])
    );
    assert_eq!(list["copies"][1]["copy"], "unknown");
    assert_eq!(list["copies"][1]["files"], Value::Null);
    assert_eq!(list["copies"][1]["bytes"], 7);
    assert_eq!(super::files::TEXT_READS.with(|reads| reads.get()), 0);
    // A second edit invalidates the cached row. Rebasing changes the base too.
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 4567, y = 0 }\n\n# saved\n").unwrap();
    let list = ask(&mut session, "copy.list", json!({}));
    assert_eq!(list["copies"][0]["files"][1]["added"], 3);
    drop(session);
    fs::remove_dir_all(root).unwrap();
}
