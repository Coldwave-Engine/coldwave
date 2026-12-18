//! The window and its event loop on a desktop and on iOS. Everything that touches
//! `winit`'s loop lives in this file. Android has its own (`android_window.rs`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};
use winit::window::{CursorGrabMode, WindowId};

use crate::activity::{Activity, EMPTY, HIDDEN, SUSPENDED, UNFOCUSED};
use crate::error::PlatformError;
use crate::keys::{Key, Keys};
use crate::window::{App, Devices, Fingers, Flow, Pointer, TimeOrder, WindowOptions};

/// A frame that returns faster than this presented nothing that waited for the display.
const UNPACED: Duration = Duration::from_millis(4);
/// How long a frame lasts when the display does not pace the loop.
const FALLBACK_FRAME: Duration = Duration::from_micros(16_667);

/// The open window.
pub struct Window {
    inner: Arc<winit::window::Window>,
    /// Whether the app asks for the pointer to be captured ([`Window::capture`]).
    wanted: std::cell::Cell<bool>,
    /// When this frame is shown ([`Window::shown_at`]).
    shown: std::cell::Cell<Option<Instant>>,
}

impl Window {
    /// The drawing area's size in pixels. Either side is 0 while the window is minimised.
    pub fn size(&self) -> (u32, u32) {
        // On iOS the inner size is the safe area, inside the notch and the home bar; the
        // view drawn into, and the place a finger is given in, is the whole screen.
        #[cfg(target_os = "ios")]
        let size = self.inner.outer_size();
        #[cfg(not(target_os = "ios"))]
        let size = self.inner.inner_size();
        (size.width, size.height)
    }

    /// How far in from each side of the drawing area what is safe to draw on begins, in
    /// pixels: left, top, right, bottom. A phone's screen has a notch or an island, a
    /// cutout and a home bar the system keeps; a desktop's window has none, all 0.
    pub fn safe_insets(&self) -> [u32; 4] {
        let (width, height) = self.size();
        let gap = |from: i64, to: i64| u32::try_from(to - from).unwrap_or(0);
        #[cfg(target_os = "ios")]
        {
            let (Ok(inner), Ok(outer)) = (self.inner.inner_position(), self.inner.outer_position()) else {
                return [0; 4];
            };
            let safe = self.inner.inner_size();
            let (left, top) = (gap(outer.x.into(), inner.x.into()), gap(outer.y.into(), inner.y.into()));
            let right = gap(i64::from(left) + i64::from(safe.width), width.into());
            let bottom = gap(i64::from(top) + i64::from(safe.height), height.into());
            [left, top, right, bottom]
        }
        #[cfg(not(target_os = "ios"))]
        {
            let _ = (width, height, gap);
            [0; 4]
        }
    }

    /// Pixels to a point, the system's unit of a thumb's or a word's size: 1 on most
    /// desktops, 2 or 3 on a phone.
    pub fn scale(&self) -> f32 {
        self.inner.scale_factor() as f32
    }

    /// When the display shows this frame: its start kept on the display's beat
    /// (`window::on_beat`), so a clock that reads it moves the same each frame.
    pub fn shown_at(&self) -> Instant {
        self.shown.get().unwrap_or_else(Instant::now)
    }

    /// How often the screen the window is on shows a new picture, in nanoseconds: 0 when
    /// the system does not say.
    pub fn refresh_ns(&self) -> u64 {
        let rate = self.inner.current_monitor().and_then(|monitor| monitor.refresh_rate_millihertz());
        rate.filter(|rate| *rate > 0).map_or(0, |rate| 1_000_000_000_000 / u64::from(rate))
    }

    /// Asks for the pointer to be captured (hidden, held where it is, its motion the
    /// device's own) or let go, from the end of this frame: once the window has the focus
    /// and the system grants it, [`Devices::captured`] says so. Let go, it is shown again
    /// where it was. A window that loses the focus lets it go, and takes it again when it
    /// has the focus back while the app still asks.
    pub fn capture(&self, on: bool) {
        self.wanted.set(on);
    }

    /// Changes the text in the title bar.
    pub fn set_title(&self, title: &str) {
        self.inner.set_title(title);
    }

    /// What a graphics device needs to draw into this window. It keeps the window alive,
    /// so it may outlive this reference.
    pub fn surface(&self) -> WindowSurface {
        WindowSurface { window: Arc::clone(&self.inner) }
    }
}

