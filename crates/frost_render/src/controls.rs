//! A phone's touch controls, drawn over the game: a stick is a ring with a round thumb
//! that follows the player's thumb, a button is a disc that says what it does. They are
//! laid out on the screen, not in the frame: at a thumb's size in points (the system's
//! units, two or three pixels on a phone), inside the safe area, and never over an
//! interface node that is shown. Nothing of the world is drawn or changed: they are the
//! player's picture. `Renderer::present` draws them last, over the letterbox's bars.

use frost_core::World;
use frost_gfx::{Batch, Camera, Color, Filter, Gfx, GfxError, Quad, Target};

use crate::{font, Renderer, Shown, FONT};

/// One control, as the player sees its slot (`frost_remote`'s `Play::controls`).
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// Where a finger takes it: `[x, y, w, h]` from the corner nearest -1, -1, in the
    /// units of a finger's place (-1 to 1 across and up the frame).
    pub region: [f32; 4],
    /// A button and what it says, or a stick.
    pub kind: ControlKind,
    /// A finger holds it now.
    pub pressed: bool,
    /// Made by the engine from the game's actions, not written by the game: a button on
    /// the frame's left or right edge rests in the bar beside the frame when there is room.
    pub made: bool,
}

/// What a [`Control`] is.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    /// A button, with the words on it.
    Button(String),
    /// A stick: where the thumb came down while one holds it (a finger's units), and its
    /// way from there inside a circle of 1.
    Stick {
        /// Where the thumb came down, while one holds it.
        from: Option<(f32, f32)>,
        /// Its way from there.
        way: (f32, f32),
    },
}

/// The words on a button: the text, its middle and the disc's width, in pixels.
pub(crate) type Words = Option<(String, (f32, f32), f32)>;

/// How the controls look: the project's `[input] controls`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsLook {
    /// 0xRRGGBB.
    pub color: u32,
    /// How much they cover at rest, 0 to 1; pressed, nearly twice as much.
    pub alpha: f32,
    /// A button's width in points; a stick's ring is 1.75 times it.
    pub size: f32,
}

impl Default for ControlsLook {
    fn default() -> Self {
        Self { color: 0xffffff, alpha: 0.35, size: 64.0 }
    }
}

/// The picture the controls are cut from: a disc, a ring and a thin ring, side by side,
/// each 64 pixels across with a soft edge, white.
pub(crate) const ATLAS: (u32, u32) = (192, 64);
/// The name the atlas is handed to the renderer under; no file of a game can have it.
pub(crate) const NAME: &str = "\u{0}controls";

/// The atlas's pixels, RGBA, top row first.
pub(crate) fn atlas() -> Vec<u8> {
    let mut pixels = vec![0; (ATLAS.0 * ATLAS.1 * 4) as usize];
    for y in 0..ATLAS.1 {
        for x in 0..ATLAS.0 {
            let cell = x / 64;
            let cx = (cell * 64 + 32) as f32;
            let distance = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - 32.0).powi(2)).sqrt();
            // Coverage of a pixel by the edge of a circle, one pixel soft.
            let inside = |radius: f32| (radius - distance + 0.5).clamp(0.0, 1.0);
            let cover = match cell {
                0 => inside(31.0),
                1 => inside(31.0) - inside(25.0),
                _ => inside(31.0) - inside(28.5),
            };
            let at = ((y * ATLAS.0 + x) * 4) as usize;
            pixels[at..at + 3].fill(255);
            pixels[at + 3] = (cover * 255.0).round() as u8;
        }
    }
    pixels
}

/// Where the screen is: `width` by `height` pixels, `scale` pixels to a point, `safe` the
/// pixels kept in from its left, top, right and bottom, the frame's rectangle on it (left,
/// bottom, width, height, in pixels from the bottom-left corner), and the one the fingers'
/// places are of: the frame's, or the whole safe part ([`Shown::beyond`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Screen {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) scale: f32,
    pub(crate) safe: [f32; 4],
    pub(crate) frame: [f32; 4],
    pub(crate) fingers: [f32; 4],
}

