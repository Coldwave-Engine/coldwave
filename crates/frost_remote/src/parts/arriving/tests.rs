//! What a job makes: the same bytes whichever job is done first, a level alone the level
//! the whole picture has, and a picture the cache keeps read a level at a time.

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
    let cooked = if packed { texture.to_packed_bytes() } else { texture.to_bytes() };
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
                let what = What::Whole(Held::Inside(made[*at].1.clone()), Texels::Rgba8, 0);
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
    let what = What::Run(Held::Inside(cooked), Texels::Rgba8, true);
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
    let what = What::Run(Held::Beside(file.into(), source.read_behind(file)), Texels::Rgba8, false);
    let made = make(&what, 1..u8::MAX).unwrap();
    let whole = Texture::made(32, 32, rgba, false, 0);
    assert_eq!(made.levels, whole.mips);
    assert_eq!((made.size, made.count), ((16, 16), 6));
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
