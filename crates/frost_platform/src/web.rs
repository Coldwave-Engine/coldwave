//! The window on the web: the page's canvas, driven by the browser's frame callback.
//!
//! The engine is built for Emscripten, and the page that hosts it is this crate's
//! `web/index.html`. The page owns what a browser gives only to script: the canvas and
//! its size in real pixels, the keyboard, and the game's files, which it fetches. It
//! hands each to the engine by calling one of the functions this file exports. The one
//! things here that reach back into the page ([`give_page`] and the few like it) call a
//! function of the page's script with numbers, through `web/seam.js`, which is linked
//! into the player; no browser structure is read from Rust, and no script is run from
//! text.
//!
//! The exported functions are named `player_…`. The names they had before, `frost_…`, are
//! still exported beside them (`web/old.rs`), so a page written for those plays on; a
//! player built with the `neutral` feature leaves the old names out.
//!
//! This file is where the crate's `unsafe` is, and all of it is the foreign function
//! boundary: the exported functions, two calls into Emscripten's C library, the page's
//! functions in `web/seam.js`, two functions the linker asks for, and the one handle
//! that names the canvas.
#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void, CStr};

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, WebWindowHandle,
    WindowHandle,
};

use crate::error::PlatformError;
use crate::keys::{Key, Keys, Motion, Pad};
use crate::window::{Answer, App, Ask, Devices, Fingers, Flow, Pointer, TimeOrder, WindowOptions};

#[cfg(not(feature = "neutral"))]
mod old;

extern "C" {
    /// Emscripten: calls `callback` from each of the browser's frame callbacks
    /// (`requestAnimationFrame`) with the frame's time in milliseconds, the moment the
    /// display's refresh began, until it returns 0.
    fn emscripten_request_animation_frame_loop(
        callback: extern "C" fn(f64, *mut c_void) -> c_int,
        user: *mut c_void,
    );
    /// Emscripten: `performance.now()`, the clock the frame's time is on.
    fn emscripten_get_now() -> f64;
    /// The C library's: fills at most 256 bytes from the browser's `crypto`, 0 when it did.
    fn getentropy(at: *mut c_void, length: usize) -> c_int;
}

// The page's side of the seam, `web/seam.js`, linked into the player: each calls a
// function of the page's `frost` object when the page has one, and passes numbers only. A
// text is where its bytes are and how many. No script is run from text, so a page needs
// no `unsafe-eval` in its Content-Security-Policy.
extern "C" {
    /// `frost.capture(on)`.
    fn seam_capture(on: c_int);
    /// `frost.given(about, at, count)`.
    fn seam_given(about: *const u8, length: usize, at: *const f32, count: usize);
    /// `frost.fusion(at)`.
    fn seam_fusion(at: *mut usize);
    /// `frost.cs(at)`: a game's C# scripts beside the player.
    fn seam_csharp(at: *mut usize);
    /// `frost.keeps()`, or 1 for a page with no such function.
    fn seam_keeps() -> c_int;
    /// `frost.save(slot, at, count)`, or 1 for a page with no such function.
    fn seam_save(slot: *const u8, length: usize, at: *const u8, count: c_int) -> c_int;
    /// `frost.readFile(name, length)`: the page hands the file over before it returns.
    fn seam_read_file(name: *const u8, length: usize);
    /// `frost.stopped()`: the program has ended; the page says so if it was an error.
    fn seam_stopped();
    /// `frost.haptic(kind)`: one buzz in the hand, its kind by its place among the six.
    fn seam_haptic(kind: c_int);
    /// `frost.framed(ms)`: a frame the page asked to have timed took this long.
    fn seam_framed(milliseconds: f64);
    /// `frost.room(code)`: the room the game plays in, empty for none.
    fn seam_room(code: *const u8, length: usize);
    /// `frost.said(name, json)`: what the game said to its page.
    fn seam_say(name: *const u8, length: usize, at: *const u8, count: usize);
    /// The browser's WebSocket, one of them a line ([`Line`]): its number.
    fn seam_line_open(address: *const u8, length: usize) -> c_int;
    fn seam_line_send(line: c_int, at: *const u8, length: usize) -> c_int;
    fn seam_line_next(line: c_int, at: *mut u8, room: usize) -> c_int;
    fn seam_line_again(line: c_int);
    fn seam_line_close(line: c_int);
}

