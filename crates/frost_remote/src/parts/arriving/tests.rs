//! What a job makes: the same bytes whichever job is done first, a level alone the level
//! the whole picture has, and a picture the cache keeps read a level at a time.

use super::jobs::kept;
use super::*;
use crate::Session;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many jobs are running now, and the most that ever ran at once. Process-wide: only
/// the tests below make pictures in this test binary's threads.
static RUNNING: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

/// Held by each test here while it makes pictures, so the counts above are one test's.
static ONE: Mutex<()> = Mutex::new(());

/// Held for one job in a test build. Each sleeps 20 ms as it starts, so that jobs meant to
/// run together are seen to overlap however fast the machine decodes; a build that is not
/// a test has no such wait.
pub(super) struct Running;

impl Running {
    pub(super) fn now() -> Self {
        let running = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
        MOST.fetch_max(running, Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(20));
        Running
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

fn picture(seed: u8, colour: bool, packed: bool) -> (Texture, frost_assets::Shared) {
    let rgba: Vec<u8> = (0..16 * 8 * 4).map(|at| (at as u8).wrapping_mul(seed)).collect();
    let texture = Texture::made(16, 8, rgba, colour, 0);
    let cooked = if packed { texture.to_packed_bytes(None, 0) } else { texture.to_bytes() };
    (texture, cooked.into())
}

fn levels_of(texture: &Texture) -> Vec<Vec<u8>> {
    std::iter::once(texture.rgba.clone()).chain(texture.mips.iter().cloned()).collect()
}

#[test]
fn pictures_are_made_together_to_the_same_bytes_in_any_order_and_no_job_outlives_its_wait() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    frost_platform::workers::grow(3);
    let made = [picture(3, true, false), picture(5, false, true), picture(7, true, true)];
    for order in [[0usize, 1, 2], [2, 0, 1], [1, 2, 0]] {
        let jobs: Vec<(workers::Handed, Slot)> = order
            .iter()
            .map(|at| {
                let what =
                    What::Whole(Held::Inside(made[*at].1.clone(), Default::default()), Texels::Rgba8, 0);
                let slot: Slot = Arc::default();
                let to = slot.clone();
                let work = move || *to.lock().unwrap() = Some(make(&what, 0..u8::MAX));
                (workers::behind(Box::new(work)), slot)
            })
            .collect();
        for (at, (handed, slot)) in order.iter().zip(jobs) {
            handed.finish();
            let got = slot.lock().unwrap().take().expect("finished").unwrap();
            assert_eq!(got.levels, levels_of(&made[*at].0), "order {order:?}");
            assert_eq!((got.size, got.texels), ((16, 8), Texels::Rgba8));
        }
        assert_eq!(RUNNING.load(Ordering::SeqCst), 0, "every job has ended when it was waited for");
    }
    assert!(MOST.load(Ordering::SeqCst) >= 2, "they ran at once");
}

#[test]
fn a_level_made_alone_is_the_level_the_whole_picture_has() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (texture, cooked) = picture(11, true, false);
    let all = levels_of(&texture);
    let what = What::Run(Held::Inside(cooked, Default::default()), Texels::Rgba8, true, 0);
    for level in 0..all.len() as u8 {
        let made = make(&what, level..level + 1).unwrap();
        assert_eq!(made.levels, [all[usize::from(level)].clone()], "level {level}");
        assert_eq!(made.size, frost_assets::level_size(16, 8, u32::from(level)));
        assert_eq!(usize::from(made.count), all.len());
    }
    let tail = make(&what, 2..u8::MAX).unwrap();
    assert_eq!(tail.levels, all[2..]);
}