/// A window as a graphics device sees it: a provider of the operating system's window
/// and display handles, through the `raw-window-handle` traits.
#[derive(Clone)]
pub struct WindowSurface {
    window: Arc<winit::window::Window>,
}

impl HasWindowHandle for WindowSurface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.window.window_handle()
    }
}

impl HasDisplayHandle for WindowSurface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.window.display_handle()
    }
}

/// Opens a window and runs the app in it until the app returns [`Flow::Exit`] or the
/// user closes the window; then drops the app and returns. Must be called on the
/// program's first thread: macOS allows a window nowhere else.
pub fn run(options: WindowOptions, app: Box<dyn App>) -> Result<(), PlatformError> {
    let event_loop = EventLoop::builder()
        .build()
        .map_err(|error| PlatformError::NoWindow { reason: crate::error::foreign(error) })?;
    let mut runner = Runner {
        options,
        app,
        window: None,
        devices: Devices::default(),
        finger: None,
        failed: None,
        stopped: false,
        away: false,
        activity: Activity::default(),
        captured: Captured::default(),
        #[cfg(feature = "pads")]
        pads: crate::pads::Pads::open(),
    };
    event_loop
        .run_app(&mut runner)
        .map_err(|error| PlatformError::Loop { reason: crate::error::foreign(error) })?;
    runner.failed.map_or(Ok(()), Err)
}

/// Tells the host page something. A desktop has no page, so nothing happens.
pub fn tell_page(_message: &str) {}

/// Hands the host page numbers. A desktop has no page, so nothing happens.
pub fn give_page(_about: &str, _numbers: &[f32]) {}

/// Files the host handed to the program since the last call. A desktop hands over none:
/// its files are on disk.
pub fn delivered_files() -> Vec<(String, Vec<u8>)> {
    Vec::new()
}

/// What the host said about time since the last call. A desktop has no host page, so
/// nothing: there time is set through the protocol.
pub fn time_orders() -> Vec<TimeOrder> {
    Vec::new()
}

