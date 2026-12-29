//! The session's screen: a window it presents to, and the pictures it draws off-screen
//! for a client. Moved here from `session.rs`, unchanged.

#[cfg(feature = "protocol")]
use std::time::Instant;

use super::*;
use std::path::Path;

mod between;
#[cfg(all(feature = "protocol", feature = "render"))]
mod moments;
#[cfg(feature = "protocol")]
mod shot;
#[cfg(feature = "show")]
mod shown;
pub(crate) use between::Between;
#[cfg(feature = "protocol")]
pub(crate) use shot::Shooting;
#[cfg(feature = "show")]
pub(crate) use shown::Showing;

impl Session {
    /// Whether the game has baked light (`[render.baked]`): what `frost export` bakes for
    /// each scene, and what gives its player the grid's reader.
    pub fn bakes(&self) -> bool {
        #[cfg(all(feature = "render", feature = "baked"))]
        return self.game.painter.light.is_some();
        #[cfg(not(all(feature = "render", feature = "baked")))]
        false
    }

    /// Whether the game has a flat mirror or screen-space reflections (`[render] mirror` or
    /// `ssr` in its project file, as read):
    /// what gives its player the mirror's pass and reader (`frost export`).
    pub fn mirrors(&self) -> bool {
        #[cfg(feature = "mirror")]
        return self.game.read_as.as_ref().is_some_and(|project| {
            project.mirror.is_some() || project.render.as_ref().is_some_and(|graph| graph.raster.ssr)
        });
        #[cfg(not(feature = "mirror"))]
        false
    }

    /// Every scene's baked light (`[render.baked]`) as a player reads it, by the scene's
    /// file: what `frost export` writes beside each as `SCENE.baked`, and `frost cook` keeps
    /// in the cache. Each scene is started in this session to bake it, as a script's
    /// `scene.load` starts it, so this is for a session loaded for the purpose. Nothing for
    /// a game with no bake.
    #[cfg(feature = "protocol")]
    pub fn baked_scenes(&mut self) -> Result<Vec<(std::path::PathBuf, Vec<u8>)>, RemoteError> {
        #[cfg(all(feature = "render", feature = "baked"))]
        {
            if self.game.painter.light.is_none() {
                return Ok(Vec::new());
            }
            let folder =
                self.game.files.first().and_then(|path| path.parent()).unwrap_or(Path::new("")).to_owned();
            let names: Vec<String> = self.game.scenes.iter().map(|(name, _)| name.clone()).collect();
            let mut baked = Vec::new();
            for name in names {
                self.game.load_scene(&name)?;
                if let Some(bytes) = self.game.painter.baked_bytes() {
                    baked.push((folder.join(&name), bytes));
                }
            }
            Ok(baked)
        }
        #[cfg(not(all(feature = "render", feature = "baked")))]
        Ok(Vec::new())
    }

    /// The colour behind everything, as 0xRRGGBB, from the project's `[window] background`.
    #[cfg(feature = "protocol")]
    pub fn background(&self) -> u32 {
        self.game.background
    }

    /// Show a development message in the window, outside the world and captured frames.
    #[cfg(feature = "render")]
    pub fn notice(&mut self, text: &str, error: bool) {
        self.game.painter.renderer.notice(text, error);
    }

    /// Opens the graphics device on a window, so [`Session::present`] can draw into it,
    /// and the sound output when the game has sounds ([`Session::silent`] says if that
    /// gave nothing).
    /// `width` and `height` are the window's size in pixels. On macOS, call this on the
    /// program's first thread.
    pub fn open_window(
        &mut self,
        window: impl WindowSource,
        width: u32,
        height: u32,
    ) -> Result<(), RemoteError> {
        let (gfx, surface) =
            Gfx::windowed(window, width, height, frost_platform::work_is_done_when_submitted())
                .map_err(RemoteError::Gfx)?;
        // `[window] vsync = false`: pictures are shown as they are drawn, where the
        // adapter can; the cap, if the game asks one, is then the loop's own to keep.
        #[cfg(feature = "wgpu")]
        let surface = {
            let mut surface = surface;
            if !self.game.vsync {
                surface.set_vsync(false);
            }
            surface
        };
        self.screen = Some(Screen {
            gfx,
            target: None,
            surface: Some(surface),
            scale: 1.0,
            pixels: 0,
            between: Between::default(),
            #[cfg(feature = "protocol")]
            shadow: None,
            #[cfg(feature = "protocol")]
            light: None,
            #[cfg(feature = "show")]
            shown: None,
        });
        let folder = self.path.parent().unwrap_or(Path::new("")).to_owned();
        self.game.painter.device_changed(&self.source, &folder, &self.game.images);
        self.open_sound();
        Ok(())
    }

    /// Presents to the window with vsync or without ([`frost_gfx::Surface::set_vsync`]):
    /// without, a frame is shown as soon as it is drawn, for measuring what a frame costs.
    /// False when there is no window or it cannot present without vsync.
    /// A page's frames come when the browser asks: there vsync stays on.
    pub fn set_vsync(&mut self, on: bool) -> bool {
        match &mut self.screen {
            #[cfg(feature = "wgpu")]
            Some(Screen { surface: Some(surface), .. }) => surface.set_vsync(on),
            #[cfg(not(feature = "wgpu"))]
            Some(Screen { surface: Some(_), .. }) => on,
            _ => false,
        }
    }

