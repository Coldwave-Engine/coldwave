//! A film's picture (`frost film`, `crate::film`): the world at a moment between two steps,
//! through a camera that is not in the game, off-screen at the film's size, read back as
//! RGBA. Nothing of it stays: the eye, the fill and the shaders' clock are put back, and
//! the numbers drawn between the steps are put back to the bit by `drawn_between`.

use super::*;
use crate::film::Shot;

impl Session {
    /// The world `t` (0 to 1) of a step past `before` (the moving numbers as they were a step
    /// back, [`Session::film_moment`]), or as it is with None, drawn through `shot` at
    /// `size`, moved aside by `shift` in clip space (a part of a pixel): eight-bit RGBA, the
    /// top row first. Opens the graphics device on first use; `E0201` with none.
    pub fn film_picture(
        &mut self,
        before: Option<(&mut frost_core::Moment, f32)>,
        shot: &Shot,
        size: (u32, u32),
        shift: [f32; 2],
    ) -> Result<Vec<u8>, RemoteError> {
        self.game.bones.look(&self.game.world);
        self.device()?;
        let shot = match *shot {
            Shot::View([left, bottom, right, top]) => {
                let (aside, up) = (shift[0] * (right - left) / 2.0, shift[1] * (top - bottom) / 2.0);
                Shot::View([left - aside, bottom - up, right - aside, top - up])
            }
            other => other,
        };
        match shot {
            Shot::Eye { at, turn, fov, ortho, near, far } => {
                let eye = frost_render::Eye { at, turn, fov, near, far, ortho, shift };
                self.game.painter.look_from(Some((eye, size)));
            }
            Shot::Game => self.game.painter.fill_to(Some(size)),
            Shot::View(_) => {}
        }
        let back = before.as_ref().map_or(0.0, |(_, t)| 1.0 - t);
        self.game.painter.set_clock_back(&self.game.time, back);
        let drawn = self.film_drawn(before, &shot, size);
        match shot {
            Shot::Eye { .. } => self.game.painter.look_from(None),
            Shot::Game => self.game.painter.fill_to(None),
            Shot::View(_) => {}
        }
        self.game.painter.set_clock_back(&self.game.time, 0.0);
        drawn
    }

    /// Keeps the world's moving numbers as they are now, before the next step: what
    /// [`Session::film_picture`] draws between.
    pub fn film_moment(&self, into: &mut frost_core::Moment) {
        self.game.world.moment(into);
    }

    fn film_drawn(
        &mut self,
        before: Option<(&mut frost_core::Moment, f32)>,
        shot: &Shot,
        size: (u32, u32),
    ) -> Result<Vec<u8>, RemoteError> {
        let screen = self.screen.as_mut().expect("the device is open");
        if screen.target.as_ref().is_some_and(|target| (target.width(), target.height()) != size) {
            screen.target = None;
        }
        if screen.target.is_none() {
            screen.target = Some(screen.gfx.target(size.0, size.1).map_err(RemoteError::Gfx)?);
        }
        {
            let counting = crate::cooking::counting();
            // A film's frame is a picture a tool takes: from the settled set of its own view.
            let seen = (&self.game.world, size);
            self.game.painter.pictures_turn(&self.source, &mut screen.gfx, seen, true)?;
            self.cooked.add(counting.drawn());
        }
        let Screen { gfx, target, .. } = screen;
        let target = target.as_ref().expect("made above");
        let drawn = self.game.pictured(|world, painter| {
            let mut draw = |world: &frost_core::World| -> Result<(), frost_gfx::GfxError> {
                for again in [false, true] {
                    match shot {
                        Shot::View(view) => {
                            let picture = painter.picture(world, Some(*view));
                            painter.render_picture(world, gfx, target, picture)?;
                        }
                        _ => {
                            painter.settle_sky(world);
                            painter.render(world, gfx, target)?;
                        }
                    }
                    // The first draw of a pipeline with a thing is drawn again once the card has
                    // it, as the same frame (`Gfx::draw_again`): a film's frames follow one
                    // another as a window's do, each with what the one before kept (`taa`'s
                    // picture, which `ssr` is traced in; live light a step on), so none is a
                    // still, as a picture read back alone is (`Session::still`).
                    if again || !gfx.drew_anew() {
                        break;
                    }
                    gfx.draw_again();
                    painter.again();
                    frost_profile::drawing_again();
                }
                Ok(())
            };
            match before {
                Some((moment, t)) => world.drawn_between(moment, t, |world| draw(world)),
                None => draw(world),
            }
        });
        drawn.map_err(RemoteError::Gfx)?;
        gfx.read(target).map_err(RemoteError::Gfx)
    }
}