struct Runner {
    options: WindowOptions,
    app: Box<dyn App>,
    window: Option<Window>,
    devices: Devices,
    /// The finger the pointer follows, while one is on the screen.
    finger: Option<u64>,
    failed: Option<PlatformError>,
    /// The app was told the program ends.
    stopped: bool,
    /// The program is away (a phone's app in the background): no frames.
    away: bool,
    activity: Activity,
    captured: Captured,
    #[cfg(feature = "pads")]
    pads: crate::pads::Pads,
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            // Back from the background: the window is the one there was, and the app
            // makes what it draws into again from it.
            self.come_back();
            return;
        }
        let attributes = winit::window::Window::default_attributes().with_title(self.options.title.clone());
        // On a phone the window is the screen: a size given would make it that many points
        // (iOS), part of the screen.
        let phone = cfg!(target_os = "ios");
        let size = LogicalSize::new(self.options.width, self.options.height);
        let attributes = if phone { attributes } else { attributes.with_inner_size(size) };
        let attributes = match self.options.fullscreen && !phone {
            true => attributes.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None))),
            false => attributes,
        };
        // With the scene life cycle (iOS 27 starts no app without it) the status
        // bar is the window's own to hide: the Info.plist's `UIStatusBarHidden` covers
        // the launch only, and a shown bar is drawn over the game.
        #[cfg(target_os = "ios")]
        let attributes = {
            use winit::platform::ios::WindowAttributesExtIOS;
            attributes.with_prefers_status_bar_hidden(true)
        };
        match event_loop.create_window(attributes) {
            Ok(window) => {
                let window = Window {
                    inner: Arc::new(window),
                    wanted: std::cell::Cell::new(false),
                    shown: std::cell::Cell::new(None),
                };
                if self.app.start(&window) == Flow::Exit {
                    event_loop.exit();
                }
                self.window = Some(window);
            }
            Err(error) => {
                self.failed = Some(PlatformError::NoWindow { reason: crate::error::foreign(error) });
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // With the window in the background no key-up arrives, so let go of everything.
            WindowEvent::Focused(false) => {
                (self.devices.keys, self.finger) = (Keys::none(), None);
                self.devices.fingers = Fingers::default();
                self.activity(UNFOCUSED, true);
                self.captured.focused = false;
                self.let_go();
            }
            WindowEvent::Focused(true) => {
                self.captured.focused = true;
                self.activity(UNFOCUSED, false);
            }
            WindowEvent::Occluded(hidden) => self.activity(HIDDEN, hidden),
            WindowEvent::Resized(size) => self.activity(EMPTY, size.width == 0 || size.height == 0),
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.window.as_ref().map_or(1.0, |window| window.inner.scale_factor());
                let [across, away] = notches(delta, scale);
                self.devices.motion.0[0] += away;
                self.devices.motion.0[1] += across;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if let Some(key) = key_of(code) {
                        self.devices.keys.press(key, event.state == ElementState::Pressed);
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                // Captured, the device's own motion is read instead (`device_event`).
                if let (Some((x, y)), false) = (self.captured.cursor, self.captured.held) {
                    self.devices.motion.0[2] += (position.x - x) as f32;
                    self.devices.motion.0[3] += (position.y - y) as f32;
                }
                self.captured.cursor = Some((position.x, position.y));
                self.point(position.x, position.y);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(key) = button_of(button) {
                    self.devices.keys.press(key, state == ElementState::Pressed);
                }
            }
            // Every finger is followed in `fingers`; the first one down is also the
            // pointer with its main button held.
            WindowEvent::Touch(touch) => {
                let down = matches!(touch.phase, TouchPhase::Started | TouchPhase::Moved);
                let area = self.window.as_ref().map_or((0, 0), Window::size);
                let at = (touch.location.x, touch.location.y);
                self.devices.touch(&mut self.finger, touch.id, at, area, down);
            }
            _ => {}
        }
    }

    // The mouse's own motion, unaccelerated where the system gives it so: read while the
    // pointer is captured, when the cursor itself stands still.
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (DeviceEvent::MouseMotion { delta: (x, y) }, true) = (event, self.captured.held) {
            self.devices.motion.0[2] += x as f32;
            self.devices.motion.0[3] += y as f32;
        }
    }

    // A phone's app sent to the background; a desktop's window is never suspended.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        if self.window.is_some() {
            self.leave();
        }
    }

    // An iPhone's warning that memory is low; no desktop sends one.
    fn memory_warning(&mut self, _: &ActiveEventLoop) {
        self.app.low_memory();
    }

    // Called on every way out, the system's quit among them, before the process ends.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.stop();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = &self.window else { return };
        if event_loop.exiting() {
            return;
        }
        // Away, nothing is drawn or played: the loop waits for the system's next event.
        if self.away {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        #[cfg(feature = "pads")]
        {
            self.devices.pads = self.pads.read();
        }
        let started = Instant::now();
        window.shown.set(Some(crate::window::on_beat(window.shown.get(), started, window.refresh_ns())));
        self.devices.captured = self.captured.held;
        let devices = self.devices.handed();
        if self.app.frame(window, devices) == Flow::Exit {
            event_loop.exit();
        }
        // The motion was this frame's; the next starts from none.
        self.devices.motion = crate::keys::Motion::NONE;
        self.follow_capture();
        // A frame that waited for the display is already paced; go straight on. One that
        // returned at once would spin, so it waits out the rest of a sixtieth of a second.
        // An app that caps its pictures says how long this turn is ([`App::turn`]).
        event_loop.set_control_flow(match (self.app.turn(), started.elapsed() < UNPACED) {
            (Some(turn), _) => ControlFlow::WaitUntil(started + turn),
            (None, true) => ControlFlow::WaitUntil(started + FALLBACK_FRAME),
            (None, false) => ControlFlow::Poll,
        });
    }
}

impl Runner {
    fn activity(&mut self, reason: u8, away: bool) {
        if let Some(active) = self.activity.set(reason, away) {
            self.app.active(active);
        }
    }

    /// The program goes away with its window (a phone's app sent to the background): the
    /// app is told once, before the system takes the window's surface, and every key and
    /// finger is let go of, since none is seen lifting from here on.
    fn leave(&mut self) {
        self.activity(SUSPENDED, true);
        if !std::mem::replace(&mut self.away, true) {
            (self.devices.keys, self.finger) = (Keys::none(), None);
            self.devices.fingers = Fingers::default();
            self.app.away();
        }
    }

    /// The program is back: the app is told once, and only after it was told it left.
    fn come_back(&mut self) {
        self.activity(SUSPENDED, false);
        if std::mem::take(&mut self.away) {
            self.app.back();
        }
    }