    /// Whether the window's frames wait for the display: null with no window.
    pub fn vsync(&self) -> Option<bool> {
        self.screen.as_ref()?.surface.as_ref().map(vsync_of)
    }

    /// What the game asks of the display now: the most pictures a second (0: as many as
    /// the display shows) and how large its 3D scene is drawn, as its project file says
    /// (`[window] fps`, `[render] scale`) or a script asked since (`frame.fps`,
    /// `frame.scale`). What a measurement names beside its numbers.
    pub fn displayed(&self) -> frost_core::Display {
        self.game.display
    }

    /// Draws the game in the tier `name` of its project file from now on, as a script's
    /// `frame.tier(name)` does: for a tool that measures a tier. A sentence when the file
    /// has no such tier.
    pub fn ask_tier(&mut self, name: &str) -> Result<(), String> {
        let tiers = self.game.read_as.as_ref().map(|project| project.tiers()).unwrap_or_default();
        let asked = frost_core::Display::tier_of("`--tier`", &tiers, name)?;
        self.game.show(asked);
        Ok(())
    }

    /// The quality tier the game is drawn in, by its name in the project file's `[tiers]`;
    /// none while it is drawn as the file is written.
    pub fn tier(&self) -> Option<&str> {
        let at = usize::from(self.game.display.tier).checked_sub(1)?;
        self.game.read_as.as_ref()?.tiers.get(at).map(|tier| tier.name.as_str())
    }

    /// How long a turn of the loop that presents should last from its start, under a cap:
    /// until the next picture is due, a sixtieth of a second at most, so that a picture
    /// is drawn at its own moment whatever the display's rate and the steps keep their
    /// pace between. None with no cap, no window, or a picture due now: the loop is then
    /// the platform's to pace (the display, or its own sixtieth for a turn that drew
    /// nothing).
    pub fn turn(&self) -> Option<std::time::Duration> {
        self.vsync()?;
        if self.away {
            return None;
        }
        self.game.pace.wait(std::time::Instant::now())
    }

    /// Says how many pixels to a point the window has now (`frost_platform::Window::scale`):
    /// 2 on a Retina screen, where a window of 960 by 540 points draws 1920 by 1080 pixels.
    pub fn set_window_scale(&mut self, scale: f32) {
        if let Some(screen) = &mut self.screen {
            screen.scale = scale;
        }
    }

    /// Says how many pixels the window's 3D scene may be drawn with, from the next picture
    /// on: a window with more draws its scene smaller and brings it to the window, as
    /// `[render] scale` does, with the interface over it at the window's own pixels. 0 (as
    /// a window starts): all of them. Only the picture changes; `frame.scale` reads what the
    /// game asked, and nothing of the world follows it. A picture drawn off the window
    /// (`draw`, `capture`) is drawn at the scale in force.
    pub fn set_scene_pixels(&mut self, pixels: u64) {
        if let Some(screen) = &mut self.screen {
            screen.pixels = pixels;
        }
    }

    /// The window the session draws into: its size in pixels, its pixels to a point and
    /// whether its frames wait for the display. None with no window.
    pub fn window(&self) -> Option<((u32, u32), f32, bool)> {
        let screen = self.screen.as_ref()?;
        let surface = screen.surface.as_ref()?;
        Some(((surface.width(), surface.height()), screen.scale, vsync_of(surface)))
    }

    /// How far in from the window's left, top, right and bottom the frame may be drawn,
    /// in pixels: a phone's safe area (`frost_platform::Window::safe_insets`). The frame is
    /// fitted inside it at its own shape; the bars beside it run under the rest, and the
    /// pointer and fingers are found in the frame where it is drawn. Not the game's: no
    /// script reads it and nothing of the world or its checksum changes with it.
    pub fn set_safe_area(&mut self, insets: [u32; 4]) {
        self.safe = insets;
    }

    /// How the shown finger slots look: the project's `[input] controls`.
    pub fn controls_look(&self) -> crate::project::ControlsLook {
        self.game.controls
    }

    /// The touch controls the player draws over the game from now on (`Play::controls`),
    /// laid out by the renderer at `scale` pixels to a point (the window's), looking as the
    /// project's `[input] controls` says. The player's, not the game's: nothing of the
    /// world, a checksum or a picture `frost run` takes.
    pub fn show_controls(&mut self, controls: &[crate::Control], scale: f32) {
        self.controls.0 = controls.to_vec();
        self.controls.1 = scale;
    }

    /// Draws `controls` over every off-screen picture from now on as a phone shows them
    /// over the game, at `scale` pixels to a point: `frost run --touch`, which shows what
    /// a phone would with no phone. Nothing of the world or a checksum changes.
    pub fn show_controls_in_pictures(&mut self, controls: &[crate::Control], scale: f32) {
        self.controls = (controls.to_vec(), scale, true);
    }

    /// Draws "Made with Coldwave" over every picture from now on, `seconds` after it began
    /// and covering the game by `shown` (0 to 1), or none (`None`): what a player shows
    /// before the game's first step ([`crate::SplashClock`]), and `frost run --splash`.
    /// The player's picture: nothing of the world, a checksum or a recording changes.
    pub fn show_splash(&mut self, splash: Option<(f32, f32)>) {
        self.game.splash.1 = splash;
    }