/// What the page has told the engine so far.
struct Page {
    keys: Keys,
    /// How far in from the canvas's left, top, right and bottom a phone's notch and home
    /// bar reach, in pixels, as the page last said (`player_safe`): all 0 but under a page
    /// that runs its canvas under them.
    safe: [u32; 4],
    activity: Vec<bool>,
    /// Where the pointer is on the canvas, once the page has said.
    pointer: Option<Pointer>,
    /// The fingers on the screen, as the page last told them.
    fingers: Fingers,
    /// What the page last said each gamepad holds.
    pads: [Pad; 4],
    /// How the pointer moved since the last frame, as the page told it.
    motion: Motion,
    /// Whether the page holds the pointer locked, as it last said.
    captured: bool,
    /// Whether the app asks for the pointer to be captured, as the page was last told.
    wanted: bool,
    /// The canvas size in pixels, once the page has said it.
    size: Option<(u32, u32)>,
    /// Files handed over and not yet taken.
    files: Vec<(String, Vec<u8>)>,
    /// Saved slots handed over and not yet taken: each slot's name and its text.
    saves: Vec<(String, String)>,
    said: Vec<String>,
    /// The room made for the file the page is writing now.
    arriving: Vec<u8>,
    /// What the page said about time and the program has not taken yet.
    orders: Vec<TimeOrder>,
    /// What the program has to tell the page, one line each, not yet taken.
    telling: Vec<u8>,
    /// The lines the page took last, ended with a NUL. The page reads them in place.
    told: Vec<u8>,
    /// The answer to what the page asked last, ended with a NUL. The page reads it in
    /// place.
    answered: Vec<u8>,
    /// The running app. It is taken out while one of its calls runs.
    app: Option<Box<dyn App>>,
    /// The size to report until the page gives one.
    fallback: (u32, u32),
    /// Whether the page asked to have each frame timed (`player_timed`).
    timed: bool,
    /// When the display shows this frame: the browser's frame time ([`Window::shown_at`]).
    shown: Option<std::time::Instant>,
    /// The program ended: the frame callback stops.
    ended: bool,
}

thread_local! {
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static PAGE: RefCell<Page> = const {
        RefCell::new(Page {
            keys: Keys::none(),
            safe: [0; 4],
            activity: Vec::new(),
            pointer: None,
            fingers: Fingers::new(),
            pads: [Pad::REST; 4],
            motion: Motion::NONE,
            captured: false,
            wanted: false,
            size: None,
            files: Vec::new(),
            saves: Vec::new(),
            said: Vec::new(),
            arriving: Vec::new(),
            orders: Vec::new(),
            telling: Vec::new(),
            told: Vec::new(),
            answered: Vec::new(),
            app: None,
            fallback: (1, 1),
            timed: false,
            shown: None,
            ended: false,
        })
    };
}

/// The page's canvas.
pub struct Window(());

/// The canvas's size and what of it is not safe to draw on, which a page says before the
/// program starts: a game that takes its shape is loaded in it at once, not twice.
pub(crate) fn screen() -> Option<crate::Screen> {
    PAGE.with_borrow(|page| page.size.map(|size| (size, page.safe)))
}

impl Window {
    /// Pixels to a point. The page sizes the canvas in device pixels and does not say the
    /// ratio, so 1: a page has no touch controls drawn larger by it.
    pub fn scale(&self) -> f32 {
        1.0
    }

    /// When the display shows this frame: the time the browser gives its frame callbacks,
    /// on the display's beat, so a clock that reads it moves the same each frame. A frame
    /// the page asks for itself (`player_frame`) is shown when it is drawn.
    pub fn shown_at(&self) -> std::time::Instant {
        PAGE.with_borrow(|page| page.shown).unwrap_or_else(std::time::Instant::now)
    }

    /// How often the screen shows a new picture: 0, as a page is not told.
    pub fn refresh_ns(&self) -> u64 {
        0
    }

    /// How far in from each side what is safe to draw on begins: a page's canvas has
    /// nothing of the system's over it, so 0 on every side.
    pub fn safe_insets(&self) -> [u32; 4] {
        PAGE.with_borrow(|page| page.safe)
    }

    /// The canvas size in pixels, as the page last reported it.
    pub fn size(&self) -> (u32, u32) {
        PAGE.with_borrow(|page| page.size.unwrap_or(page.fallback))
    }

    /// Asks for the pointer to be captured (the browser's pointer lock) or let go. A
    /// browser locks it only in answer to a person's press, so the page asks at once while
    /// the press that led here still counts as one (`navigator.userActivation`), else at
    /// the next press or key on the canvas, and the browser may refuse; a person's Escape
    /// lets it go. [`Devices::captured`] says what the page holds.
    pub fn capture(&self, on: bool) {
        let changed = PAGE.with_borrow_mut(|page| std::mem::replace(&mut page.wanted, on) != on);
        if changed {
            // SAFETY: a number, and nothing borrowed.
            unsafe { seam_capture(on.into()) };
        }
    }

