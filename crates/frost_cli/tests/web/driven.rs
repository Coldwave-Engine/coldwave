//! A page that drives the player itself: the calls a page makes and waits for
//! (`frost.drive`, `frost.replay`, `frost.advance`, `frost.reset`, `frost.seek`, `frost.checksum`),
//! in both web builds, against what `frost run` comes to natively. And the page's side of
//! the engine's own calls (`frost_platform`'s `web/seam.js`), which runs no script from
//! text: the pages here are served under a Content-Security-Policy without
//! `'unsafe-eval'`, and a refusal fails the test.

use super::browser::*;
use serde_json::{json, Value};

/// The policy the pages are given, as a tag in the page: the page's own script is in
/// the page (`'unsafe-inline'`; a site that keeps it in a file needs only `'self'`), and
/// WebAssembly is compiled (`'wasm-unsafe-eval'`). No `'unsafe-eval'`.
const POLICY: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; \
                      style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'";

/// Writes the policy into an exported page, with a line on the console for anything the
/// browser then refuses.
fn under_policy(out: &Path) {
    watched(out, true);
}

/// Has an exported page say on the console, in a line that starts `page error: `, every
/// error its scripts do not catch and every promise that fails unheard: a page that
/// names an object it never made says so here. With `policy`, the page is also given
/// [`POLICY`], and says what the browser refuses under it.
fn watched(out: &Path, policy: bool) {
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    let policy = match policy {
        true => format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}\">\n"),
        false => String::new(),
    };
    let tag = format!(
        "<meta charset=\"utf-8\">\n{policy}<script>\
         window.addEventListener('error', function (event) {{ console.log('page error: ' + event.message); }});\
         window.addEventListener('unhandledrejection', function (event) {{ console.log('page error: ' + event.reason); }});\
         document.addEventListener('securitypolicyviolation', function (event) {{ \
         console.log('refused by the policy: ' + event.violatedDirective + ' ' + event.blockedURI); }});</script>"
    );
    assert!(page.contains("<meta charset=\"utf-8\">"), "the page's head is as this test knows it");
    fs::write(out.join("index.html"), page.replacen("<meta charset=\"utf-8\">", &tag, 1)).unwrap();
}

/// What `frost run --headless --steps N` prints for a game: the world's checksum at the
/// last step and the run's.
pub(super) fn native(game: &Path, steps: u32) -> (String, String) {
    let run = frost().args(["run", "--headless", "--steps", &steps.to_string()]).arg(game).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let printed = String::from_utf8(run.stdout).unwrap();
    let line = |start: &str| {
        printed.lines().find_map(|line| line.strip_prefix(start)).unwrap_or_else(|| panic!("{printed}"))
    };
    (line("world checksum: ").to_owned(), line("run checksum: ").to_owned())
}

pub(super) use super::page::Driven;

