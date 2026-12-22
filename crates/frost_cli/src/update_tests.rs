//! `frost update` against a release kept in a folder (`file://`): no network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

const NEWEST: &str = "9.9.9-r9";
const OURS: &str = "9.9.8-r7";

fn root(name: &str) -> PathBuf {
    let root = frost_platform::test_folder().join(format!("frost-update-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

/// A download's folder as `scripts/release` makes one: frost, its players' stamp,
/// CHANGES.md and SHA256SUMS.
fn download(folder: &Path, source: &str, frost: &str, changes: &str) {
    fs::create_dir_all(folder.join("players")).unwrap();
    fs::write(folder.join("frost"), frost).unwrap();
    fs::write(folder.join("players/source.txt"), format!("{source}\n")).unwrap();
    fs::write(folder.join("CHANGES.md"), changes).unwrap();
    fs::write(folder.join("SHA256SUMS"), "").unwrap();
}

/// Packs `stem` of `packed` into the release `NEWEST` of `site`, with its sha256 beside it.
fn release(site: &Path, packed: &Path, stem: &str) {
    let release = site.join("releases").join(NEWEST);
    fs::create_dir_all(&release).unwrap();
    let archive = release.join(format!("{stem}.tar.gz"));
    let tar = Command::new("tar").arg("-czf").arg(&archive).arg(stem).current_dir(packed).status();
    assert!(tar.unwrap().success());
    let sum = frost_assets::sha256::sha256(&fs::read(&archive).unwrap()).replace("sha256:", "");
    fs::write(release.join(format!("{stem}.tar.gz.sha256")), format!("{sum}  {stem}.tar.gz\n")).unwrap();
    fs::write(site.join("releases/latest.txt"), format!("{NEWEST}\n")).unwrap();
}

/// The newest release's CHANGES.md: nine entries, its revision.
const CHANGES: &str = "# Changes\n\n- **Ninth**: i.\n- **Eighth**: h.\n- **Seventh**: g.\n- **6**\n- **5**\n- **4**\n- **3**\n- **2**\n- **1**\n";

/// A machine with a frost the installer put in `home/.coldwave`, the part csharp inside it,
/// and a site that publishes `NEWEST`, its download and its part.
fn machine(name: &str) -> (PathBuf, Place) {
    let root = root(name);
    let home = root.join(".coldwave");
    download(&home, "old", "old frost", "# Changes\n\n- **Oldest**: a.\n");
    fs::write(home.join(".installed"), "coldwave-9.9.8-r7-x.tar.gz\n").unwrap();
    let parts = home.join("parts");
    let old_part = parts.join("csharp").join(parts::stem_of(OURS, "-csharp").unwrap());
    download(&old_part, "old", "old part", "");
    let packed = root.join("packed");
    for suffix in ["", "-csharp"] {
        let stem = parts::stem_of(NEWEST, suffix).unwrap();
        download(&packed.join(&stem), "new", &format!("new frost{suffix}"), CHANGES);
        release(&root.join("site"), &packed, &stem);
    }
    let from = format!("file://{}", slashed(&root.join("site")));
    (root, Place { home, parts: Some(parts), from, suffix: "" })
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// Everything under `folder`, each file with its text: what "nothing was changed" is held to.
fn everything(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut all = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path.clone());
            }
            all.push((path.clone(), read(&path)));
        }
    }
    all.sort();
    all
}

#[test]
fn a_frost_and_its_part_are_updated_whole_and_the_update_is_undone() {
    let (root, place) = machine("whole");
    let Done::Updated(said, changes) = updated(&place, OURS, false).unwrap() else { panic!("not updated") };
    assert!(said.starts_with(&format!("frost is {NEWEST} now")) && said.contains("--undo"), "{said}");
    assert!(said.contains("the part csharp came with it"), "{said}");
    assert_eq!(changes, "2 changes since revision 7, newest first:\n\n- **Ninth**: i.\n- **Eighth**: h.\n");
    assert_eq!(read(&place.home.join("frost")), "new frost");
    let stem = parts::stem_of(NEWEST, "");
    assert_eq!(read(&place.home.join(".installed")), format!("{}.tar.gz\n", stem.unwrap()));
    let part = place.home.join("parts/csharp").join(parts::stem_of(NEWEST, "-csharp").unwrap());
    assert_eq!(read(&part.join("frost")), "new frost-csharp");
    assert_eq!(
        fs::read_dir(place.home.join("parts/csharp")).unwrap().count(),
        1,
        "the old part went with the old frost"
    );
    assert_eq!(read(&place.before().join("frost")), "old frost");
    let left: Vec<_> = fs::read_dir(&root).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert!(!left.iter().any(|name| name.to_string_lossy().starts_with(".frost-update")), "{left:?}");
    // Up to date now: nothing to do, and nothing done.
    let now = everything(&root);
    assert!(
        matches!(updated(&place, NEWEST, false).unwrap(), Done::Newest(said) if said.contains("the newest"))
    );
    assert_eq!(everything(&root), now);
    // Undone: the old frost and its own part back, the newer gone, nothing kept to undo again.
    let said = undone(&place).unwrap();
    assert!(said.starts_with("the frost from before the last update is back"), "{said}");
    assert_eq!(read(&place.home.join("frost")), "old frost");
    let old_part = place.home.join("parts/csharp").join(parts::stem_of(OURS, "-csharp").unwrap());
    assert_eq!(read(&old_part.join("frost")), "old part");
    let said = undone(&place).unwrap_err();
    assert!(said.starts_with("E0587: there is no earlier frost to go back to"), "{said}");
}

