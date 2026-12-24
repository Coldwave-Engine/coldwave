//! A web page that starts on its first scene's files (`later.rs`, docs/design/web-loading.md):
//! the files fetched while the game plays may arrive at any step, in any order, or never,
//! and the recorded run is the same run, step for step.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use frost_remote::{Changed, Session, LATER};

/// The template every case plays: pictures, one of which only its foes show, sounds and a
/// recorded run of 3,732 steps.
fn arena() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arena/game.toml")
}

/// The steps of the run each case plays and holds to the run with every file here.
const STEPS: u64 = 1200;

thread_local! {
    // The page's files: those it has, by name. A file on its way is not among them.
    #[allow(clippy::missing_const_for_thread_local)]
    static HERE: RefCell<BTreeMap<String, Vec<u8>>> = RefCell::new(BTreeMap::new());
}

/// Reads a file the way a page does: what it has, and an error for one not here yet.
fn page(path: &Path) -> Result<Vec<u8>, String> {
    let name = frost_platform::slashed(path);
    HERE.with_borrow(|here| here.get(&name).cloned()).ok_or_else(|| "the page has no such file".to_owned())
}

/// The game's files as an export ships them (pictures as they are: the template's are PNG),
/// with a `later.toml` beside them that puts every picture and sound on its way, the
/// first scene's too: harder than any export's (`Session::later_files`), whose rule is
/// held below and in `frost_cli`. And those names, in their order.
fn exported() -> (BTreeMap<String, Vec<u8>>, Vec<String>) {
    let game = arena();
    let session = Session::load(&game).unwrap();
    let folder = game.parent().unwrap();
    let mut files: Vec<(String, Vec<u8>)> = session
        .files()
        .iter()
        .map(|file| {
            let name = frost_platform::slashed(file.strip_prefix(folder).unwrap());
            (
                if name.ends_with("game.toml") { "game.toml".to_owned() } else { name },
                std::fs::read(file).unwrap(),
            )
        })
        .collect();
    let mut later = Vec::new();
    let mut text = String::from("later = 1\n\n");
    for (name, bytes) in &files {
        let head = match name.rsplit_once('.').map(|(_, kind)| kind) {
            Some("png") => {
                let (width, height) = frost_assets::image::size(bytes).unwrap();
                format!("picture = [{width}, {height}]")
            }
            Some("wav") => {
                let clip = frost_audio::Clip::read(bytes).unwrap();
                format!("sound = [{}, {}, {}, 0]", clip.rate(), clip.channels(), clip.moments())
            }
            _ => continue,
        };
        let sha256 = frost_assets::sha256::sha256(bytes);
        text += &format!("[[file]]\nname = {name:?}\nsha256 = \"{sha256}\"\n{head}\n\n");
        later.push(name.clone());
    }
    files.push((LATER.to_owned(), text.into_bytes()));
    (files.into_iter().collect(), later)
}

/// Loads the game from the page with `waiting` not here yet.
fn loaded(files: &BTreeMap<String, Vec<u8>>, waiting: &[String]) -> Session {
    let mut here = files.clone();
    here.retain(|name, _| !waiting.contains(name));
    HERE.with_borrow_mut(|page| *page = here);
    Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).unwrap()
}

/// A file arrives: the page has it and hands it over, as `frost.file` does.
fn arrive(session: &mut Session, files: &BTreeMap<String, Vec<u8>>, name: &str) {
    HERE.with_borrow_mut(|page| page.insert(name.to_owned(), files[name].clone()));
    let changed = session.file_changed(Path::new(name), SystemTime::now()).unwrap();
    assert!(matches!(changed, Changed::Redrawn(_) | Changed::Swapped(_)), "{name}: {changed:?}");
}

