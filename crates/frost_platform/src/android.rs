//! Android: what a game needs there beyond its window and loop (`android_window.rs`).
//!
//! The player is a library androidx's GameActivity loads (the apk's only Java, which
//! `frost export android` puts in; `android-activity`'s `game-activity` glue). It starts in `android_main`, which [`android_main!`] writes into the
//! player, and [`begin`] does here what a desktop's program had before its `main`:
//!
//! - What the program prints goes to the system's log under the program's own name
//!   (`adb logcat -s frost_player`), a line at a time, and [`end`] waits for the last of it.
//!   `android-activity` has already sent standard output and error there when
//!   `android_main` starts, as `RustStdoutStderr`, from a thread nothing can wait for:
//!   with it alone, the lines a game prints just before it ends are lost with the
//!   process (measured, see `to_the_log`). So they are pointed at a pipe of this file's.
//! - The game's files are the app's assets, `assets/game/...` in the apk, named in
//!   `assets/frost-files.txt` (an apk's folders cannot be listed); [`read_file`] reads
//!   each on demand, so decoded assets leave no copy of their files in the session.
//! - A game's saves are kept in the app's own folder ([`home`], which `saves.rs` takes
//!   where another system has `HOME`). The environment is not written: other threads of
//!   the process, the system's own among them, may be reading it.
//! - The arguments are `game.toml`, then those in a system property of the app's own,
//!   `debug.frost.args.` and its id (`adb shell setprop debug.frost.args.dev.coldwave.embers
//!   "--hold 360"`): how a test asks for a held step, since an app is not started with a
//!   command line. Whoever has `adb` can set it, for a shipped game too, so it reaches
//!   one app and what it can ask for is kept small: `--out` there takes a name, written
//!   into the app's own `pictures` folder ([`picture_file`]), not a path.
//!
//! # A game that ends, ends its process
//!
//! When the program's `main` returns because the game ended (it asked to, or could not
//! go on), the activity is finished and then the process is ended: a person who starts
//! the app again gets a new one, as on a desktop.
//!
//! The order matters, and nothing here can ask for it directly. A process that ends
//! under an activity the system still counts as shown is started again at once, and the
//! game with it: with the process ended inside `android_main`, a game that ended by
//! itself came back four times a second, for ever (seen on the emulator). It is
//! `android-activity` that asks the system to finish the activity, after `android_main`
//! returns, by a message to the activity's own thread; nothing it hands out reaches the
//! `ANativeActivity` that asking takes (`activity_as_ptr` is the Java object, not that).
//! So the end is hung on the one thing that runs after that request is made: what the
//! `android_main` thread drops as it exits ([`LAST`]). It hands [`end`] to the
//! activity's thread behind the request, by two turns of that thread's loop, since the
//! loop does not say in which order it takes two things ready in one turn; the second
//! turn comes after the activity was told to finish. `tests/mobile/android.rs` holds
//! that a game which ends stays ended and starts again when asked.
//!
//! A `main` that panics ends the same way where a panic unwinds (`dev`, `release`):
//! `android-activity` catches it, asks for the finish, and the thread exits. The shipped
//! player is built with the `ship` profile, where a panic aborts the process and the
//! system writes its tombstone.
//!
//! A second activity made while the first one's game runs is also answered by a call of
//! `android_main`, on another thread. The exported manifest says
//! `launchMode="singleTask"`, so the system makes no second one and hands a second start
//! to the first; and [`begin`] holds it here too: it lets one caller in a process
//! through, and a second returns at once, touching nothing of the first, whose game goes
//! on (`android-activity` then finishes the second activity). Before this the second
//! entry found no event loop to make, returned, and ended the process under the running
//! game (seen on the emulator).
//!
//! # An activity the system destroys
//!
//! The system destroys a running game's activity when it wants to: the developer option
//! that keeps no activities, as soon as the person leaves the app; a setting changed
//! that the apk's manifest does not say the app takes itself (it names every one it
//! can, `frost_cli/src/export/mobile.rs`). The loop hears it and ends
//! (`android_window.rs`, which tells [`destroyed`]): the app is stopped, which finishes
//! its saves, and `main` returns. The process is not ended then. The system keeps it,
//! as it keeps any app's, and makes the next activity in it: at once for a changed
//! setting, or when the person comes back. That is a call of `android_main` again, and
//! [`begin`] lets it through: the run before is over ([`over`]), and the game starts
//! again from its saves. Ending the process instead would lose the game for a changed
//! setting: the system does not start a process again that died under an activity it
//! was making anew (seen on the emulator: "app died, no saved state", and the launcher).
//!
//! # `unsafe`
//!
//! The calls into the system's C library need `unsafe`, which this crate allows in this
//! file, in `web.rs` and in `ios.rs` only. Each block says what it relies on. The window,
//! its surface and the assets are reached through `winit`, `ndk` and `wgpu`, with no
//! `unsafe` here: the window's surface is let go of on the thread `android_main` runs on,
//! inside the system's wait for it, before the system takes the window
//! (`android_window.rs`, `frost_gfx/src/surface.rs`).
#![allow(unsafe_code)]