#[test]
fn a_picture_the_cache_keeps_is_read_a_run_of_levels_at_a_time() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (texture, cooked) = picture(13, false, false);
    let all = levels_of(&texture);
    let folder = std::env::temp_dir().join(format!("frost-arriving-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("kept");
    std::fs::write(&file, &cooked[..]).unwrap();
    let one = kept(&file, 1..2, None).unwrap();
    assert_eq!(one.levels, [all[1].clone()]);
    let tail = kept(&file, 3..u8::MAX, None).unwrap();
    assert_eq!((tail.levels, tail.size), (all[3..].to_vec(), (2, 1)));
    // One cut short is an error that says so, not a short level.
    std::fs::write(&file, &cooked[..cooked.len() - 3]).unwrap();
    assert!(kept(&file, 0..u8::MAX, None).unwrap_err().contains("could not be read"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_picture_decoded_with_no_cache_has_the_levels_the_cook_would_keep() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let rgba: Vec<u8> = (0..32 * 32 * 4).map(|at| (at as u32 * 7 % 251) as u8).collect();
    let png = frost_assets::image::encode(32, 32, &rgba);
    let source = Source::memory(Path::new("game.toml"), [("art/a.png".to_owned(), png)]);
    let file = Path::new("art/a.png");
    let whole = Texture::made(32, 32, rgba, false, 0);
    // And so has one the cache kept as it was seen first, and let go of since.
    for cached in [None, Some(std::env::temp_dir().join("frost-arriving-let-go"))] {
        let held = Held::Beside(file.into(), source.read_behind(file), Default::default(), cached);
        let made = make(&What::Run(held, Texels::Rgba8, false, 0), 1..u8::MAX).unwrap();
        assert_eq!(made.levels, whole.mips);
        assert_eq!((made.size, made.count), ((16, 16), 6));
    }
}

/// The order a played game's loads land in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::parts) enum Arrival {
    /// As their jobs are done.
    #[default]
    Done,
    /// The last begun first.
    Reversed,
    /// The first begun alone, one a frame.
    One,
    /// None ever does.
    Never,
}

impl Arrival {
    /// Whether the load at `at` of `loads` on their way may land now.
    pub(super) fn lands(self, at: usize, loads: usize) -> bool {
        match self {
            Arrival::Done => true,
            Arrival::Reversed => at + 1 == loads,
            Arrival::One => at == 0,
            Arrival::Never => false,
        }
    }
}

/// `fixtures/NAME`'s game with `stream` for its `[stream]` table (nothing: none) and `edit`
/// over the bytes of each of its files.
fn game(name: &str, stream: &str, edit: impl Fn(&str, Vec<u8>) -> Vec<u8>) -> Session {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name);
    let mut files = Vec::new();
    for inside in ["", "art/"] {
        for entry in std::fs::read_dir(folder.join(inside)).unwrap() {
            let path = entry.unwrap().path();
            let name = format!("{inside}{}", path.file_name().unwrap().to_str().unwrap());
            if !path.is_file() || name.ends_with(".py") {
                continue;
            }
            let mut bytes = std::fs::read(&path).unwrap();
            if name == "game.toml" {
                let text = String::from_utf8(bytes).unwrap();
                let mut text = text.split("\n[stream]\n").next().unwrap().to_owned();
                if !stream.is_empty() {
                    text += &format!("\n[stream]\n{stream}\n");
                }
                bytes = text.into_bytes();
            }
            let bytes = edit(&name, bytes);
            files.push((name, bytes));
        }
    }
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// `drawn`, or false on a machine with no graphics adapter.
fn drew<T>(drawn: Result<T, RemoteError>) -> Option<T> {
    match drawn {
        Err(error) if error.to_string().starts_with("E0201") => {
            println!("SKIPPED: {error}");
            None
        }
        drawn => Some(drawn.unwrap()),
    }
}

/// Draws the world as it is until everything its view asked for is there.
fn settled(session: &mut Session) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    // A played game goes through its draws in a few frames.
    for _ in 0..8 {
        session.draw_as_played().unwrap();
    }
    loop {
        session.draw_as_played().unwrap();
        let levels = &session.game.painter.arriving;
        if levels.settled() {
            return;
        }
        assert!(std::time::Instant::now() < until, "{:?} is still to come", levels.waiting());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// The checksum of every one of 300 steps, and the pictures read back on the way at three
/// of them, every other step drawn as a played game draws it, its loads landing as `arrival`.
fn flown(stream: &str, arrival: Arrival) -> (Vec<u64>, Vec<Vec<u8>>) {
    let mut session = game("finer", stream, |_, bytes| bytes);
    session.game.painter.arriving.arrival = arrival;
    let (mut sums, mut shots) = (vec![session.checksum()], Vec::new());
    for step in 1..=300u64 {
        session.step_recorded().unwrap();
        let _ = drew(session.draw_as_played());
        if step % 100 == 0 {
            shots.extend(drew(session.capture()).map(|frame| frame.png));
        }
        sums.push(session.checksum());
    }
    (sums, shots)
}

#[test]
fn a_run_and_its_pictures_are_the_same_whatever_arrives_when() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // What is always on the device: three pictures' levels of 128 pixels and smaller.
    let floors = 3 * 4 * (0..8).map(|level| 1u64 << (2 * level)).sum::<u64>();
    // With no ring, and never drawn: the run the others must be.
    let mut undrawn = game("finer", "", |_, bytes| bytes);
    let mut plain = vec![undrawn.checksum()];
    for _ in 0..300 {
        undrawn.step_recorded().unwrap();
        plain.push(undrawn.checksum());
    }
    let budgets = [
        format!("memory = {floors}\ndevice = {floors}"),
        "memory = \"2MiB\"\ndevice = \"3MiB\"".to_owned(),
        "memory = \"all\"\ndevice = \"all\"".to_owned(),
    ];
    for reach in ["0", "600", "\"all\""] {
        for budget in &budgets {
            let stream = format!("reach = {reach}\n{budget}");
            let mut first: Option<Vec<Vec<u8>>> = None;
            for arrival in [Arrival::Done, Arrival::Reversed, Arrival::One, Arrival::Never] {
                let (sums, shots) = flown(&stream, arrival);
                assert!(sums == plain, "{stream}, {arrival:?}: another run");
                let first = first.get_or_insert_with(|| shots.clone());
                assert!(shots == *first, "{stream}, {arrival:?}: another picture");
            }
        }
    }
}

#[test]
fn a_played_eye_crossing_a_boundary_a_hundred_times_loads_nothing_after_the_second_crossing() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // Back and forth 2.8 m at walking speed (1.4 m a second), two seconds a crossing, over
    // the place where the middle board is read a level finer.
    let walk = "function step(dt)
        state.t = (state.t or 0) + dt
        local half = (state.t / 2) % 2
        set(find(\"camera\"), \"Transform\", \"z\", FROM + 2.8 * (half < 1 and half or 2 - half))
    end";
    let edit = |from: f32| {
        move |name: &str, bytes: Vec<u8>| match name {
            "walk.luau" => walk.replace("FROM", &from.to_string()).into_bytes(),
            "game.toml" => {
                let text = String::from_utf8(bytes).unwrap();
                text.replace("size = [640, 360]", "size = [160, 360]").into_bytes()
            }
            _ => bytes,
        }
    };
    let mut crossed = false;
    for from in [-3.0, 0.0, 3.0] {
        let mut session =
            game("finer", "reach = 40\nahead = 0\ndevice = \"all\"\nmemory = \"2MiB\"", edit(from));
        let mut asked = std::collections::BTreeSet::new();
        let mut after = None;
        for step in 1..=100 * 120u64 {
            session.step_recorded().unwrap();
            let Some(()) = drew(session.draw_as_played()) else { return };
            let levels = &session.game.painter.arriving;
            asked.insert(levels.asks.iter().map(|ask| ask.fine.log2().floor() as i32).collect::<Vec<_>>());
            // The first two crossings wait at every place for what it asks: they saw it all.
            if step <= 2 * 120 {
                settled(&mut session);
                after = Some(session.game.painter.arriving.ledger.loads);
            }
        }
        crossed |= asked.len() > 1;
        assert_eq!(Some(session.game.painter.arriving.ledger.loads), after, "from {from}");
    }
    assert!(crossed, "no place where a picture is read a level finer was crossed");
}

/// What a page has fetched, each file by its name: read by the jobs' threads too.
static PAGE: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

fn page(path: &Path) -> Result<Vec<u8>, String> {
    let named = frost_platform::slashed(path);
    let page = PAGE.lock().unwrap();
    let found = page.iter().find(|(name, _)| *name == named);
    found.map(|(_, bytes)| bytes.clone()).ok_or_else(|| "it is not here yet".to_owned())
}

/// The files a web export of a fixture ships, and which of them a page fetches while it plays.
fn exported(fixture: &str) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    exported_as(fixture, "game.toml")
}

/// The same of the fixture's project file `project`.
fn exported_as(fixture: &str, project: &str) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(fixture);
    let native = Session::load(&folder.join(project)).unwrap();
    let mut shipped: Vec<(String, Vec<u8>)> = Vec::new();
    for file in native.files() {
        let (bytes, name) = (std::fs::read(file).unwrap(), file.strip_prefix(&folder).unwrap());
        let name = frost_platform::slashed(name);
        shipped.push(match [".glb", ".gltf", ".shape.toml"].iter().any(|end| name.ends_with(end)) {
            true => {
                let near =
                    |other: &str| std::fs::read(file.with_file_name(other)).map_err(|no| no.to_string());
                (format!("{name}.vmsh"), crate::cooking::model_shipped(file, &bytes, &near, "web").unwrap())
            }
            false if name.ends_with(".atlas.toml") => {
                let beside =
                    |other: &str| std::fs::read(file.with_file_name(other)).map_err(|no| no.to_string());
                let near = crate::listed(file.parent().unwrap());
                let atlas = crate::cooking::cooked_atlas_in(file, &bytes, (&beside, &near), None).unwrap();
                (format!("{name}.vatl"), atlas.to_bytes())
            }
            false => (name, bytes),
        });
    }
    let (later, text) = native.later_files(&mut shipped);
    shipped.push((crate::later::FILE.to_owned(), text.into_bytes()));
    (shipped, later)
}

/// A game of an export loaded again is the same game and the same pictures, and nothing its
/// files are made into is made, decoded or put on the device twice.
#[test]
fn a_game_loaded_again_keeps_what_the_one_before_made_of_its_files() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    for fixture in ["viewmodel", "fur", "decals", "glade", "quarry", "modelblocks"] {
        let (shipped, later) = exported(fixture);
        // The large pictures on their way still, but for the first, and then all here.
        for waiting in [later.get(1..).unwrap_or_default(), &[]] {
            *PAGE.lock().unwrap() =
                shipped.iter().filter(|(name, _)| !waiting.contains(name)).cloned().collect();
            let load = || Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None);
            let seen = |session: &mut Session| {
                let first = session.picture();
                (0..30).for_each(|_| session.step().unwrap());
                (first, session.checksum(), session.picture())
            };
            // Every model of a file, its levels and its coats: what is made of nothing is made again.
            let kept = |session: &Session| {
                let renderer = &session.game.painter.renderer;
                let made = renderer.model_names().into_iter().filter(|name| {
                    shipped
                        .iter()
                        .any(|(file, _)| file.strip_suffix(".vmsh").is_some_and(|file| name.contains(file)))
                });
                made.map(|name| (Arc::as_ptr(&renderer.shared_model(&name).unwrap()), name))
                    .collect::<Vec<_>>()
            };
            let mut fresh = load().unwrap();
            let (first, sum, last) = seen(&mut fresh);
            let Some(first) = drew(first) else { return };
            let last = last.unwrap();
            let mut session = load().unwrap();
            let _ = seen(&mut session);
            let (models, decoded) = (kept(&session), super::super::meshes::model_pictures_decoded());
            for _ in 0..2 {
                #[cfg(feature = "luau")]
                let code = session.game.scripts.host().bytecode();
                session.reset().unwrap();
                #[cfg(feature = "luau")]
                assert!(
                    code.is_some() && session.game.scripts.host().bytecode() == code,
                    "{fixture}: its scripts"
                );
                let (again, again_sum, again_last) = seen(&mut session);
                assert!(again.unwrap() == first, "{fixture}: its first picture");
                assert_eq!(again_sum, sum, "{fixture}");
                assert!(again_last.unwrap() == last, "{fixture}: its picture at step 30");
            }
            assert_eq!(
                super::super::meshes::model_pictures_decoded(),
                decoded,
                "{fixture}: a picture was decoded again"
            );
            assert!(kept(&session) == models, "{fixture}: a model was made again");
        }
    }
}