/// The run's checksum at every step, with `arrivals` (a step and a file) delivered before
/// the step they name.
fn played(files: &BTreeMap<String, Vec<u8>>, waiting: &[String], arrivals: &[(u64, String)]) -> Vec<u64> {
    let mut session = loaded(files, waiting);
    let mut sums = vec![session.checksum()];
    for step in 1..=STEPS {
        for (_, name) in arrivals.iter().filter(|(at, _)| *at == step) {
            arrive(&mut session, files, name);
        }
        session.step_recorded().unwrap();
        sums.push(session.checksum());
    }
    sums
}

#[test]
fn the_first_scene_needs_what_it_draws_and_plays_and_small_files_never_wait() {
    // The arena's first frame draws its floor, the things, shade and glow; its recorded
    // run, all in that one scene, brings the foes and plays every sound on the way.
    let session = Session::load(&arena()).unwrap();
    let needed = session.first_need();
    assert_eq!(needed[..4], ["art/things.png", "art/shade.png", "art/glow.png", "art/floor.png"]);
    for name in ["art/foes.png", "sounds/spark.wav", "sounds/theme.wav"] {
        assert!(
            needed.contains(&name.to_owned()),
            "{name} is drawn or played in the first scene: {needed:?}"
        );
    }
    // And none of its files is larger than a round trip carries: nothing waits.
    let (files, later) = exported();
    let mut shipped: Vec<_> = files.into_iter().filter(|(name, _)| name != LATER).collect();
    assert_eq!(session.later_files(&mut shipped).0, [] as [String; 0]);
    assert!(later.contains(&"art/foes.png".to_owned()) && later.len() > 8, "{later:?}");
}

#[test]
fn a_recorded_run_is_the_same_run_whenever_its_files_arrive() {
    let (files, later) = exported();
    assert!(later.len() > 2, "{later:?}");
    let whole = played(&files, &[], &[]);
    // Never: everything on its way stays so to the end.
    assert_eq!(played(&files, &later, &[]), whole, "with files that never arrive");
    // All at once, at the first step.
    let first: Vec<_> = later.iter().map(|name| (1, name.clone())).collect();
    assert_eq!(played(&files, &later, &first), whole, "with every file at step 1");
    // One at a time, in the reverse of the page's order, a few hundred steps apart.
    let reversed: Vec<_> =
        later.iter().rev().enumerate().map(|(at, name)| (37 + 97 * at as u64, name.clone())).collect();
    assert_eq!(played(&files, &later, &reversed), whole, "with files arriving late and out of order");
}

#[test]
fn a_seek_and_a_reset_with_files_on_their_way_come_to_the_same_world() {
    let (files, later) = exported();
    let whole = played(&files, &[], &[]);
    let mut session = loaded(&files, &later);
    // Half of them arrive, then the game goes back and forth over its run.
    for name in later.iter().step_by(2) {
        arrive(&mut session, &files, name);
    }
    session.seek(STEPS / 2).unwrap();
    assert_eq!(session.checksum(), whole[(STEPS / 2) as usize]);
    session.reset().unwrap();
    assert_eq!(session.checksum(), whole[0]);
    session.seek(STEPS).unwrap();
    assert_eq!(session.checksum(), whole[STEPS as usize]);
}

#[test]
fn a_pack_takes_a_file_beside_it_only_as_the_export_sealed_it() {
    let (files, later) = exported();
    let first: Vec<(String, Vec<u8>)> = files
        .iter()
        .filter(|(name, _)| !later.contains(name))
        .map(|(name, bytes)| (name.clone(), bytes.clone()))
        .collect();
    let pack = frost_remote::Pack::from_bytes("game.pack", frost_assets::pack::write(&first)).unwrap();
    // The page has the pack's files' names and none of the files beside it yet.
    HERE.with_borrow_mut(|page| page.clear());
    let mut session =
        Session::from_pack_keeping(Path::new("game.toml"), (pack, Some(page)), |_, _| None, None).unwrap();
    let before = session.checksum();
    arrive(&mut session, &files, "art/foes.png");
    assert_eq!(session.checksum(), before);
    // A file that is not the one exported is refused, and the game runs on as it was.
    HERE.with_borrow_mut(|page| page.insert(later[1].clone(), b"RIFF and something else".to_vec()));
    let refused = session.file_changed(Path::new(&later[1]), SystemTime::now()).unwrap_err().to_string();
    assert!(refused.contains("SHA-256"), "{refused}");
    assert_eq!(session.checksum(), before);
}