    /// Captures the pointer or lets it go, as the app asks, while the window has the
    /// focus. Locked where the system can (macOS, Wayland), else held inside the window
    /// (Windows, X11); hidden either way, and put back where it was when let go. A phone
    /// has no pointer to capture and grants nothing.
    fn follow_capture(&mut self) {
        let Some(window) = &self.window else { return };
        let wanted = window.wanted.get() && self.captured.focused;
        if wanted == self.captured.held || cfg!(any(target_os = "ios", target_os = "android")) {
            return;
        }
        if !wanted {
            self.let_go();
            return;
        }
        let inner = &window.inner;
        let held = inner
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| inner.set_cursor_grab(CursorGrabMode::Confined))
            .is_ok();
        if held {
            inner.set_cursor_visible(false);
            self.captured.kept = self.captured.cursor;
        }
        self.captured.held = held;
    }

    /// Lets a captured pointer go: shown again, where it was when it was captured.
    fn let_go(&mut self) {
        let Some(window) = &self.window else { return };
        if !std::mem::take(&mut self.captured.held) {
            return;
        }
        let inner = &window.inner;
        let _ = inner.set_cursor_grab(CursorGrabMode::None);
        inner.set_cursor_visible(true);
        if let Some((x, y)) = self.captured.kept.take() {
            let _ = inner.set_cursor_position(winit::dpi::PhysicalPosition::new(x, y));
        }
    }

    /// Tells the app the program ends, once.
    fn stop(&mut self) {
        if !std::mem::replace(&mut self.stopped, true) {
            self.app.stop();
        }
    }

    /// The pointer is at this place in the window, in pixels from its top-left corner.
    fn point(&mut self, x: f64, y: f64) {
        let Some(window) = &self.window else { return };
        let (width, height) = window.size();
        if let Some(pointer) = Pointer::within(x, y, f64::from(width), f64::from(height)) {
            self.devices.pointer = Some(pointer);
        }
    }
}

/// Where the pointer's capture stands: what the system granted, where the cursor was when
/// it was captured, where it is now, and whether the window has the focus.
#[derive(Debug)]
struct Captured {
    held: bool,
    kept: Option<(f64, f64)>,
    cursor: Option<(f64, f64)>,
    focused: bool,
}

impl Default for Captured {
    fn default() -> Self {
        Self { held: false, kept: None, cursor: None, focused: true }
    }
}

/// A wheel's turn as notches across (right) and away from the person: a line is a notch,
/// and a touchpad's pixels (in points, `scale` pixels each) are a notch every 100.
fn notches(delta: MouseScrollDelta, scale: f64) -> [f32; 2] {
    // winit's sign is the content's way: a wheel turned away moves it down (+y), and one
    // pushed right moves it left (-x).
    match delta {
        MouseScrollDelta::LineDelta(x, y) => [-x, y],
        MouseScrollDelta::PixelDelta(at) => {
            let points = |pixels: f64| (pixels / scale.max(0.01) / 100.0) as f32;
            [-points(at.x), points(at.y)]
        }
    }
}

/// `MouseLeft`: the first of the buttons, which follow the 44 keys.
#[cfg(test)]
const MAIN_BUTTON: Key = Key::BUTTONS[0];

/// The key a mouse button is, when it is one this crate names.
fn button_of(button: MouseButton) -> Option<Key> {
    match button {
        MouseButton::Left => Some(Key::BUTTONS[0]),
        MouseButton::Right => Some(Key::BUTTONS[1]),
        MouseButton::Middle => Some(Key::BUTTONS[2]),
        _ => None,
    }
}

/// The key at a physical position, when it is one this crate names.
fn key_of(code: KeyCode) -> Option<Key> {
    const LETTERS: [KeyCode; 26] = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    // The same order as `keys::NAMED`.
    const NAMED: [KeyCode; 8] = [
        KeyCode::Space,
        KeyCode::Enter,
        KeyCode::Tab,
        KeyCode::Escape,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
    ];
    // The rest of the keyboard, the same order as `keys::NAMED` after the pad's buttons.
    const REST: [KeyCode; 53] = [
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::Insert,
        KeyCode::Delete,
        KeyCode::Backspace,
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::CapsLock,
        KeyCode::BracketLeft,
        KeyCode::BracketRight,
        KeyCode::Semicolon,
        KeyCode::Quote,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
        KeyCode::Backslash,
        KeyCode::Minus,
        KeyCode::Equal,
        KeyCode::Backquote,
        KeyCode::Numpad0,
        KeyCode::Numpad1,
        KeyCode::Numpad2,
        KeyCode::Numpad3,
        KeyCode::Numpad4,
        KeyCode::Numpad5,
        KeyCode::Numpad6,
        KeyCode::Numpad7,
        KeyCode::Numpad8,
        KeyCode::Numpad9,
        KeyCode::NumpadAdd,
        KeyCode::NumpadSubtract,
        KeyCode::NumpadMultiply,
        KeyCode::NumpadDivide,
        KeyCode::NumpadDecimal,
        KeyCode::NumpadEnter,
    ];
    if let Some(at) = REST.iter().position(|known| *known == code) {
        return Key::at(63 + at as u8);
    }
    let index = LETTERS.iter().chain(&DIGITS).chain(&NAMED).position(|known| *known == code)?;
    Key::at(index as u8)
}