/// A 2D game's pictures are whole in it too: an atlas with its pages and frames, a picture with
/// its normal map.
#[test]
fn a_game_loaded_again_has_its_atlases_frames_and_its_normal_maps() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    for (fixture, project) in
        [("atlas", "game.toml"), ("flipbook", "game.toml"), ("lights2d", "normals.toml")]
    {
        let (shipped, _) = exported_as(fixture, project);
        *PAGE.lock().unwrap() = shipped;
        let mut session = Session::from_reader_keeping(Path::new(project), page, |_, _| None, None).unwrap();
        let seen = |session: &mut Session| {
            let first = session.picture();
            (0..30).for_each(|_| session.step().unwrap());
            (first, session.checksum(), session.picture())
        };
        let (first, sum, last) = seen(&mut session);
        let Some(first) = drew(first) else { return };
        let last = last.unwrap();
        for _ in 0..2 {
            session.reset().unwrap();
            let (again, again_sum, again_last) = seen(&mut session);
            assert!(again.unwrap() == first, "{fixture}: its first picture");
            assert_eq!(again_sum, sum, "{fixture}");
            assert!(again_last.unwrap() == last, "{fixture}: its picture at step 30");
        }
    }
}

/// A page's picture whose models' pictures arrive while it plays comes to the very bytes of
/// one that had them all, and on the way each picture is seen one level finer at a time.
#[test]
fn a_picture_that_arrives_sharpens_a_level_at_a_time_to_what_it_would_have_been() {
    // The second's are on a model bent by its joints, whose paint holds them too.
    for fixture in ["viewmodel", "retarget"] {
        arrives_and_sharpens(fixture);
    }
}

