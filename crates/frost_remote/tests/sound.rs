//! Sound through a session. Nothing here needs a sound device or opens one: a session
//! with no window writes down what the game asked to be heard and plays nothing, which
//! is what a test or an agent checks.

mod common;

use std::path::Path;

use common::{fixtures, send};
use frost_core::SoundRequest;
use frost_remote::{Changed, Dialect, RemoteError, Server, Session, Trust};
use serde_json::{json, Value};

/// A WAV file: mono, 8 bits, 8000 samples a second, of this many samples.
fn wav_file(samples: u32) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(8000u32.to_le_bytes());
    file.extend(8000u32.to_le_bytes());
    file.extend(b"\x01\0\x08\0data");
    file.extend(samples.to_le_bytes());
    file.extend(vec![128; samples as usize]);
    file
}

/// A game with one script and the sounds `a.wav` and `sfx/b.wav`.
fn game(script: &str) -> Vec<(String, Vec<u8>)> {
    let project = "scene = \"s.toml\"\nscripts = [\"play.luau\"]\nsounds = [\"a.wav\", \"sfx/b.wav\"]\n";
    vec![
        ("game.toml".into(), project.into()),
        ("s.toml".into(), "[dot]\nTransform = { x = 1, y = 1 }\n".into()),
        ("play.luau".into(), script.into()),
        ("a.wav".into(), wav_file(80)),
        ("sfx/b.wav".into(), wav_file(8)),
    ]
}

fn load(script: &str) -> Result<Session, RemoteError> {
    Session::from_files(Path::new("game.toml"), game(script))
}

#[test]
fn pong_asks_for_its_sounds_at_the_same_steps_every_run_and_its_checksum_is_what_it_was() {
    let game = fixtures().join("../pong/game.toml");
    let mut session = Session::load(&game).unwrap();
    // A game's sounds are listed after its scripts: a script's file is still its script's,
    // and a sound's file is nobody's script.
    assert_eq!(session.script_file(&game.with_file_name("pong.luau")), Some("pong.luau"));
    assert_eq!(session.script_file(&game.with_file_name("sounds/win.wav")), None);
    assert_eq!(session.sounds(), ["sounds/hit.wav", "sounds/wall.wav", "sounds/point.wav", "sounds/win.wav"]);
    assert_eq!(session.silent(), None, "no window, so no output was opened or wanted");
    for _ in 0..2124 {
        session.step_recorded().unwrap();
    }
    // The checksum of the match before Pong had sounds: asking for one changes nothing.
    assert_eq!(format!("{:016x}", session.checksum()), "c9017ffb53a25238");

    let requests = session.sound_requests();
    assert_eq!(requests.len(), 27);
    let play = |name: &str, volume, pitch| SoundRequest::Play {
        name: name.to_owned(),
        volume,
        pitch,
        pan: 0.0,
        player: None,
    };
    assert_eq!(requests[0], (112, play("sounds/hit.wav", 1.0, 1.03)));
    assert_eq!(requests[1], (128, play("sounds/wall.wav", 0.6, 1.0)));
    assert_eq!(requests[3], (277, play("sounds/point.wav", 1.0, 1.0)));
    assert_eq!(requests[26], (2117, play("sounds/win.wav", 1.0, 1.0)));
    let count = |wanted: &str| {
        requests
            .iter()
            .filter(|(_, request)| matches!(request, SoundRequest::Play { name, .. } if name == wanted))
            .count()
    };
    assert_eq!(
        ["hit", "wall", "point", "win"].map(|name| count(&format!("sounds/{name}.wav"))),
        [11, 10, 5, 1],
        "six points were played: five end with the point sound and the last with the win"
    );

    // The same list over the protocol.
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let reply =
        send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"audio.requests","params":{"since":2082}}"#);
    assert_eq!(
        reply["result"],
        json!({
            "step": 2124,
            "made": 27,
            "music": null,
            "sounds": ["sounds/hit.wav", "sounds/wall.wav", "sounds/point.wav", "sounds/win.wav"],
            "requests": [
                {"step": 2082, "request": "play", "name": "sounds/wall.wav", "volume": 0.6000000238418579, "pitch": 1.0, "pan": 0.0, "seconds": null},
                {"step": 2117, "request": "play", "name": "sounds/win.wav", "volume": 1.0, "pitch": 1.0, "pan": 0.0, "seconds": null},
            ],
        })
    );
}