/// The arcade fixture's recorded game, 600 steps of it, driven by the page: the page's
/// checksum is the native run's after 600 steps at once, after a reset and 600 more one
/// at a time (every step's, folded as `frost run` folds its run checksum), and after a
/// seek back to 300 and 300 more. While the page drives, no step runs by itself; and the
/// keys a page holds when it asks for a step are that step's keys, so the recording's
/// first 181 steps played as key presses are the recorded game.
#[test]
fn a_page_drives_600_steps_resets_and_seeks_to_the_native_run_s_checksums_in_both_web_builds() {
    let test = "a_page_drives_600_steps_resets_and_seeks_to_the_native_run_s_checksums_in_both_web_builds";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_driven");
    let out = folder.join("site");
    let game = fixture("arena").join("game.toml");
    let (at_600, run_600) = native(&game, 600);
    let (at_300, _) = native(&game, 300);
    let (at_181, _) = native(&game, 181);
    let (at_0, _) = native(&game, 0);

    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    for build in ["gl", "gpu"] {
        let player = fs::read_to_string(out.join(build).join("frost_player.js")).unwrap();
        assert!(!player.contains("eval("), "the {build} player's script still holds an eval");
    }
    under_policy(&out);

    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "480x270", folder.join(format!("chrome-{backend}")));
        // The game has run on its own clock since it started. From here the page drives.
        let said = page.run(
            r#"
            const wait = (ms) => new Promise((done) => setTimeout(done, ms));
            const out = { ran: frost.drive(true).step };
            await wait(400);
            out.stood = frost.drive(true).step;
            out.reset = frost.reset();
            await wait(400);
            out.still = { step: frost.drive(true).step, checksum: frost.checksum() };
            out.at600 = frost.replay(600);
            out.sum = frost.checksum();
            out.again = frost.reset();
            out.every = [frost.checksum()];
            for (let step = 0; step < 600; step++) out.every.push(frost.replay().checksum);
            out.back = frost.seek(300);
            out.on = frost.replay(300);
            out.start = frost.seek(0);
            // The recording's first 181 steps as a keyboard plays them: 90 with nothing
            // held, 91 with Space.
            frost.reset();
            frost.advance(90);
            // By the name the export had before, which a page written for it still calls.
            Module.ccall("frost_key", "number", ["string", "number"], ["Space", 1]);
            out.keyed = frost.advance(91);
            Module.ccall("player_key", "number", ["string", "number"], ["Space", 0]);
            try { frost.advance(40000); out.many = "ran"; } catch (error) { out.many = String(error); }
            out.after = frost.checksum();
            out.own = frost.drive(false).step;
            await wait(600);
            out.later = frost.drive(true).step;
            return out;
            "#,
        );
        println!(
            "{backend}: step 600 {}, step 300 {}, 601 checksums of the run, {} steps of its own in 0.6 s",
            said["at600"]["checksum"],
            said["back"]["checksum"],
            said["later"].as_u64().unwrap() - said["own"].as_u64().unwrap()
        );
        assert_eq!(said["stood"], said["ran"], "{backend}: a driven game ran steps of its own");
        assert_eq!(said["reset"], json!({ "step": 0, "checksum": at_0 }), "{backend}");
        assert_eq!(said["still"], said["reset"], "{backend}: frames passed and the game stood");
        assert_eq!(said["at600"], json!({ "step": 600, "checksum": at_600 }), "{backend}: 600 at once");
        assert_eq!(said["sum"], json!(at_600), "{backend}: frost.checksum() is the same number");
        assert_eq!(said["again"], said["reset"], "{backend}: reset from step 600");
        let every = said["every"].as_array().unwrap();
        assert_eq!(every.len(), 601);
        let mut run = frost_remote::RunSum::new();
        for world in every {
            run.add(u64::from_str_radix(world.as_str().unwrap(), 16).unwrap());
        }
        assert_eq!(format!("{:016x}", run.get()), run_600, "{backend}: the run, step by step");
        assert_eq!(every[600], json!(at_600), "{backend}: reset, then 600 again");
        assert_eq!(said["back"], json!({ "step": 300, "checksum": at_300 }), "{backend}: seek(300)");
        assert_eq!(said["on"], json!({ "step": 600, "checksum": at_600 }), "{backend}: and 300 more");
        assert_eq!(said["start"], said["reset"], "{backend}: seek(0)");
        assert_eq!(said["keyed"], json!({ "step": 181, "checksum": at_181 }), "{backend}: keys by step");
        let many = said["many"].as_str().unwrap();
        assert!(many.contains("more than the 36000 a page may ask for at once"), "{backend}: {many}");
        assert_eq!(said["after"], json!(at_181), "{backend}: what is refused moves nothing");
        assert_eq!(said["own"], 181, "{backend}");
        assert!(said["later"].as_u64().unwrap() > 181 + 10, "{backend}: its own clock runs again: {said}");
        assert_eq!(page.refused(), [""; 0], "{backend}: the policy refused something");
    }
}