fn arrives_and_sharpens(fixture: &str) {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (shipped, later) = exported(fixture);
    assert!(later.len() >= 2, "{later:?}");
    let started = |waiting: &[String]| {
        *PAGE.lock().unwrap() = shipped.iter().filter(|(name, _)| !waiting.contains(name)).cloned().collect();
        let mut session =
            Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).unwrap();
        for _ in 0..40 {
            session.step().unwrap();
        }
        session
    };
    let Some(whole) = drew(started(&[]).picture()) else { return };
    let mut session = started(&later);
    let small = session.picture().unwrap();
    assert!(small != whole, "a small level is not the picture");
    session.draw_as_played().unwrap();
    for name in &later {
        let file = shipped.iter().find(|(known, _)| known == name).unwrap().clone();
        PAGE.lock().unwrap().push(file);
        session.file_changed(Path::new(name), std::time::SystemTime::now()).unwrap();
    }
    // Every level each picture is seen at, in turn, until all are as fine as they are.
    let mut seen: std::collections::BTreeMap<usize, Vec<u8>> = std::collections::BTreeMap::new();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        session.draw_as_played().unwrap();
        let levels = &session.game.painter.arriving;
        for one in &levels.sharpening {
            let seen = seen.entry(one.entry).or_default();
            if seen.last() != Some(&one.at) {
                seen.push(one.at);
            }
        }
        if levels.ledger.all_here() && levels.sharpening.is_empty() {
            break;
        }
        assert!(std::time::Instant::now() < until, "{:?} is still to come", levels.waiting());
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(seen.len(), later.len(), "{seen:?}");
    for (entry, levels) in &seen {
        let from = session.game.painter.arriving.ledger.entries[*entry].size.0.ilog2() as u8 - 6;
        assert_eq!(*levels, (1..from).rev().collect::<Vec<_>>(), "from 64 pixels, one finer at a time");
    }
    assert!(
        session.picture().unwrap() == whole,
        "{fixture}: with everything here it is the whole game's picture"
    );
}