    /// A shipped player's catch of a script's failed step (`fatal = "fatal.toml"` in the
    /// project): the game's scene is replaced by that one at once, its scripts are not told
    /// (the step that failed would fail again), and each `Text` whose `source` is `"error"`
    /// shows `error`. Nothing is stepped after it; [`Session::reset`] starts the game again,
    /// with the person's saves. False, and nothing done, when the project names no card.
    pub fn show_fatal(&mut self, error: &str) -> Result<bool, RemoteError> {
        let shown = self.game.show_fatal(error)?;
        self.hear();
        Ok(shown)
    }

    /// What [`Session::set_safe_area`] last said: all 0 on a desktop and in a browser.
    pub fn safe_area(&self) -> [u32; 4] {
        self.safe
    }

    /// The program is going away (a phone's app sent to the background): the window's
    /// surface is let go of, as the system takes it back, and the sound is held. Nothing
    /// is drawn until [`Session::back`]; the game is not stepped by this, so a caller that
    /// keeps a clock starts it again on the way back (`Play::start`).
    pub fn away(&mut self) {
        if let Some(Screen { surface: Some(surface), .. }) = &mut self.screen {
            surface.let_go();
        }
        self.away = true;
        self.hold_sound(true);
    }

    /// The window is another than the one opened: Android took that one while the
    /// program was away and gave this. What was drawn into is let go of, and the next
    /// present makes the surface from the new window.
    pub fn moved(&mut self, window: impl WindowSource) {
        if let Some(Screen { surface: Some(surface), .. }) = &mut self.screen {
            surface.moved_to(window);
        }
    }

    /// The program is back after [`Session::away`]: the next present makes the window's
    /// surface again, and the sound goes on from where it was held.
    pub fn back(&mut self) {
        self.game.pace.reset();
        self.away = false;
        self.hold_sound(false);
    }

    /// The step the recorded input ends at, once it was read (a recording in a file of its
    /// own is read at the first step): where its longest player's input ends. Past it,
    /// every action is at rest. `frost test --write` writes a run that long at least, and a
    /// player that measures (`--measure`) plays to it.
    pub fn recorded_steps(&self) -> u64 {
        self.game.recorded_end()
    }

    /// Draws the world as it is now into the window, `width` by `height` pixels, and
    /// hands the frame to the display. The frame keeps its shape, as large as fits, in the
    /// middle of the window, with the background colour beside it.
    /// Returns whether a picture was shown: a hidden, covered or minimised window shows
    /// none, and that is not an error. The game does not wait for one: it steps, answers
    /// the protocol and takes reloads the same (a reload's `to_step` is set by the step,
    /// only its `to_screen` by a picture). Does nothing, and returns `false`, when the
    /// session has no window.
    pub fn present(&mut self, width: u32, height: u32) -> Result<bool, RemoteError> {
        if self.away || !matches!(&self.screen, Some(Screen { surface: Some(_), .. })) {
            return Ok(false);
        }
        let now = std::time::Instant::now();
        if !self.game.pace.due(now) {
            return Ok(false);
        }
        self.game.bones.look(&self.game.world);
        // The model pictures waiting for a draw; what that cooked (a model's pictures are
        // cooked at the first draw) is added to game.info's `cooked`, and said when slow.
        #[cfg(feature = "render")]
        {
            #[cfg(feature = "protocol")]
            let counting = crate::cooking::counting();
            let screen = self.screen.as_mut().expect("screen exists");
            let target = screen.surface.as_ref().map_or((width, height), |on| (on.width(), on.height()));
            let seen = (&self.game.world, target);
            #[cfg(feature = "fur")]
            self.game.painter.renderer.cover(self.game.splash.1.is_some());
            self.game.painter.pictures_turn(&self.source, &mut screen.gfx, seen, false)?;
            #[cfg(feature = "protocol")]
            self.cooked.add(counting.drawn());
        }
        let steps = self.steps();
        self.widen((width, height))?;
        #[cfg(feature = "render")]
        let (under, beyond) = (self.under(), self.beyond((width, height)).is_some());
        // A player's look is seen at once, though its step is still to be played.
        #[cfg(all(feature = "net", feature = "3d"))]
        let looked = self.looked();
        #[cfg(not(all(feature = "net", feature = "3d")))]
        let looked = None;
        // And what they pressed, where a thing says so.
        #[cfg(feature = "net")]
        let mut lent = self.lent_at_once();
        #[cfg(not(feature = "net"))]
        let mut lent = [];
        let Some(Screen { gfx, surface: Some(surface), scale, pixels, between, .. }) = &mut self.screen
        else {
            return Ok(false);
        };
        surface.resize(width, height);
        self.game.painter.fit_window((surface.width(), surface.height()), *pixels);
        // An outline's ring is as wide in points on any screen.
        gfx.set_points(*scale);
        frost_profile::begin_picture();
        #[cfg(feature = "render")]
        let (controls, look) =
            (self.controls.0.iter().map(crate::Control::drawn).collect::<Vec<_>>(), self.game.controls);
        // Live, the picture is drawn between the last two steps (`screen/between.rs`).
        let mut none = frost_core::Moment::default();
        let (moment, t) = between.picture(steps).unwrap_or((&mut none, 1.0));
        let (painter, interface) = (&mut self.game.painter, &mut self.game.interface);
        painter.set_clock_back(&self.game.time, 1.0 - t);
        // How far behind its last step the picture is, in thousandths of a step: a
        // frame's motion is the steps it ran less the change of this.
        frost_profile::count("picture.behind", ((1.0 - t) * 1000.0).round() as u64);
        #[cfg(feature = "render")]
        let shown_with = frost_render::Shown {
            safe: self.safe,
            controls: &controls,
            look: frost_render::ControlsLook { color: look.color, alpha: look.alpha, size: look.size },
            scale: self.controls.1,
            under,
            beyond,
            splash: self.game.splash.1.map(|(seconds, shown)| frost_render::Splash { seconds, shown }),
            running_slow: self.game.pace.running_slow(now),
            rate: self.game.pace.measured(now),
            #[cfg(feature = "timings")]
            timings: crate::timings::lines(&mut self.game.stores.timings, gfx, &self.game.script_names),
        };
        // As `Game::pictured`, beside the timings lent above.
        let shown = self.game.world.drawn_begun(&self.game.animation.begun, |world| {
            let present = |world: &mut frost_core::World| {
                painter.present(
                    world,
                    gfx,
                    surface,
                    #[cfg(feature = "render")]
                    shown_with,
                )
            };
            world.drawn_at(looked, |world| {
                world.drawn_faded(&mut lent, |world| {
                    world.drawn_between(moment, t, |world| interface.on_screen(world, present))
                })
            })
        });
        #[cfg(feature = "net")]
        self.drew_at_once(lent);
        self.game.painter.set_clock_back(&self.game.time, 0.0);
        if shown.map_err(RemoteError::Gfx)? != Presented::Shown {
            return Ok(false);
        }
        self.game.pace.shown(now);
        frost_profile::drew(self.steps());
        self.reloads_shown();
        Ok(true)
    }

