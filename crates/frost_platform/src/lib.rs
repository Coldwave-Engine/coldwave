//! `frost_platform` is layer 1 of Coldwave: the seam to the operating system, and to the
//! browser.
//!
//! It owns the window and its event loop, turns the keyboard into values for the game's
//! input actions, and watches files for changes. It is the only crate that depends on
//! `winit`, and no `winit` type appears in its public API, so the windowing library can be
//! swapped without touching a caller. Code that differs by operating system belongs here
//! and nowhere else: `desktop.rs` is every desktop, through `winit`, and `web.rs` is the
//! browser.
//!
//! # The window
//!
//! [`run`] opens one window and calls an [`App`] once when the window exists and then once
//! per frame, on the thread that called it, until the app or the user closes the window.
//! The loop does not wait for the display: an app that presents with vsync is paced by
//! that, and an app whose frame returns at once (a hidden window presents nothing) is
//! held to about sixty frames a second so it does not spin a processor core.
//!
//! The graphics crate draws into the window through [`Window::surface`]. What crosses
//! between the two crates is the `raw-window-handle` traits and nothing else: neither
//! crate names the other, or the other's library. See `frost_gfx` for why.
//!
//! # The web
//!
//! The web target is `wasm32-unknown-emscripten`: the one web target that builds Luau,
//! which is C++. There the same [`run`] and [`App`] work, with these differences.
//!
//! - The window is the page's `<canvas id="canvas">`, and [`run`] returns at once: the
//!   browser calls the app once per display refresh from then on. A program's `main`
//!   therefore ends while its game goes on.
//! - The page tells the engine what it needs to know by calling three exported functions:
//!   `player_resize(width, height)` with the canvas size in device pixels, `player_key(code,
//!   down)` with a `KeyboardEvent.code` (the same physical keys as [`Key`]), and
//!   `player_file_room(length)` then `player_file(name)` with a file of the game, as bytes.
//!   [`game_reader`] requests one file through that seam and consumes it immediately;
//!   [`delivered_file`] takes unsolicited changes, such as a saved script arriving in
//!   an open tab. On a desktop the function returns nothing.
//! - `player_time(rate, steps)` is how the page pauses, slows and steps the game: the
//!   program takes what was said with [`time_orders`]. On a desktop there is never any.
//! - `player_active(on)` says the page gained (1) or lost (0) focus or visibility; the
//!   app hears it as [`App::active`] at the start of the next frame.
//! - A page that reads the game or drives its clock itself asks and waits for the
//!   answer: `player_checksum()`, `player_drive(on)`, `player_step(count)`,
//!   `player_step_recorded(count)`, `player_reset()` and `player_seek(step)` each reach the
//!   program as an [`Ask`] ([`App::asked`]) and return its [`Answer`] as text.
//! - A page that reads what its frames take: `player_frame()` runs one now,
//!   `player_timed(on)` has the page told after each, and `player_timings()` returns what
//!   the program timed since it was last asked ([`App::timings`]).
//!   The functions' old names (`frost_resize` and the rest) are exported beside them
//!   unless the player is built with this crate's `neutral` feature.
//! - [`tell_page`] is the other direction: a line of text the page's script takes once a
//!   frame. Sound travels this way, to the browser's own audio. On a desktop it does
//!   nothing. [`give_page`] hands the page numbers at once, by calling its script's
//!   `frost.given`: sound the engine decoded itself travels this way.
//! - [`web_page`] is that page: it fetches the game's files, asks the browser for a WebGPU
//!   device, and loads the player built for what it got (`gpu/` or `gl/`).
//! - The link arguments the web needs (exports, memory growth, the two EGL functions
//!   `wgpu` looks for and Emscripten does not have) are this crate's too: its build script
//!   hands them to the binary as `DEP_FROST_PLATFORM_WEB_LINK_ARGS`. So is the page's side
//!   of the calls the engine makes into the page (`src/web/seam.js`, handed over as
//!   `DEP_FROST_PLATFORM_WEB_JS_LIBRARY`): imported functions, so no page needs
//!   `unsafe-eval` in its Content-Security-Policy.
//! - A panic ends the game: the web profile aborts on panic, and the page shows what was
//!   printed.
//!
//! # Phones
//!
//! On iOS and Android the window is the whole screen; a finger is the pointer, and each
//! finger is followed for the finger slots. On iOS `desktop.rs` runs as it is, through
//! `winit`. Android has a loop of its own (`android_window.rs`, over the
//! `android-activity` crate `winit` is built on there), which hears what `winit`'s does
//! not pass on: the activity destroyed. What the app is told for each thing the system
//! says of its activity is `life.rs`.
//! On iOS the program is the app's executable and its game is `game/game.toml` beside it,
//! in the app's bundle, as on a desktop. On Android it is a library androidx's
//! GameActivity loads (`android.rs`): its game is the apk's assets, handed over before
//! it starts as a web page hands its files, and what it prints goes to the system's log.
//!
//! Exporting functions and handing the canvas to the graphics crate need `unsafe`, which
//! the workspace forbids. This crate carries the workspace's lint table with `unsafe_code`
//! lowered from `forbid` to `deny`, and three files, `web.rs`, `android.rs` and `ios.rs`
//! (an iPhone's haptics), allow it. A test in `frost_cli` fails if any other file contains
//! `unsafe`.
//!
//! # Keys
//!
//! A [`Key`] is a physical key, named by what a US keyboard prints on it: `"A"` to `"Z"`,
//! `"0"` to `"9"`, `"Space"`, `"Enter"`, `"Tab"`, `"Escape"`, `"Left"`, `"Right"`, `"Up"`,
//! `"Down"`. Names are positions, so `"W"` is the same finger on every layout.
//! [`Bindings`] maps keys to a game's input actions: a button is 1 while its key is down,
//! and an axis is its positive key minus its negative key.
//!
//! `"Back"` is Android's Back ([`Key::BACK`]): handed to an app that takes it
//! ([`App::takes`]) and left to the system for one that does not.
//!
//! The pointer's buttons are keys too: `"MouseLeft"`, `"MouseRight"`, `"MouseMiddle"`.
//! A finger on a touch screen is the pointer with `"MouseLeft"` down, so a game written
//! for a mouse plays by touch. Where the pointer is comes with the keys each frame, as
//! [`Devices`]: a [`Pointer`] in fractions of the drawing area.
//!
//! A gamepad's buttons are keys as well (`"PadA"`, `"PadStart"`, `"PadUp"`), and each
//! direction of its sticks is a [`Stick`] (`"PadLeftX"`), an axis with a dead centre.
//! [`Devices`] carries up to four [`Pad`]s. On the web the page reads them from the
//! browser. A desktop reads them when this crate is built with the `pads` feature
//! (`src/pads.rs`, the one file that touches `gilrs`); without it every pad is at rest.
//! A pad keeps its player while it is plugged in, and one taken out moves nobody.
//!
//! # Files
//!
//! [`Watch`] reports files whose modification time changed since it last looked. It asks
//! the file system each time it is polled; there is no background thread and no
//! notification API. One look at a handful of files costs a few microseconds.
//!
//! # Saves
//!
//! A [`SavePlace`] is where a game's saves are kept between runs: a folder on a desktop
//! (the system's own place for a person's data, by the game's id), the page's
//! `localStorage` in a browser. `src/saves.rs` says where on each system and how a write
//! is made whole or not at all.
//!
//! # Lines
//!
//! A [`Line`] carries datagrams to one host and back, what a game plays with others through
//! a relay on: a UDP socket, or a page's WebSocket.
//!
//! # Workers
//!
//! [`workers`] is the program's one pool of threads, shared by whatever splits a step's
//! work: the 2D physics' parts of a step, a compiled script's chunks of rows. Whoever waits
//! for work it handed over runs queued work itself meanwhile, so the work is done on a
//! web build too, where there are no threads.