/// A game that fills its window (`[window] fit = "fill"`) is live in a frame of the
/// page's shape, and its world is that frame's: its interface is anchored to the frame's
/// edges and its script reads `frame.size()`. Its recording was made in the project's
/// frame, and the frame is input: on a tall page, `frost.seek` and `frost.replay` from
/// step 0 play the recording in its own frame, to the worlds `frost run` comes to, and
/// `frost.reset()` gives the page's frame back.
#[test]
fn a_recording_plays_in_the_frame_it_was_made_in_on_a_page_of_another_shape_in_both_web_builds() {
    let test = "a_recording_plays_in_the_frame_it_was_made_in_on_a_page_of_another_shape_in_both_web_builds";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_driven_fill");
    let out = folder.join("site");
    let game = fixture("fill").join("game.toml");
    let (at_0, at_60, at_120) = (native(&game, 0).0, native(&game, 60).0, native(&game, 120).0);
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    watched(&out, false);

    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "390x844", folder.join(format!("chrome-{backend}")));
        let said = page.run(
            r#"
            frost.drive(true);
            const out = { live: frost.reset() };
            out.start = frost.seek(0);
            out.end = frost.replay(120);
            out.back = frost.seek(60);
            out.on = frost.replay(60);
            out.reset = frost.reset();
            out.again = frost.replay(120);
            out.last = frost.reset();
            return out;
            "#,
        );
        println!("{backend}: live at step 0 {}, the recording's {}", said["live"]["checksum"], at_0);
        assert_ne!(said["live"]["checksum"], json!(at_0), "{backend}: live, the page's frame is another");
        assert_eq!(said["start"], json!({ "step": 0, "checksum": at_0 }), "{backend}: seek(0)");
        assert_eq!(said["end"], json!({ "step": 120, "checksum": at_120 }), "{backend}: the recording");
        assert_eq!(said["back"], json!({ "step": 60, "checksum": at_60 }), "{backend}: seek(60)");
        assert_eq!(said["on"], json!({ "step": 120, "checksum": at_120 }), "{backend}: and 60 more");
        assert_eq!(said["reset"], said["live"], "{backend}: a reset is the live game again");
        assert_eq!(said["again"], json!({ "step": 120, "checksum": at_120 }), "{backend}: replay from 0");
        assert_eq!(said["last"], said["live"], "{backend}");
        assert_eq!(page.refused(), [""; 0], "{backend}: the page's script failed");
    }
}

