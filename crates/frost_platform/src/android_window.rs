//! The window and its event loop on Android: the activity's own events, read from
//! `android-activity` (the crate under `winit`'s Android side, which `winit` hands on),
//! with no `winit` loop between.
//!
//! `winit` 0.30 runs this loop too, and drops one event: the activity being destroyed.
//! The system waits in its `onDestroy` until `android_main` has returned, so a loop that
//! does not hear of it never ends and the app stops answering (seen: a setting changed
//! that the manifest did not name, then "isn't responding"). Here the loop ends when the
//! activity is destroyed: the app is stopped, which finishes its saves, `run` returns
//! and the program's `main` returns. The system makes the next activity in the same
//! process, at once or when the person comes back, and the program starts again there,
//! the game from its saves (`android.rs`, "An activity the system destroys").
//!
//! What the app is told for each event is `life.rs`, tested on any machine. What is
//! here is what touches the system, all of it through safe calls: the native window is
//! `ndk`'s `NativeWindow`, which counts its own references and hands a graphics device
//! its handle.

use std::time::{Duration, Instant};

use winit::platform::android::activity::input::{InputEvent, KeyAction, MotionAction};
use winit::platform::android::activity::ndk::native_window::NativeWindow;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use winit::raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};

use crate::activity::{Activity, SUSPENDED, UNFOCUSED};
use crate::error::PlatformError;
use crate::keys::Keys;
use crate::life::{key_of, Life, Said, Tell};
use crate::window::{App, Devices, Fingers, Flow, TimeOrder, WindowOptions};

/// A frame that returns faster than this presented nothing that waited for the display.
const UNPACED: Duration = Duration::from_millis(4);
/// The pictures a second a game that asks for no rate is shown at: battery first, on a
/// 120 Hz screen too.
const PHONE_FPS: f32 = 60.0;
/// How long a frame lasts when the display does not pace the loop.
const FALLBACK_FRAME: Duration = Duration::from_micros(16_667);

/// The window: the activity's, which is the screen.
pub struct Window {
    app: AndroidApp,
    native: NativeWindow,
    /// When this frame is shown ([`Window::shown_at`]), and the display's refresh it is
    /// kept on, asked of the system when the window is made and when the game's rate is told.
    shown: std::cell::Cell<Option<std::time::Instant>>,
    refresh: std::cell::Cell<Option<u64>>,
}

impl Window {
    /// The drawing area's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        let side = |pixels: i32| u32::try_from(pixels).unwrap_or(0);
        (side(self.native.width()), side(self.native.height()))
    }

    /// How far in from each side of the drawing area what is safe to draw on begins, in
    /// pixels: left, top, right, bottom (the cutout, the system's bars). The window is
    /// drawn under both (the exported app's theme: `shortEdges`, a see-through navigation
    /// bar), so the system is asked what covers it, through the window's insets
    /// (`android.rs`); with no answer yet, the part the activity's content is given.
    pub fn safe_insets(&self) -> [u32; 4] {
        if let Some((bars, cutout)) = crate::android::window_insets(&self.app) {
            return crate::window::widest(bars, cutout);
        }
        let (width, height) = self.size();
        let gap = |from: i64, to: i64| u32::try_from(to - from).unwrap_or(0);
        if !self.content_known() {
            return [0; 4];
        }
        let rect = self.app.content_rect();
        // Before the window is laid out the rectangle is empty: nothing is known to cover
        // anything yet (it is not the whole window covered).
        if rect.right <= rect.left || rect.bottom <= rect.top {
            return [0; 4];
        }
        let (left, top) = (gap(0, rect.left.into()), gap(0, rect.top.into()));
        [left, top, gap(rect.right.into(), width.into()), gap(rect.bottom.into(), height.into())]
    }

    /// Whether the system has said where the window's content is: before it has, the
    /// content's rectangle is empty and [`Window::safe_insets`] would take the whole
    /// window for unsafe.
    fn content_known(&self) -> bool {
        let rect = self.app.content_rect();
        rect.right > rect.left && rect.bottom > rect.top
    }

    /// Pixels to a point: the screen's density over Android's 160 dots an inch.
    pub fn scale(&self) -> f32 {
        self.app.config().density().map_or(1.0, |density| density as f32 / 160.0)
    }

    /// When the display shows this frame: its start kept on the display's beat
    /// (`window::on_beat`), so a clock that reads it moves the same each frame.
    pub fn shown_at(&self) -> std::time::Instant {
        self.shown.get().unwrap_or_else(std::time::Instant::now)
    }

    /// How often the screen shows a new picture, in nanoseconds: the display's rate as
    /// Android gives it (`android.rs`, `refresh_rate`), or 0 when it does not say.
    pub fn refresh_ns(&self) -> u64 {
        crate::android::refresh_rate(&self.app).map_or(0, |hz| (1e9 / f64::from(hz)).round() as u64)
    }

    /// Does nothing on Android: a finger is no pointer to hide or hold, and
    /// [`Devices::captured`] stays false.
    pub fn capture(&self, _on: bool) {}

    /// An activity shows no title.
    pub fn set_title(&self, _title: &str) {}

    /// What a graphics device needs to draw into this window. It keeps the native window
    /// alive, and is this window's only: one the system gives later is another
    /// ([`App::moved`] is handed it).
    pub fn surface(&self) -> WindowSurface {
        WindowSurface { native: self.native.clone() }
    }
}