#[cfg(not(target_os = "emscripten"))]
mod activity;
#[cfg(target_os = "android")]
#[doc(hidden)]
pub mod android;
#[cfg(target_os = "android")]
mod android_window;
#[cfg(any(target_os = "android", test))]
mod apk;
#[cfg(not(any(target_os = "emscripten", target_os = "android")))]
mod desktop;
mod error;
mod files;
#[cfg(target_os = "ios")]
mod ios;
mod keys;
#[cfg(any(target_os = "android", test))]
mod life;
#[cfg(not(target_os = "emscripten"))]
mod line;
// A desktop's alone: Android's window (`android_window.rs`) reads no pads, and an Android
// player built with `pads`, as a download's is, would carry it unused.
#[cfg(all(feature = "pads", not(any(target_os = "emscripten", target_os = "android"))))]
mod pads;
mod page;
mod saves;
#[cfg(target_os = "emscripten")]
mod web;
mod window;
pub mod workers;

#[cfg(target_os = "android")]
pub use android_window::{
    csharp_page, delivered_file, fusion_page, give_page, run, tell_page, time_orders, Window, WindowSurface,
};
#[cfg(not(any(target_os = "emscripten", target_os = "android")))]
pub use desktop::{
    csharp_page, delivered_file, fusion_page, give_page, run, tell_page, time_orders, Window, WindowSurface,
};
pub use error::PlatformError;
pub use files::{
    beside, others_may_read, put_whole, random_bytes, slashed, take_away, test_folder, write_private, Seen,
    Watch, Watcher,
};
pub use keys::{Binding, Bindings, Key, Keys, Motion, Pad, Relative, Stick};
#[cfg(not(target_os = "emscripten"))]
pub use line::Line;
pub use page::{web_manifest, web_page, web_page_csharp, Around, Controls, Loader, Pause, Sizes, WebPage};
pub use saves::SavePlace;
#[cfg(target_os = "emscripten")]
pub use web::{
    csharp_page, delivered_file, fusion_page, give_page, page_said, run, say_page, show_room, stopped,
    tell_page, time_orders, Line, Window, WindowSurface,
};