    /// Draws the world as it is now, off-screen, and returns the picture; `E0201` with no graphics device.
    #[cfg(feature = "protocol")]
    pub fn capture(&mut self) -> Result<Frame, RemoteError> {
        self.capture_within(u32::MAX, u32::MAX)
    }

    /// The same as [`Session::capture`], with the picture shrunk to fit inside `width` by `height`
    /// pixels: its shape kept, the smaller bound deciding, never larger than the frame. A project with
    /// `filter = "linear"` is shrunk smoothly, any other to hard pixels. For a client that shows it small.
    #[cfg(feature = "protocol")]
    pub fn capture_within(&mut self, width: u32, height: u32) -> Result<Frame, RemoteError> {
        self.capture_with(width, height, false)
    }

    /// The world as it is now, drawn off-screen at the frame's size: its pixels, eight
    /// bits a channel RGBA, the top row first, with the width and height. The same
    /// drawing and read-back [`Session::capture`] makes its picture from, in a program
    /// that has no protocol: what a shipped player takes its own picture with
    /// (`frost_player --picture-at`). Opens no window. Fails with `E0201` on a machine with
    /// no graphics adapter.
    pub fn pixels(&mut self) -> Result<(u32, u32, Vec<u8>), RemoteError> {
        self.draw_to_read()?;
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let target = screen.target.as_ref().expect("drawing made the target");
        let rgba = screen.gfx.read(target).map_err(RemoteError::Gfx)?;
        Ok((target.width(), target.height(), rgba))
    }

    /// The frame has another size: pictures are drawn into a target of the frame's, so the
    /// next one makes its target anew.
    pub(crate) fn retarget(&mut self) {
        #[cfg(feature = "protocol")]
        if let Some(screen) = &mut self.screen {
            screen.target = None;
        }
    }

    /// Draws every later picture `width` by `height` pixels (`Some`), the frame in its
    /// middle as large as fits and the camera seeing on beside it with no bars, or at the
    /// frame's own size again (`None`). Only pictures change: the game keeps its frame, so
    /// what it plays and its checksums are the same at any picture size. A frame of
    /// another shape, which the game does see, is [`Session::resize`]. A tool's: built
    /// with the protocol, as the painter's fill is.
    #[cfg(all(feature = "protocol", feature = "render"))]
    pub fn draw_at(&mut self, size: Option<(u32, u32)>) {
        self.game.painter.fill_to(size);
    }

    /// [`Session::pixels`] as a PNG file, written by the cook's writer (`frost_assets`, over
    /// `miniz_oxide`, which the picture reader already brings): no PNG crate in a player.
    #[cfg(feature = "render")]
    pub fn picture(&mut self) -> Result<Vec<u8>, RemoteError> {
        let (width, height, rgba) = self.pixels()?;
        Ok(frost_assets::image::encode(width, height, &rgba))
    }

    /// In a 3D game, the matrix from the world to clip space the last picture drawn (in a
    /// window or off-screen) drew its meshes with, its columns one after another, as
    /// frame.capture's `view_projection`. None in a 2D game, or before a picture.
    pub fn view_projection(&self) -> Option<[f32; 16]> {
        self.game.painter.drawn_view_projection()
    }