use std::cell::Cell;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{BufRead, BufReader, PipeWriter, Read, Write};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

// The system's C library as the NDK's own headers declare it, generated by `ndk-sys`,
// which `android-activity` hands on: no declaration of these is written by hand here.
use winit::platform::android::activity::ndk::native_window::NativeWindow;
use winit::platform::android::activity::ndk_sys::{__android_log_write, _exit, dup2};
pub use winit::platform::android::activity::AndroidApp;

/// Where the process's run is: none (not begun, or over because the activity was
/// destroyed, and the next activity may begin one), running ([`RUNNING`]), or ended
/// with the process about to follow ([`ENDED`]).
static RUN: AtomicU8 = AtomicU8::new(0);
const RUNNING: u8 = 1;
const ENDED: u8 = 2;
/// The writing end of the pipe the log's thread reads, kept open for the life of the
/// process: standard output and error are copies of it.
static PIPE: OnceLock<PipeWriter> = OnceLock::new();

/// The loop of the run heard its activity destroyed ([`destroyed`]), until [`over`].
static DESTROYED: AtomicBool = AtomicBool::new(false);

/// The app of the run, for the event loop.
static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);
/// The app's own folder.
static HOME: OnceLock<PathBuf> = OnceLock::new();
/// Answers once the log's thread has written every line printed before [`END`].
static WRITTEN: Mutex<Option<Receiver<()>>> = Mutex::new(None);

/// The name the system's log shows the program's lines under.
const TAG: &CStr = c"frost_player";
/// What [`end`] prints last: the log's thread answers a line that ends with it and does
/// not write it. No line a program prints has this control character.
const END: &str = "\u{4}frost_player has ended";
/// The most a system property's value takes with the zero that ends it: bionic's
/// `PROP_VALUE_MAX`, which `__system_property_get` never writes past.
const PROPERTY_ROOM: usize = 92;

// SAFETY: declared as bionic's `sys/system_properties.h` has it, for every Android this
// builds for, where `int` is `c_int` and `char` is `c_char`. The one declaration written
// by hand: `ndk-sys` does not have it, and the crate that does (`android-properties`,
// under `android-activity`) is not one this crate may name.
extern "C" {
    fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
}

/// Writes the `android_main` GameActivity's glue calls, which starts the
/// program by calling `$start` (the player's `main`) once [`begin`] has run, and ends
/// the process once it has returned or panicked and the activity is told to finish.
/// When it returned because its activity was destroyed the process is left, and the
/// call for the next activity starts the program again; a call while it runs returns
/// at once.
///
/// The one `unsafe` thing here is the name: `#[no_mangle]` puts `android_main` among the
/// library's symbols as it is written, where `android-activity` (inside `winit`) looks
/// for it, declared `extern "Rust" { fn android_main(app: AndroidApp); }`. That holds
/// while the function written here has that very signature, with the `AndroidApp` of the
/// `winit` this crate is built with (the one type this file hands on), and while the
/// library has one such function: this macro is used once, in `frost_player/src/lib.rs`.
/// `frost_player` forbids `unsafe`; the compiler does not hold a macro of another crate
/// to that, so this is the place that answers for it.
#[macro_export]
macro_rules! android_main {
    ($start:path) => {
        #[no_mangle]
        fn android_main(app: $crate::android::AndroidApp) {
            if $crate::android::begin(app) {
                let _ = $start();
                $crate::android::over();
            }
        }
    };
}