/// Whether work handed to the graphics device counts as done once it is submitted: so in a
/// browser, where WebGL2 runs each call as it is made and says nothing is done until the
/// page's script returns. A host passes this to the graphics device when it opens a window.
pub fn work_is_done_when_submitted() -> bool {
    cfg!(target_os = "emscripten")
}

/// Tells a web page that the program has ended. Anywhere else there is no page to tell.
#[cfg(not(target_os = "emscripten"))]
pub fn stopped() {}

/// Puts the code of the room a game plays in into the page's address, so that the address
/// is the room's link; with no room, takes it out. Anywhere else there is no address.
#[cfg(not(target_os = "emscripten"))]
pub fn show_room(_room: Option<&str>) {}

/// Tells the web page the game runs in what the game said to it. Anywhere else there is none.
#[cfg(not(target_os = "emscripten"))]
pub fn say_page(_name: &str, _json: &str) {}

/// What the web page the game runs in said to it since the last call, a line of TOML each.
#[cfg(not(target_os = "emscripten"))]
pub fn page_said() -> Vec<String> {
    Vec::new()
}
pub use window::{
    Answer, App, Ask, Devices, Finger, Fingers, Flow, Pointer, TimeOrder, WindowOptions, MOST_FINGERS,
};

/// Whether this program runs on a phone, whose screen is touched and has no mouse: a
/// player's made touch controls are drawn from the start there, and elsewhere only once
/// a finger has touched the screen.
pub const PHONE: bool = cfg!(any(target_os = "ios", target_os = "android"));

/// Whether this program runs in a web page, which reads what its frames take itself
/// (`frost.frames`): a player there leaves out what only a desktop's or a phone's needs.
pub const WEB: bool = cfg!(target_os = "emscripten");

/// The items given, on Android only: what a program has there and nowhere else (the
/// player's library, `crates/frost_player/src/lib.rs`), since which system a build is for is
/// this crate's to know.
#[cfg(target_os = "android")]
#[macro_export]
macro_rules! on_android {
    ($($item:item)*) => { $($item)* };
}

/// The items given, on Android only; this is not Android, so nothing.
#[cfg(not(target_os = "android"))]
#[macro_export]
macro_rules! on_android {
    ($($item:item)*) => {};
}