impl Screen {
    /// A finger's place (-1 to 1 across and up) in pixels from the bottom-left.
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let [left, bottom, wide, tall] = self.fingers;
        (left + (x + 1.0) / 2.0 * wide, bottom + (y + 1.0) / 2.0 * tall)
    }

    /// A point held inside the safe area, `room` pixels in from its edges.
    fn inside(&self, (x, y): (f32, f32), room: f32) -> (f32, f32) {
        let [left, top, right, bottom] = self.safe;
        let (x0, x1) = (left + room, (self.width - right - room).max(left + room));
        let (y0, y1) = (bottom + room, (self.height - top - room).max(bottom + room));
        (x.clamp(x0, x1), y.clamp(y0, y1))
    }
}

/// What a [`Mark`] is cut from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cell {
    /// The atlas's disc.
    Disc,
    /// The atlas's thin ring: a button's edge, a stick's reach.
    Ring,
    /// A flat bar `tall` high: a glyph's stroke.
    Bar,
}

/// A shape to draw, in pixels from the screen's bottom-left: a cell of the atlas or a bar,
/// its middle, its width (and a bar's height), and how much it covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mark {
    pub(crate) cell: Cell,
    pub(crate) middle: (f32, f32),
    pub(crate) wide: f32,
    pub(crate) tall: f32,
    pub(crate) alpha: f32,
}

impl Mark {
    fn round(cell: Cell, middle: (f32, f32), wide: f32, alpha: f32) -> Self {
        Self { cell, middle, wide, tall: wide, alpha }
    }
}

/// A simple picture for a button whose words are a common action's: jump an arrow up,
/// fire a dot, pause two bars. `None` for any other words, which are written instead.
fn glyph(words: &str, middle: (f32, f32), wide: f32, alpha: f32) -> Option<Vec<Mark>> {
    let (x, y) = middle;
    let bar = |dx: f32, dy: f32, w: f32, h: f32| Mark {
        cell: Cell::Bar,
        middle: (x + dx, y + dy),
        wide: w,
        tall: h,
        alpha,
    };
    let unit = wide / 16.0;
    match words.to_ascii_uppercase().as_str() {
        "JUMP" | "UP" => {
            // A stem and a head of four steps, each narrower: an arrow up, in whole steps.
            let mut marks = vec![bar(0.0, -1.5 * unit, 1.6 * unit, 4.0 * unit)];
            marks.extend((0..4).map(|step| {
                let step = step as f32;
                bar(0.0, (0.5 + step) * unit, (7.0 - 2.0 * step) * unit, unit)
            }));
            Some(marks)
        }
        "FIRE" | "SHOOT" | "ATTACK" => Some(vec![Mark::round(Cell::Disc, middle, 5.0 * unit, alpha)]),
        "PAUSE" | "MENU" => Some(vec![
            bar(-1.6 * unit, 0.0, 1.8 * unit, 6.0 * unit),
            bar(1.6 * unit, 0.0, 1.8 * unit, 6.0 * unit),
        ]),
        _ => None,
    }
}

