//! A game loaded again from the same files: what the renderer of the game before had made of
//! them, and had on the device, is the new one's, and nothing is decoded, made or put there
//! twice. Whoever loads the game knows that the files are the same (`frost_remote`'s
//! `parts/again.rs`); here a model is the same when it is the very one ([`Arc::ptr_eq`]), and
//! a mesh when every picture it is painted with came over too.

use std::sync::Arc;

use frost_gfx::{Image, Mesh};

use crate::meshes::Parts;
use crate::Renderer;

impl Renderer {
    /// The model kept as `name`, to be kept by another renderer as the same one
    /// ([`Self::set_model`]).
    pub fn shared_model(&self, name: &str) -> Option<Arc<Parts>> {
        self.meshes.iter().find(|(known, _)| known == name).map(|(_, parts)| parts.clone())
    }

    /// Whether a model's picture let its pixels go and is not on the device: after the
    /// device changed, until each is handed over again with [`Self::set_model_picture`].
    /// One that comes by level is never lost: it is drawn from what arrives.
    pub fn model_pictures_lost(&self) -> bool {
        self.pictures.iter().enumerate().any(|(at, picture)| {
            let whole = picture.model && self.wants.arrived_later(at as u32).is_none();
            let whole = whole && !self.wants.waits(at as u32);
            whole && picture.pixels.is_empty() && self.uploaded.get(at).is_none()
        })
    }

    /// Whether the model's picture `name` is on the device, or came over from the game before.
    pub fn has_model_picture(&self, name: &str) -> bool {
        self.named.get(name).is_some_and(|&at| {
            self.wants.waits(at) || (at as usize) < self.uploaded.len() && !self.stale.contains(&at)
        })
    }

    /// Keeps the picture `name`, whose pixels something reads (a sprite's, a sky's), as `before`
    /// has it, and what is on the device of it too once that game is let go
    /// ([`Self::take_over`]): an atlas with every page of it and its frames. False, with nothing
    /// kept, when `before` has none, or let the pixels of one go.
    pub fn keep_image_of(&mut self, name: &str, before: &Renderer) -> bool {
        let theirs = |page: &str| {
            let at = before.named.get(page).filter(|at| !before.gone.contains(at))?;
            Some(&before.pictures[*at as usize]).filter(|kept| !kept.model && !kept.pixels.is_empty())
        };
        let pages = before.pages_of(name);
        if !pages.iter().all(|page| theirs(page).is_some()) {
            return false;
        }
        for page in pages {
            if let Some(picture) = theirs(&page) {
                self.keep(&page, picture.clone());
                self.kept_of.push(page);
            }
        }
        if let Some(frames) = before.frames.all_of(name) {
            self.set_frames(name, frames);
        }
        true
    }

    /// Takes over from `before`, the renderer of the game that is let go and drew with the same
    /// device, the model pictures `names` (each made of the same bytes in both games), every
    /// mesh of a model the two share, the coats grown on such a model, the engine's own effect
    /// sheet and the sky. What it has not is made as ever.
    pub fn take_over<'a>(&mut self, before: &mut Renderer, names: impl Iterator<Item = &'a str>) {
        let mut images: Vec<Option<Image>> = before.uploaded.drain(..).map(Some).collect();
        let mut taken = |name: &str| {
            let at = before.named.get(name).filter(|at| !before.stale.contains(at))?;
            images.get_mut(*at as usize).and_then(Option::take).map(|image| (*at as usize, image))
        };
        // Those beside a normal map lie on shelves of pairs, put there together.
        #[cfg(feature = "normals2d")]
        let paired = self.lit.normals.any();
        #[cfg(not(feature = "normals2d"))]
        let paired = false;
        for name in std::mem::take(&mut self.kept_of) {
            if let Some((_, image)) = taken(&name).filter(|_| !paired) {
                self.wants.wait(self.named[&name], image);
            }
        }
        #[cfg(feature = "specks")]
        let names = names.chain([crate::specks::EFFECTS]);
        for name in names {
            // One a sprite or a sky reads was kept with its pixels, by the game's own load.
            if self.reads_pixels(name) || before.reads_pixels(name) {
                continue;
            }
            let Some((at, image)) = taken(name) else { continue };
            if self.named.get(name).is_none_or(|own| self.wants.arrived_later(*own).is_none()) {
                let theirs = before.pictures[at].clone();
                self.keep(name, crate::Picture { pixels: Vec::new(), levels: Vec::new(), ..theirs });
                self.wants.wait(self.named[name], image);
            } else {
                self.swap_picture(name, image);
            }
            #[cfg(feature = "specks")]
            if name == crate::specks::EFFECTS {
                self.set_frames(name, crate::specks::frames());
            }
        }
        self.atmosphere.take_over(&mut before.atmosphere);
        #[cfg(feature = "fur")]
        self.take_coats(before);
        self.take_solids(before);
    }

    /// The meshes of [`Self::take_over`], and what was worked out from their corners.
    fn take_solids(&mut self, before: &mut Renderer) {
        if !self.on_device.is_empty() {
            return;
        }
        // One that waits to be painted again is made anew.
        let unpainted = before.wants.unpainted();
        let mut theirs: Vec<Option<Mesh>> = Vec::with_capacity(before.on_device.len());
        for (at, mesh) in before.on_device.drain(..).enumerate() {
            theirs.push((!unpainted.contains(&(at as u32))).then_some(mesh));
        }
        // Each of their models, and the place of its first mesh.
        let mut first = 0;
        let firsts = before.meshes.iter().enumerate().map(|(at, (name, parts))| {
            first += parts.len();
            (name.as_str(), (at, first - parts.len(), parts))
        });
        let known: std::collections::HashMap<_, _> = firsts.collect();
        for (name, parts) in &self.meshes {
            let same = known.get(name.as_str()).filter(|(_, _, model)| Arc::ptr_eq(model, parts));
            for (part, (_, look)) in parts.iter().enumerate() {
                let waits = |name: &str| self.named.get(name).is_some_and(|at| self.wants.waits(*at));
                let painted = look.pictures().all(waits);
                let mesh = same.filter(|_| painted).and_then(|(_, first, _)| theirs.get_mut(first + part));
                self.handed.push(mesh.and_then(Option::take));
            }
            let balls = same.and_then(|(_, first, _)| before.casting.balls.get(*first..first + parts.len()));
            match balls {
                Some(balls) => self.casting.balls.extend_from_slice(balls),
                None => self.casting.balls.extend(crate::casting::balls_of(parts)),
            }
            self.lods.boxes.push(match same.and_then(|(at, ..)| before.lods.boxes.get(*at)) {
                Some(known) => *known,
                None => crate::lods::around(parts.iter().flat_map(|(data, _)| &data.positions)),
            });
        }
    }
}