/// A model's level of detail that arrives while a page plays is drawn once its pictures are on
/// the device, and they go there in the frames' own turns: no frame waits for them all. One
/// picture read back has the whole of it at once, and is the picture of a game that had it.
#[test]
fn a_level_of_detail_that_arrives_is_drawn_once_its_pictures_are_there() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = std::env::temp_dir().join(format!("frost-levels-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("art")).unwrap();
    let gun =
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/viewmodel/art/pistol.glb"));
    let gun = gun.unwrap();
    // Far enough for its level to be drawn.
    let files = [
        ("game.toml", &b"space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [160, 90]\n"[..]),
        (
            "scene.toml",
            b"[camera]\nTransform = { z = 60 }\nCamera = { fov = 30 }\n\
              [air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n\
              [gun]\nMesh = { file = \"art/gun.glb\" }\n",
        ),
        ("art/gun.glb", &gun),
        ("art/gun.lod1.glb", &gun),
    ];
    for (name, bytes) in files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
    let (shipped, later) = exported(folder.to_str().unwrap());
    std::fs::remove_dir_all(&folder).unwrap();
    let level = "art/gun.lod1.glb.vmsh";
    // The model's own pictures are here: what is on its way is the level.
    assert!(later.iter().any(|name| name == level), "{later:?}");
    let later = [level.to_owned()];
    let started = |waiting: &[String]| {
        *PAGE.lock().unwrap() = shipped.iter().filter(|(name, _)| !waiting.contains(name)).cloned().collect();
        Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).unwrap()
    };
    let Some(whole) = drew(started(&[]).picture()) else { return };
    let decoded = super::super::meshes::model_pictures_decoded;
    let arrives = |session: &mut Session| {
        session.draw_as_played().unwrap();
        *PAGE.lock().unwrap() = shipped.clone();
        session.file_changed(Path::new(&later[0]), std::time::SystemTime::now()).unwrap();
        assert_eq!(session.game.painter.arriving.unpainted.len(), 1, "its pictures are to come");
    };
    let mut session = started(&later);
    arrives(&mut session);
    let pictures = session.game.painter.arriving.unpainted[0].2.len();
    assert!(pictures >= 2, "{pictures}");
    let mut landed = Vec::new();
    while !session.game.painter.arriving.unpainted.is_empty() {
        assert!(landed.len() < 10_000, "{landed:?}");
        let had = decoded();
        session.draw_as_played().unwrap();
        landed.push(decoded() - had);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(landed.iter().sum::<usize>(), pictures);
    assert!(landed.iter().all(|landed| *landed <= SWAPS), "{landed:?}");
    assert!(session.picture().unwrap() == whole);
    let mut read = started(&later);
    arrives(&mut read);
    assert!(read.picture().unwrap() == whole);
    assert!(read.game.painter.arriving.unpainted.is_empty(), "a picture read back waits for all");
}

#[test]
fn a_picture_two_models_share_is_kept_as_the_first_to_name_it_says() {
    // The rings' model and the stripes' name one picture, and one of the two asks for its
    // levels to keep its cover (a cutoff of a half: 128).
    let shared = |covers: &'static str| {
        move |name: &str, bytes: Vec<u8>| {
            if !name.ends_with(".gltf") {
                return bytes;
            }
            let text = String::from_utf8(bytes).unwrap().replace("\"stripes.png\"", "\"rings.png\"");
            let asked = "\"alphaMode\": \"MASK\", \"extras\": {\"coverage\": true}, \"pbrMetallicRoughness\"";
            match name == covers {
                true => text.replace("\"pbrMetallicRoughness\"", asked).into_bytes(),
                false => text.into_bytes(),
            }
        }
    };
    for stream in ["", "reach = 600"] {
        for (covers, kept) in [("art/rings.gltf", 128), ("art/stripes.gltf", 0)] {
            let session = game("finer", stream, shared(covers));
            let levels = &session.game.painter.arriving;
            let at = levels.ledger.entries.iter().position(|entry| entry.name == "art/rings.png").unwrap();
            let Due::Beside(_, _, cutoff) = &levels.from[at].due else { panic!("it is beside its models") };
            assert_eq!(*cutoff, kept, "[stream] {stream}: {covers} asks for it");
            assert_eq!(levels.ledger.entries[at].whole, stream.is_empty() || kept > 0);
        }
    }
}