    /// The line `frost run --shot` and a held `frost_player` print of [`Session::view_projection`]:
    /// `view projection: ` and its 16 numbers, each as short as gives it back exactly.
    pub fn view_projection_line(&self) -> Option<String> {
        let matrix = self.view_projection()?;
        Some(format!("view projection: {}", matrix.map(|n| n.to_string()).join(" ")))
    }

    /// The draw calls each pass of the frame graph made in the last picture drawn (in a
    /// window or off-screen), in the passes' order; empty before one is drawn.
    pub fn pass_draws(&self) -> &[u32] {
        self.screen.as_ref().map_or(&[], |screen| screen.gfx.pass_draws())
    }

    /// Waits until the graphics device has done the work handed to it, as a frame shown
    /// waits for it: what `frost bench --draw` and `frost profile` time a frame to, so that
    /// a frame's time is the card's as well as the processor's. Nothing to wait for before
    /// a device is opened.
    pub fn wait_for_device(&self) {
        if let Some(screen) = &self.screen {
            let _span = frost_profile::span("gpu.wait");
            screen.gfx.settle();
        }
    }

    /// Whether the graphics device times each pass on the card: none before a device is
    /// opened.
    pub fn times_passes(&self) -> Option<bool> {
        self.screen.as_ref().map(|screen| screen.gfx.times_passes())
    }

    /// The milliseconds each pass of the frame graph took on the CPU in the last picture
    /// drawn, in the passes' order; empty before one is drawn. A measurement.
    pub fn pass_times(&self) -> &[f64] {
        self.screen.as_ref().map_or(&[], |screen| screen.gfx.pass_times())
    }

    /// Draws the frame as it is played ([`Session::draw_as_played`]) and waits for the device
    /// to have drawn it, as a measured frame is; whether it did. On a machine with no graphics
    /// adapter (`E0201`) it does not, looks for one once, and `profile.summary` says so.
    pub fn draw_and_wait(&mut self) -> Result<bool, RemoteError> {
        if self.blind {
            return Ok(false);
        }
        {
            let _span = frost_profile::span("draw");
            match self.draw_as_played() {
                Err(_) if self.blind => return Ok(false),
                drawn => drawn?,
            }
        }
        self.wait_for_device();
        Ok(true)
    }

    /// The graphics device, opened off-screen if there is none yet.
    fn device(&mut self) -> Result<(), RemoteError> {
        if self.screen.is_none() {
            let gfx = Gfx::headless();
            self.blind = matches!(gfx, Err(frost_gfx::GfxError::NoAdapter { .. }));
            let gfx = gfx.map_err(RemoteError::Gfx)?;
            let folder = self.path.parent().unwrap_or(Path::new("")).to_owned();
            self.game.painter.device_changed(&self.source, &folder, &self.game.images);
            self.screen = Some(Screen {
                gfx,
                target: None,
                surface: None,
                scale: 1.0,
                pixels: 0,
                between: Between::default(),
                #[cfg(feature = "protocol")]
                shadow: None,
                #[cfg(feature = "protocol")]
                light: None,
                #[cfg(feature = "show")]
                shown: None,
            });
        }
        Ok(())
    }

    /// Opens the graphics device and has it begin every pipeline the game is drawn with,
    /// drawing nothing. They are built on threads of their own, so this returns while
    /// they are: the first picture then waits only for those not built yet, and
    /// [`Session::pipelines_ready`] says how far they are. Fails as [`Session::draw`] does.
    pub fn warm(&mut self) -> Result<(), RemoteError> {
        self.device()?;
        let screen = self.screen.as_mut().expect("opened just above");
        self.game.painter.warm(&mut screen.gfx).map_err(RemoteError::Gfx)
    }

    /// How many of the pipelines the device was asked for are built, and how many were
    /// asked for: what `game.warm` answers. None before the device is opened.
    pub fn pipelines_ready(&mut self) -> Option<(usize, usize)> {
        self.screen.as_mut().map(|screen| screen.gfx.pipelines_ready())
    }

    /// Draws the world as it is now, off-screen, for a picture that is read back: a still
    /// ([`Session::still`]), so a game played to a step, put back to it, drawn on the way
    /// or not, or read twice draws one picture there. It is drawn again, once the card has
    /// finished it, when the frame was the first draw of a pipeline with one of its things
    /// (`Gfx::drew_anew`), so the picture is the settled one, the first a process draws as
    /// every one after it. Not a still when it follows the last ([`Session::frames_follow`]).
    fn draw_to_read(&mut self) -> Result<(), RemoteError> {
        self.device()?;
        // Only a tool writes the pictures of steps in a row.
        #[cfg(feature = "protocol")]
        let follows = self.shot.follows;
        #[cfg(not(feature = "protocol"))]
        let follows = false;
        if !follows {
            self.still();
        }
        self.draw()?;
        let gfx = &mut self.screen.as_mut().expect("drawing opened the device").gfx;
        if gfx.drew_anew() {
            match follows {
                true => gfx.draw_again(),
                false => gfx.still(),
            }
            self.game.painter.again();
            // The picture counts once in its frame (`profile.frame`), as in its step's record.
            frost_profile::drawing_again();
            self.draw()?;
        }
        Ok(())
    }

    /// Whether the pictures read back from now on follow one another, each with what the one
    /// before kept (`taa`'s picture, live light), as a window's frames do; else each is a
    /// still ([`Session::still`]), as they start. For the pictures of steps in a row.
    #[cfg(feature = "protocol")]
    pub fn frames_follow(&mut self, follow: bool) {
        self.shot.follows = follow;
    }