#[test]
fn every_kind_of_request_is_written_down_with_its_step_and_a_reset_starts_the_list_again() {
    let script = r#"
sound.volume(0.5)
music.play("a.wav", { volume = 0.25 })
local steps = 0
function step(dt)
    steps += 1
    if steps == 2 then
        sound.play("sfx/b.wav", { volume = 0.5, pitch = 2 })
        sound.effects(0.75)
        sound.mono(true)
        music.stop(0.5)
        music.pause()
        music.resume()
        music.volume(0.5, 1.5)
    end
end
"#;
    let session = load(script).unwrap();
    let loading =
        [(0, SoundRequest::Volume(0.5)), (0, SoundRequest::Music { name: "a.wav".to_owned(), volume: 0.25 })];
    assert_eq!(session.sound_requests(), loading, "what a script asks for as it loads is step 0");

    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let mut call = |method: &str, params: Value| {
        send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    };
    let before = call("game.info", json!({}))["result"]["checksum"].clone();
    call("game.step", json!({"steps": 3}));
    let heard = call("audio.requests", json!({}));
    assert_eq!(heard["result"]["made"], heard["result"]["requests"].as_array().unwrap().len());
    assert_eq!(
        heard["result"]["requests"],
        json!([
            {"step": 0, "request": "volume", "name": null, "volume": 0.5, "pitch": null, "pan": null, "seconds": null},
            {"step": 0, "request": "music", "name": "a.wav", "volume": 0.25, "pitch": null, "pan": null, "seconds": null},
            {"step": 2, "request": "play", "name": "sfx/b.wav", "volume": 0.5, "pitch": 2.0, "pan": 0.0, "seconds": null},
            {"step": 2, "request": "effects", "name": null, "volume": 0.75, "pitch": null, "pan": null, "seconds": null},
            {"step": 2, "request": "mono", "name": null, "volume": null, "pitch": null, "pan": null, "seconds": null, "on": true},
            {"step": 2, "request": "stop", "name": null, "volume": null, "pitch": null, "pan": null, "seconds": 0.5},
            {"step": 2, "request": "pause", "name": null, "volume": null, "pitch": null, "pan": null, "seconds": null},
            {"step": 2, "request": "resume", "name": null, "volume": null, "pitch": null, "pan": null, "seconds": null},
            {"step": 2, "request": "fade", "name": null, "volume": 0.5, "pitch": null, "pan": null, "seconds": 1.5},
        ])
    );
    assert_eq!(call("audio.requests", json!({"since": 3}))["result"]["requests"], json!([]));

    call("game.reset", json!({}));
    let again = call("audio.requests", json!({}));
    assert_eq!(again["result"]["requests"].as_array().unwrap().len(), 2, "only what loading asked for");
    assert_eq!(call("game.info", json!({}))["result"]["checksum"], before, "sound is not in the checksum");
}

#[test]
fn the_latest_256_requests_are_kept() {
    let mut session = load("function step(dt) for i = 1, 100 do sound.play(\"a.wav\") end end").unwrap();
    for _ in 0..3 {
        session.step().unwrap();
    }
    let requests = session.sound_requests();
    assert_eq!((requests.len(), requests[0].0, requests[255].0), (256, 1, 3));
    assert_eq!(requests.iter().filter(|(step, _)| *step == 1).count(), 56, "the oldest 44 were let go");
}

#[test]
fn a_sound_that_was_not_loaded_is_refused_whether_or_not_anything_can_be_heard() {
    let mut session = load("function step(dt) sound.play(\"a.wav\") sound.play(\"c.wav\") end").unwrap();
    let refused = session.step().unwrap_err();
    assert_eq!(
        refused.to_string(),
        "E0421: a script asked for the sound \"c.wav\", which was not loaded with the game. Did you mean \"a.wav\"? Loaded: a.wav, sfx/b.wav. A sound is loaded when the project file lists it under `sounds`; fix the name in the script, or list the file there if it is another sound. See `frost reference sound.play`."
    );
    assert_eq!(session.sound_requests().len(), 1, "what was asked for before it is kept");
    // With no name near it, the file is to be listed.
    let mut session = load("function step(dt) sound.play(\"sfx/boom.wav\") end").unwrap();
    let refused = session.step().unwrap_err().to_string();
    assert!(
        refused.contains("loaded with the game. Loaded: a.wav, sfx/b.wav.")
            && refused.contains("add \"sfx/boom.wav\" there"),
        "{refused}"
    );

    let loading = load("music.play(\"theme.wav\")").err().unwrap();
    assert_eq!(loading.code(), "E0421");
}