/// A page's timings (`frost.frames`, `frost.profile`, `frost.timings`), in both web builds:
/// frames drawn at once on the recorded input are the recorded game (600 of them, a step
/// each, end on the native run's checksum) and come with the engine's own spans, once a
/// frame each; frames the browser asks for are timed only between `frost.profile(true)`
/// and `frost.profile(false)`, with the time from one to the next.
#[test]
fn a_page_reads_what_its_frames_took_by_the_engine_s_spans_in_both_web_builds() {
    if !web_allowed("a_page_reads_what_its_frames_took_by_the_engine_s_spans_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_timed");
    let out = folder.join("site");
    let game = fixture("arena").join("game.toml");
    let (at_600, _) = native(&game, 600);
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    under_policy(&out);
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "480x270", folder.join(format!("chrome-{backend}")));
        let said = page.run(
            r#"
            const wait = (ms) => new Promise((done) => setTimeout(done, ms));
            const out = { before: frost.timings(), shown: await frost.shown };
            await wait(300);
            out.unasked = frost.timings();
            frost.seek(0);
            out.drawn = await frost.frames(600, 1);
            out.at = frost.drive(true);
            out.alone = [frost.replay(2, false), frost.advance(1, false), frost.seek(600)];
            out.still = await frost.frames(5, 0);
            out.stood = frost.checksum();
            frost.drive(false);
            frost.profile(true);
            await wait(900);
            out.live = frost.timings();
            frost.profile(false);
            await wait(200);
            out.off = frost.timings();
            return out;
            "#,
        );
        let span = |of: &Value, name: &str| {
            of["spans"]
                .as_array()
                .unwrap()
                .iter()
                .find(|span| span["name"] == name)
                .cloned()
                .unwrap_or(Value::Null)
        };
        let drawn = &said["drawn"];
        println!("{backend}: {}", drawn["text"].as_str().unwrap_or_default());
        println!("{backend}: {}", said["live"]["text"].as_str().unwrap_or_default());
        assert_eq!(said["before"]["frames"], 0, "{backend}: nothing is timed before it is asked for");
        // The game is seen after the program is ready, at the step its first picture is of.
        let shown = &said["shown"];
        let (ready, seen) = (shown["ready_ms"].as_f64().unwrap(), shown["shown_ms"].as_f64().unwrap());
        assert!(ready > 0.0 && seen >= ready && shown["shown_step"].is_u64(), "{backend}: {shown}");
        assert_eq!(said["unasked"]["frames"], 0, "{backend}: nor kept while the game plays");
        assert_eq!(drawn["frames"], 600, "{backend}");
        assert_eq!(said["at"], json!({ "step": 600, "checksum": at_600 }), "{backend}: a step a frame");
        assert_eq!(drawn["steps"]["median"], 1, "{backend}: {drawn}");
        // Steps asked for without their checksum answer the step alone.
        let back = json!({ "step": 600, "checksum": at_600 });
        assert_eq!(said["alone"], json!([{ "step": 602 }, { "step": 603 }, back]), "{backend}");
        for name in ["step", "render.frame", "gpu.submit"] {
            let one = span(drawn, name);
            assert_eq!(one["count"], 1, "{backend}: `{name}` ran once in a frame: {drawn}");
            assert!(one["worst"].as_f64().unwrap() > 0.0, "{backend}: `{name}` took no time: {drawn}");
        }
        // A page's clock answers in steps of 0.1 ms that are not exact in binary (0.1 comes
        // back as 0.0999999996), and a span's time is rounded to one decimal: the whole is
        // held to its part within a hundredth of that step, not to the last bit.
        let whole = drawn["ms"]["median"].as_f64().unwrap();
        assert!(
            whole > 0.0 && whole + 0.001 >= span(drawn, "render.frame")["ms"].as_f64().unwrap(),
            "{backend}: {drawn}"
        );
        assert!(
            drawn["through_ms"].as_f64().unwrap() > 0.0 && drawn["gap_ms"].is_null(),
            "{backend}: {drawn}"
        );
        assert!(drawn["counters"]["draw_calls"].as_f64().unwrap() >= 1.0, "{backend}: {drawn}");
        assert!(drawn["text"].as_str().unwrap().contains("render.frame"), "{backend}: {drawn}");
        // Frames with no step asked for are pictures of a game that stands.
        assert_eq!(said["still"]["steps"]["worst"], 0, "{backend}: {}", said["still"]);
        assert_eq!(said["stood"], json!(at_600), "{backend}: drawing moved the game");
        let live = &said["live"];
        assert!(live["frames"].as_u64().unwrap() >= 5, "{backend}: {live}");
        assert!(
            live["fps"].as_f64().unwrap() > 1.0 && live["gap_ms"]["median"].as_f64().unwrap() > 0.0,
            "{backend}: {live}"
        );
        assert_eq!(span(live, "render.frame")["count"], 1, "{backend}: {live}");
        assert_eq!(said["off"]["frames"], 0, "{backend}: frost.profile(false) forgets and stops");
        assert_eq!(page.refused(), [""; 0], "{backend}: the policy refused something");
    }
}