/// A control's marks and its words, laid out on `screen`. A button's disc and a stick's
/// ring rest in their region's lower outer corner (the thumb's own), the disc as wide as
/// the look's size or the region if that is smaller; the ring moves to where the thumb
/// came down while one holds it, its knob as far out as the thumb has pushed. All are held
/// inside the safe area. A game that wants a button elsewhere gives it a region there.
pub(crate) fn lay_out(control: &Control, look: ControlsLook, screen: &Screen) -> (Vec<Mark>, Words) {
    let point = screen.scale.max(1.0);
    let [x, y, w, h] = control.region;
    let (low, high) = (screen.at((x, y)), screen.at((x + w, y + h)));
    let (region_w, region_h) = (high.0 - low.0, high.1 - low.1);
    let margin = 12.0 * point;
    let rest = look.alpha;
    let pressed = (look.alpha * 1.8).min(1.0);
    match &control.kind {
        ControlKind::Button(words) => {
            let wide = (look.size * point).min(region_w).min(region_h).max(8.0);
            let mut middle = screen.inside(corner(screen, low, high, wide), wide / 2.0 + margin);
            // A made button on the frame's edge rests in the bar beside it when it fits.
            if control.made {
                if let Some(across) = in_bar(screen, x, x + w, wide + 2.0 * margin) {
                    middle.0 = across;
                }
            }
            // A translucent disc inside a thin ring, a little smaller and brighter pressed.
            let wide = if control.pressed { wide * 0.94 } else { wide };
            let fill = if control.pressed { (rest * 1.3).min(1.0) } else { rest * 0.55 };
            let edge = if control.pressed { (rest * 2.4).min(1.0) } else { (rest * 1.6).min(1.0) };
            let ink = (rest * 2.4).min(0.95);
            let mut marks = vec![
                Mark::round(Cell::Disc, middle, wide, fill),
                Mark::round(Cell::Ring, middle, wide, edge),
            ];
            match glyph(words, middle, wide, ink) {
                Some(drawn) => {
                    marks.extend(drawn);
                    (marks, None)
                }
                None => (marks, Some((words.to_uppercase(), middle, wide))),
            }
        }
        ControlKind::Stick { from, way } => {
            let wide = look.size * point * 1.75;
            let resting = corner(screen, low, high, wide);
            let middle = screen.inside(from.map_or(resting, |from| screen.at(from)), wide / 2.0 + margin);
            let knob = (middle.0 + way.0 * wide / 2.0, middle.1 + way.1 * wide / 2.0);
            let alpha = if from.is_some() { pressed } else { rest };
            let ring = Mark::round(Cell::Ring, middle, wide, (rest * 1.6).min(1.0));
            (vec![ring, Mark::round(Cell::Disc, knob, wide * 0.45, alpha)], None)
        }
    }
}

/// The middle of the bar beside the frame that a region from `left` to `right` (a finger's
/// units) touches, when that bar, inside the safe area, is at least `room` pixels wide.
fn in_bar(screen: &Screen, left: f32, right: f32, room: f32) -> Option<f32> {
    let [frame_left, _, frame_wide, _] = screen.fingers;
    let (bar_left, bar_right) = match (left <= -0.999, right >= 0.999) {
        (_, true) => (frame_left + frame_wide, screen.width - screen.safe[2]),
        (true, false) => (screen.safe[0], frame_left),
        _ => return None,
    };
    (bar_right - bar_left >= room).then_some((bar_left + bar_right) / 2.0)
}

/// Where a mark `wide` pixels across rests in a region from `low` to `high`: in its corner
/// nearest the screen's bottom edge and the side the region is on, where a thumb is.
fn corner(screen: &Screen, low: (f32, f32), high: (f32, f32), wide: f32) -> (f32, f32) {
    let left = (low.0 + high.0) / 2.0 < screen.width / 2.0;
    let across = if left { low.0 + wide / 2.0 } else { high.0 - wide / 2.0 };
    (across, low.1 + wide / 2.0)
}

/// Whether a mark lies over a rectangle (left, bottom, right, top, in pixels).
fn over(mark: &Mark, [left, bottom, right, top]: [f32; 4]) -> bool {
    let (half, high) = (mark.wide / 2.0, mark.tall / 2.0);
    mark.middle.0 + half > left
        && mark.middle.0 - half < right
        && mark.middle.1 + high > bottom
        && mark.middle.1 - high < top
}