    /// Does nothing on the web: the page owns its title.
    pub fn set_title(&self, _title: &str) {}

    /// What a graphics device needs to draw into the canvas.
    pub fn surface(&self) -> WindowSurface {
        WindowSurface(())
    }
}

/// The canvas as a graphics device sees it, through the `raw-window-handle` traits.
#[derive(Clone)]
pub struct WindowSurface(());

impl HasWindowHandle for WindowSurface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // The number is the canvas's `data-raw-handle` id by the trait's convention.
        // Emscripten has one canvas, `Module.canvas`, and the graphics library uses that
        // one whatever the number says.
        let canvas = RawWindowHandle::Web(WebWindowHandle::new(1));
        // SAFETY: the handle must stay valid for the lifetime it is borrowed for. It
        // holds a plain number and no pointer, and the canvas it stands for belongs to
        // the page, which outlives the program.
        Ok(unsafe { WindowHandle::borrow_raw(canvas) })
    }
}

impl HasDisplayHandle for WindowSurface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::web())
    }
}

/// Starts the app on the page's canvas and returns at once: the browser then calls the
/// app once per frame for as long as the page lives, or until the app returns
/// [`Flow::Exit`]. `options` gives the size to assume until the page reports the real one.
pub fn run(options: WindowOptions, mut app: Box<dyn App>) -> Result<(), PlatformError> {
    PAGE.with_borrow_mut(|page| page.fallback = (options.width.max(1), options.height.max(1)));
    if app.start(&Window(())) == Flow::Exit {
        stopped();
        return Ok(());
    }
    PAGE.with_borrow_mut(|page| page.app = Some(app));
    // SAFETY: `beat` is a plain function that lives as long as the program, and the user
    // pointer is null and never read, which is all Emscripten asks of the callback.
    unsafe { emscripten_request_animation_frame_loop(beat, std::ptr::null_mut()) };
    Ok(())
}

/// The browser's frame callback: one frame, shown at `time` (milliseconds on
/// `performance.now()`'s clock). 0 once the program has ended, which stops the callback.
extern "C" fn beat(time: f64, _: *mut c_void) -> c_int {
    // SAFETY: no arguments and no preconditions; it reads the page's clock.
    let ago = (unsafe { emscripten_get_now() } - time).max(0.0) / 1000.0;
    let now = std::time::Instant::now();
    let shown = now.checked_sub(std::time::Duration::from_secs_f64(ago)).unwrap_or(now);
    PAGE.with_borrow_mut(|page| page.shown = Some(shown));
    frame();
    c_int::from(!PAGE.with_borrow(|page| page.ended))
}

/// Takes the app out of the page, with what the devices hold now. The app is out while
/// one of its calls runs, so it can ask the page for files. The motion since the last
/// taking goes with it.
fn taken() -> Option<(Box<dyn App>, Devices)> {
    PAGE.with_borrow_mut(|page| {
        let app = page.app.take()?;
        let devices = Devices {
            keys: page.keys.handed(),
            pointer: page.pointer,
            fingers: page.fingers.handed(),
            pads: page.pads,
            motion: std::mem::replace(&mut page.motion, Motion::NONE),
            captured: page.captured,
        };
        Some((app, devices))
    })
}

/// Called by the page when the canvas's window gains or loses focus or visibility: 1 when
/// it has both, 0 when it lacks either. The game hears it at the start of the next frame.
#[no_mangle]
pub extern "C" fn player_active(active: c_int) {
    PAGE.with_borrow_mut(|page| page.activity.push(active != 0));
}

/// Tells the page that the program has ended, which a page must show when it was an error:
/// nothing else moves on it then.
pub fn stopped() {
    // SAFETY: no arguments, and nothing borrowed.
    unsafe { seam_stopped() };
}

/// One browser frame. A page that asked for timings (`player_timed`) is told what the
/// frame took when it is over; one that did not costs the frame one flag read.
fn frame() {
    let Some((mut app, devices)) = taken() else { return };
    let timed = PAGE.with_borrow(|page| page.timed).then(std::time::Instant::now);
    for active in PAGE.with_borrow_mut(|page| std::mem::take(&mut page.activity)) {
        app.active(active);
    }
    match app.frame(&Window(()), devices) {
        Flow::Continue => PAGE.with_borrow_mut(|page| page.app = Some(app)),
        Flow::Exit => {
            PAGE.with_borrow_mut(|page| page.ended = true);
            stopped();
        }
    }
    if let Some(since) = timed {
        // SAFETY: a number, and nothing borrowed: the app is back in its place, so the
        // page may ask for its timings before it returns.
        unsafe { seam_framed(since.elapsed().as_secs_f64() * 1000.0) };
    }
}