/// Dropped when the thread it was first touched on exits: see "A game that ends, ends
/// its process".
struct Last {
    /// The thread's run is over with its activity destroyed: the process is left.
    left: Cell<bool>,
}

thread_local! {
    /// On the `android_main` thread of a run, from [`begin`]: its drop is the last
    /// thing that thread does, after `android-activity` has asked for the activity to be
    /// finished.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static LAST: Last = const { Last { left: Cell::new(false) } };
}

impl Drop for Last {
    fn drop(&mut self) {
        if self.left.get() {
            return;
        }
        RUN.store(ENDED, Ordering::SeqCst);
        // No app: `begin` did not come to its end (it panicked, where a panic unwinds).
        // The process is left: ending it here would be ending it before the activity is
        // told to finish, and the system would start it again.
        let Some(app) = app() else { return };
        app.clone().run_on_java_main_thread(Box::new(move || {
            app.run_on_java_main_thread(Box::new(|| end()));
        }));
    }
}

/// The loop heard the run's activity destroyed, and ends for that.
pub(crate) fn destroyed() {
    DESTROYED.store(true, Ordering::SeqCst);
}

/// The run is over: `main` has returned. Said before `android_main` returns, which is
/// what the system waits for when it destroys an activity, so that the activity it makes
/// next finds what became of the run ([`begin`]): the game ended, and the process
/// follows; or its activity was destroyed, the process is left, and the next activity
/// may begin a run. A `main` that panics does not come here; [`LAST`] says the game
/// ended then, as the thread exits.
pub fn over() {
    if !DESTROYED.swap(false, Ordering::SeqCst) {
        RUN.store(ENDED, Ordering::SeqCst);
        return;
    }
    println!("frost_player: the activity was destroyed; the game ended, and starts again with the next.");
    LAST.with(|last| last.left.set(true));
    // The destroyed activity's app is no run's.
    *APP.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    RUN.store(0, Ordering::SeqCst);
}

/// What the program needs before it starts: see the top of this file. A call while no
/// run is on says yes, the program may start: the first in a process, or one after a
/// run whose activity was destroyed. Any other says no and has changed nothing but
/// where the program's lines go, which it puts back.
pub fn begin(app: AndroidApp) -> bool {
    if let Err(run) = RUN.compare_exchange(0, RUNNING, Ordering::SeqCst, Ordering::SeqCst) {
        // `android-activity` took standard output and error for its own log thread when
        // this second activity was made: the first run's lines go where they went.
        if let Some(pipe) = PIPE.get() {
            standard_streams_to(pipe);
        }
        match run {
            RUNNING => {
                eprintln!("frost_player: a second activity was made while the game runs; it is left alone.")
            }
            // The game was started again in the moment between its end and its process's.
            _ => eprintln!(
                "frost_player: an activity was made while the game that ended is leaving; it starts no game, and the process ends."
            ),
        }
        return false;
    }
    LAST.with(|last| last.left.set(false));
    DESTROYED.store(false, Ordering::SeqCst);
    // The log's thread is made once a process; `android-activity` takes standard output
    // and error for its own with every activity, so they are pointed back each time.
    match PIPE.get() {
        Some(pipe) => standard_streams_to(pipe),
        None => to_the_log(),
    }
    // Each stage before the first frame says itself, so a start that hangs on a busy
    // device says where (`android_window.rs` says the rest).
    println!("frost_player: begun in process {}", std::process::id());
    if let Some(home) = app.internal_data_path() {
        let _ = HOME.set(home);
    }
    *APP.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(app);
    true
}