/// The rectangles of the interface nodes that are shown and have a `Rect` (a panel, a
/// button), in pixels: a control is not drawn over one. A node in a node that is hidden
/// is hidden too. Only things on the screen (`Screen`) are in the frame's units.
pub(crate) fn panels(world: &World, screen: &Screen, frame: (f32, f32)) -> Vec<[f32; 4]> {
    let (Some(node), Some(rect), Some(place), Some(on_screen)) = (
        world.component("Node"),
        world.component("Rect"),
        world.component("Transform"),
        world.component("Screen"),
    ) else {
        return Vec::new();
    };
    let shown = |entity| matches!(world.get(entity, node, "shown"), Ok(frost_core::Value::Bool(true)));
    let number = |entity, component, field| match world.get(entity, component, field) {
        Ok(frost_core::Value::F32(value)) => value,
        _ => 0.0,
    };
    let in_shown = |entity| {
        let mut at = Some(entity);
        for _ in 0..32 {
            let Some(here) = at else { return true };
            if !shown(here) {
                return false;
            }
            at = match world.get(here, node, "parent") {
                Ok(frost_core::Value::Str(parent)) if !parent.is_empty() => world.named(&parent),
                _ => None,
            };
        }
        true
    };
    let [left, bottom, wide, tall] = screen.frame;
    let to_pixels = |x: f32, y: f32| (left + x / frame.0 * wide, bottom + y / frame.1 * tall);
    world
        .entities(rect)
        .filter(|&entity| world.has(entity, node) && world.has(entity, on_screen) && in_shown(entity))
        .map(|entity| {
            let (x, y) = (number(entity, place, "x"), number(entity, place, "y"));
            let (w, h) = (number(entity, rect, "w"), number(entity, rect, "h"));
            let (x0, y0) = to_pixels(x - w / 2.0, y - h / 2.0);
            let (x1, y1) = to_pixels(x + w / 2.0, y + h / 2.0);
            [x0, y0, x1, y1]
        })
        .collect()
}

/// The quads of `controls` on `screen` for a draw whose camera is `seen` (the whole
/// target), the atlas being picture `atlas` and the font picture `font_image`: each
/// control's marks and words, unless one of its marks lies over a shown panel.
pub(crate) fn quads(
    controls: &[Control],
    look: ControlsLook,
    screen: &Screen,
    panels: &[[f32; 4]],
    seen: Camera,
    (atlas, font_image): (u32, u32),
    out: &mut Vec<Quad>,
) {
    // Pixels from the bottom-left to the camera's units.
    let per = ((seen.right - seen.left) / screen.width, (seen.top - seen.bottom) / screen.height);
    let to = |(x, y): (f32, f32)| (seen.left + x * per.0, seen.bottom + y * per.1);
    let tint =
        |alpha: f32| Color { a: (alpha.clamp(0.0, 1.0) * 255.0).round() as u8, ..Color::rgb(look.color) };
    for control in controls {
        let (marks, words) = lay_out(control, look, screen);
        if marks.iter().any(|mark| panels.iter().any(|panel| over(mark, *panel))) {
            continue;
        }
        for mark in &marks {
            let (x, y) = to(mark.middle);
            let (w, h) = (mark.wide * per.0.abs(), mark.tall * per.1.abs());
            let uv = match mark.cell {
                Cell::Disc => [0.0, 0.0, 1.0 / 3.0, 1.0],
                Cell::Ring => [2.0 / 3.0, 0.0, 1.0, 1.0],
                Cell::Bar => {
                    out.push(Quad::flat(x, y, w, h, tint(mark.alpha)));
                    continue;
                }
            };
            out.push(Quad { image: Some(atlas), uv, ..Quad::flat(x, y, w, h, tint(mark.alpha)) });
        }
        let Some((words, middle, wide)) = words else { continue };
        // Whole pixels to a font pixel, the words at most four fifths of the disc across.
        let (across, high) = font::extent(&words);
        // Small capitals: at most three fifths of the disc across and a fifth of it high.
        let size = ((wide * 0.6 / across.max(1.0)).min(wide * 0.2 / high.max(1.0))).floor().max(1.0) as i32;
        let style = font::Style {
            at: middle,
            align: 0.5,
            size,
            color: tint((look.alpha * 2.4).min(0.95)),
            image: font_image,
        };
        font::layout(&words, style, |quad| {
            let (x, y) = to((quad.x, quad.y));
            out.push(Quad { x, y, w: quad.w * per.0.abs(), h: quad.h * per.1.abs(), ..quad });
        });
    }
}