/// The engine's own calls into the page run under the same policy: a game that saves
/// asks the page whether it keeps saves and has it keep one (`frost.keeps`, `frost.save`),
/// which were scripts the engine had the page evaluate.
#[test]
fn a_game_that_saves_plays_under_a_policy_without_unsafe_eval_in_both_web_builds() {
    if !web_allowed("a_game_that_saves_plays_under_a_policy_without_unsafe_eval_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_policy");
    let (project, out) = (folder.join("kept"), folder.join("site"));
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"k.luau\"]\nid = \"web.policy\"\n")
        .unwrap();
    fs::write(project.join("s.toml"), "").unwrap();
    let script = "function on_scene()\n    local kept = save.get(\"profile\") or { launches = 0 }\n    \
                  kept.launches += 1\n    save.set(\"profile\", kept)\n    print(\"launch \" .. kept.launches)\nend\n";
    fs::write(project.join("k.luau"), script).unwrap();
    let export = frost()
        .args(["export", "web"])
        .arg(project.join("game.toml"))
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    under_policy(&out);

    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "320x180", folder.join(format!("chrome-{backend}")));
        let said = page.run(
            r#"
            await new Promise((done) => setTimeout(done, 300));
            return { kept: String(/launches = \d+/.exec(localStorage.getItem("frost.save.web.policy.profile"))),
                     launched: frost.lines.filter((line) => line.indexOf("launch ") === 0),
                     again: frost.reset().step };
            "#,
        );
        println!("{backend}: {said}");
        assert_eq!(said["launched"], json!(["launch 1"]), "{backend}");
        assert_eq!(said["kept"], json!("launches = 1"), "{backend}: the page kept the save");
        assert_eq!(said["again"], 0, "{backend}");
        assert_eq!(page.refused(), [""; 0], "{backend}: the policy refused something");
    }
}

/// Every place in `text` where the engine's name stands: `frost` that is not inside
/// another word (`event`, `given`), in any case, with what is around it.
fn old_names(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let inside =
        |at: usize| lower[..at].chars().next_back().is_some_and(|before| before.is_ascii_lowercase());
    let around = |at: usize| {
        let (from, to) = (at.saturating_sub(24), (at + 24).min(lower.len()));
        lower.get(from..to).unwrap_or("frost").to_owned()
    };
    lower.match_indices("frost").filter(|(at, _)| !inside(*at)).map(|(at, _)| around(at)).collect()
}

/// An export with `--player-name` sends a browser none of the engine's names: the page
/// and the player's script hold no `frost` and no `coldwave`, the player's files are named
/// as asked, and the program holds neither name but for one word, the key the world keeps
/// a streamed scene's state under (`frost_stream`), which is part of a game's checksum and
/// so stays until every checksum may change. The game's own files are the game's. And the
/// player it names plays the same game: 600 recorded steps to the native checksum.
#[test]
fn an_export_with_a_player_name_sends_a_browser_none_of_the_engine_s_names() {
    if !web_allowed("an_export_with_a_player_name_sends_a_browser_none_of_the_engine_s_names") {
        return;
    }
    let folder = scratch("web_named");
    let out = folder.join("site");
    let game = fixture("arena").join("game.toml");
    let (at_600, _) = native(&game, 600);
    // Each file is named in what `--verbose` says.
    let export = frost()
        .args(["export", "web", "--player-name", "player", "--verbose"])
        .arg(&game)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let sizes = String::from_utf8(export.stdout).unwrap();
    assert!(sizes.contains("gpu/player.wasm") && sizes.contains("gl/player.js"), "{sizes}");

    assert_eq!(old_names(&fs::read_to_string(out.join("index.html")).unwrap()), [""; 0], "index.html");
    for build in ["gl", "gpu"] {
        let mut files: Vec<_> =
            fs::read_dir(out.join(build)).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        files.sort();
        assert_eq!(files, ["player.js", "player.wasm", "player.wasm.gz"], "{build}");
        let script = fs::read_to_string(out.join(build).join("player.js")).unwrap();
        assert_eq!(old_names(&script), [""; 0], "{build}/player.js");
        // The program is not text: the names are looked for as bytes, in any case.
        let program = fs::read(out.join(build).join("player.wasm")).unwrap().to_ascii_lowercase();
        let places = |name: &[u8]| -> Vec<usize> {
            program
                .windows(name.len())
                .enumerate()
                .filter(|(_, bytes)| *bytes == name)
                .map(|(at, _)| at)
                .collect()
        };
        let around =
            |at: usize| String::from_utf8_lossy(&program[at.saturating_sub(24)..at + 24]).into_owned();
        let named: Vec<String> = places(b"coldwave").into_iter().map(around).collect();
        assert_eq!(named, [""; 0], "{build}/player.wasm");
        let prefixed: Vec<String> = places(b"frost_")
            .into_iter()
            .filter(|at| !program[*at..].starts_with(b"frost_stream"))
            .map(around)
            .collect();
        assert_eq!(prefixed, [""; 0], "{build}/player.wasm");
        println!(
            "{build}: no coldwave, {} frost_ (the stream's key), {} `frost ` as a command in a message",
            places(b"frost_").len(),
            places(b"`frost ").len()
        );
    }

    under_policy(&out);
    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let profile = folder.join(format!("chrome-{backend}"));
        let mut page = Driven::open_named(port, backend, "480x270", profile, "player", "player");
        let said = page.run(
            r#"
            player.drive(true);
            player.reset();
            return { at600: player.replay(600), old: typeof window.frost,
                     lines: player.lines.filter((line) => /^player: (playing|the page drives)/.test(line)) };
            "#,
        );
        println!("{backend}: {said}");
        assert_eq!(said["at600"], json!({ "step": 600, "checksum": at_600 }), "{backend}");
        assert_eq!(said["old"], "undefined", "{backend}");
        assert_eq!(said["lines"].as_array().unwrap().len(), 2, "{backend}: {said}");
        assert_eq!(page.refused(), [""; 0], "{backend}: the policy refused something");
    }
}

