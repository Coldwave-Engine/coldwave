//! The web build's sound, in a real browser: a page starts sounds after a key press, its
//! music is held, let go and faded as the desktop's mixer does it, and a page opened with
//! `?mute` makes none. Like `web.rs`, these run only with `FROST_WEB_TESTS=1`.

mod browser;

use browser::*;

#[test]
fn pong_s_sounds_are_started_by_the_browser_s_audio_after_a_key_press_and_dropped_before_one() {
    if !web_allowed(
        "pong_s_sounds_are_started_by_the_browser_s_audio_after_a_key_press_and_dropped_before_one",
    ) {
        return;
    }
    let folder = scratch("web_sound");
    let out = folder.join("site");
    let game = fixture("pong").join("game.toml");
    // What the game asks for in its first 400 steps, from a run with no window.
    let native =
        frost().args(["run", "--headless", "--steps", "400", "--sounds"]).arg(&game).output().unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    let printed = String::from_utf8(native.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    // "sound: step 112 play sounds/hit.wav 1 1.03" is "play sounds/hit.wav 1 1.03" on the page.
    let asked: Vec<&str> = printed
        .lines()
        .filter_map(|line| line.strip_prefix("sound: step ")?.split_once(' ').map(|(_, request)| request))
        .collect();
    assert_eq!(asked.len(), 5, "{printed}");

    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    println!("{}", String::from_utf8(export.stdout).unwrap());
    // Fetched by the page, which reads the sounds out of what it fetched: no sound is
    // played in the first frame, so they are fetched while the game plays.
    assert!(exported(&out, "sounds/hit.wav"));

    let (port, reports) = serve(out.clone());
    for (backend, gesture) in [("gl", true), ("gpu", true), ("gl", false)] {
        let pressed = if gesture { "&gesture=1" } else { "" };
        let url = format!(
            "http://127.0.0.1:{port}/?backend={backend}&size=960x540&hold=400&report=/report{pressed}"
        );
        let _browser = Browser::open(&url, folder.join(format!("chrome-{backend}-{gesture}")));
        let report = reports
            .recv_timeout(Duration::from_secs(60))
            .unwrap_or_else(|_| panic!("the {backend} page never reported"));
        let holding = format!("frost_player: holding at step 400 checksum {checksum}");
        assert!(report.lines.lines().any(|line| line == holding), "{backend} printed:\n{}", report.lines);
        let heard: Vec<&str> = report.sounds.lines().collect();
        println!("pong {backend} gesture {gesture}: sound is {heard:?}");
        match gesture {
            // Every sound was decoded, and each request made a buffer source that was
            // started: the same requests, in the same order, as the run with no window.
            true => {
                assert_eq!((heard[0], heard[2]), ("ready", "4 decoded"), "{heard:?}");
                assert_eq!(heard[3..], asked, "{backend}");
            }
            // No key was pressed: no audio context was made and the sounds were dropped.
            false => assert_eq!(heard, ["locked", "no context", "0 decoded"]),
        }
    }
}

/// Holding the music, letting it go on, fading it and fading it out reach the browser's audio as the
/// same requests, in the same order, as a run with no window makes. The game's Ogg
/// Vorbis sounds are decoded by the engine and not by the browser, and what the page is
/// handed is, bit for bit, what a desktop decodes.
#[test]
fn music_is_held_let_go_and_faded_by_the_browser_s_audio_as_asked() {
    if !web_allowed("music_is_held_let_go_and_faded_by_the_browser_s_audio_as_asked") {
        return;
    }
    let folder = scratch("web_music");
    let out = folder.join("site");
    let game = fixture("music").join("game.toml");
    let native =
        frost().args(["run", "--headless", "--steps", "60", "--sounds"]).arg(&game).output().unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    let printed = String::from_utf8(native.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    let (steps, asked): (Vec<&str>, Vec<&str>) =
        printed.lines().filter_map(|line| line.strip_prefix("sound: step ")?.split_once(' ')).unzip();
    assert_eq!(
        asked,
        [
            "music theme.ogg 0.8 1",
            "play blip.wav 0.5 1 -0.5",
            "play blip.wav 0.5 2 1",
            "fade 0.25 0.5",
            "play tune.ogg 0.5 1",
            "play blip.wav 0.1 1",
            "play blip.wav 0.2 1",
            "play blip.wav 0.2 1",
            "play blip.wav 0.2 1",
            "play blip.wav 0.2 1",
            "effects 0.5",
            "pause",
            "play blip.wav 1 1",
            "resume",
            "fade 1 0",
            "stop 0.05"
        ],
        "{printed}"
    );
    // Each sound the page was handed: its length in moments and a hash of its samples,
    // which `a_file_is_poured_in_parts_that_are_the_whole_of_it_in_order` in frost_audio
    // finds for the same files decoded on this machine.
    let given = ["given theme.ogg 485100 b5ac08bf", "given tune.ogg 44100 13c45327"];
    // What the run sounds like on a desktop: the left and right of 48,000 moments.
    let wav = folder.join("native.wav");
    let taped =
        frost().args(["run", "--headless", "--steps", "60", "--wav"]).arg(&wav).arg(&game).output().unwrap();
    assert!(taped.status.success(), "{}", String::from_utf8_lossy(&taped.stderr));
    let native: Vec<f32> = fs::read(&wav).unwrap()[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|sample| f32::from(i16::from_le_bytes(*sample)) / 32768.0)
        .collect();

    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let url = format!(
            "http://127.0.0.1:{port}/?backend={backend}&size=320x180&hold=60&report=/report&gesture=1&tape={}",
            steps.join(",")
        );
        let _browser = Browser::open(&url, folder.join(format!("chrome-{backend}")));
        // The page reports twice: the held picture with what its sound did, and the tape.
        let next = || {
            reports
                .recv_timeout(Duration::from_secs(60))
                .unwrap_or_else(|_| panic!("the {backend} page never reported"))
        };
        let (mut report, mut tape) = (next(), next());
        if report.backend == "tape" {
            std::mem::swap(&mut report, &mut tape);
        }
        let holding = format!("frost_player: holding at step 60 checksum {checksum}");
        assert!(report.lines.lines().any(|line| line == holding), "{backend} printed:\n{}", report.lines);
        let heard: Vec<&str> = report.sounds.lines().collect();
        println!("music {backend}: sound is {heard:?}");
        assert_eq!((heard[0], heard[2]), ("ready", "3 decoded"), "{heard:?}");
        assert_eq!(heard[3..], [asked.as_slice(), &given].concat(), "{backend}");
        same_sound(backend, &native, &tape.png);
    }
}

/// `?mute`: the page an editor shows from elsewhere, which cannot mute it from outside.
/// It opens no audio at all, so the game asks for its sounds and nothing is heard, and
/// it plays the same game to the same checksum.
#[test]
fn a_muted_page_opens_no_sound_and_plays_the_same_game() {
    if !web_allowed("a_muted_page_opens_no_sound_and_plays_the_same_game") {
        return;
    }
    let folder = scratch("web_mute");
    let out = folder.join("site");
    let game = fixture("music").join("game.toml");
    let native = frost().args(["run", "--headless", "--steps", "60"]).arg(&game).output().unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    let printed = String::from_utf8(native.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out.clone());
    let url =
        format!("http://127.0.0.1:{port}/?backend=gl&size=320x180&hold=60&report=/report&gesture=1&mute");
    let _browser = Browser::open(&url, folder.join("chrome"));
    let report = reports.recv_timeout(Duration::from_secs(60)).expect("the muted page never reported");
    let holding = format!("frost_player: holding at step 60 checksum {checksum}");
    assert!(report.lines.lines().any(|line| line == holding), "printed:\n{}", report.lines);
    // Its sound: muted, no audio context, nothing decoded, nothing started.
    let heard: Vec<&str> = report.sounds.lines().collect();
    assert_eq!(heard, ["muted", "no context", "0 decoded"], "{heard:?}");
}

/// Requires the sound a page made of a run, by its browser's audio with no device, to
/// be the sound `frost run --wav` wrote: the same requests at the same moments through
/// the page's code and through the desktop's mixer. `tape` is 32-bit floats, left and
/// right, each from -1 to 1. The two are not the same arithmetic. The file is rounded
/// to 16 bits (0.00003), which is all the difference in most steps. A browser starts a
/// track that was held on a whole moment of it, where the mixer may stand between two;
/// where a gain starts to move the mixer is one moment ahead; and the browser decodes
/// and resamples a WAV file (the blip of step 30) better than the mixer's straight
/// lines do. Measured in Chrome: 0.0080 at most, in the blip, and 0.0005 at most from
/// the blip's end to after the music was let go.
fn same_sound(backend: &str, native: &[f32], tape: &[u8]) {
    const NEAR: f32 = 0.01;
    const HOLD: f32 = 0.001;
    let web: Vec<f32> = tape.as_chunks::<4>().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect();
    assert_eq!(web.len(), native.len(), "{backend}: 60 steps of 800 moments, left and right");
    let apart = |from: usize, to: usize| {
        let pairs = native[from * 1600..to * 1600].iter().zip(&web[from * 1600..to * 1600]);
        pairs.map(|(native, web)| (native - web).abs()).fold(0.0, f32::max)
    };
    let by_step: Vec<String> = (0..60).map(|step| format!("{:.5}", apart(step, step + 1))).collect();
    println!(
        "music {backend}: the tape is at most {:.5} from the desktop's; by step: {}",
        apart(0, 60),
        by_step.join(" ")
    );
    assert!(apart(0, 60) <= NEAR, "{backend}: {} apart", apart(0, 60));
    // The music is held in step 30 (the blip over it is done by step 33) and let go in step 45.
    let (held, let_go) = (apart(33, 44), apart(44, 49));
    assert!(held <= HOLD && let_go <= HOLD, "{backend}: {held} while held, {let_go} around the letting go");
}

#[test]
fn effect_loops_and_a_crossfade_match_the_native_tape_in_both_browsers() {
    if !web_allowed("effect_loops_and_a_crossfade_match_the_native_tape_in_both_browsers") {
        return;
    }
    same_tape(&scratch("web_loops"), &fixture("loops").join("game.toml"));
}

/// One channel on the page is the mixer's: the loops fixture, its loops to the left and
/// the right of its music, asked for one channel at step 40, for two at 130 and for one
/// again at 190, is the desktop's tape in both browsers.
#[test]
fn everything_summed_to_one_channel_matches_the_native_tape_in_both_browsers() {
    if !web_allowed("everything_summed_to_one_channel_matches_the_native_tape_in_both_browsers") {
        return;
    }
    let folder = scratch("web_mono");
    let game = folder.join("game");
    fs::create_dir(&game).unwrap();
    for file in fs::read_dir(fixture("loops")).unwrap().map(|file| file.unwrap().path()) {
        if file.is_file() {
            fs::copy(&file, game.join(file.file_name().unwrap())).unwrap();
        }
    }
    let script = fs::read_to_string(game.join("loops.luau")).unwrap();
    let asks = "    if state.n == 40 or state.n == 190 then sound.mono(true) end\n    if state.n == 130 then sound.mono(false) end\nend\n";
    assert!(script.ends_with("\nend\n"), "{script}");
    fs::write(game.join("loops.luau"), script.strip_suffix("end\n").unwrap().to_owned() + asks).unwrap();
    same_tape(&folder, &game.join("game.toml"));
}

/// Holds what both browsers' audio makes of a game's 240 steps to the desktop's tape of
/// them, within 0.01 at every sample.
fn same_tape(folder: &Path, game: &Path) {
    let out = folder.join("site");
    let wav = folder.join("native.wav");
    let run = frost()
        .args(["run", "--headless", "--steps", "240", "--sounds", "--wav"])
        .arg(&wav)
        .arg(game)
        .output()
        .unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8(run.stdout).unwrap();
    let steps: Vec<&str> = printed
        .lines()
        .filter_map(|line| line.strip_prefix("sound: step ")?.split_once(' ').map(|p| p.0))
        .collect();
    let native: Vec<f32> = fs::read(wav).unwrap()[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|n| f32::from(i16::from_le_bytes(*n)) / 32768.0)
        .collect();
    let export = frost().args(["export", "web"]).arg(game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out);
    for backend in ["gl", "gpu"] {
        let url = format!(
            "http://127.0.0.1:{port}/?backend={backend}&hold=240&report=/report&gesture=1&tape={}",
            steps.join(",")
        );
        let _browser = Browser::open(&url, folder.join(format!("chrome-{backend}")));
        let next = || reports.recv_timeout(Duration::from_secs(60)).expect("loop tape reported");
        let (mut picture, mut tape) = (next(), next());
        if picture.backend == "tape" {
            std::mem::swap(&mut picture, &mut tape);
        }
        let web: Vec<f32> = tape.png.as_chunks::<4>().0.iter().map(|n| f32::from_le_bytes(*n)).collect();
        assert_eq!(native.len(), web.len());
        let difference = native.iter().zip(&web).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(difference < 0.01, "{backend} loop tape differs by {difference}");
        assert!(web.iter().all(|n| n.abs() < 1.0));
    }
}