#[test]
fn an_ogg_file_is_a_sound_and_one_longer_than_ten_seconds_can_only_be_the_music() {
    let music = fixtures().join("../music");
    let game = |script: &str| {
        let project =
            "scene = \"s.toml\"\nscripts = [\"play.luau\"]\nsounds = [\"theme.ogg\", \"tune.ogg\"]\n";
        let files = vec![
            ("game.toml".to_owned(), project.into()),
            ("s.toml".to_owned(), "[dot]\nTransform = { x = 1, y = 1 }\n".into()),
            ("play.luau".to_owned(), script.into()),
            ("theme.ogg".to_owned(), std::fs::read(music.join("theme.ogg")).unwrap()),
            ("tune.ogg".to_owned(), std::fs::read(music.join("tune.ogg")).unwrap()),
        ];
        Session::from_files(Path::new("game.toml"), files)
    };
    let mut session =
        game("music.play(\"theme.ogg\")\nfunction step(dt) sound.play(\"tune.ogg\") end").unwrap();
    assert!(session.ogg(), "a player for it is built with the decoder");
    session.step().unwrap();
    assert_eq!(session.sound_requests().len(), 2);
    // The short one can be the music too.
    game("music.play(\"tune.ogg\")").unwrap();

    let refused = game("sound.play(\"theme.ogg\")").err().unwrap();
    assert_eq!(
        refused.to_string(),
        "E0430: a script asked `sound.play` or `sound.loop` for \"theme.ogg\", an Ogg file 11 seconds long. One longer than 10 seconds is decoded as it plays and can only be the music: start it with `music.play`, or cut it to 10 seconds or less, or save it as a WAV file, which is played whole at any length. See `frost reference music.play`."
    );
    assert!(!load("").unwrap().ogg());
}

#[test]
fn sound_files_that_are_missing_or_cannot_be_played_are_errors_that_name_the_file() {
    let with = |name: &str, bytes: Option<&[u8]>| {
        let mut files = game("");
        files.retain(|(file, _)| file != name);
        files.extend(bytes.map(|bytes| (name.to_owned(), bytes.to_vec())));
        Session::from_files(Path::new("game.toml"), files).err().unwrap()
    };
    let gone = with("sfx/b.wav", None);
    assert!(matches!(&gone, RemoteError::Read { path, .. } if path == Path::new("sfx/b.wav")), "{gone}");

    let mp3 = with("a.wav", Some(b"ID3\x03\0\0\0\0"));
    assert_eq!((mp3.code(), mp3.file()), ("E0901", Some(Path::new("a.wav"))));
    assert_eq!(
        mp3.to_string(),
        "E0901: a.wav cannot be played as a sound: it is not a WAV file that can be read: it does not start as a WAV file does. Save the sound again as a WAV file (16-bit PCM is the usual kind)."
    );
    // What starts as an Ogg file is read as one, whatever its name.
    let ogg = with("a.wav", Some(b"OggS\0\x02\0\0"));
    assert_eq!((ogg.code(), ogg.file()), ("E0903", Some(Path::new("a.wav"))));
    assert_eq!(
        ogg.to_string(),
        "E0903: a.wav cannot be played as a sound: it is not an Ogg Vorbis file that can be read: it does not start as an Ogg Vorbis file does. Save the sound again as Ogg Vorbis (not Opus, which also comes in .ogg files), or as a WAV file."
    );
    let mut surround = wav_file(8);
    surround[22] = 6;
    let surround = with("a.wav", Some(&surround));
    assert_eq!(surround.code(), "E0902");
    assert!(surround
        .to_string()
        .starts_with("E0902: a.wav cannot be played as a sound: it holds 6 channels,"));

    // A check finds every bad sound, beside whatever else is wrong.
    let mut files = game("function step(dt) end");
    files[3].1 = b"RIFF".to_vec();
    files[4].1 = b"ID3".to_vec();
    let mut good = game("function step(dt) end");
    good.push(("other/game.toml".into(), Vec::new()));
    let session = Session::from_files(Path::new("game.toml"), good).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    for (name, bytes) in files {
        server.session().put_file(&name, bytes);
    }
    let found = send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"game.check"}"#);
    let problems: Vec<_> = found["result"]["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| (problem["code"].as_str().unwrap(), problem["file"].as_str().unwrap()))
        .collect();
    assert_eq!(problems, [("E0901", "a.wav"), ("E0901", "sfx/b.wav")]);
}