/// The page an export writes runs: the arcade template's, as it is written and with no
/// policy, in both builds. Its scripts raise no error and leave no promise failed (a
/// page whose object is declared under one name and used under another raises
/// `ReferenceError` in its first lines, draws nothing, and fails here), the game starts,
/// its own clock steps it, and the page's object is whole.
#[test]
fn an_exported_page_starts_its_game_with_no_error_on_the_console_in_both_web_builds() {
    if !web_allowed("an_exported_page_starts_its_game_with_no_error_on_the_console_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_page_runs");
    let out = folder.join("site");
    let export = frost()
        .args(["export", "web"])
        .arg(fixture("arena").join("game.toml"))
        .arg("--out")
        .arg(&out)
        .output();
    let export = export.unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    // One name for the page's object, declared and used.
    let text = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(text.contains("var frost = window.frost = {") && text.contains("\"page\": frost,"), "{text}");
    watched(&out, false);

    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let mut page = Driven::open(port, backend, "480x270", folder.join(format!("chrome-{backend}")));
        let said = page.run(
            r#"
            const wait = (ms) => new Promise((done) => setTimeout(done, ms));
            const before = frost.drive(false).step;
            await wait(700);
            const calls = ["checksum", "drive", "advance", "replay", "reset", "seek", "time", "step", "file"];
            return { before: before, after: frost.drive(false).step, backend: frost.backend, started: frost.started,
                     missing: calls.filter((name) => typeof frost[name] !== "function"),
                     loader: !!document.getElementById("loader"),
                     canvas: [document.getElementById("canvas").width, document.getElementById("canvas").height] };
            "#,
        );
        println!("{backend}: {said}");
        assert_eq!(said["backend"], backend);
        assert_eq!(said["started"], true, "{backend}");
        assert_eq!(said["missing"], json!([]), "{backend}");
        assert_eq!(said["canvas"], json!([480, 270]), "{backend}");
        assert!(said["after"].as_u64().unwrap() > said["before"].as_u64().unwrap() + 10, "{backend}: {said}");
        assert_eq!(page.refused(), [""; 0], "{backend}: the page raised an error");
    }
}

