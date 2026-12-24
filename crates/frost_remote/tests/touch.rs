//! A game played on a phone by touch controls nobody wrote: `fixtures/thumbs` declares its
//! actions and keys and `profile = "phone"`, nothing more. The engine makes a stick, a
//! button and a corner button from them; thumbs on those (through the platform's finger
//! list and the play loop, as a phone gives them) play the fixture's own recording, step
//! for step, and come to the checksum it is held to.

use std::path::{Path, PathBuf};

use frost_platform::{Devices, Pointer};
use frost_remote::{Play, Session};

fn thumbs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/thumbs/game.toml")
}

/// A finger down: its id, and where it is across and down in fractions of the screen.
type Finger = (u64, f64, f64);

/// What the hand does, frame by frame: how many frames, and where each finger is (by its
/// id) in fractions of a 320 by 160 screen, the frame's own. The stick's reach is 3/16 of
/// the frame's height, so 30 pixels across or up is a full push, exactly.
fn hand() -> Vec<(u32, Vec<Finger>)> {
    let stick = (0.25, 0.75);
    let right = (stick.0 + 30.0 / 320.0, stick.1);
    let down = (stick.0, stick.1 + 30.0 / 160.0);
    vec![
        (10, vec![]),
        (6, vec![(1, stick.0, stick.1)]),
        (40, vec![(1, right.0, right.1)]),
        (3, vec![(1, right.0, right.1), (2, 0.75, 0.5)]),
        (30, vec![(1, right.0, right.1)]),
        (20, vec![(1, down.0, down.1)]),
        (5, vec![]),
        (3, vec![(3, 0.95, 0.05)]),
        (20, vec![]),
        (3, vec![(4, 0.95, 0.05)]),
        (30, vec![]),
    ]
}

/// The fixture played live by `hand`, from its first step.
fn played() -> (Session, Play) {
    let mut session = Session::load(&thumbs()).unwrap();
    let mut play = Play::new(&session).unwrap();
    let mut devices = Devices::default();
    for (frames, down) in hand() {
        for finger in devices.fingers.iter().collect::<Vec<_>>() {
            if !down.iter().any(|(id, _, _)| *id == finger.id) {
                devices.fingers.up(finger.id);
            }
        }
        for (id, x, y) in &down {
            devices.fingers.down(*id, Pointer::within(*x, *y, 1.0, 1.0).unwrap());
        }
        for _ in 0..frames {
            play.input(&mut session, devices, (320, 160));
            session.step().unwrap();
        }
    }
    (session, play)
}

#[test]
fn a_game_with_only_actions_gets_a_stick_a_button_and_a_corner_button() {
    let session = Session::load(&thumbs()).unwrap();
    let slots = session.fingers();
    let made: Vec<_> = slots
        .iter()
        .map(|slot| (slot.press.as_deref(), slot.x.as_deref(), slot.y.as_deref(), slot.stick.is_some()))
        .collect();
    assert_eq!(
        made,
        [
            (Some("pause"), None, None, false),
            (Some("jump"), None, None, false),
            (None, Some("move_x"), Some("move_y"), true),
        ]
    );
    assert!(slots.iter().all(|slot| slot.generated && slot.shown));
    assert!(session.fills(), "the phone profile fills the screen");
    assert_eq!(session.profile(), frost_remote::Profile::Phone);
}

#[test]
fn thumbs_on_the_made_controls_play_the_fixture_s_recording() {
    let (touched, play) = played();
    let recording = touched.recording();
    if std::env::var_os("FROST_PRINT_RECORDING").is_some() {
        println!("{recording}");
    }
    // The controls are drawn once a finger has touched.
    assert_eq!(play.controls(&touched).len(), 3);
    // The fixture's recording is what these thumbs gave, stretch for stretch.
    let written = std::fs::read_to_string(thumbs()).unwrap();
    let kept: String = written
        .lines()
        .skip_while(|line| !line.starts_with("recording = ["))
        .take_while(|line| !line.starts_with("[input.keys]"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(kept.trim(), recording.trim(), "the fixture's recording is the thumbs' input");
    // And played back, it comes to the same world at every step's end.
    let mut replayed = Session::load(&thumbs()).unwrap();
    for _ in 0..touched.steps() {
        replayed.step_recorded().unwrap();
    }
    assert_eq!(replayed.checksum(), touched.checksum());
    // A full push of the stick is a full push of the keys: exactly 1 across, -1 down;
    // JUMP and PAUSE are 1 while their thumbs are down.
    for held in ["move_x = 1", "move_y = -1", "jump = 1", "pause = 1"] {
        assert!(recording.contains(held), "{held} in\n{recording}");
    }
}

/// The fit policy a phone profile gives: the frame keeps its height and takes the safe
/// area's shape when the player starts (a tall frame keeps its width), and the way up is
/// the written frame's own unless `orientation` says "any". What turning the phone does
/// after that is the renderer's: the frame, whole and unstretched, in the middle of the
/// new shape (`frost_render`'s fit tests).
#[test]
fn a_phone_fills_its_shape_keeping_the_frame_s_height() {
    let session = Session::load(&thumbs()).unwrap();
    assert_eq!(session.filled(((2340, 1080), [0; 4])), (347, 160), "an iPhone on its side");
    assert_eq!(session.filled(((1600, 800), [0; 4])), (320, 160), "the frame's own shape");
    assert_eq!(session.filled(((1080, 2340), [0; 4])), (74, 160), "upright: the height is kept");
    assert_eq!(session.filled(((0, 0), [0; 4])), (320, 160), "no screen yet: the written frame");
    assert_eq!(session.orientation(), Some(true), "left out: the frame's shape, on its side");
}

/// A page knows its screen before the game is loaded, and a game loaded for it is the one
/// a player that learns it from its window makes by loading the game again: the same
/// world, now and after a reset. A game that does not fill is in its own frame.
#[test]
fn a_game_loaded_for_a_screen_is_the_one_resized_to_it() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fill");
    fn read(path: &Path) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|error| error.to_string())
    }
    for (project, screen) in [("game.toml", ((390, 844), [0, 40, 0, 20])), ("game.toml", ((0, 0), [0; 4]))] {
        let project = folder.join(project);
        let mut resized = Session::load(&project).unwrap();
        let (wide, tall) = resized.filled(screen);
        resized.resize(wide, tall).unwrap();
        let mut loaded = Session::from_reader_keeping(&project, read, |_, _| None, Some(screen)).unwrap();
        for _ in 0..2 {
            assert_eq!(loaded.frame_size(), (wide, tall));
            assert_eq!(loaded.checksum(), resized.checksum());
            loaded.step_recorded().unwrap();
            resized.step_recorded().unwrap();
            assert_eq!(loaded.checksum(), resized.checksum());
            loaded.reset().unwrap();
            resized.reset().unwrap();
        }
    }
    let plain = folder.join("../pong/game.toml");
    let own = Session::load(&plain).unwrap();
    let loaded = Session::from_reader_keeping(&plain, read, |_, _| None, Some(((390, 844), [0; 4]))).unwrap();
    assert_eq!((loaded.frame_size(), loaded.checksum()), (own.frame_size(), own.checksum()));
}