impl Renderer {
    /// Draws `world` as [`Renderer::render`] does, into an off-screen target, with the
    /// touch controls and the safe area of [`Shown`] as [`Renderer::present`] draws them
    /// into a window: the picture a phone shows, taken with no phone.
    #[allow(clippy::too_many_arguments)]
    pub fn render_shown(
        &mut self,
        world: &World,
        gfx: &mut Gfx,
        target: &Target,
        clear: Color,
        camera: Camera,
        shown: Shown<'_>,
    ) -> Result<(), GfxError> {
        let _frame = frost_profile::span("render.frame");
        let prepare = frost_profile::span("render.prepare");
        let atlas = (!shown.controls.is_empty()).then(|| self.controls_atlas()).transpose()?;
        let size = (target.width(), target.height());
        let splash = self.splash_ready(size, shown)?;
        self.pixels = crate::fit::pixels(camera, size, self.pixel());
        self.batch(world, camera);
        self.upload(gfx)?;
        self.upload_meshes(world, gfx)?;
        let over = self.quads.len() as u32;
        let fitted = self.fitted(camera, size, if shown.under { [0; 4] } else { shown.safe }, clear);
        if let Some(atlas) = atlas {
            self.draw_controls(world, camera, fitted, size, shown, atlas);
        }
        if let Some((splash, layout, picture)) = splash {
            self.draw_splash(fitted, size, &layout, splash, picture);
        }
        if shown.running_slow {
            crate::slow::draw(&mut self.quads, fitted, size, shown.safe, shown.scale);
        }
        self.target_tall = target.height();
        drop(prepare);
        self.lods.pace.draws();
        let view = self.solid(world, camera, fitted);
        self.hulls(gfx);
        let _finish = frost_profile::span("render.finish");
        self.drawn_clip = self.solid.is_some().then_some(view.clip);
        let (quads, layers, meshes) = (&self.quads, &self.layers, &self.draws);
        let (tuned, resting, joints) = (&self.tuned(world), &self.resting(world), &self.posing.joints);
        let specks = self.specks;
        let growing = self.growing();
        let batch = Batch {
            clear,
            camera: fitted,
            quads,
            layers,
            clips: &self.clips,
            #[cfg(feature = "masks")]
            masks: self.masks(),
            #[cfg(feature = "lights2d")]
            lights: self.lit.lights(),
            over,
            meshes,
            specks,
            tuned,
            resting,
            view,
            joints,
            cover: growing.as_ref().map(|growing| growing.cover()).unwrap_or_default(),
            atlas_casts: &[],
            instance_ids: &self.casting.ids,
            visibility: &self.casting.visibility,
            bounds: &self.casting.bounds.packed,
            held: &self.view_model.draws,
            numbers: &self.sprites.numbers,
        };
        gfx.render(target, &batch, &self.uploaded, &self.on_device);
        Ok(())
    }
    /// Where every shown thing on the screen (`Screen`) is drawn, in the frame's units:
    /// `[left, bottom, right, top]` of each rectangle, picture and text, a text's box
    /// placed by its `align`. A node hidden, or in a hidden node, is left out. What a
    /// player keeps its made corner buttons clear of: a score, hearts, a title.
    pub fn screen_boxes(&mut self, world: &World) -> Vec<[f32; 4]> {
        let node = world.component("Node");
        let shown = |entity| {
            let Some(node) = node else { return true };
            let mut at = Some(entity);
            for _ in 0..32 {
                let Some(here) = at else { return true };
                if world.has(here, node)
                    && !matches!(world.get(here, node, "shown"), Ok(frost_core::Value::Bool(true)))
                {
                    return false;
                }
                at = match world.get(here, node, "parent") {
                    Ok(frost_core::Value::Str(parent)) if !parent.is_empty() => world.named(&parent),
                    _ => None,
                };
            }
            true
        };
        let number = |entity, component, field| match world.get(entity, component, field) {
            Ok(frost_core::Value::F32(value)) => value,
            _ => 0.0,
        };
        let things: Vec<_> = world
            .entities(self.screen)
            .filter(|&entity| world.has(entity, self.transform) && shown(entity))
            .collect();
        let mut boxes = Vec::new();
        for entity in things {
            let (x, y) = (number(entity, self.transform, "x"), number(entity, self.transform, "y"));
            let centred = |(w, h): (f32, f32)| [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0];
            if world.has(entity, self.rect) {
                boxes.push(centred((number(entity, self.rect, "w"), number(entity, self.rect, "h"))));
            }
            if world.has(entity, self.sprite) {
                let (mut w, mut h) = (number(entity, self.sprite, "w"), number(entity, self.sprite, "h"));
                let image = match world.get(entity, self.sprite, "image") {
                    Ok(frost_core::Value::Str(name)) => self.named.get(name.as_str()).copied(),
                    _ => None,
                };
                if let Some(picture) = image.and_then(|at| self.pictures.get(at as usize)) {
                    if w <= 0.0 {
                        w = picture.width as f32;
                    }
                    if h <= 0.0 {
                        h = picture.height as f32;
                    }
                }
                boxes.push(centred((w, h)));
            }
            if world.has(entity, self.text) {
                if let Some((w, h)) = self.measure(world, entity) {
                    let align = number(entity, self.text, "align");
                    boxes.push([x - align * w, y - h / 2.0, x + (1.0 - align) * w, y + h / 2.0]);
                }
            }
        }
        boxes
    }
    /// The touch controls' picture's place among the pictures, handed over the first time.
    pub(crate) fn controls_atlas(&mut self) -> Result<u32, GfxError> {
        if let Some(&at) = self.named.get(NAME) {
            return Ok(at);
        }
        self.set_image(NAME, ATLAS.0, ATLAS.1, atlas())?;
        let at = self.named[NAME];
        self.pictures[at as usize].fixed = true;
        self.pictures[at as usize].filter = Filter::Linear;
        Ok(at)
    }