    /// The next picture drawn is a still: the world's picture alone. What a frame keeps
    /// for the next is not the world's: `taa`'s picture and the place it stands aside,
    /// which screen-space reflections are traced in, move with the frames drawn, live light
    /// with the light of each, and a change of level with the steps between them. A still
    /// keeps nothing of the frames before (`Gfx::still`), has each thing whole at one level, and
    /// starts live light from its bake again, traced for the world as it is until it has
    /// settled (`frost_render::Renderer::still`). Nor is what a view ring had time
    /// to load: a still waits for the levels its own view asks for. What a picture read back is,
    /// and what a player shows of a step it holds. Nothing without a graphics device yet,
    /// whose first frame keeps nothing.
    pub fn still(&mut self) {
        if let Some(screen) = &mut self.screen {
            screen.gfx.still();
        }
        self.game.painter.still();
    }

    /// Draws the world as it is now, off-screen, for a picture to be read: a physical sky
    /// is worked out whole for this moment, as a capture's must be. Opens the graphics
    /// device on first use; fails with `E0201` on a machine that has none.
    pub fn draw(&mut self) -> Result<(), RemoteError> {
        self.drawn(true)
    }

    /// Draws the world as it is now, off-screen, and reads nothing back, as a window draws
    /// it: the work a frame costs a played game, for measuring (`frost bench --draw`,
    /// `frost profile`). A physical sky is built again only when what it is made of changed.
    pub fn draw_as_played(&mut self) -> Result<(), RemoteError> {
        self.drawn(false)
    }