/// A sound is only heard: a changed one is taken in place and the game goes on; one that
/// does not read is refused, the game and its sound as they were. (An Ogg file that
/// becomes long enough to be streamed, which `sound.play` refuses, loads the game again.)
#[test]
fn a_changed_sound_file_is_taken_in_place() {
    let mut session = load("function step(dt) sound.play(\"a.wav\") end").unwrap();
    session.step().unwrap();
    let stood = (session.steps(), session.checksum(), session.sound_requests().len());
    session.put_file("a.wav", wav_file(16));
    let changed = session.file_changed(Path::new("a.wav"), std::time::SystemTime::now());
    assert_eq!(changed, Ok(Changed::Swapped("a.wav".to_owned())));
    assert_eq!((session.steps(), session.checksum(), session.sound_requests().len()), stood);
    session.put_file("a.wav", b"RIFF".to_vec());
    let refused = session.file_changed(Path::new("a.wav"), std::time::SystemTime::now()).unwrap_err();
    assert!(refused.to_string().contains("a.wav"), "{refused}");
    assert_eq!((session.steps(), session.checksum(), session.sound_requests().len()), stood);
}

/// A browser holds every sound decoded, so a long one in a game meant for a browser is
/// warned of by a check, with what it costs. A desktop streams it: no `[web]`, no warning.
#[test]
fn a_check_warns_of_a_sound_over_three_minutes_in_a_game_with_a_web_table() {
    let files = |seconds: u32, web: &str| {
        let project = format!("scene = \"s.toml\"\nsounds = [\"music/long.wav\"]\n{web}");
        vec![
            ("game.toml".to_owned(), project.into_bytes()),
            ("s.toml".to_owned(), b"[dot]\nTransform = { x = 1, y = 1 }\n".to_vec()),
            ("music/long.wav".to_owned(), wav_file(8000 * seconds)),
        ]
    };
    let problems =
        |seconds, web| Session::from_files(Path::new("game.toml"), files(seconds, web)).unwrap().problems();
    let found = problems(181, "[web]\naccent = 0xffec27\n");
    assert_eq!(found.len(), 1, "{found:?}");
    let warning = &found[0];
    assert_eq!((warning.error, warning.code.as_str()), (false, "W0437"));
    assert_eq!(warning.file_in(Path::new("")).as_deref(), Some("music/long.wav"));
    assert!(
        warning.message.starts_with(
            "W0437 music/long.wav: this sound is 3 min 1 s long, and the project has a `[web]` table. In a browser every sound is decoded whole when the game loads, and this one is about 6 MB of the tab's memory"
        ),
        "{}",
        warning.message
    );
    assert_eq!(problems(180, "[web]\n"), [], "three minutes is not over three minutes");
    // The game's name under `[web]` only is its own warning, at the project file.
    let named = problems(180, "[web]\ntitle = \"Long\"\n");
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!((named[0].error, named[0].code.as_str()), (false, "W0439"));
    assert_eq!(named[0].file_in(Path::new("")).as_deref(), Some("game.toml"));
    assert_eq!(problems(181, ""), [], "a game with no `[web]` table is not held to a browser's limits");
}

#[test]
fn a_taped_run_that_sums_over_full_scale_is_a_warning_with_how_much_and_where() {
    // Both sounds at their loudest: each sample is 127 of 128, and two of them at once
    // are nearly twice what can be played.
    let script = r#"
local steps = 0
function step(dt)
    steps += 1
    if steps == 3 then sound.play("a.wav", { volume = 0.5 }) end
    if steps == 5 then
        sound.play("a.wav")
        sound.play("sfx/b.wav")
    end
end
"#;
    let mut files = game(script);
    for (_, file) in files.iter_mut().filter(|(name, _)| name.ends_with(".wav")) {
        file[44..].fill(255);
    }
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    assert_eq!((session.taped_peak(), session.taped_too_loud()), (None, None), "nothing is taped unasked");
    session.tape_sound();
    for _ in 0..4 {
        session.step().unwrap();
    }
    let peak = session.taped_peak().unwrap();
    assert!((peak - 0.5 * 127.0 / 128.0).abs() < 1e-3, "{peak}");
    assert_eq!(session.taped_too_loud(), None, "half of full scale is no warning");
    for _ in 0..3 {
        session.step().unwrap();
    }
    // b.wav is 8 moments at 8,000 a second, which is 48 of the tape's.
    let warning = session.taped_too_loud().unwrap();
    assert!(
        warning.starts_with(
            "W0438 the sound of this run is over full scale in 48 of its moments (48,000 a second), first in step 5, and 1.98 times full scale at its loudest."
        ),
        "{warning}"
    );
}