/// Ends the process, once the last lines the program printed are in the system's log
/// (waited for two seconds at most). Called on the activity's thread when `main` has
/// returned and the activity is told to finish: see "A game that ends, ends its
/// process" at the top of this file. The status is 0 whatever `main` returned: the
/// system does not hand an app's status to anyone, and `main` has printed its error.
fn end() -> ! {
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{END}");
    let _ = out.flush();
    let written = WRITTEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
    if let Some(written) = written {
        let _ = written.recv_timeout(Duration::from_secs(2));
    }
    // `_exit` and not `std::process::exit`: that one runs every loaded library's
    // destructors, the system's own among them, under the feet of the system's threads
    // that still run (its renderer, its binder), which is a crash now and then.
    // SAFETY: `_exit` takes any status, reads and writes nothing of the program's and
    // does not return. Nothing of the game is left to finish: `main` has returned, so
    // the session is dropped and its saves are written.
    unsafe { _exit(0) }
}

/// The app's own folder, where its saves are kept, once [`begin`] has run.
pub(crate) fn home() -> Option<PathBuf> {
    HOME.get().cloned()
}

/// The app of the run, once [`begin`] has run.
pub(crate) fn app() -> Option<AndroidApp> {
    APP.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// Android has no live file deliveries: the player reads its APK on demand.
pub(crate) fn delivered_files() -> Vec<(String, Vec<u8>)> {
    Vec::new()
}

/// The game (`game.pack`, the sealed pack, when the apk has one; else `game.toml`) and the
/// words of the app's own property (`apk::property`); the game alone for an app whose
/// folder names none.
pub(crate) fn arguments() -> Vec<String> {
    let mut value = [0_u8; PROPERTY_ROOM];
    let name = home().and_then(|home| crate::apk::property(&home)).and_then(|name| CString::new(name).ok());
    if let Some(name) = name {
        // SAFETY: `name` is a string that ends with a zero and lives through the call,
        // and `value` is `PROP_VALUE_MAX` bytes the call may write, which is the most it
        // writes for any property, the ending zero among them. Nothing is read through
        // either pointer after the call: the bytes are read as the array they are, up
        // to the first zero or all of them (`apk::arguments`).
        unsafe { __system_property_get(name.as_ptr(), value.as_mut_ptr().cast::<c_char>()) };
    }
    let packed = app().is_some_and(|app| app.asset_manager().open(c"game/game.pack").is_some());
    crate::apk::arguments(if packed { "game.pack" } else { "game.toml" }, &value)
}

/// The file `--out NAME` writes: `pictures/NAME` in the app's own folder, which is made
/// (`apk::picture_file` says why a path is refused).
pub(crate) fn picture_file(said: &str) -> Result<PathBuf, String> {
    let home = home().ok_or("the system gave the app no folder of its own to write a picture into.")?;
    let file = crate::apk::picture_file(&home, said)?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("cannot make {}: {error}", crate::slashed(folder)))?;
    }
    Ok(file)
}

/// Reads one asset from the APK, again after a reset or device loss. No copy of the
/// APK's complete game is kept in memory.
pub(crate) fn read_file(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let name =
        CString::new(format!("game/{}", crate::game_path(path)?)).map_err(|error| error.to_string())?;
    let app = app().ok_or("the Android app has not started")?;
    let manager = app.asset_manager();
    let mut asset = manager.open(&name).ok_or("the APK has no such file")?;
    let mut bytes = Vec::new();
    asset.read_to_end(&mut bytes).map_err(|error| error.to_string())?;
    Ok(bytes)
}

/// Makes standard output and standard error copies of the pipe's writing end.
fn standard_streams_to(pipe: &PipeWriter) {
    // SAFETY: `dup2` touches no memory. The first descriptor is the pipe's open writing
    // end, which `PIPE` keeps open for the life of the process. 1 and 2 are the standard
    // streams, open when this runs on the pipe `android-activity` made for its own log
    // thread at the activity's `onCreate`: `dup2` closes that pipe's last writing ends
    // (its thread reads the end and stops) and puts this one in their place, in one step
    // each, so a thread printing meanwhile writes to one pipe or the other. Nothing in
    // the process holds 1 or 2 as anything but the standard streams. A call that fails
    // leaves that stream where it was: its lines are then logged as `RustStdoutStderr`.
    unsafe {
        dup2(pipe.as_raw_fd(), 1);
        dup2(pipe.as_raw_fd(), 2);
    }
}

