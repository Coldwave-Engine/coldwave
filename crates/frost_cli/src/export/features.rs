//! What a game's player is built with: the Cargo features of `frost_player` for what the
//! game uses, and nothing else.

use frost_remote::Session;

use super::csharp;

/// The player's Cargo features for this game: what it does not use it does not ship.
/// `web` is for the browser; a phone plays sound through its own device, as a desktop.
pub(super) fn features(session: &Session, backend: &str, web: bool) -> String {
    let mut features = format!("{backend},render");
    // 3D drawing: for a game with `space = "3d"` or a frame graph that draws meshes or a
    // sky, read from its project file (`Session::three`). A 2D world has none of the
    // components 3D is drawn from, so no script of a 2D game can make one.
    if session.three() {
        features.push_str(",3d");
        // Baked light: the grid each scene is lit by, read beside it (`[render] baked`,
        // `Session::bakes`), which a 3D game without it never ships.
        if session.bakes() {
            features.push_str(",baked");
        }
        // A flat mirror: its pass, its view and the reader the lit modules take it by
        // (`[render] mirror`, `Session::mirrors`), which a 3D game without it never ships.
        if session.mirrors() {
            features.push_str(",mirror");
        }
    }
    // Luau's host: a library needs it too, even with no script to take it in, and a game
    // whose scripts are all C# does not (its host comes with `csharp`, below).
    if session.scripted() {
        features.push_str(",script");
    }
    if session.uses_3d_physics() {
        features.push_str(",physics3d");
        if session.uses_3d_navigation() {
            features.push_str(",nav3d");
        }
    } else if session.uses_physics() {
        features.push_str(",physics");
    }
    if !session.sounds().is_empty() {
        // The machine's sound device on a desktop, the browser's own audio on the web.
        features.push_str(if web { ",webaudio" } else { ",audio" });
    }
    if session.ogg() {
        features.push_str(",ogg");
    }
    if session.basis() {
        features.push_str(",basis");
    }
    if session.jpeg() {
        features.push_str(",jpeg");
    }
    if session.animated() {
        features.push_str(",anim");
    }
    if session.interfaced() {
        features.push_str(",ui");
    }
    // Screens compiled from TSX (UI 2): the player runs what the compiler made.
    if session.scripts().iter().any(|script| script == frost_remote::SCREENS_SCRIPT) {
        features.push_str(",screens");
    }
    // Text styles, pixel-perfect drawing, order in a layer, a mask's cut, terrains, Aseprite
    // files taken as atlases, 2D lights,
    // their shadows (a lit game whose scenes give a thing an `Occluder`, which only then is
    // declared: in any other nothing can cast one), their normal maps (a lit game that loads
    // a picture with one beside it), specks (a game whose texts name an `Emitter` or a
    // `Burst`, which only then are declared), fur (a 3D game whose texts name `Fur`), quality
    // that adapts through the game's tiers (`[tiers] adapt`), the timings over the window, and talking with the web page.
    let (styled, pixel, ordered, masked) =
        (session.styled(), session.pixel(), session.ordered(), session.masked());
    let more = [
        (styled, ",fonts"),
        (pixel, ",pixel"),
        (ordered, ",order"),
        (masked, ",masks"),
        (session.terrained(), ",terrain"),
        (session.aseprite(), ",aseprite"),
        (session.lit(), ",lights2d"),
        (session.shadowed(), ",shadows2d"),
        (session.normaled(), ",normals2d"),
        (session.speckled(), ",specks"),
        (session.furred(), ",fur"),
        (!session.adapt_tiers().is_empty(), ",adapt"),
        (session.timings(), ",timings"),
        (session.talks(), ",page"),
    ];
    more.iter().filter(|(asked, _)| *asked).for_each(|(_, feature)| features.push_str(feature));
    // The scene reader, for a game that loads a large scene: a small one loads in
    // microseconds either way.
    if session.large_scenes() {
        features.push_str(",reader");
    }
    // A game in C# is played with its scripts compiled ahead of time.
    if session.scripts().iter().any(|script| script.ends_with(".cs")) {
        features.push_str(match (web, csharp::beside(session)) {
            // A module that asks the engine, or one beside .NET in a mixed game, is
            // answered by the player's own calls for C#.
            (true, _) if csharp::called() => ",csweb,fusion",
            (true, false) => ",fusion",
            (true, true) => ",csweb",
            // On a desktop or a phone: Fusion's machine code when it has the whole game
            // and made it (`csharp::fuse`), .NET's ahead of time otherwise.
            // A mixed game has both: its marked scripts as Fusion's, the others as .NET's.
            (false, _) if csharp::mixed() => ",csharp,fusion-native",
            (false, _) if csharp::fused() => ",fusion-native",
            (false, _) => ",csharp",
        });
    }
    // A desktop reads gamepads with a library of its own, linked only into a game that
    // binds one; in a browser the page reads them.
    let pad = |name: &String| name.starts_with("Pad");
    if !web && session.keys().iter().any(|key| pad(&key.positive) || key.negative.as_ref().is_some_and(pad)) {
        features.push_str(",pads");
    }
    // Played with other players: over UDP, or through the relay the project names, which
    // is the only way for a browser (it has no UDP).
    if session.relayed() || (!web && session.netted()) {
        features.push_str(if session.relayed() { ",net,relayed" } else { ",net" });
        // The flags of the engine's own tests (`--condition` and its kin): never in a
        // game that ships, only when a test asks.
        if std::env::var_os("FROST_NET_TEST").is_some_and(|on| on == "1") {
            features.push_str(",net-test");
        }
    }
    features
}

#[cfg(test)]
#[path = "features_tests.rs"]
mod tests;