#[test]
#[cfg(all(feature = "basis", feature = "protocol"))]
fn a_ktx2_picture_with_fewer_levels_than_its_size_has_is_drawn_from_the_first_frame() {
    use frost_assets::blocks::{make_levels, Kind, Made};
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // 512 pixels a side, so its levels of 128 and smaller begin at its third.
    let rgba: Vec<u8> =
        (0..512 * 512).flat_map(|at| [(at % 512 / 2) as u8, (at / 1024) as u8, 90, 255]).collect();
    let texture = Texture::made(512, 512, rgba, true, 0);
    let Made::Blocks(file) = make_levels(&texture, Kind::Colour, frost_assets::Faithful::Any).unwrap() else {
        panic!("blocks hold a gradient")
    };
    for levels in [1u32, 2, 3] {
        // The file's own number of levels, the largest first in its list of them.
        let mut file = file.clone();
        file[40..44].copy_from_slice(&levels.to_le_bytes());
        let edit = |name: &str, bytes: Vec<u8>| if name == "art/rings.png" { file.clone() } else { bytes };
        let mut played = game("finer", "reach = 600", edit);
        let Some(()) = drew(played.draw_as_played()) else { return };
        let first = drew(game("finer", "reach = 600", edit).capture()).unwrap();
        assert!(drew(played.capture()).unwrap().png == first.png, "{levels} levels: another picture");
    }
}