/// Sends standard output and standard error to the system's log, a line at a time,
/// from a thread that lives as long as the process. Called once ([`begin`]).
///
/// `android-activity` does the same before `android_main` (tag `RustStdoutStderr`), and
/// this replaces it for one reason: nothing can wait for its thread. Measured on the
/// emulator with this function left out and a game that prints and ends
/// (`--picture-at`): of twelve starts, four lost the last line printed before the process
/// ended. Here [`end`] prints a mark, and the thread answers when it has logged all that
/// came before it.
fn to_the_log() {
    let Ok((reading, writing)) = std::io::pipe() else {
        return;
    };
    standard_streams_to(PIPE.get_or_init(|| writing));
    let (wrote, written) = channel();
    *WRITTEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(written);
    std::thread::spawn(move || {
        for line in BufReader::new(reading).split(b'\n').map_while(Result::ok) {
            // The end, after what was printed before it with no line's end of its own.
            let (line, ended) = match line.strip_suffix(END.as_bytes()) {
                Some(before) => (before.to_vec(), true),
                None => (line, false),
            };
            // A line with a zero inside is not one the log's call can be given.
            if let Some(line) = CString::new(line).ok().filter(|line| !(ended && line.is_empty())) {
                // 4 is the log's "info".
                // SAFETY: `TAG` and `line` are strings that end with a zero and live
                // through the call, which keeps neither pointer; the log may be written
                // from any thread.
                unsafe { __android_log_write(4, TAG.as_ptr(), line.as_ptr()) };
            }
            if ended {
                let _ = wrote.send(());
            }
        }
    });
}

/// What the system says covers the edges of the activity's window, in pixels, left, top,
/// right and bottom: its bars (`WindowInsets.getSystemWindowInset*`, the navigation bar a
/// window drawn under it is told of) and its display cutout (`DisplayCutout.getSafeInset*`,
/// Android 9 and later). `None` when the window has no insets yet, or a call failed: the
/// caller falls back to the activity's content rectangle.
///
/// The app's only Java is GameActivity, so these are asked of the window's views through JNI, by the
/// raw interface the system's `jni.h` declares (a table of functions on a `JNIEnv`), with
/// no JNI crate: what is asked is eight getters, on the thread `android_main` runs on.
pub(crate) fn window_insets(app: &AndroidApp) -> Option<([i32; 4], Option<[i32; 4]>)> {
    jni::insets(app.vm_as_ptr(), app.activity_as_ptr())
}

/// The rate the screen shows pictures at, a second: the decor view's display's
/// `getRefreshRate()`. `None` before the window has a display, or when a call failed.
pub(crate) fn refresh_rate(app: &AndroidApp) -> Option<f32> {
    jni::refresh_rate(app.vm_as_ptr(), app.activity_as_ptr())
}

/// One buzz in the player's hand ([`crate::haptic`]), by the decor view's own
/// `performHapticFeedback`: it needs no permission, and does nothing where the person
/// turned touch feedback off. The numbers are Android's `HapticFeedbackConstants`: a tick
/// (6), a click (1), a heavy click (0), and from Android 11 its words for a thing done (16)
/// and a thing refused (17), which an older one answers it did not do, so the next is
/// asked. Android has no word for a warning, which is felt as heavy.
pub(crate) fn haptic(kind: frost_core::Haptic) {
    use frost_core::Haptic;
    let Some(app) = app() else { return };
    let asked: &[i32] = match kind {
        Haptic::Light => &[6],
        Haptic::Medium => &[1],
        Haptic::Heavy | Haptic::Warning => &[0],
        Haptic::Success => &[16, 1],
        Haptic::Error => &[17, 0],
    };
    jni::haptic(app.vm_as_ptr(), app.activity_as_ptr(), asked);
}