/// Fusion modules run in the browser. A desktop uses the C# runtime instead.
pub fn fusion_page(_: &mut [usize; 13]) {}

/// A page's .NET runtime runs C# beside a web player. A desktop has its own.
pub fn csharp_page(_: &mut [usize; 12]) {}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn physical_keys_map_to_the_keys_with_the_same_names() {
        let cases = [
            (KeyCode::KeyA, "A"),
            (KeyCode::KeyD, "D"),
            (KeyCode::KeyZ, "Z"),
            (KeyCode::Digit0, "0"),
            (KeyCode::Digit9, "9"),
            (KeyCode::Space, "Space"),
            (KeyCode::Enter, "Enter"),
            (KeyCode::Tab, "Tab"),
            (KeyCode::Escape, "Escape"),
            (KeyCode::ArrowLeft, "Left"),
            (KeyCode::ArrowRight, "Right"),
            (KeyCode::ArrowUp, "Up"),
            (KeyCode::ArrowDown, "Down"),
            (KeyCode::PageUp, "PageUp"),
            (KeyCode::F1, "F1"),
            (KeyCode::F12, "F12"),
            (KeyCode::ShiftLeft, "ShiftLeft"),
            (KeyCode::ControlRight, "ControlRight"),
            (KeyCode::Backquote, "Backquote"),
            (KeyCode::Numpad7, "Numpad7"),
            (KeyCode::NumpadEnter, "NumpadEnter"),
        ];
        for (code, name) in cases {
            assert_eq!(key_of(code).map(Key::name).as_deref(), Some(name));
        }
        // Every name of the rest of the keyboard is its winit code's, as a browser's.
        // Android's Back, the last key, is no keyboard's.
        for key in (63..Key::COUNT).filter_map(Key::at).filter(|key| *key != Key::BACK) {
            assert_eq!(key_of_name(&key.name()), Some(key), "{}", key.name());
        }
        assert_eq!(key_of_name("Back"), None);
        assert_eq!(key_of(KeyCode::Pause), None);
        let all = (0..Key::COUNT).filter_map(Key::at).count();
        assert_eq!(
            all,
            26 + 10 + 8 + 3 + 16 + 53 + 1,
            "every key has a physical key in the tables above, or is a button of the pointer or a pad, or is Android's Back"
        );
    }

    #[test]
    fn mouse_buttons_are_the_keys_with_their_names() {
        let cases = [
            (MouseButton::Left, "MouseLeft"),
            (MouseButton::Right, "MouseRight"),
            (MouseButton::Middle, "MouseMiddle"),
        ];
        for (button, name) in cases {
            assert_eq!(button_of(button).map(Key::name).as_deref(), Some(name));
        }
        assert_eq!(button_of(MouseButton::Back), None);
        assert_eq!(MAIN_BUTTON.name(), "MouseLeft");
    }

    /// An app that writes down what it is told of the program going away and coming back.
    struct Told(Rc<std::cell::RefCell<Vec<&'static str>>>);

    impl App for Told {
        fn start(&mut self, _: &Window) -> Flow {
            Flow::Continue
        }

        fn frame(&mut self, _: &Window, _: Devices) -> Flow {
            Flow::Continue
        }

        fn stop(&mut self) {
            self.0.borrow_mut().push("stop");
        }

        fn away(&mut self) {
            self.0.borrow_mut().push("away");
        }

        fn back(&mut self) {
            self.0.borrow_mut().push("back");
        }
    }

    /// What Android does to a running app, in the orders it does it: the surface taken
    /// (`suspended`) and given back (`resumed`), either said twice, back before any away,
    /// and the end while away. The app hears each change once, in order.
    #[test]
    fn an_app_is_told_once_each_time_the_program_goes_away_and_comes_back() {
        let told = Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut runner = Runner {
            options: WindowOptions {
                title: String::new(),
                width: 1,
                height: 1,
                fullscreen: false,
                fps: None,
            },
            app: Box::new(Told(Rc::clone(&told))),
            window: None,
            devices: Devices::default(),
            finger: Some(7),
            failed: None,
            stopped: false,
            away: false,
            activity: Activity::default(),
            captured: Captured::default(),
            #[cfg(feature = "pads")]
            pads: crate::pads::Pads::open(),
        };
        runner.devices.keys.set(MAIN_BUTTON, true);
        runner.devices.fingers.down(7, Pointer { x: 0.5, y: 0.5 });
        // A window made for the first time is not a way back.
        runner.come_back();
        assert!(told.borrow().is_empty());
        runner.leave();
        // Nothing is held while away: no finger is seen lifting there.
        assert_eq!(runner.devices.keys, Keys::none());
        assert_eq!(runner.devices.fingers, Fingers::default());
        assert_eq!(runner.finger, None);
        runner.leave();
        assert_eq!(*told.borrow(), ["away"]);
        runner.come_back();
        runner.come_back();
        assert_eq!(*told.borrow(), ["away", "back"]);
        // Away again, and the program ends there: stopped once, and not brought back.
        runner.leave();
        runner.stop();
        runner.stop();
        assert_eq!(*told.borrow(), ["away", "back", "away", "stop"]);
        assert!(runner.away);
    }

    /// An app that counts how often it was told the program ends.
    struct Counted(Rc<Cell<u32>>);

    impl App for Counted {
        fn start(&mut self, _: &Window) -> Flow {
            Flow::Continue
        }

        fn frame(&mut self, _: &Window, _: Devices) -> Flow {
            Flow::Continue
        }

        fn stop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn an_app_is_told_once_that_the_program_ends() {
        let told = Rc::new(Cell::new(0));
        let mut runner = Runner {
            options: WindowOptions {
                title: String::new(),
                width: 1,
                height: 1,
                fullscreen: false,
                fps: None,
            },
            app: Box::new(Counted(Rc::clone(&told))),
            window: None,
            devices: Devices::default(),
            finger: None,
            failed: None,
            stopped: false,
            away: false,
            activity: Activity::default(),
            captured: Captured::default(),
            #[cfg(feature = "pads")]
            pads: crate::pads::Pads::open(),
        };
        // What winit's `exiting` calls, on a closed window and on the system's quit alike.
        runner.stop();
        runner.stop();
        assert_eq!(told.get(), 1);
    }

    #[test]
    fn a_wheel_turned_away_is_a_notch_up_and_a_touchpad_a_notch_every_hundred_points() {
        assert_eq!(notches(MouseScrollDelta::LineDelta(0.0, 1.0), 1.0), [-0.0, 1.0]);
        assert_eq!(notches(MouseScrollDelta::LineDelta(-2.0, 0.0), 1.0), [2.0, 0.0]);
        let pixels = MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, -300.0));
        assert_eq!(notches(pixels, 2.0), [-0.0, -1.5], "300 pixels at 2 a point are 150 points");
    }

    /// The winit code of a key's name, by winit's own name for it.
    fn key_of_name(name: &str) -> Option<Key> {
        // winit names its codes as a browser does; Debug prints that name.
        ALL_CODES.iter().find(|code| format!("{code:?}") == name).and_then(|code| key_of(*code))
    }

    const ALL_CODES: [KeyCode; 53] = [
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::Insert,
        KeyCode::Delete,
        KeyCode::Backspace,
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::CapsLock,
        KeyCode::BracketLeft,
        KeyCode::BracketRight,
        KeyCode::Semicolon,
        KeyCode::Quote,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
        KeyCode::Backslash,
        KeyCode::Minus,
        KeyCode::Equal,
        KeyCode::Backquote,
        KeyCode::Numpad0,
        KeyCode::Numpad1,
        KeyCode::Numpad2,
        KeyCode::Numpad3,
        KeyCode::Numpad4,
        KeyCode::Numpad5,
        KeyCode::Numpad6,
        KeyCode::Numpad7,
        KeyCode::Numpad8,
        KeyCode::Numpad9,
        KeyCode::NumpadAdd,
        KeyCode::NumpadSubtract,
        KeyCode::NumpadMultiply,
        KeyCode::NumpadDivide,
        KeyCode::NumpadDecimal,
        KeyCode::NumpadEnter,
    ];
}