/// The file a player's `--out FILE` writes its picture to: the path as written, and on
/// Android, where the arguments are a property anyone with `adb` can set, a name only,
/// in the app's own `pictures` folder (`apk.rs`). On iOS a name alone goes into the app's
/// own `Documents/pictures`, which an iPhone lets the app write and `devicectl device
/// copy from` read (`frost play NAME.app` fetches it); a path is used as written, which
/// the simulator, on the Mac's own disk, can write.
pub fn picture_file(said: &str) -> Result<std::path::PathBuf, String> {
    #[cfg(target_os = "android")]
    return android::picture_file(said);
    #[cfg(target_os = "ios")]
    {
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        let file = in_documents(home.as_deref(), said);
        if let (Some(folder), true) = (file.parent(), file.is_absolute()) {
            std::fs::create_dir_all(folder)
                .map_err(|error| format!("cannot make {}: {error}", slashed(folder)))?;
        }
        Ok(file)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Ok(std::path::PathBuf::from(said))
}

/// Where iOS writes `--out said`: a name alone, in `Documents/pictures` of the app's own
/// folder `home`; anything else, as written.
#[cfg_attr(not(any(target_os = "ios", test)), allow(dead_code))]
fn in_documents(home: Option<&std::path::Path>, said: &str) -> std::path::PathBuf {
    let plain =
        std::path::Path::new(said).file_name().is_some_and(|name| name == said) && !said.starts_with('.');
    match (home, plain) {
        (Some(home), true) => home.join("Documents/pictures").join(said),
        _ => std::path::PathBuf::from(said),
    }
}

/// One buzz in the player's hand. In an app, by the phone's own word for each kind: as
/// strong as the person knows it from other apps, and nothing where they turned haptics off
/// in the system. In a browser a short vibration of the page's own lengths, and nothing where
/// it has none or nobody has touched the page yet. Nothing on a desktop.
pub fn haptic(kind: frost_core::Haptic) {
    #[cfg(target_os = "ios")]
    ios::haptic(kind);
    #[cfg(target_os = "android")]
    android::haptic(kind);
    #[cfg(target_os = "emscripten")]
    web::haptic(kind);
    #[cfg(not(any(target_os = "ios", target_os = "android", target_os = "emscripten")))]
    let _ = kind;
}

/// The program's arguments after its own name. On Android, where an app is started with
/// no command line, they are `game.toml` and the words of the app's own system property,
/// `debug.frost.args.` and its id (`android.rs`).
pub fn arguments() -> Vec<String> {
    #[cfg(target_os = "android")]
    return android::arguments();
    #[cfg(not(target_os = "android"))]
    std::env::args().skip(1).collect()
}

/// Reads a game file from its host, returning owned bytes for the consumer.
pub type GameReader = fn(&std::path::Path) -> Result<Vec<u8>, String>;

/// A host's file reader, when games live in a browser's fetched files or an APK.
/// Reads one file at a time, again on reload, reset or graphics-device recovery.
/// Desktops use the filesystem and return None.
pub fn game_reader() -> Option<GameReader> {
    #[cfg(target_os = "emscripten")]
    return Some(web::read_file);
    #[cfg(target_os = "android")]
    return Some(android::read_file);
    #[cfg(not(any(target_os = "emscripten", target_os = "android")))]
    None
}

/// The size of the screen's part the game is shown in, in pixels, and how far in from its
/// left, top, right and bottom what is safe to draw on begins.
pub type Screen = ((u32, u32), [u32; 4]);

/// The [`Screen`] where it is known before a window opens: in a web page. Elsewhere the
/// window says it.
pub fn screen() -> Option<Screen> {
    #[cfg(target_os = "emscripten")]
    return web::screen();
    #[cfg(not(target_os = "emscripten"))]
    None
}

/// A host file's lexical path: glTF pictures may go up from their model's folder.
#[cfg(any(target_os = "emscripten", target_os = "android", test))]
fn game_path(path: &std::path::Path) -> Result<String, String> {
    use std::path::Component;
    let mut parts = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => parts.push(name.to_string_lossy().into_owned()),
            Component::CurDir => {}
            Component::ParentDir if !parts.is_empty() => {
                parts.pop();
            }
            _ => return Err("the file must be inside the game's folder".to_owned()),
        }
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
mod host_paths {
    #[test]
    fn on_ios_a_picture_s_name_goes_into_the_app_s_documents() {
        let home = std::path::Path::new("/var/mobile/Containers/Data/Application/A");
        assert_eq!(super::in_documents(Some(home), "p.png"), home.join("Documents/pictures/p.png"));
        assert_eq!(
            super::in_documents(Some(home), "/Users/me/out/p.png"),
            std::path::PathBuf::from("/Users/me/out/p.png")
        );
        assert_eq!(super::in_documents(Some(home), ".p.png"), std::path::PathBuf::from(".p.png"));
        assert_eq!(super::in_documents(None, "p.png"), std::path::PathBuf::from("p.png"));
    }

    #[test]
    fn pictures_resolve_from_the_models_folder_but_stay_inside_the_game() {
        use super::game_path;
        use std::path::Path;
        assert_eq!(game_path(Path::new("art/models/../textures/a.png")).unwrap(), "art/textures/a.png");
        assert_eq!(game_path(Path::new("./game.toml")).unwrap(), "game.toml");
        assert!(game_path(Path::new("../outside.png")).is_err());
        assert!(game_path(Path::new("/outside.png")).is_err());
    }
}
