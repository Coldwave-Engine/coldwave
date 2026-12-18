//! Quality that adapts (`[tiers] adapt`): a player draws in a tier the game names
//! while the card is behind. Only the picture follows: the world, its checksum and what a
//! script reads back are the game's at every tier, a game that does not ask has nothing to
//! step through, and a tier the game asks for itself ends it.

use std::path::Path;

use frost_core::Display;
use frost_remote::Session;

/// A crate on a lit floor that a script turns, keeping what it reads of the display.
const SCENE: &str = r#"
[cam]
Transform = { x = 0, y = 2, z = 6, turn = { x = -15 } }
Camera = { fov = 50 }

[box]
Transform = { x = 0, y = 0.5, z = 0 }
Mesh = { file = "art/crate.gltf" }

[sun]
Light = { kind = "sun", color = 0xffffff, energy = 2, shadows = true }

[air]
Light = { kind = "ambient", color = 0x404040, energy = 1 }
"#;

const TURNS: &str = "function step(dt)\n  local box = find(\"box\")\n  set(box, \"Transform\", \"x\", get(box, \"Transform\", \"x\") + 0.01)\n  state.tier = frame.tier() or \"none\"\n  state.fps, state.scale = frame.fps(), frame.scale()\nend\n";

const TIERS: &str = "\n[render]\nmsaa = 4\nbloom = {}\n\n[tiers]\nadapt = [\"medium\", \"low\"]\n\n[tiers.low]\nfps = 30\nscale = 0.5\nmsaa = 1\nbloom = false\nshadows = false\n\n[tiers.medium]\nmsaa = 1\n";

fn game(more: &str, script: &str) -> Result<Session, String> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let project = format!("space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"main.luau\"]\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\n{more}");
    let files = [
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("main.luau".to_owned(), script.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
    ];
    Session::from_files(Path::new("game.toml"), files).map_err(|error| error.to_string())
}

#[test]
fn the_tiers_to_adapt_through_are_named_best_first_and_a_game_that_does_not_ask_has_none() {
    let session = game(TIERS, TURNS).unwrap();
    // Tiers count by name (low 1, medium 2); the order is the key's.
    assert_eq!(session.adapt_tiers(), [2, 1]);
    assert_eq!((session.tier_name(2), session.tier_name(1)), (Some("medium"), Some("low")));
    let bare = game(&TIERS.replace("[tiers]\nadapt = [\"medium\", \"low\"]\n", ""), TURNS).unwrap();
    assert!(bare.adapt_tiers().is_empty(), "off unless the game asks");
    for (wrong, said) in [
        ("[\"high\"]", "names `high`, which is not a tier of this file"),
        ("[]", "names no tier"),
        ("[\"low\", \"low\"]", "names `low` twice"),
        ("true", "tiers.adapt"),
    ] {
        let text = TIERS.replace("[\"medium\", \"low\"]", wrong);
        let error = game(&text, TURNS).err().unwrap_or_else(|| panic!("{wrong} was read"));
        assert!(error.contains(said), "{wrong}: {error}");
    }
}

#[test]
fn the_world_and_what_a_script_reads_are_the_same_at_every_tier_and_only_the_picture_follows() {
    let mut asked = game(TIERS, TURNS).unwrap();
    let mut adapted = game(TIERS, TURNS).unwrap();
    for step in 0..120u64 {
        // Every tier and back, the way a player steps them.
        if step % 30 == 0 {
            let tier = [2, 1, 2, 0][(step / 30) as usize];
            assert!(adapted.adapt(tier));
        }
        asked.step().unwrap();
        adapted.step().unwrap();
        assert_eq!(asked.checksum(), adapted.checksum(), "step {}", step + 1);
        assert_eq!(asked.displayed(), adapted.displayed(), "a script reads what the game asked");
    }
    // What is drawn: the tier's keys over what is asked.
    assert!(adapted.adapt(1));
    assert_eq!(adapted.drawn_as(), Display { fps: 30, scale: 0.5, tier: 1 });
    assert_eq!(adapted.displayed(), Display { fps: 0, scale: 1.0, tier: 0 });
    let Ok(own) = asked.picture() else { return eprintln!("SKIPPED: no graphics adapter") };
    let low = adapted.picture().unwrap();
    assert_ne!(own, low, "the tier is drawn");
    // Back to the game as it asks: the same bytes as a game that never adapted.
    assert!(adapted.adapt(0));
    assert_eq!(adapted.drawn_as(), adapted.displayed());
    assert_eq!(adapted.picture().unwrap(), own, "drawn as before, byte for byte");
}

#[test]
fn a_tier_the_game_asks_for_itself_wins_and_ends_the_adapting_for_good() {
    let asks = "function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 10 then frame.tier(\"medium\") end\nend\n";
    let mut session = game(TIERS, asks).unwrap();
    assert!(session.adapt(1), "adapted to low");
    for _ in 0..10 {
        session.step().unwrap();
    }
    assert_eq!(session.drawn_as().tier, 2, "the game's own choice is drawn");
    assert!(session.adapt_tiers().is_empty(), "nothing to step through any more");
    assert!(!session.adapt(1), "refused");
    assert_eq!(session.drawn_as().tier, 2);
    for _ in 0..20 {
        let _ = session.step();
    }
    assert!(session.adapt_tiers().is_empty() && !session.adapt(1), "for good, after more steps");
}