/// A game that plays `sfx/b.wav` every third step, starts the music at step 4, pauses it
/// at 8 and resumes it at 11. It counts in `state`, which a snapshot puts back.
const EVERY_THIRD: &str = r#"
function step(dt)
    state.n = (state.n or 0) + 1
    if state.n % 3 == 0 then sound.play("sfx/b.wav") end
    if state.n == 4 then music.play("a.wav") end
    if state.n == 8 then music.pause() end
    if state.n == 11 then music.resume() end
end
"#;

fn requested(session: &Session) -> Vec<u64> {
    session.sound_requests().iter().map(|(step, _)| *step).collect()
}

#[test]
fn a_game_put_back_has_the_requests_and_the_music_it_had_then() {
    let mut server = Server::new(load(EVERY_THIRD).unwrap(), Dialect::Protocol, Trust::Write);
    let mut call = |method: &str, params: Value| {
        let reply = send(
            &mut server,
            &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string(),
        );
        assert!(reply.get("error").is_none(), "{method}: {reply}");
        reply["result"].clone()
    };
    call("game.step", json!({"steps": 5}));
    let then = call("audio.requests", json!({}));
    let id = call("game.snapshot", json!({}))["id"].clone();
    call("game.step", json!({"steps": 7}));
    let later = call("audio.requests", json!({}));
    assert_eq!(later["music"], json!({"name": "a.wav", "since": 4, "paused": false}), "{later}");
    // Put back to step 5 with no step after it: what was asked after 5 was asked in a
    // future the game left, and the music is as it was at 5.
    call("game.restore", json!({"id": id}));
    let back = call("audio.requests", json!({}));
    assert_eq!(
        (&back["requests"], &back["made"], &back["music"]),
        (&then["requests"], &then["made"], &then["music"])
    );
    assert_eq!(back["music"], json!({"name": "a.wav", "since": 4, "paused": false}));
    // Played on to 12, every request is there once, as the first time.
    call("game.step", json!({"steps": 7}));
    assert_eq!(call("audio.requests", json!({})), later);
}

#[test]
fn the_music_playing_is_said_after_its_start_has_left_the_latest_256() {
    let script = r#"
local steps = 0
function step(dt)
    steps += 1
    if steps == 1 then music.play("a.wav") end
    for i = 1, 200 do sound.play("sfx/b.wav") end
    if steps == 4 then music.pause() end
    if steps == 5 then music.stop(0) end
end
"#;
    let mut session = load(script).unwrap();
    assert_eq!(session.music(), None, "none before it is asked for");
    for _ in 0..3 {
        session.step().unwrap();
    }
    assert!(!requested(&session).contains(&1), "the start is no longer among the latest 256");
    assert_eq!(session.music(), Some(("a.wav", 1, false)));
    session.step().unwrap();
    assert_eq!(session.music(), Some(("a.wav", 1, true)), "paused");
    session.step().unwrap();
    assert_eq!(session.music(), None, "stopped");
}

#[test]
fn a_restore_that_is_refused_leaves_the_requests_and_the_music_as_they_are() {
    // The thing made at step 8 is not there at step 5, so a change to it cannot be made
    // again there: the restore is refused and the game stays at step 10.
    let script = r#"
function step(dt)
    state.n = (state.n or 0) + 1
    if state.n % 3 == 0 then sound.play("sfx/b.wav") end
    if state.n == 2 then music.play("a.wav") end
    if state.n == 8 then
        spawn("Transform", { name = "late" })
        music.stop()
    end
end
"#;
    let mut server = Server::new(load(script).unwrap(), Dialect::Protocol, Trust::Write);
    let mut call = |method: &str, params: Value| {
        send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    };
    call("game.step", json!({"steps": 5}));
    let id = call("game.snapshot", json!({}))["result"]["id"].clone();
    call("game.step", json!({"steps": 5}));
    let set = json!({"entity": "late", "component": "Transform", "field": "x", "value": 3});
    assert!(call("world.set", set).get("error").is_none());
    let before = call("audio.requests", json!({}))["result"].clone();
    assert_eq!((&before["made"], &before["music"]), (&json!(5), &Value::Null), "{before}");

    let refused = call("game.restore", json!({"id": id, "again": true}));
    assert!(refused.get("error").is_some(), "{refused}");
    assert_eq!(call("audio.requests", json!({}))["result"], before);
}