#[test]
fn a_page_s_loose_file_is_taken_only_as_the_export_sealed_it() {
    // A file served loose (no pack) is held to its SHA-256 as one beside a pack is: a
    // stale or substituted file is refused and the game runs on where it was.
    let (files, later) = exported();
    let mut session = loaded(&files, &later);
    for _ in 0..30 {
        session.step_recorded().unwrap();
    }
    let (before, steps) = (session.checksum(), session.steps());
    let other = files["sounds/pop.wav"].clone();
    HERE.with_borrow_mut(|page| page.insert("sounds/spark.wav".to_owned(), other));
    let refused =
        session.file_changed(Path::new("sounds/spark.wav"), SystemTime::now()).unwrap_err().to_string();
    assert!(refused.contains("SHA-256"), "{refused}");
    assert_eq!((session.checksum(), session.steps()), (before, steps));
}

#[test]
fn a_file_that_arrived_and_is_not_the_one_exported_is_an_error_not_a_wait() {
    // Here when the game loads, and wrong: said, not drawn as nothing for ever.
    let (mut files, later) = exported();
    files.insert("art/foes.png".to_owned(), b"not a picture".to_vec());
    HERE.with_borrow_mut(|page| *page = files.clone());
    let refused = Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).err();
    let refused = refused.expect("a damaged file that arrived loads").to_string();
    assert!(refused.contains("art/foes.png") && refused.contains("SHA-256"), "{refused}");
    // One not here yet is waited for.
    assert!(later.contains(&"art/foes.png".to_owned()));
}

#[test]
fn a_game_s_own_later_toml_is_not_the_export_s() {
    // A game may have a file of that name of its own; a host's game loads with it.
    let (mut files, _) = exported();
    files.insert(LATER.to_owned(), b"file = \"example\"\n".to_vec());
    HERE.with_borrow_mut(|page| *page = files.clone());
    Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).unwrap();
}

#[test]
fn a_picture_in_blocks_on_its_way_is_kept_by_its_size_and_taken_in_blocks_when_it_arrives() {
    // A KTX2 file under a PNG's name, as an export ships a picture it cooked into blocks,
    // that the scene does not show: on its way, then here, by the same file and SHA-256.
    let ktx2 = std::fs::read(arena().with_file_name("../packed/art/crate.ktx2")).unwrap();
    let (width, height) = frost_assets::ktx2::size(&ktx2).unwrap();
    let sha256 = frost_assets::sha256::sha256(&ktx2);
    let later = format!(
        "later = 1\n\n[[file]]\nname = \"art/far.png\"\nsha256 = \"{sha256}\"\npicture = [{width}, {height}]\n"
    );
    let files: BTreeMap<String, Vec<u8>> = [
        ("game.toml", b"scene = \"s.toml\"\nimages = [\"art/far.png\"]\n".to_vec()),
        ("s.toml", b"[shown]\nTransform = { x = 0, y = 0 }\n".to_vec()),
        ("art/far.png", ktx2),
        (LATER, later.into_bytes()),
    ]
    .into_iter()
    .map(|(name, bytes)| (name.to_owned(), bytes))
    .collect();
    let far =
        |session: &Session| session.pictures().iter().find(|picture| picture.name == "art/far.png").cloned();
    let mut session = loaded(&files, &["art/far.png".to_owned()]);
    assert!(far(&session).is_none_or(|picture| !picture.in_blocks()), "not here, so not in blocks");
    let before = session.checksum();
    arrive(&mut session, &files, "art/far.png");
    let here = far(&session).expect("the picture is here");
    assert!(here.in_blocks() && (here.width, here.height) == (width, height), "{here:?}");
    assert_eq!(session.checksum(), before, "arriving changes nothing in the world");
}