/// A browser that refuses a device with the kinds of compressed pictures its adapter says
/// it has is asked again without them, and the game draws with WebGPU still: it is not
/// handed to WebGL2 for it. The page is asked for WebGPU by name, so falling back fails.
#[test]
fn a_device_refused_with_compressed_pictures_is_asked_for_again_without_them() {
    if !web_allowed("a_device_refused_with_compressed_pictures_is_asked_for_again_without_them") {
        return;
    }
    let folder = scratch("web_device_refused");
    let out = folder.join("site");
    let game = fixture("arena").join("game.toml");
    let export = frost().args(["export", "web"]).arg(game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let refusing = "\
        window.asked = [];\
        var given = GPUAdapter.prototype.requestDevice;\
        GPUAdapter.prototype.requestDevice = function (wanted) {\
          window.asked.push(wanted && wanted.requiredFeatures ? wanted.requiredFeatures.length : null);\
          if (window.asked.length === 1) return Promise.reject(new TypeError('refused by the test'));\
          return given.call(this, wanted);\
        };";
    in_another_browser(&out, refusing);

    let (port, _reports) = serve(out.clone());
    let mut page = Driven::open(port, "gpu", "480x270", folder.join("chrome-gpu"));
    let said = page.run("return { backend: frost.backend, started: frost.started, asked: window.asked };");
    println!("{said}");
    assert_eq!((&said["backend"], &said["started"]), (&json!("gpu"), &json!(true)));
    assert_eq!(said["asked"].as_array().map(Vec::len), Some(2), "refused once, then given: {said}");
    assert!(said["asked"][0].is_number() && said["asked"][1].is_null(), "then with none asked for: {said}");
}

/// The page of the export `out`, run in a browser that `script` has changed first.
fn in_another_browser(out: &Path, script: &str) {
    let page = fs::read_to_string(out.join("index.html")).unwrap();
    let head = "<meta charset=\"utf-8\">";
    assert!(page.contains(head), "the page's head is as this test knows it");
    let page = page.replacen(head, &format!("{head}\n<script>{script}</script>"), 1);
    fs::write(out.join("index.html"), page).unwrap();
}

/// A phone's WebGL2 (an iPhone's, many an Android's) cannot blend the texels of a picture of
/// 32-bit floats, which a Mac's can: the browser here is made to say so (it has no
/// `OES_texture_float_linear`), and draws the same picture, within the lit bound. The
/// physical sky's light, a rig's joints and the shadows of 2D lights are read from such
/// pictures, and were nothing there.
#[test]
fn a_browser_that_blends_no_floats_draws_the_same_picture() {
    if !web_allowed("a_browser_that_blends_no_floats_draws_the_same_picture") {
        return;
    }
    let folder = scratch("web_no_float_linear");
    for (name, game, size) in [
        ("sky", "flint/game.toml", "640x360"),
        ("rig", "retarget/game.toml", "480x270"),
        ("shadows", "lights2d/shadows.toml", "320x192"),
    ] {
        let out = folder.join(name);
        let export = ["export", "web", "--recording"];
        let export = frost().args(export).arg(fixture(game)).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        let (port, reports) = serve(out.clone());
        let mut drawn = Vec::new();
        for browser in ["mac", "phone"] {
            if browser == "phone" {
                in_another_browser(&out, "\
                    var gl = WebGL2RenderingContext.prototype, all = gl.getSupportedExtensions, one = gl.getExtension;\
                    var linear = function (name) { return /texture_float_linear/.test(name); };\
                    gl.getSupportedExtensions = function () { return all.call(this).filter(function (name) { return !linear(name); }); };\
                    gl.getExtension = function (name) { return linear(name) ? null : one.call(this, name); };");
            }
            let url = format!("http://127.0.0.1:{port}/?backend=gl&size={size}&hold=30&report=/report");
            let _browser = Browser::open(&url, folder.join(format!("chrome-{name}-{browser}")));
            let report =
                reports.recv_timeout(Duration::from_secs(60)).expect("the page reported its picture");
            fs::write(folder.join(format!("{name}-{browser}.png")), &report.png).unwrap();
            drawn.push(rgb(&report.png));
        }
        assert!(drawn[0].2.iter().any(|value| *value > 60), "{name}: a picture with something in it");
        super::bound::held("gl", &drawn[0].2, &drawn[1].2, None)
            .unwrap_or_else(|why| panic!("{name}: {why}"));
    }
}