/// Tells the system the rate the game wants its window shown at
/// (`ANativeWindow_setFrameRate`, Android 11 and later; looked up as the program runs, so
/// the player still starts on Android 8 to 10, which are told nothing). True when told.
pub(crate) fn ask_frame_rate(window: &NativeWindow, hz: f32) -> bool {
    type SetFrameRate = unsafe extern "C" fn(*mut c_void, f32, i8) -> i32;
    // `dlfcn.h`'s two, which `ndk-sys` does not generate: declared by hand, as POSIX has them.
    extern "C" {
        fn dlopen(file: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const RTLD_NOW: c_int = 2;
    // ANATIVEWINDOW_FRAME_RATE_COMPATIBILITY_DEFAULT: the game's own pace, which the
    // system may round to a rate the screen has.
    const COMPATIBILITY_DEFAULT: i8 = 0;
    // SAFETY: `dlopen` and `dlsym` take C strings that live through the calls and return
    // a handle or null; libandroid stays loaded for the life of the process (the activity
    // links it). The symbol, when there, is the NDK's `ANativeWindow_setFrameRate` with the
    // type `native_window.h` declares, and `window.ptr()` is a live `ANativeWindow*` that
    // `window` holds a reference to through the call.
    unsafe {
        let library = dlopen(c"libandroid.so".as_ptr(), RTLD_NOW);
        if library.is_null() {
            return false;
        }
        let symbol = dlsym(library, c"ANativeWindow_setFrameRate".as_ptr());
        if symbol.is_null() {
            return false;
        }
        let set: SetFrameRate = std::mem::transmute::<*mut c_void, SetFrameRate>(symbol);
        set(window.ptr().as_ptr().cast(), hz, COMPATIBILITY_DEFAULT) == 0
    }
}

/// The few JNI calls made of the window's views, by their places in the interface's tables
/// (`jni.h`: `JNINativeInterface` and `JNIInvokeInterface`, fixed since Java 1.6).
mod jni {
    use std::ffi::{c_char, c_int, c_void};

    type Env = *mut *const *const c_void;
    type Vm = *mut *const *const c_void;
    type Object = *mut c_void;
    type Method = *mut c_void;

    const VERSION_1_6: c_int = 0x0001_0006;
    // JNIInvokeInterface.
    const ATTACH_CURRENT_THREAD: usize = 4;
    const GET_ENV: usize = 6;
    // JNINativeInterface.
    const EXCEPTION_CLEAR: usize = 17;
    const DELETE_LOCAL_REF: usize = 23;
    const GET_OBJECT_CLASS: usize = 31;
    const GET_METHOD_ID: usize = 33;
    const CALL_OBJECT_METHOD_A: usize = 36;
    const CALL_BOOLEAN_METHOD_A: usize = 39;
    const CALL_INT_METHOD_A: usize = 51;
    const CALL_FLOAT_METHOD_A: usize = 57;
    const EXCEPTION_CHECK: usize = 228;

    /// The function at `at` in the table `env` (or a VM) points at.
    ///
    /// SAFETY: `table` is a live `JNIEnv*` or `JavaVM*`, whose first word points at its
    /// interface's table, and `at` is the place of a function of type `F` in it.
    unsafe fn function<F: Copy>(table: *mut *const *const c_void, at: usize) -> F {
        let functions = *table;
        let pointer = *functions.add(at);
        std::mem::transmute_copy::<*const c_void, F>(&pointer)
    }

    /// The `JNIEnv` of this thread, attaching it to the VM when it is not yet.
    ///
    /// SAFETY: `vm` is the process's `JavaVM*` (`AndroidApp::vm_as_ptr`).
    unsafe fn env(vm: Vm) -> Option<Env> {
        let mut env: Env = std::ptr::null_mut();
        let get: unsafe extern "C" fn(Vm, *mut Env, c_int) -> c_int = function(vm, GET_ENV);
        if get(vm, &mut env, VERSION_1_6) == 0 && !env.is_null() {
            return Some(env);
        }
        let attach: unsafe extern "C" fn(Vm, *mut Env, *mut c_void) -> c_int =
            function(vm, ATTACH_CURRENT_THREAD);
        (attach(vm, &mut env, std::ptr::null_mut()) == 0 && !env.is_null()).then_some(env)
    }

    /// A call that asks one object for another or for a number.
    struct Calls(Env);

    impl Calls {
        /// The method `name` of `sig` on `object`'s class, or `None` (an exception the
        /// lookup threw, as a method an older Android lacks, is cleared).
        ///
        /// SAFETY: `object` is a live reference of this thread's env.
        unsafe fn method(&self, object: Object, name: &str, sig: &str) -> Option<Method> {
            let class_of: unsafe extern "C" fn(Env, Object) -> Object = function(self.0, GET_OBJECT_CLASS);
            let id: unsafe extern "C" fn(Env, Object, *const c_char, *const c_char) -> Method =
                function(self.0, GET_METHOD_ID);
            let class = class_of(self.0, object);
            if class.is_null() {
                return None;
            }
            let (name, sig) = (std::ffi::CString::new(name).ok()?, std::ffi::CString::new(sig).ok()?);
            let method = id(self.0, class, name.as_ptr(), sig.as_ptr());
            self.drop_local(class);
            (!self.thrown() && !method.is_null()).then_some(method)
        }

        /// `object.name()`, an object, or `None` for null or a throw.
        ///
        /// SAFETY: as [`Calls::method`].
        unsafe fn object(&self, object: Object, name: &str, sig: &str) -> Option<Object> {
            let method = self.method(object, name, sig)?;
            let call: unsafe extern "C" fn(Env, Object, Method, *const c_void) -> Object =
                function(self.0, CALL_OBJECT_METHOD_A);
            let found = call(self.0, object, method, std::ptr::null());
            (!self.thrown() && !found.is_null()).then_some(found)
        }

        /// `object.name()`, a whole number, or `None` for a throw.
        ///
        /// SAFETY: as [`Calls::method`].
        unsafe fn int(&self, object: Object, name: &str) -> Option<i32> {
            let method = self.method(object, name, "()I")?;
            let call: unsafe extern "C" fn(Env, Object, Method, *const c_void) -> c_int =
                function(self.0, CALL_INT_METHOD_A);
            let found = call(self.0, object, method, std::ptr::null());
            (!self.thrown()).then_some(found)
        }

        /// `object.name()`, a float, or `None` for a throw.
        ///
        /// SAFETY: as [`Calls::method`].
        unsafe fn float(&self, object: Object, name: &str) -> Option<f32> {
            let method = self.method(object, name, "()F")?;
            let call: unsafe extern "C" fn(Env, Object, Method, *const c_void) -> f32 =
                function(self.0, CALL_FLOAT_METHOD_A);
            let found = call(self.0, object, method, std::ptr::null());
            (!self.thrown()).then_some(found)
        }

        /// `object.name(asked)`, true or false, or `None` for a throw.
        ///
        /// SAFETY: as [`Calls::method`].
        unsafe fn told(&self, object: Object, name: &str, asked: i32) -> Option<bool> {
            let method = self.method(object, name, "(I)Z")?;
            let call: unsafe extern "C" fn(Env, Object, Method, *const i64) -> u8 =
                function(self.0, CALL_BOOLEAN_METHOD_A);
            // A `jvalue`: eight bytes, whose first four are its `int`, since every Android
            // is little-endian.
            let done = call(self.0, object, method, &i64::from(asked));
            (!self.thrown()).then_some(done != 0)
        }

        /// The decor view of `activity`'s window, which is what the window shows.
        ///
        /// SAFETY: as [`Calls::method`].
        unsafe fn decor(&self, activity: Object) -> Option<Object> {
            let window = self.object(activity, "getWindow", "()Landroid/view/Window;")?;
            let decor = self.object(window, "getDecorView", "()Landroid/view/View;");
            self.drop_local(window);
            decor
        }

        /// The four insets `object` gives by `prefix` and Left, Top, Right, Bottom.
        ///
        /// SAFETY: as [`Calls::method`].
        unsafe fn sides(&self, object: Object, prefix: &str) -> Option<[i32; 4]> {
            let side = |name: &str| self.int(object, &format!("{prefix}{name}"));
            Some([side("Left")?, side("Top")?, side("Right")?, side("Bottom")?])
        }

        /// Whether the last call threw; the exception is cleared.
        ///
        /// SAFETY: the env is this thread's.
        unsafe fn thrown(&self) -> bool {
            let check: unsafe extern "C" fn(Env) -> u8 = function(self.0, EXCEPTION_CHECK);
            if check(self.0) == 0 {
                return false;
            }
            let clear: unsafe extern "C" fn(Env) = function(self.0, EXCEPTION_CLEAR);
            clear(self.0);
            true
        }

        /// Lets a local reference go.
        ///
        /// SAFETY: `object` is a local reference of this env, used no more.
        unsafe fn drop_local(&self, object: Object) {
            let delete: unsafe extern "C" fn(Env, Object) = function(self.0, DELETE_LOCAL_REF);
            delete(self.0, object);
        }
    }

    /// The display's rate: see [`super::refresh_rate`].
    pub(super) fn refresh_rate(vm: *mut c_void, activity: *mut c_void) -> Option<f32> {
        if vm.is_null() || activity.is_null() {
            return None;
        }
        // SAFETY: as in `insets`: live VM and activity, each local reference let go of
        // before returning, every call one `jni.h` declares by its place.
        unsafe {
            let calls = Calls(env(vm.cast())?);
            let decor = calls.decor(activity)?;
            let display = calls.object(decor, "getDisplay", "()Landroid/view/Display;");
            calls.drop_local(decor);
            let display = display?;
            let hz = calls.float(display, "getRefreshRate");
            calls.drop_local(display);
            hz.filter(|hz| *hz > 0.0)
        }
    }

    /// The first of `asked` the decor view says it did: see [`super::haptic`].
    pub(super) fn haptic(vm: *mut c_void, activity: *mut c_void, asked: &[i32]) -> Option<i32> {
        if vm.is_null() || activity.is_null() {
            return None;
        }
        // SAFETY: as in `insets`: live VM and activity, the one local reference let go of
        // before returning, every call one `jni.h` declares by its place.
        unsafe {
            let calls = Calls(env(vm.cast())?);
            let decor = calls.decor(activity)?;
            let did =
                asked.iter().find(|one| calls.told(decor, "performHapticFeedback", **one) == Some(true));
            calls.drop_local(decor);
            did.copied()
        }
    }

    /// The window's bars and its cutout: see [`super::window_insets`].
    pub(super) fn insets(vm: *mut c_void, activity: *mut c_void) -> Option<([i32; 4], Option<[i32; 4]>)> {
        if vm.is_null() || activity.is_null() {
            return None;
        }
        // SAFETY: `vm` is the process's VM and `activity` a global reference to the
        // activity, both alive while the `AndroidApp` they came from is; each local
        // reference made here is let go of before returning, and every call is one
        // `jni.h` declares, by its place, with its own types. A method an older Android
        // lacks throws, which is cleared and answered with `None`.
        unsafe {
            let calls = Calls(env(vm.cast())?);
            let decor = calls.decor(activity)?;
            let insets = calls.object(decor, "getRootWindowInsets", "()Landroid/view/WindowInsets;");
            calls.drop_local(decor);
            let insets = insets?;
            let bars = calls.sides(insets, "getSystemWindowInset");
            let cutout = calls.object(insets, "getDisplayCutout", "()Landroid/view/DisplayCutout;");
            let notch = cutout.and_then(|cutout| {
                let sides = calls.sides(cutout, "getSafeInset");
                calls.drop_local(cutout);
                sides
            });
            calls.drop_local(insets);
            Some((bars?, notch))
        }
    }
}