    /// Settles the view ring for the frame as it would be drawn now (`stream.await`), by
    /// `until`: whether every level of every picture is on the device, and the bytes this
    /// put there. `E0598` when it is not settled by then.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub(crate) fn await_view(&mut self, until: std::time::Instant) -> Result<(bool, u64), RemoteError> {
        self.device()?;
        let screen = self.screen.as_mut().expect("opened just above");
        let size = self.game.painter.eye_frame().unwrap_or(self.game.size);
        let painter = &mut self.game.painter;
        let before = painter.arriving.ledger.loaded_bytes;
        painter.arriving.until = Some(until);
        let settled = painter.pictures_turn(&self.source, &mut screen.gfx, (&self.game.world, size), true);
        painter.arriving.until = None;
        settled?;
        Ok((painter.arriving.read().3, painter.arriving.ledger.loaded_bytes - before))
    }

    fn drawn(&mut self, exact: bool) -> Result<(), RemoteError> {
        self.game.bones.look(&self.game.world);
        self.device()?;
        let screen = self.screen.as_mut().expect("opened just above");
        // The frame's own size, or an eye's picture's while one of another size is asked.
        let size = self.game.painter.eye_frame().unwrap_or(self.game.size);
        if screen.target.as_ref().is_some_and(|target| (target.width(), target.height()) != size) {
            screen.target = None;
        }
        let target = match &mut screen.target {
            Some(target) => target,
            empty => empty.insert(screen.gfx.target(size.0, size.1).map_err(RemoteError::Gfx)?),
        };
        let gfx = &mut screen.gfx;
        // The model pictures waiting for a draw; what that cooked (a model's pictures are
        // cooked at the first draw) is added to game.info's `cooked`, and said when slow.
        #[cfg(feature = "render")]
        {
            #[cfg(feature = "protocol")]
            let counting = crate::cooking::counting();
            self.game.painter.pictures_turn(&self.source, gfx, (&self.game.world, size), exact)?;
            #[cfg(feature = "protocol")]
            self.cooked.add(counting.drawn());
        }
        frost_profile::begin_picture();
        #[cfg(feature = "render")]
        if self.controls.2 || self.game.splash.1.is_some() {
            let shown = if self.controls.2 { &self.controls.0[..] } else { &[] };
            let controls: Vec<_> = shown.iter().map(crate::Control::drawn).collect();
            let look = self.game.controls;
            let shown = frost_render::Shown {
                safe: [0; 4],
                controls: &controls,
                look: frost_render::ControlsLook { color: look.color, alpha: look.alpha, size: look.size },
                scale: self.controls.1,
                under: false,
                beyond: false,
                splash: self.game.splash.1.map(|(seconds, shown)| frost_render::Splash { seconds, shown }),
                running_slow: false,
                rate: None,
                #[cfg(feature = "timings")]
                timings: "",
            };
            self.game
                .pictured(|world, painter| painter.render_shown(world, gfx, target, shown))
                .map_err(RemoteError::Gfx)?;
            frost_profile::drew(self.steps());
            return Ok(());
        }
        if exact {
            self.game.painter.settle_sky(&self.game.world);
        }
        self.game.pictured(|world, painter| painter.render(world, gfx, target)).map_err(RemoteError::Gfx)?;
        frost_profile::drew(self.steps());
        Ok(())
    }

    /// The same as [`Session::capture_within`], and with `physics` set the colliders, joints and contacts
    /// are drawn over the frame before it is shrunk: `physics.read` as a picture; colours in the reference.
    #[cfg(feature = "protocol")]
    pub fn capture_with(&mut self, width: u32, height: u32, physics: bool) -> Result<Frame, RemoteError> {
        self.capture_as(width, height, if physics { Overlay::Physics } else { Overlay::None }, false)
    }

    /// The same as [`Session::capture_with`], and with `fast` the picture is written as quickly as it can
    /// be rather than as small: the same pixels in a larger PNG, for frames shown live, never one kept.
    #[cfg(feature = "protocol")]
    pub(crate) fn capture_as(
        &mut self,
        width: u32,
        height: u32,
        overlay: Overlay,
        fast: bool,
    ) -> Result<Frame, RemoteError> {
        let started = Instant::now();
        self.draw_to_read()?;
        let drawn = Instant::now();
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let target = screen.target.as_ref().expect("drawing made the target");
        let mut rgba = screen.gfx.read(target).map_err(RemoteError::Gfx)?;
        let full = (target.width(), target.height());
        match overlay {
            Overlay::None => {}
            Overlay::Physics => {
                let (sizes, clip) = ((full, self.game.size), self.game.painter.drawn_view_projection());
                self.game.physics.overlay(&self.game.world.eyes(self.shown), &mut rgba, sizes, clip);
            }
            Overlay::Skeleton => {
                self.game.pictured(|world, painter| painter.draw_skeletons(world, &mut rgba, full));
            }
        }
        let (width, height) = crate::scale::fit(full, (width.max(1), height.max(1)));
        let rgba = match (width, height) == full {
            true => rgba,
            false => crate::scale::shrink(&rgba, full, (width, height), self.game.smooth),
        };
        // A picture of the game tuned otherwise than its project says so in a text chunk.
        let png = crate::picture::with_text(
            self.encoded(width, height, &rgba, fast, started, drawn),
            crate::picture::SET,
            &self.off_default(),
        );
        Ok(Frame { png, width, height })
    }

    /// Draws the world's rectangle `view`, `[left, bottom, right, top]`, as it is now,
    /// off-screen, instead of what the game's camera shows, and returns the picture
    /// shrunk to fit `width` by `height`: what an editor that sees more than the camera
    /// shows. What is on the screen is drawn on the camera's rectangle. Nothing in the
    /// game changes. With `fast`, written as `Session::capture_as` writes it.
    #[cfg(feature = "protocol")]
    pub fn capture_view(
        &mut self,
        view: [f32; 4],
        width: u32,
        height: u32,
        fast: bool,
    ) -> Result<Frame, RemoteError> {
        let started = Instant::now();
        self.draw_to_read()?;
        let picture = self.game.painter.picture(&self.game.world, Some(view));
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let full = picture.size;
        let target = screen.gfx.target(full.0, full.1).map_err(RemoteError::Gfx)?;
        let game = &mut self.game;
        game.painter
            .render_picture(&game.world, &mut screen.gfx, &target, picture)
            .map_err(RemoteError::Gfx)?;
        let drawn = Instant::now();
        let rgba = screen.gfx.read(&target).map_err(RemoteError::Gfx)?;
        let (width, height) = crate::scale::fit(full, (width.max(1), height.max(1)));
        let rgba = match (width, height) == full {
            true => rgba,
            false => crate::scale::shrink(&rgba, full, (width, height), self.game.smooth),
        };
        Ok(Frame { png: self.encoded(width, height, &rgba, fast, started, drawn), width, height })
    }

    /// Draws the world as it is now, off-screen, and returns one of the frame graph's
    /// own targets as the frame left it, shrunk to fit `width` by `height` as
    /// [`Session::capture_within`] shrinks the frame. Fails with `E0208` for a name the
    /// graph does not keep. With `fast`, written as `Session::capture_as` writes it.
    #[cfg(feature = "protocol")]
    pub fn capture_target(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        fast: bool,
    ) -> Result<Frame, RemoteError> {
        let started = Instant::now();
        self.draw_to_read()?;
        let drawn = Instant::now();
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let (full_w, full_h, rgba) = screen.gfx.read_target(name).map_err(RemoteError::Gfx)?;
        let full = (full_w, full_h);
        let (width, height) = crate::scale::fit(full, (width.max(1), height.max(1)));
        let rgba = match (width, height) == full {
            true => rgba,
            false => crate::scale::shrink(&rgba, full, (width, height), self.game.smooth),
        };
        Ok(Frame { png: self.encoded(width, height, &rgba, fast, started, drawn), width, height })
    }
}

impl Session {
    /// Runs `draw` on the game as its recorded run stands at `step`, played aside, and
    /// leaves this game as it was: its world, step, checksum, kept moments and snapshots.
    /// From a moment the session keeps at or before the step when there is one (this
    /// game's own painter then draws it, and the game is put back after); else on a game
    /// loaded aside from the same files, drawn on this session's graphics device, lent to
    /// it. Played quietly: no print, no sound, no save is kept, as every replay aside.
    #[cfg(feature = "protocol")]
    pub(crate) fn at_recorded_step<T>(
        &mut self,
        step: u64,
        draw: impl FnOnce(&mut Session) -> Result<T, RemoteError>,
    ) -> Result<T, RemoteError> {
        let mut draw = Some(draw);
        let kept = self.aside_from_keyframe(step, true, |session| {
            let draw = draw.take().expect("drawn once");
            while session.game.time.steps() < step {
                session.game.step(true, frost_profile::Run::Aside)?;
                session.game.sounds.asked.clear();
            }
            draw(session)
        });
        if let Some((_, answer)) = kept {
            return answer;
        }
        let draw = draw.take().expect("not drawn above");
        let mut aside = self.aside(false)?;
        self.lending(&mut aside, |aside| {
            crate::keyframes::quietly(|| {
                while aside.steps() < step {
                    aside.step_recorded()?;
                }
                draw(aside)
            })
        })
    }