/// A window as a graphics device sees it: a provider of the system's window and display
/// handles, through the `raw-window-handle` traits.
#[derive(Clone)]
pub struct WindowSurface {
    native: NativeWindow,
}

impl HasWindowHandle for WindowSurface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.native.window_handle()
    }
}

impl HasDisplayHandle for WindowSurface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::android())
    }
}

/// Runs the app in the activity's window until the app returns [`Flow::Exit`] or the
/// system destroys the activity; then returns. Called on the thread `android_main` runs
/// on, which is the one the activity's events are read on.
pub fn run(options: WindowOptions, app: Box<dyn App>) -> Result<(), PlatformError> {
    let Some(system) = crate::android::app() else {
        return Err(PlatformError::NoWindow {
            reason: "the program was not started as an Android app".into(),
        });
    };
    let mut runner = Runner {
        system: system.clone(),
        app,
        life: Life::default(),
        activity: Activity::default(),
        window: None,
        devices: Devices::default(),
        finger: None,
        first: None,
        begun: false,
        fps: options.fps.map_or(PHONE_FPS, f32::from),
    };
    // How long the loop waits for an event before the next frame: not at all after a
    // frame the display paced.
    let mut wait = Duration::ZERO;
    println!("frost_player: the game is loaded; waiting for the system's window");
    while !runner.life.over() {
        // Away, or with no window yet, nothing is drawn: the loop waits for the system.
        // A first window still waiting to hear where its content is looks again soon.
        let timeout = match runner.first {
            Some(_) => Some(Duration::from_millis(10)),
            None => runner.life.plays().then_some(wait),
        };
        system.poll_events(timeout, |event| {
            if let PollEvent::Main(event) = event {
                runner.main(&event);
            }
        });
        runner.first_window();
        runner.input();
        if !runner.life.plays() {
            continue;
        }
        let started = Instant::now();
        if runner.frame() == Flow::Exit {
            runner.hear(Said::Exit);
        }
        // A frame that waited for the display is already paced; one that returned at
        // once would spin, so the loop waits out the rest of a sixtieth of a second.
        // An app that caps its pictures says how long this turn is ([`App::turn`]).
        wait = match (runner.app.turn(), started.elapsed() < UNPACED) {
            (Some(turn), _) => turn.saturating_sub(started.elapsed()),
            (None, true) => FALLBACK_FRAME.saturating_sub(started.elapsed()),
            (None, false) => Duration::ZERO,
        };
    }
    Ok(())
}

/// Tells the host page something. An app has no page, so nothing happens.
pub fn tell_page(_message: &str) {}

/// Hands the host page numbers. An app has no page, so nothing happens.
pub fn give_page(_about: &str, _numbers: &[f32]) {}

/// The game's files, the first time: the app's assets (`android.rs`).
pub fn delivered_files() -> Vec<(String, Vec<u8>)> {
    crate::android::delivered_files()
}

/// What the host said about time since the last call: an app has no host page.
pub fn time_orders() -> Vec<TimeOrder> {
    Vec::new()
}