/// Called by the page: one frame now, as the browser's frame callback runs it (the steps
/// the clock owes, the picture, the hand-over to the graphics card), without waiting for
/// the display. `frost.frames` draws with it.
#[no_mangle]
pub extern "C" fn player_frame() {
    PAGE.with_borrow_mut(|page| page.shown = None);
    frame();
}

/// Called by the page: from now on tell it what each frame took (`on` not 0, the page's
/// `frost.framed(ms)` after every frame), or stop. Off when the program starts.
#[no_mangle]
pub extern "C" fn player_timed(on: c_int) {
    PAGE.with_borrow_mut(|page| page.timed = on != 0);
}

/// Called by the page: what the program timed since the page last asked, as the lines
/// [`App::timings`] gives, in a NUL-terminated text that stays where it is until the page
/// next asks anything. Empty when no game is running.
#[no_mangle]
pub extern "C" fn player_timings() -> *const c_char {
    let timings = match PAGE.with_borrow_mut(|page| page.app.take()) {
        Some(mut app) => {
            let timings = app.timings();
            PAGE.with_borrow_mut(|page| page.app = Some(app));
            timings
        }
        None => String::new(),
    };
    answered(timings.replace('\0', " "))
}

/// Asks the running app and keeps its answer as the text the page reads: the step and
/// the checksum (16 hexadecimal digits) with a space between, or `!` and why not. With
/// no app to ask (the program has not started, has ended, or is inside a frame, which
/// only a page's function called by the engine can find it in), that is the answer.
fn ask(ask: Ask) -> *const c_char {
    let answer = match taken() {
        Some((mut app, devices)) => {
            let answer = app.asked(&Window(()), devices, ask);
            PAGE.with_borrow_mut(|page| page.app = Some(app));
            answer
        }
        None => Err("the game is not running, or is in the middle of a frame".to_owned()),
    };
    answered(match (ask, answer) {
        (Ask::Sum, Ok((_, checksum))) => format!("{checksum:016x}"),
        (Ask::Sum, Err(_)) => String::new(),
        (Ask::Unsummed(..), Ok((step, _))) => step.to_string(),
        (_, answer) => answer_line(&answer),
    })
}

/// An answer as the page reads it.
fn answer_line(answer: &Answer) -> String {
    match answer {
        Ok((step, checksum)) => format!("{step} {checksum:016x}"),
        Err(why) => format!("!{}", why.replace('\0', " ")),
    }
}

/// Keeps `text` where the page reads it, until the next answer.
fn answered(text: String) -> *const c_char {
    PAGE.with_borrow_mut(|page| {
        page.answered = text.into_bytes();
        page.answered.push(0);
        page.answered.as_ptr().cast()
    })
}

/// How many steps a page asked for, from the number it passed: none for a negative one.
fn steps(steps: c_int) -> u32 {
    u32::try_from(steps).unwrap_or(0)
}

/// Called by the page: the game's checksum as it stands, the number `frost run` prints as
/// `world checksum`, as 16 hexadecimal digits in a NUL-terminated text that stays where
/// it is until the page next asks anything. Empty when no game is running. It may be
/// asked after any step.
#[no_mangle]
pub extern "C" fn player_checksum() -> *const c_char {
    ask(Ask::Sum)
}

/// Called by the page: from now on the page drives the clock (`on` not 0), and the game
/// runs no step of its own, only those the page asks for; or the game's own clock does
/// again (0). The answer, as every function's below: the step the game stands at and its
/// checksum there, `"600 6247c06f39f26f2b"`, or `!` and why what was asked was not done,
/// in a NUL-terminated text that stays where it is until the page next asks anything.
#[no_mangle]
pub extern "C" fn player_drive(on: c_int) -> *const c_char {
    ask(Ask::Drive(on != 0))
}

/// Called by the page: run `count` fixed steps now, on the keys, pointer and pads the
/// page holds at this moment, and answer when they have run. Unlike [`player_time`], which
/// leaves its steps for the next frame. With `unsummed` not 0 the answer is the step
/// alone, `"600"`: the checksum, which reads the whole world, is not worked out. A page
/// that passes one number is answered with both, as before there was a second.
#[no_mangle]
pub extern "C" fn player_step(count: c_int, unsummed: c_int) -> *const c_char {
    ask(if unsummed != 0 { Ask::Unsummed(steps(count), false) } else { Ask::Step(steps(count)) })
}