/// The loudest sample of the last `steps` steps on the tape (16 bits, two sides, 800
/// moments a step).
#[cfg(feature = "tape")]
fn loudest(session: &Session, steps: usize) -> u16 {
    let file = session.taped_sound().unwrap();
    let last = &file[file.len() - steps * 800 * 4..];
    last.chunks(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]]).unsigned_abs()).max().unwrap()
}

#[cfg(feature = "tape")]
#[test]
fn music_turned_down_after_the_snapshot_is_heard_in_the_game_put_back() {
    // The volumes are not in the latest requests for long, and a track started again at
    // the volume of the future the game left would be silent here.
    let script = r#"
function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 1 then music.play("a.wav") end
    if state.n == 8 then
        music.volume(0)
        sound.volume(0)
    end
end
"#;
    let mut files = game(script);
    files[3].1[44..].fill(228);
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.tape_sound();
    let play = |session: &mut Session, steps: usize| (0..steps).for_each(|_| session.step().unwrap());
    play(&mut session, 5);
    assert!(loudest(&session, 1) > 0, "the music is heard");
    let (id, _) = session.snapshot().unwrap();
    play(&mut session, 25);
    assert_eq!(loudest(&session, 1), 0, "turned all the way down");
    session.restore(id).unwrap();
    play(&mut session, 2);
    assert!(loudest(&session, 1) > 0, "put back to step 5, the music is as loud as it was then");
    // And it is turned down again when the game comes to step 8 again.
    play(&mut session, 25);
    assert_eq!(loudest(&session, 1), 0);
}

/// The last `steps` steps on the tape as moments: left and right, 16 bits each.
#[cfg(feature = "tape")]
fn sides(session: &Session, steps: usize) -> Vec<[i16; 2]> {
    let file = session.taped_sound().unwrap();
    let last = file[file.len() - steps * 800 * 4..].as_chunks::<4>().0;
    last.iter().map(|m| [i16::from_le_bytes([m[0], m[1]]), i16::from_le_bytes([m[2], m[3]])]).collect()
}

#[cfg(feature = "tape")]
#[test]
fn a_sound_all_the_way_left_is_the_same_on_both_sides_of_the_tape_with_mono_on_and_as_it_was_with_none() {
    // A loop at the far left; `MONO` is what the game says of one channel, and when.
    let script = |mono: &str| {
        format!(
            "function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 1 then state.hum = sound.loop(\"a.wav\", {{ pan = -1 }}) end
    {mono}
end
"
        )
    };
    let taped = |mono: &str| {
        let mut files = game(&script(mono));
        files[3].1[44..].fill(228);
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        session.tape_sound();
        session
    };
    let play = |session: &mut Session, steps: usize| (0..steps).for_each(|_| session.step().unwrap());
    let (mut plain, mut off) = (taped(""), taped("if state.n == 1 then sound.mono(false) end"));
    let mut asked =
        taped("if state.n == 4 then sound.mono(true) end if state.n == 12 then sound.mono(false) end");
    // Never asked, the sound is on the left alone, and saying "off" writes the same bytes.
    play(&mut plain, 8);
    play(&mut off, 8);
    play(&mut asked, 8);
    assert!(sides(&plain, 1).iter().all(|[left, right]| *left > 0 && *right == 0));
    assert!(plain.taped_sound().unwrap() == off.taped_sound().unwrap());
    // Asked, both sides are the same, each half of what the left was (to the rounding).
    for ([left, right], [was, _]) in sides(&asked, 1).into_iter().zip(sides(&plain, 1)) {
        assert!(left == right && (i32::from(left) * 2 - i32::from(was)).abs() <= 2, "{left} {right} {was}");
    }
    assert_eq!(asked.checksum(), plain.checksum(), "what is heard is not in the world");
    // Switched off again, the tape is as it is with none; and the game put back to when
    // it was on is one channel again.
    let (id, _) = asked.snapshot().unwrap();
    play(&mut plain, 8);
    play(&mut asked, 8);
    assert_eq!(sides(&asked, 1), sides(&plain, 1));
    asked.restore(id).unwrap();
    play(&mut asked, 2);
    assert!(sides(&asked, 1).iter().all(|[left, right]| left == right && *left > 0));
}