/// Fusion modules run in the browser.
pub fn fusion_page(_: &mut [usize; 13]) {}

/// A page's .NET runtime runs C# beside a web player. An Android player has its own.
pub fn csharp_page(_: &mut [usize; 12]) {}

struct Runner {
    system: AndroidApp,
    app: Box<dyn App>,
    life: Life,
    activity: Activity,
    window: Option<Window>,
    devices: Devices,
    /// The finger the pointer follows, while one is on the screen.
    finger: Option<u64>,
    /// Since when the first window waits to be given to the app: the system says where
    /// its content is (inside the cutout and its bars) a moment after it makes the
    /// window, and a game that fills takes its frame's shape from that when it starts.
    first: Option<Instant>,
    /// The app has been given its first window.
    begun: bool,
    /// The pictures a second the game asks the system for: `[window] fps`, or 60.
    fps: f32,
}

impl Runner {
    /// One of the activity's events. This runs inside the system's wait for its answer:
    /// when it returns from the window being taken, the app has let go of the surface.
    fn main(&mut self, event: &MainEvent<'_>) {
        if let Some(name) = named(event) {
            println!("frost_player: the system says {name}");
        }
        match event {
            MainEvent::InitWindow { .. } => {
                // The window the system has now; none (taken again already) is no news.
                if let Some(native) = self.system.native_window() {
                    let window = Window {
                        app: self.system.clone(),
                        native,
                        shown: Default::default(),
                        refresh: Default::default(),
                    };
                    let known = window.content_known();
                    self.window = Some(window);
                    match self.begun || crate::life::first_window_given(known, Duration::ZERO) {
                        true => self.given(),
                        false => self.first = Some(Instant::now()),
                    }
                }
            }
            MainEvent::TerminateWindow { .. } => {
                self.first = None;
                self.hear(Said::NoWindow);
                self.window = None;
            }
            MainEvent::Destroy => {
                crate::android::destroyed();
                self.hear(Said::Destroyed);
            }
            MainEvent::Pause => self.hear(Said::Paused),
            MainEvent::Resume { .. } => self.hear(Said::Resumed),
            // In the background no finger is seen lifting, so everything is let go of.
            MainEvent::LostFocus => {
                self.let_go();
                self.activity(UNFOCUSED, true);
            }
            MainEvent::GainedFocus => self.activity(UNFOCUSED, false),
            MainEvent::LowMemory => self.app.low_memory(),
            _ => {}
        }
    }

    /// The window there is now is the app's.
    fn given(&mut self) {
        (self.first, self.begun) = (None, true);
        self.hear(Said::Window);
    }

    /// Gives the app a first window that waited, once the system has said where its
    /// content is or has taken too long to.
    fn first_window(&mut self) {
        let Some(since) = self.first else { return };
        let known = self.window.as_ref().is_some_and(Window::content_known);
        if crate::life::first_window_given(known, since.elapsed()) {
            self.given();
        }
    }

    fn activity(&mut self, reason: u8, away: bool) {
        if let Some(active) = self.activity.set(reason, away) {
            self.app.active(active);
        }
    }

    /// Tells the app what `life.rs` says it is told for this.
    fn hear(&mut self, said: Said) {
        for tell in self.life.hear(said) {
            match (tell, &self.window) {
                (Tell::Start, Some(window)) => {
                    let (width, height) = window.size();
                    println!("frost_player: starting in the window, {width} by {height}");
                    if self.app.start(window) == Flow::Exit {
                        self.hear(Said::Exit);
                        return;
                    }
                    // Asked once the app's surface is made: a swapchain connecting to the
                    // window drops a rate it was told before.
                    let told = crate::android::ask_frame_rate(&window.native, self.fps);
                    let shows = crate::android::refresh_rate(&self.system);
                    println!("{}", crate::life::rate_said(shows, self.fps, told));
                }
                (Tell::Back, Some(window)) => {
                    self.app.moved(window);
                    crate::android::ask_frame_rate(&window.native, self.fps);
                    self.app.back();
                    self.activity(SUSPENDED, false);
                }
                (Tell::Away, _) => {
                    self.let_go();
                    self.activity(SUSPENDED, true);
                    self.app.away();
                }
                (Tell::Stop, _) => self.app.stop(),
                // Told of a window there is none of: `life.rs` asks for none.
                (Tell::Start | Tell::Back, None) => {}
            }
        }
    }