/// Called by the page: run `count` fixed steps now on the game's recorded input,
/// whatever it records (keys, a pointer, sticks), and answer when they have run.
/// `unsummed` is [`player_step`]'s.
#[no_mangle]
pub extern "C" fn player_step_recorded(count: c_int, unsummed: c_int) -> *const c_char {
    ask(if unsummed != 0 { Ask::Unsummed(steps(count), true) } else { Ask::Replay(steps(count)) })
}

/// Called by the page: start the game again from step 0, from the files it has.
#[no_mangle]
pub extern "C" fn player_reset() -> *const c_char {
    ask(Ask::Reset)
}

/// Called by the page: put the game at `step` of its recorded run, backwards or
/// forwards.
#[no_mangle]
pub extern "C" fn player_seek(step: f64) -> *const c_char {
    // A number that is no step (negative, not a number) is step 0.
    ask(Ask::Seek(if step >= 0.0 { step as u64 } else { 0 }))
}

/// The next file the page handed over without a read request, in the order they came.
pub fn delivered_file() -> Option<(String, Vec<u8>)> {
    PAGE.with_borrow_mut(|page| (!page.files.is_empty()).then(|| page.files.remove(0)))
}

/// Reads one of the page's fetched files. The page is the backing store for resets;
/// the engine holds only the file currently being decoded, never the whole download.
pub(crate) fn read_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let name = crate::game_path(path)?;
    // SAFETY: the name stays alive until the synchronous call returns. The page copies
    // the name and hands the bytes through `player_file_room` and `player_file`.
    unsafe { seam_read_file(name.as_ptr(), name.len()) };
    PAGE.with_borrow_mut(|page| {
        let at = page
            .files
            .iter()
            .rposition(|(file, _)| *file == name)
            .ok_or_else(|| "the page has no such file".to_owned())?;
        Ok(page.files.remove(at).1)
    })
}

/// What the page said about time since the last call, in the order it said it.
pub fn time_orders() -> Vec<TimeOrder> {
    PAGE.with_borrow_mut(|page| std::mem::take(&mut page.orders))
}

/// Called by the page: run the game at `rate` (0 is paused, 1 is its own speed; a
/// negative number leaves the rate as it is), and then run `steps` fixed steps now.
#[no_mangle]
pub extern "C" fn player_time(rate: f64, steps: c_int) {
    let order = TimeOrder { rate: (rate >= 0.0).then_some(rate as f32), steps: steps.max(0) as u32 };
    PAGE.with_borrow_mut(|page| page.orders.push(order));
}

/// Tells the page something: one line of text, which the page's script takes the next
/// time it asks ([`player_told`]) and makes sense of. The program's sound requests travel
/// this way, to the browser's own audio. A line break in `message` becomes a space.
pub fn tell_page(message: &str) {
    PAGE.with_borrow_mut(|page| {
        page.telling.extend(message.bytes().map(|byte| if byte == b'\n' || byte == 0 { b' ' } else { byte }));
        page.telling.push(b'\n');
    });
}

/// Hands the page numbers, at once: the page's `frost.given(about, at, count)` is called
/// before this returns, with where the numbers are in the program's memory and how many
/// there are. The page copies what it wants during the call; afterwards the numbers
/// are the caller's again. A page with no such function is not called. Decoded sound
/// travels this way.
pub fn give_page(about: &str, numbers: &[f32]) {
    // SAFETY: the page's function reads `about` and `numbers`, both borrowed for the
    // whole call, which returns when the page's script has; the page keeps no address.
    unsafe { seam_given(about.as_ptr(), about.len(), numbers.as_ptr(), numbers.len()) };
}

/// Has the page buzz in the hand, where its browser can ([`crate::haptic`]).
pub(crate) fn haptic(kind: frost_core::Haptic) {
    // SAFETY: the page's function takes one number, and keeps nothing.
    unsafe { seam_haptic(kind as c_int) };
}