    /// Adds the touch controls' quads over everything, the bars too: `camera` is the
    /// frame's, `seen` what the whole target shows, `size` the target in pixels.
    pub(crate) fn draw_controls(
        &mut self,
        world: &World,
        camera: Camera,
        seen: Camera,
        size: (u32, u32),
        shown: Shown<'_>,
        atlas: u32,
    ) {
        let (width, height) = (size.0 as f32, size.1 as f32);
        let per = ((seen.right - seen.left) / width, (seen.top - seen.bottom) / height);
        let frame = [
            (camera.left - seen.left) / per.0,
            (camera.bottom - seen.bottom) / per.1,
            (camera.right - camera.left) / per.0,
            (camera.top - camera.bottom) / per.1,
        ];
        let safe = shown.safe.map(|side| side as f32);
        let [left, top, right, bottom] = safe;
        let within = [left, bottom, width - left - right, height - top - bottom];
        let fingers = if shown.beyond { within } else { frame };
        let screen = Screen { width, height, scale: shown.scale, safe, frame, fingers };
        let frame_size = ((camera.right - camera.left).abs(), (camera.top - camera.bottom).abs());
        let panels = panels(world, &screen, frame_size);
        quads(shown.controls, shown.look, &screen, &panels, seen, (atlas, FONT), &mut self.quads);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone on its side, 2622 by 1206 pixels at 3 to a point, with an island's 186
    /// pixels kept at each side and 60 at the bottom, and a 16:9 frame fitted inside.
    fn phone() -> Screen {
        let (wide, tall) = (1146.0 * 16.0 / 9.0, 1146.0);
        let frame = [(2622.0 - wide) / 2.0, 60.0, wide, tall];
        Screen {
            width: 2622.0,
            height: 1206.0,
            scale: 3.0,
            safe: [186.0, 0.0, 186.0, 60.0],
            frame,
            fingers: frame,
        }
    }

    #[test]
    fn controls_are_a_thumb_s_size_in_points_inside_the_safe_area() {
        let screen = phone();
        let jump = Control {
            region: [0.55, -0.9, 0.35, 0.6],
            kind: ControlKind::Button("jump".into()),
            pressed: false,
            made: false,
        };
        let (marks, words) = lay_out(&jump, ControlsLook::default(), &screen);
        assert_eq!((marks[0].cell, marks[1].cell), (Cell::Disc, Cell::Ring), "a disc in a thin ring");
        assert_eq!(marks[0].wide, 192.0, "64 points at 3 pixels a point");
        assert!(marks[0].alpha < marks[1].alpha, "the fill is fainter than the edge");
        assert!(words.is_none() && marks[2..].iter().all(|mark| mark.cell == Cell::Bar), "JUMP is an arrow");
        let go = Control { kind: ControlKind::Button("go".into()), ..jump.clone() };
        assert_eq!(lay_out(&go, ControlsLook::default(), &screen).1.map(|words| words.0), Some("GO".into()));
        // The stick rests in its region's lower outer corner, kept off the island.
        let walk = Control {
            region: [-1.0, -1.0, 1.0, 2.0],
            kind: ControlKind::Stick { from: None, way: (0.0, 0.0) },
            pressed: false,
            made: false,
        };
        let (marks, _) = lay_out(&walk, ControlsLook::default(), &screen);
        let ring = marks[0];
        assert_eq!(ring.wide, 336.0);
        assert!(ring.middle.0 - ring.wide / 2.0 >= 186.0, "{ring:?} under the island");
        assert!(ring.middle.1 - ring.wide / 2.0 >= 60.0, "{ring:?} on the home bar");
        // Held and pushed right: the ring where the thumb came down, the knob at its edge.
        let held = Control {
            kind: ControlKind::Stick { from: Some((-0.5, 0.0)), way: (1.0, 0.0) },
            pressed: true,
            ..walk
        };
        let (marks, _) = lay_out(&held, ControlsLook::default(), &screen);
        assert_eq!(marks[1].middle.0 - marks[0].middle.0, 168.0, "the knob at the ring's edge");
        assert!(marks[1].alpha > marks[0].alpha, "brighter while held");
    }

    #[test]
    fn a_control_over_a_shown_panel_is_not_drawn() {
        let screen = phone();
        let middle = Control {
            region: [-0.2, -0.2, 0.4, 0.4],
            kind: ControlKind::Button("go".into()),
            pressed: false,
            made: false,
        };
        let seen = Camera { left: 0.0, right: 2622.0, bottom: 0.0, top: 1206.0 };
        let mut out = Vec::new();
        quads(std::slice::from_ref(&middle), ControlsLook::default(), &screen, &[], seen, (1, 0), &mut out);
        assert!(!out.is_empty());
        out.clear();
        let panel = [1000.0, 400.0, 1600.0, 800.0];
        quads(&[middle], ControlsLook::default(), &screen, &[panel], seen, (1, 0), &mut out);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn the_atlas_is_a_disc_a_ring_and_a_thin_ring() {
        let pixels = atlas();
        let alpha = |x: u32, y: u32| pixels[((y * ATLAS.0 + x) * 4 + 3) as usize];
        assert_eq!((alpha(32, 32), alpha(0, 0)), (255, 0), "the disc's middle and its corner");
        assert_eq!((alpha(96, 32), alpha(96 + 28, 32)), (0, 255), "the ring's hole and its band");
        assert!(alpha(160 + 26, 32) == 0 && alpha(160 + 30, 32) > 250, "the thin ring's band");
    }

    #[test]
    fn a_made_button_on_the_frame_s_edge_rests_in_the_bar_beside_it() {
        // A frame 4:3 in the middle of a wide screen: bars of 711 pixels at each side.
        let screen = Screen {
            width: 2622.0,
            height: 1206.0,
            scale: 3.0,
            safe: [0.0; 4],
            frame: [711.0, 0.0, 1200.0, 1206.0],
            fingers: [711.0, 0.0, 1200.0, 1206.0],
        };
        let pause = Control {
            region: [0.75, 0.7, 0.25, 0.3],
            kind: ControlKind::Button("pause".into()),
            pressed: false,
            made: true,
        };
        let (marks, _) = lay_out(&pause, ControlsLook::default(), &screen);
        assert_eq!(marks[0].middle.0, (1911.0 + 2622.0) / 2.0, "in the middle of the right bar");
        let written = Control { made: false, ..pause };
        assert!(
            lay_out(&written, ControlsLook::default(), &screen).0[0].middle.0 < 1911.0,
            "a written one stays in the frame"
        );
    }
}
