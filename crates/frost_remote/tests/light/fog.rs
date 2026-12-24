//! The light lamps give the fog they stand in (`Light.fog`): on the twin as on the device,
//! before a surface, a see-through one and nothing at all, and asked for by a scene, a script
//! or neither in words. In a flat mirror: `tests/mirror.rs`.
use super::*;

/// The scene with each of its lamps lighting the fog: a point, another and a spot.
fn lamps() -> String {
    let mut scene = SCENE.to_owned();
    for (lamp, fog) in [("range = 5 }", 1.0), ("range = 4 }", 0.5), ("inner = 12, outer = 22 }", 2.0)] {
        assert_eq!(scene.matches(lamp).count(), 1);
        scene = scene.replace(lamp, &format!("{}, fog = {fog} }}", lamp.trim_end_matches(" }")));
    }
    scene
}

#[test]
fn a_pixel_behind_fog_that_lamps_light_is_the_device_s_within_the_lit_bound() {
    let ground = "haze = 3, fog = 0.3, fog_height = 2 }";
    for fog in [
        "[mist]\nFog = { color = 0x183040, density = 0.09 }".to_owned(),
        format!("[sky]\nSky = {{ time = 19, turn = 180, haze_far = 40, {ground}"),
        format!("[sky]\nSky = {{ look = \"clear\", time = 18.2, {ground}"),
    ] {
        let Some(found) = grid(&format!("{}\n{fog}\n", lamps())) else { return };
        assert!(found.kinds.contains("fog_light"), "{fog}: {:?}", found.kinds);
        assert!(found.words.iter().any(|word| word.starts_with("fog_light the fog before this point")));
    }
}

/// The same looked at with no perspective, where every ray goes one way from a place of its own.
#[test]
fn a_pixel_seen_with_no_perspective_behind_lit_fog_is_the_device_s_too() {
    let turned = std::f64::consts::FRAC_PI_8.sin_cos();
    let eye =
        json!({"at": [0, 5, 5], "turn": [-turned.0, 0, 0, turned.1], "ortho": 6, "near": 0.1, "far": 30});
    let scene = format!("{}\n[mist]\nFog = {{ color = 0x183040, density = 0.09 }}\n", lamps());
    let Some(found) = grid_seen(&scene, "", eye) else { return };
    assert!(found.kinds.contains("fog_light"), "{:?}", found.kinds);
}

/// Forty lamps in the fog: those past the strongest light it as the sixteen do.
#[test]
fn lamps_past_the_strongest_light_the_fog_too() {
    let mut scene = String::from(
        "[cam]\nTransform = { x = 0, y = 5, z = 9, turn = { x = -32 } }\nCamera = { fov = 60 }\n\n[floor]\nTransform = { x = 0, y = -0.1, z = -2, sx = 24, sy = 0.1, sz = 20 }\nMesh = { file = \"art/crate.gltf\" }\n\n[mist]\nFog = { color = 0x101820, density = 0.06 }\n\n[dusk]\nLight = { kind = \"ambient\", color = 0x8090a0, energy = 0.1 }\n",
    );
    for i in 0..40 {
        let (x, z) = ((i % 8) as f32 * 2.6 - 9.1, (i / 8) as f32 * -2.9 + 2.0);
        scene += &format!(
            "\n[lamp{i}]\nTransform = {{ x = {x}, y = 0.9, z = {z} }}\nLight = {{ kind = \"point\", color = 0xffb060, energy = 1.5, range = 2.6, fog = 1 }}\n"
        );
    }
    let Some(found) = grid(&scene) else { return };
    assert!(found.kinds.contains("fog_light"), "{:?}", found.kinds);
}

/// The first picture of `scene`, after a step of `script` where there is one: rows of RGBA.
pub(super) fn picture(scene: &str, script: Option<&str>) -> Option<Vec<u8>> {
    let scripts = if script.is_some() { "scripts = [\"main.luau\"]\n" } else { "" };
    let project = format!(
        "space = \"3d\"\nscene = \"s.toml\"\n{scripts}\n[window]\nsize = [320, 180]\nbackground = 0x000000\n"
    );
    let mut files = vec![("game.toml", project), ("s.toml", scene.to_owned())];
    files.extend(script.map(|script| ("main.luau", script.to_owned())));
    let files = files.into_iter().map(|(name, text)| (name.to_owned(), text));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    if script.is_some() {
        let stepped = ask(&mut server, "game.step", json!({}));
        assert!(stepped["error"].is_null(), "{stepped}");
    }
    let answer = ask(&mut server, "frame.capture", json!({}));
    if answer["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return None;
    }
    Some(decode(&unbase64(answer["result"]["png"].as_str().unwrap_or_else(|| panic!("{answer}")))).2)
}