/// Fills `bytes` from the browser's `crypto`.
pub(crate) fn random_bytes(bytes: &mut [u8]) -> std::io::Result<()> {
    for some in bytes.chunks_mut(256) {
        // SAFETY: it writes `some.len()` bytes, at most the 256 it takes, into `some`.
        if unsafe { getentropy(some.as_mut_ptr().cast(), some.len()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Puts the code of the room a game plays in into the page's address, so that the address
/// is the room's link; with no room, takes it out.
pub fn show_room(room: Option<&str>) {
    let room = room.unwrap_or("");
    // SAFETY: the page's function reads `room`, borrowed for the whole call.
    unsafe { seam_room(room.as_ptr(), room.len()) };
}

/// Tells the page what the game said to it: a name and its value as JSON.
pub fn say_page(name: &str, json: &str) {
    // SAFETY: the page's function reads both texts, borrowed for the whole call.
    unsafe { seam_say(name.as_ptr(), name.len(), json.as_ptr(), json.len()) };
}

/// What the page said to the game since the last call, a line of TOML each.
pub fn page_said() -> Vec<String> {
    PAGE.with_borrow_mut(|page| std::mem::take(&mut page.said))
}

/// Called by the page: the bytes written into the room [`player_file_room`] made are what it
/// says to the game (`frost.say`). What is no text is not taken.
#[no_mangle]
pub extern "C" fn player_said() {
    PAGE.with_borrow_mut(|page| {
        page.said.extend(String::from_utf8(std::mem::take(&mut page.arriving)));
    });
}

/// A line of datagrams to one host, as `src/line.rs` says: here the browser's WebSocket,
/// which `web/seam.js` opens again whenever the network cuts it, so that a cut is only
/// datagrams lost.
pub struct Line(c_int);

impl Line {
    /// A line to the WebSocket at `web`; what is before it is a program's that has UDP.
    pub fn open(_host: &str, _udp: u16, web: &str) -> Self {
        // SAFETY: the page's script copies the text before it returns.
        Self(unsafe { seam_line_open(web.as_ptr(), web.len()) })
    }

    /// Sends a datagram: false when the line takes none now, because it is not open or
    /// what was sent before still waits in it.
    pub fn send(&self, bytes: &[u8]) -> bool {
        // SAFETY: the page's script copies the bytes before it returns.
        unsafe { seam_line_send(self.0, bytes.as_ptr(), bytes.len()) != 0 }
    }

    /// The next datagram that came, over `buffer`: its length, or `None` when none waits.
    pub fn receive(&self, buffer: &mut [u8]) -> Option<usize> {
        // SAFETY: the page's script writes at most `buffer.len()` bytes into `buffer`,
        // borrowed for the whole call, and answers how many, or -1 for no datagram.
        let n = unsafe { seam_line_next(self.0, buffer.as_mut_ptr(), buffer.len()) };
        usize::try_from(n).ok()
    }

    /// Opens the line anew: for one on which nothing has come for a while, which the
    /// browser may not have found out is dead.
    pub fn again(&self) {
        // SAFETY: a number, and nothing borrowed.
        unsafe { seam_line_again(self.0) };
    }

    /// Nothing: a page does not know where it is.
    pub fn address(&self) -> Option<std::net::SocketAddr> {
        None
    }

    /// Nothing: a browser says why a WebSocket did not open in its console alone.
    pub fn trouble(&self) -> Option<String> {
        None
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        // SAFETY: a number, and nothing borrowed.
        unsafe { seam_line_close(self.0) };
    }
}

/// Exchanges a synchronous Fusion request with the page. The first six words are its
/// loan; word 6 selects count/fresh/step, word 7 receives the result; words 8 and 9 are
/// where the step's arena starts and ends, for a module that takes from it; word 10 is
/// where the ring a step writes its sets down in is (0 for none); words 11 and 12 where the
/// room of a module's statics area starts and ends. The caller keeps the loan's world, the arena, the
/// area and the ring exclusively borrowed until this returns.
pub fn fusion_page(words: &mut [usize; 13]) {
    // SAFETY: the page's function reads and writes the thirteen words, exclusively
    // borrowed for the whole call, and the memory they lend, which the caller holds.
    unsafe { seam_fusion(words.as_mut_ptr()) };
}

/// Asks the page's .NET runtime, which runs a game's C# scripts beside the player, for
/// one function of theirs: twelve words, the first which function and the last its answer
/// (`frost_script`'s `dotnet.rs`'s `page`). Synchronous, as [`fusion_page`] is.
pub fn csharp_page(words: &mut [usize; 12]) {
    // SAFETY: the page's function reads and writes the twelve words, exclusively borrowed
    // for the whole call, and the memory they name, which the caller holds.
    unsafe { seam_csharp(words.as_mut_ptr()) };
}

/// Called by the page: hands over every line [`tell_page`] was given since the last
/// call, as one NUL-terminated text of lines, each ended with a line break. The text
/// stays where it is until the next call.
#[no_mangle]
pub extern "C" fn player_told() -> *const c_char {
    PAGE.with_borrow_mut(|page| {
        page.told = std::mem::take(&mut page.telling);
        page.told.push(0);
        page.told.as_ptr().cast()
    })
}

/// Reads a string the page passed. `None` for a null pointer.
///
/// # Safety
///
/// `text` must be null or point to a NUL-terminated string that stays valid for the call.
unsafe fn text(text: *const c_char) -> Option<String> {
    // SAFETY: the caller's contract, which is how Emscripten's `ccall` passes a string.
    (!text.is_null()).then(|| unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned())
}

/// Called by the page before [`player_file`]: makes room for a file of `length` bytes and
/// returns where the page is to write them, in the program's memory.
#[no_mangle]
pub extern "C" fn player_file_room(length: usize) -> *mut u8 {
    PAGE.with_borrow_mut(|page| {
        page.arriving = vec![0; length];
        page.arriving.as_mut_ptr()
    })
}

/// Called by the page: the bytes written into the room [`player_file_room`] made are one of
/// the game's files, or a file that changed, and this is its name.
///
/// # Safety
///
/// `name` must be null or a NUL-terminated string valid for the call.
#[no_mangle]
pub unsafe extern "C" fn player_file(name: *const c_char) {
    // SAFETY: the same contract as this function's.
    if let Some(name) = unsafe { text(name) } {
        PAGE.with_borrow_mut(|page| {
            let contents = std::mem::take(&mut page.arriving);
            page.files.push((name, contents));
        });
    }
}

/// Called by the page before the program starts: the bytes written into the room
/// [`player_file_room`] made are the text the page kept for a saved slot, and this is the
/// slot's name. A text that is not UTF-8 is not a save and is dropped.
///
/// # Safety
///
/// `slot` must be null or a NUL-terminated string valid for the call.
#[no_mangle]
pub unsafe extern "C" fn player_save(slot: *const c_char) {
    // SAFETY: the same contract as this function's.
    if let Some(slot) = unsafe { text(slot) } {
        PAGE.with_borrow_mut(|page| {
            if let Ok(kept) = String::from_utf8(std::mem::take(&mut page.arriving)) {
                page.saves.push((slot, kept));
            }
        });
    }
}

/// Whether the page has somewhere to keep saves: false when the browser gives the page
/// no storage at all, as one does that blocks a site's data. A page with no code for
/// saves is not asked.
pub(crate) fn page_keeps() -> bool {
    // SAFETY: no arguments, and nothing borrowed.
    unsafe { seam_keeps() != 0 }
}

/// The saved slots the page handed over since the last call.
pub(crate) fn delivered_saves() -> Vec<(String, String)> {
    PAGE.with_borrow_mut(|page| std::mem::take(&mut page.saves))
}

/// Has the page keep `kept` as the slot `slot`, or forget the slot: the page's
/// `frost.save(slot, at, count)` is called before this returns, with where the text is in
/// the program's memory and how many bytes it is (-1 to forget), and answers whether the
/// browser took it. A page with no such function keeps nothing, and that is no failure:
/// its game was exported as one that saves nothing.
pub(crate) fn save_page(slot: &str, kept: Option<&str>) -> bool {
    // A save is at most `MOST_BYTES` long, far below what the number holds.
    let (at, count) = kept.map_or((std::ptr::null(), -1), |kept| (kept.as_ptr(), kept.len() as c_int));
    // SAFETY: the page's function reads `slot` and `kept`, both borrowed for the whole
    // call, and nothing else.
    unsafe { seam_save(slot.as_ptr(), slot.len(), at, count) != 0 }
}

/// Called by the page: a key went down (`down` not 0) or came up, named by the
/// browser's code for its position. An empty code lets go of every key. Returns 1 when
/// the key is one the engine knows, so the page can keep the browser from acting on it.
///
/// # Safety
///
/// `code` must be null or a NUL-terminated string valid for the call.
#[no_mangle]
pub unsafe extern "C" fn player_key(code: *const c_char, down: c_int) -> c_int {
    // SAFETY: the same contract as this function's.
    let Some(code) = (unsafe { text(code) }) else { return 0 };
    PAGE.with_borrow_mut(|page| {
        if code.is_empty() {
            page.keys = Keys::none();
            page.fingers = Fingers::new();
        }
        Key::coded(&code).is_some_and(|key| {
            page.keys.press(key, down != 0);
            true
        })
    })
    .into()
}

/// Called by the page: the pointer (the mouse, or the first finger on a touch screen) is
/// at this place on the canvas, as fractions of its width and height from its top-left
/// corner. Its buttons arrive through [`player_key`], as `"MouseLeft"` and the like.
#[no_mangle]
pub extern "C" fn player_pointer(x: f64, y: f64) {
    PAGE.with_borrow_mut(|page| page.pointer = Pointer::within(x, y, 1.0, 1.0));
}

/// Called by the page: a finger on a touch screen, by the browser's number for it, is down
/// (`down` not 0) at this place on the canvas, in fractions as [`player_pointer`]'s, or has
/// lifted. Every finger comes this way; the first one is also the pointer.
#[no_mangle]
pub extern "C" fn player_finger(id: f64, x: f64, y: f64, down: c_int) {
    PAGE.with_borrow_mut(|page| match Pointer::within(x, y, 1.0, 1.0) {
        Some(at) if down != 0 => page.fingers.down(id as u64, at),
        _ => page.fingers.lift(id as u64),
    });
}

/// Called by the page: gamepad `index` (0 to 3) now holds this, as the browser's standard
/// gamepad reports it: bit n of `buttons` is button n, and the four numbers are its axes.
/// A pad that is there has bit 16 of `buttons` set, above its sixteen buttons; one that
/// was unplugged, or never there, is told with none.
#[no_mangle]
pub extern "C" fn player_pad(
    index: c_int,
    buttons: c_int,
    left_x: f64,
    left_y: f64,
    right_x: f64,
    right_y: f64,
) {
    let axes = [left_x, left_y, right_x, right_y].map(|axis| axis as f32);
    PAGE.with_borrow_mut(|page| {
        if let Some(pad) = usize::try_from(index).ok().and_then(|at| page.pads.get_mut(at)) {
            let there = buttons as u32 & (1 << 16) != 0;
            *pad = if there { Pad::standard(buttons as u32, axes) } else { Pad::REST };
        }
    });
}

/// Called by the page: the wheel turned this many notches across (right) and away from
/// the person since it last said (a line a notch, a page's pixels a notch every 100).
#[no_mangle]
pub extern "C" fn player_wheel(across: f64, away: f64) {
    PAGE.with_borrow_mut(|page| {
        page.motion.0[0] += away as f32;
        page.motion.0[1] += across as f32;
    });
}

/// Called by the page: the pointer moved this many of the canvas's pixels right and down
/// (locked, the mouse's own motion).
#[no_mangle]
pub extern "C" fn player_motion(right: f64, down: f64) {
    PAGE.with_borrow_mut(|page| {
        page.motion.0[2] += right as f32;
        page.motion.0[3] += down as f32;
    });
}

/// Called by the page: the pointer is locked to the canvas now (`locked` not 0), or no
/// longer is (the program let it go, the person pressed Escape, or the page lost focus).
#[no_mangle]
pub extern "C" fn player_captured(locked: c_int) {
    PAGE.with_borrow_mut(|page| page.captured = locked != 0);
}

/// Called by the page: a phone's notch and home bar reach this many pixels in from the
/// canvas's left, top, right and bottom (the page's `env(safe-area-inset-*)`).
#[no_mangle]
pub extern "C" fn player_safe(left: c_int, top: c_int, right: c_int, bottom: c_int) {
    let side = |pixels: c_int| u32::try_from(pixels).unwrap_or(0);
    PAGE.with_borrow_mut(|page| page.safe = [side(left), side(top), side(right), side(bottom)]);
}

/// Called by the page: the canvas is now this many pixels wide and high.
#[no_mangle]
pub extern "C" fn player_resize(width: c_int, height: c_int) {
    let side = |pixels: c_int| u32::try_from(pixels).unwrap_or(0);
    PAGE.with_borrow_mut(|page| page.size = Some((side(width), side(height))));
}

// Emscripten's EGL is version 1.4. The WebGL2 graphics path is compiled against EGL 1.5
// and so names two 1.5 functions. It never calls them: with no display handle it takes
// the 1.4 path. The linker still wants them to exist. Defining them here is narrower than
// telling the linker to ignore every undefined symbol, which would hide real mistakes.

/// Never called; see above. Returns no display.
#[no_mangle]
pub extern "C" fn eglGetPlatformDisplay(_: u32, _: *mut c_void, _: *const isize) -> *mut c_void {
    std::ptr::null_mut()
}

/// Never called; see above. Returns no surface.
#[no_mangle]
pub extern "C" fn eglCreatePlatformWindowSurface(
    _: *mut c_void,
    _: *mut c_void,
    _: *mut c_void,
    _: *const isize,
) -> *mut c_void {
    std::ptr::null_mut()
}