#[test]
#[cfg(all(feature = "basis", feature = "protocol"))]
fn a_shot_of_pictures_in_blocks_is_the_same_first_and_after_others() {
    use frost_assets::blocks::{make_levels, Kind, Made};
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // The pictures beside the boards at half their side, in blocks: a quarter of the bytes
    // they are taken to be until they are read.
    let made = std::cell::RefCell::new(std::collections::BTreeMap::<String, Vec<u8>>::new());
    let blocks = |name: &str, bytes: Vec<u8>| {
        if !name.ends_with(".png") {
            return bytes;
        }
        let mut made = made.borrow_mut();
        let make = || {
            let (width, height, rgba) = super::super::atlases::decoded(&bytes).unwrap();
            let whole = Texture::made(width, height, rgba, true, 0);
            let half = Texture::made(width / 2, height / 2, whole.mips[0].clone(), true, 0);
            match make_levels(&half, Kind::Colour, frost_assets::Faithful::Any).unwrap() {
                Made::Blocks(file) => file,
                other => panic!("{other:?}"),
            }
        };
        made.entry(name.to_owned()).or_insert_with(make).clone()
    };
    // Room for the floors as pixels and one picture's levels in blocks, not three's.
    let stream = "reach = \"all\"\nmemory = \"all\"\ndevice = 600000";
    let levels = |session: &Session| {
        let ledger = &session.game.painter.arriving.ledger;
        assert!(ledger.settled() && ledger.device_bytes() <= ledger.device);
        ledger.entries.iter().map(|entry| (entry.blocks, entry.have)).collect::<Vec<_>>()
    };
    let mut fresh = game("finer", stream, blocks);
    let Some(first) = drew(fresh.capture()) else { return };
    let held = levels(&fresh);
    assert!(held.iter().any(|(_, level)| *level > 0), "the budget holds them whole: {held:?}");
    assert!(drew(fresh.capture()).unwrap().png == first.png, "the second is another");
    assert_eq!(levels(&fresh), held);
    let mut after = game("finer", stream, blocks);
    for _ in 0..150 {
        after.step_recorded().unwrap();
        after.draw_as_played().unwrap();
    }
    after.seek(0).unwrap();
    assert!(drew(after.capture()).unwrap().png == first.png, "after a flight it is another");
    assert_eq!(levels(&after), held);
}