fn red(picture: &[u8], x: usize, y: usize) -> i32 {
    i32::from(picture[(y * 320 + x) * 4])
}

/// The most two pictures are apart, in levels.
pub(super) fn apart(one: &[u8], other: &[u8]) -> i32 {
    one.iter().zip(other).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).max().unwrap()
}

/// How many pixels are lighter than black.
fn lit(picture: &[u8]) -> usize {
    picture.chunks(4).filter(|pixel| pixel[0] > 0).count()
}

/// A lamp in black fog before an eye that looks level at it, so all that is lit is the fog.
const ALONE: &str = "[cam]\nTransform = { y = 1.5, z = 6 }\nCamera = { fov = 50 }\n[mist]\nFog = { color = 0x000000, density = 0.12 }\n[lamp]\nTransform = { y = 1.5 }\nLight = { kind = \"point\", color = 0xffa050, energy = 6, range = 3, fog = 2 }\n";

/// A black pane or wall across the view at `z`.
fn wall(z: f32, more: &str) -> String {
    format!("[wall]\nTransform = {{ y = 1.5, z = {z}, sx = 90, sy = 90, sz = 0.1 }}\nMesh = {{ file = \"box\", tint = 0x000000 }}\n{more}")
}

#[test]
fn the_fog_glows_before_nothing_as_before_a_far_wall_and_stops_at_a_near_one() {
    let Some(open) = picture(ALONE, None) else { return };
    // Brightest at the lamp and none past its reach.
    assert!(red(&open, 160, 90) > red(&open, 200, 90) + 20 && red(&open, 200, 90) > 20);
    assert_eq!(red(&open, 5, 5), 0);
    let walled = picture(&(ALONE.to_owned() + &wall(-20.0, "")), None).unwrap();
    assert!(lit(&open) > 5000, "{}", lit(&open));
    assert!(apart(&open, &walled) <= 1, "a wall past its reach is as nothing: {}", apart(&open, &walled));
    // Half the lamp's reach is behind a wall at its middle, all of it behind one before it.
    let half = picture(&(ALONE.to_owned() + &wall(-0.05, "")), None).unwrap();
    assert!((20..red(&open, 200, 90)).contains(&red(&half, 200, 90)), "{}", red(&half, 200, 90));
    let hidden = picture(&(ALONE.to_owned() + &wall(3.2, "")), None).unwrap();
    assert_eq!(lit(&hidden), 0, "nothing glows before a wall nearer than its reach");
}

#[test]
fn a_see_through_pane_dims_the_glow_behind_it_and_not_the_glow_before_it() {
    let clear = "Opacity = { alpha = 0.5 }\n";
    let Some(open) = picture(ALONE, None) else { return };
    // A black pane past the lamp's reach leaves the light before it as it was; one before it
    // dims it as it dims a wall: by half at each of the box's two sides.
    let behind = picture(&(ALONE.to_owned() + &wall(-3.2, clear)), None).unwrap();
    assert!(apart(&open, &behind) <= 1, "{}", apart(&open, &behind));
    let before = picture(&(ALONE.to_owned() + &wall(3.2, clear)), None).unwrap();
    for x in [120, 160, 200] {
        let (whole, seen) = (red(&open, x, 90), red(&before, x, 90));
        assert!((seen * 4 - whole).abs() <= 4, "({x}, 90): {seen} of {whole}");
    }
}

#[test]
fn a_script_that_never_names_it_draws_what_a_scene_that_says_so_does() {
    let dark = ALONE.replace(", fog = 2 }", " }");
    let built = "local part = \"Li\" .. \"ght\"\nfunction step()\n    set(find(\"lamp\"), part, \"f\" .. \"og\", 2)\nend\n";
    let said = "function step()\n    set(find(\"lamp\"), \"Light\", \"fog\", 2)\nend\n";
    let Some(open) = picture(ALONE, Some("function step() end\n")) else { return };
    for script in [built, said] {
        let shown = picture(&dark, Some(script)).unwrap();
        assert_eq!(apart(&open, &shown), 0, "{script}");
    }
    let never = picture(&dark, Some("function step() end\n")).unwrap();
    assert_eq!(lit(&never), 0, "a lamp that does not ask lights no fog");
}