    fn let_go(&mut self) {
        (self.devices.keys, self.finger) = (Keys::none(), None);
        self.devices.fingers = Fingers::default();
    }

    fn frame(&mut self) -> Flow {
        match &self.window {
            Some(window) => {
                let devices = self.devices.handed();
                let now = std::time::Instant::now();
                let refresh = window.refresh.get().unwrap_or_else(|| window.refresh_ns());
                window.refresh.set(Some(refresh));
                window.shown.set(Some(crate::window::on_beat(window.shown.get(), now, refresh)));
                let flow = self.app.frame(window, devices);
                // The rate the game asks now, told when it changes (a script's `frame.fps`):
                // the screen itself then shows that many pictures a second.
                let fps = self.app.fps().map_or(PHONE_FPS, f32::from);
                if fps != self.fps {
                    self.fps = fps;
                    let told = crate::android::ask_frame_rate(&window.native, fps);
                    let shows = crate::android::refresh_rate(&self.system);
                    println!("{}", crate::life::rate_said(shows, fps, told));
                    window.refresh.set(None);
                }
                flow
            }
            None => Flow::Continue,
        }
    }

    /// Reads the fingers and keys the system has for the activity. A key this crate does
    /// not name is left to the system. Back is the game's when it binds it
    /// ([`App::takes`]): answered here, so the system does nothing more with it. Unbound
    /// it is left to the system, which finishes the activity as it does any app's that
    /// has no use for Back (seen on Android 14): the loop ends with the app stopped, its
    /// saves finished, and the game starts again from them when it is opened again.
    fn input(&mut self) {
        let back = self.app.takes(crate::keys::Key::BACK);
        let Ok(mut events) = self.system.input_events_iter() else { return };
        let area = self.window.as_ref().map_or((0, 0), Window::size);
        while events.next(|event| match event {
            InputEvent::MotionEvent(motion) => {
                let down = match motion.action() {
                    MotionAction::Down | MotionAction::PointerDown | MotionAction::Move => true,
                    MotionAction::Up | MotionAction::PointerUp | MotionAction::Cancel => false,
                    _ => return InputStatus::Unhandled,
                };
                // A finger put down or lifted is the event's own; a move or a cancel is
                // of every finger on the screen.
                let one = matches!(
                    motion.action(),
                    MotionAction::Down
                        | MotionAction::PointerDown
                        | MotionAction::Up
                        | MotionAction::PointerUp
                );
                for pointer in motion
                    .pointers()
                    .filter(|pointer| !one || pointer.pointer_index() == motion.pointer_index())
                {
                    let id = u64::try_from(pointer.pointer_id()).unwrap_or(0);
                    let at = (f64::from(pointer.x()), f64::from(pointer.y()));
                    self.devices.touch(&mut self.finger, id, at, area, down);
                }
                InputStatus::Handled
            }
            InputEvent::KeyEvent(key) => match key_of(u32::from(key.key_code()), back) {
                Some(named) => {
                    self.devices.keys.press(named, key.action() == KeyAction::Down);
                    InputStatus::Handled
                }
                None => InputStatus::Unhandled,
            },
            _ => InputStatus::Unhandled,
        }) {}
    }
}

/// What the system says of the activity, by the name a log line gives it; none for what
/// comes often (input, a redraw asked for) or says nothing of where a start is.
fn named(event: &MainEvent<'_>) -> Option<&'static str> {
    Some(match event {
        MainEvent::InitWindow { .. } => "the window is made",
        MainEvent::TerminateWindow { .. } => "the window is taken",
        MainEvent::WindowResized { .. } => "the window is resized",
        MainEvent::GainedFocus => "focus gained",
        MainEvent::LostFocus => "focus lost",
        MainEvent::ConfigChanged { .. } => "a setting changed",
        MainEvent::LowMemory => "memory is low",
        MainEvent::Start => "start",
        MainEvent::Resume { .. } => "resume",
        MainEvent::Pause => "pause",
        MainEvent::Stop => "stop",
        MainEvent::Destroy => "destroy",
        _ => return None,
    })
}