/// A thing with fur the game spawns at step 60. An export that notes the coats of the recorded
/// run has the coat before it is seen; one that does not shows the thing without it and grows
/// it in the next frames; and a picture read back has it at once, the same bytes in all three.
#[test]
fn a_coat_the_recorded_run_shows_is_grown_before_it_is_seen() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = std::env::temp_dir().join(format!("frost-coats-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let files = [
        (
            "game.toml",
            "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"come.luau\"]\nmodels = [\"pom.shape.toml\"]\n\
             replay = { steps = 80, checksum = \"0000000000000000\" }\n[window]\nsize = [160, 90]\n",
        ),
        (
            "scene.toml",
            "[camera]\nTransform = { y = 0.2, z = 3 }\nCamera = { fov = 30 }\n\
             [air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n\
             [floor]\nTransform = { y = -1, sx = 9, sy = 0.1, sz = 9 }\nMesh = { file = \"box\" }\n",
        ),
        (
            "come.luau",
            "function step()\nstate.n = (state.n or 0) + 1\nif state.n == 60 then\n\
             spawn({ Transform = {}, Mesh = { file = \"pom.shape.toml\" }, Fur = { length = 0.1 } })\nend\nend\n",
        ),
        ("pom.shape.toml", "[part.pom]\nsphere = [0.4, 0.4, 0.4]\ncolor = 0xc88a50\n"),
    ];
    for (name, text) in files {
        std::fs::write(folder.join(name), text).unwrap();
    }
    let native = Session::load(&folder.join("game.toml")).unwrap();
    let mut shipped: Vec<(String, Vec<u8>)> =
        files.map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec())).into();
    let (later, text) = native.later_files(&mut shipped);
    assert!(later.is_empty() && native.coats_file().unwrap() == text, "{text}");
    assert_eq!(text.matches("file = \"pom.shape.toml\"").count(), 1, "{text}");
    std::fs::remove_dir_all(&folder).unwrap();

    let there = |session: &Session| {
        session.game.painter.renderer.model_names().iter().any(|name| name == "pom.shape.toml#fur")
    };
    let step = |session: &mut Session, steps: usize| (0..steps).for_each(|_| session.step().unwrap());
    let started = |noted: bool| {
        let mut files = shipped.clone();
        files.extend(noted.then(|| (crate::later::FILE.to_owned(), text.clone().into_bytes())));
        *PAGE.lock().unwrap() = files;
        Session::from_reader_keeping(Path::new("game.toml"), page, |_, _| None, None).unwrap()
    };
    // A picture read back, of a game that drew nothing before it.
    let mut still = started(false);
    step(&mut still, 60);
    let Some(whole) = drew(still.picture()) else { return };

    let mut noted = started(true);
    noted.draw_as_played().unwrap();
    assert!(!there(&noted), "the first picture waits for no coat of a later moment");
    // As many frames as a slow machine needs.
    let frames = (1..10_000).find(|_| {
        noted.draw_as_played().unwrap();
        there(&noted)
    });
    assert!(frames.is_some(), "{} coats", text.matches("[[coat]]").count());
    step(&mut noted, 60);
    assert!(noted.picture().unwrap() == whole);

    let mut unsaid = started(false);
    unsaid.draw_as_played().unwrap();
    step(&mut unsaid, 60);
    unsaid.draw_as_played().unwrap();
    assert!(!there(&unsaid), "no frame grows a coat whole");
    let grown = (1..10_000).any(|_| {
        unsaid.draw_as_played().unwrap();
        there(&unsaid)
    });
    assert!(grown && unsaid.picture().unwrap() == whole);

    // A picture read back in the middle of it.
    let mut read = started(false);
    read.draw_as_played().unwrap();
    step(&mut read, 60);
    read.draw_as_played().unwrap();
    assert!(read.picture().unwrap() == whole);
}