#[test]
fn check_says_what_is_newest_and_changes_nothing() {
    let (root, place) = machine("check");
    let before = everything(&root);
    let said = updated(&place, OURS, true).unwrap();
    assert_eq!(
        said,
        Done::Newer(format!("this frost is {OURS}, and the newest is {NEWEST}: `frost update` takes it"))
    );
    assert_eq!(everything(&root), before);
    // A frost newer than the newest release is left as it is.
    assert!(
        matches!(updated(&place, "9.9.9-r10", false).unwrap(), Done::Newest(said) if said.contains("newer than the newest release"))
    );
}

#[test]
fn a_file_that_is_not_the_one_released_changes_nothing() {
    let (root, place) = machine("refused");
    let published = root.join("site/releases").join(NEWEST);
    let sum = published.join(format!("{}.tar.gz.sha256", parts::stem_of(NEWEST, "-csharp").unwrap()));
    fs::write(&sum, format!("{}  x\n", "0".repeat(64))).unwrap();
    let before = everything(&root);
    let said = updated(&place, OURS, false).unwrap_err();
    assert!(
        said.starts_with("E0586: the file fetched is not the one released")
            && said.ends_with("Nothing was changed."),
        "{said}"
    );
    assert_eq!(everything(&root), before, "the part's sum differs: the frost is not switched either");
    // A part built from another source than the download: refused the same way.
    let packed = root.join("packed");
    let stem = parts::stem_of(NEWEST, "-csharp").unwrap();
    download(&packed.join(&stem), "other", "new frost-csharp", CHANGES);
    release(&root.join("site"), &packed, &stem);
    let before = everything(&root);
    let said = updated(&place, OURS, false).unwrap_err();
    assert!(
        said.contains("built from another source than new") && said.ends_with("Nothing was changed."),
        "{said}"
    );
    assert_eq!(everything(&root), before);
    // No release named where it looks.
    fs::remove_file(root.join("site/releases/latest.txt")).unwrap();
    let said = updated(&place, OURS, false).unwrap_err();
    assert!(said.starts_with("E0586: could not fetch") && said.contains("latest.txt"), "{said}");
}

#[test]
fn a_frost_no_download_put_there_is_not_updated() {
    let (root, mut place) = machine("checkout");
    assert_eq!(downloaded(&place), Ok(()));
    fs::remove_file(place.home.join("SHA256SUMS")).unwrap();
    let said = downloaded(&place).unwrap_err();
    assert!(
        said.starts_with("E0581: this frost was not installed from a download")
            && said.contains("cargo build"),
        "{said}"
    );
    // The part's own frost is not the one to update.
    place.home = place.parts.clone().unwrap().join("csharp").join(parts::stem_of(OURS, "-csharp").unwrap());
    assert!(downloaded(&place).unwrap_err().starts_with("E0581: this frost is a part's"));
    let _ = root;
}

#[test]
fn a_folder_of_the_person_s_own_where_the_old_frost_would_be_kept_is_left_alone() {
    let (root, place) = machine("theirs");
    fs::create_dir_all(place.before()).unwrap();
    fs::write(place.before().join("notes.txt"), "mine").unwrap();
    let before = everything(&root);
    let said = updated(&place, OURS, false).unwrap_err();
    assert!(
        said.starts_with("E0586: ")
            && said.contains(".coldwave.before")
            && said.ends_with("Nothing was changed."),
        "{said}"
    );
    assert_eq!(everything(&root), before);
}

/// A part kept outside the frost's folder stays, whole, where the new one cannot be put.
#[cfg(unix)]
#[test]
fn a_part_that_cannot_be_replaced_is_still_there() {
    use std::os::unix::fs::PermissionsExt;
    let (root, mut place) = machine("elsewhere");
    let parts = root.join("parts");
    fs::rename(place.home.join("parts"), &parts).unwrap();
    place.parts = Some(parts.clone());
    let old = everything(&parts);
    let mode = |mode| fs::set_permissions(&parts, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o555);
    let done = updated(&place, OURS, false);
    mode(0o755);
    let Done::Updated(said, _) = done.unwrap() else { panic!("not updated") };
    assert!(said.contains("where the old one still is: `frost install csharp` gets it"), "{said}");
    assert_eq!(everything(&parts), old);
    // And one that can be is, with nothing left beside it.
    fs::remove_dir_all(&place.home).unwrap();
    download(&place.home, "old", "old frost", "");
    let Done::Updated(said, _) = updated(&place, OURS, false).unwrap() else { panic!("not updated") };
    assert!(said.contains("the part csharp was updated in"), "{said}");
    let new = parts.join("csharp").join(parts::stem_of(NEWEST, "-csharp").unwrap());
    assert_eq!(read(&new.join("frost")), "new frost-csharp");
    assert_eq!(fs::read_dir(&parts).unwrap().count(), 1);
}