    /// Runs `work` on `aside`, a game loaded beside this one, with this session's graphics
    /// device lent to it: it opens none of its own.
    #[cfg(feature = "protocol")]
    pub(crate) fn lending<T>(&mut self, aside: &mut Session, work: impl FnOnce(&mut Session) -> T) -> T {
        aside.screen = self.screen.take();
        let done = work(aside);
        self.screen = aside.screen.take();
        // The device drew the other game's frame graph last: this one's is made ready again.
        self.game.painter.drawing.ready = false;
        done
    }
}

/// What `frame.capture {overlay}` draws over the frame before it is shrunk.
#[cfg(feature = "protocol")]
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Overlay {
    None,
    /// The colliders, joints and contacts: what `physics.read` answers.
    Physics,
    /// The bones of every posed thing, as the pose drawn places them.
    Skeleton,
}

/// What a held frame is a picture of: the step, the world's checksum, the edits made, the
/// sun's shadow map's matrices (which follow the eye), a pose asked for the picture and the player
/// it is shown to. What was copied out of the device for it is good while these are the same.
#[cfg(feature = "protocol")]
pub(crate) type HeldKey = (u64, u64, usize, Vec<u32>, Option<(u32, String, u32)>, PlayerId);

/// How many times this process has copied a sun's shadow map out of the device.
#[cfg(feature = "protocol")]
static SHADOW_COPIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many times this process has copied a sun's shadow map out of the device, for
/// `frame.at`'s light: once a held frame.
#[cfg(feature = "protocol")]
pub fn shadow_maps_copied() -> usize {
    SHADOW_COPIES.load(std::sync::atomic::Ordering::Relaxed)
}

impl Session {
    /// The four by four block of the sun's shadow map from texel `first`, as a picture
    /// drawn now casts it with the map's matrices `clips` (one, or a cascade's each; see
    /// [`frost_gfx::lit::sunlit`]). The map is copied out once a held frame: kept while all
    /// it is drawn of is the same ([`HeldKey`]), and drawn and copied again when it is not.
    /// None when it casts no shadows.
    #[cfg(feature = "protocol")]
    pub(crate) fn shadow_texels(
        &mut self,
        first: [i32; 2],
        clips: &[[f32; 16]],
    ) -> Result<Option<[f32; 16]>, RemoteError> {
        let key = self.held(clips);
        let kept = self.screen.as_ref().and_then(|screen| screen.shadow.as_ref());
        if let Some((_, map)) = kept.filter(|(known, _)| *known == key) {
            return Ok(Some(frost_gfx::lit::block_of(map, first)));
        }
        self.draw_to_read()?;
        let screen = self.screen.as_mut().expect("drawing opened the device");
        screen.shadow = None;
        let Some(map) = screen.gfx.shadow_map().map_err(RemoteError::Gfx)? else { return Ok(None) };
        SHADOW_COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let block = frost_gfx::lit::block_of(&map, first);
        screen.shadow = Some((key, map));
        Ok(Some(block))
    }

    /// The grid a picture drawn now is lit by where the light is kept live
    /// (`[render.baked] live`), which the card traces and keeps: a still's, traced for the
    /// world as it stands and read back once a held frame, as the shadow map is. None where
    /// the light is not live, and on a machine with no graphics device, where a frame's view
    /// has the processor's.
    #[cfg(feature = "protocol")]
    pub(crate) fn live_light(&mut self) -> Result<Option<std::sync::Arc<frost_gfx::Baked>>, RemoteError> {
        if !self.game.painter.lit_live() || self.device().is_err() {
            return Ok(None);
        }
        let key = self.held(&[]);
        let kept = self.screen.as_ref().and_then(|screen| screen.light.as_ref());
        if let Some((_, grid)) = kept.filter(|(known, _)| *known == key) {
            return Ok(Some(std::sync::Arc::clone(grid)));
        }
        self.draw_to_read()?;
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let grid = self.game.painter.live_light(&mut screen.gfx);
        screen.light = grid.clone().map(|grid| (key, grid));
        Ok(grid)
    }

    /// What the frame held now is a picture of, its shadow map drawn with `clips`.
    #[cfg(feature = "protocol")]
    fn held(&self, clips: &[[f32; 16]]) -> HeldKey {
        (
            self.steps(),
            self.game.checksum(),
            self.game.edits.len(),
            clips.iter().flatten().map(|n| n.to_bits()).collect(),
            self.game.painter.asked_pose(),
            self.shown,
        )
    }
}

/// Whether `surface`'s frames wait for the display: always in a page.
fn vsync_of(surface: &Surface) -> bool {
    #[cfg(feature = "wgpu")]
    {
        surface.vsync()
    }
    #[cfg(not(feature = "wgpu"))]
    {
        let _ = surface;
        true
    }
}
