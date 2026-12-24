//! An exported game loaded again (a room is entered, a page asks for a reset): its files are
//! what they were ([`Source::unchanging`]), so what the game before made of its models is the new
//! one's. As it loads it takes each model that is kept, its rig and its pictures' places
//! ([`Painter::mesh_again`]), reading and working out nothing; once it is loaded and the other
//! is let go, what is on the graphics device too ([`Painter::take_over`]). What is not there
//! (a file that arrived since, a model only the new scene names) is read as ever.

use std::path::{Path, PathBuf};

use super::super::{shapes, Painter};
use super::Levels;
use crate::error::RemoteError;
use crate::ring::NONE;
use crate::source::Source;

/// A model's file, the files it names beside itself, and how reading it went.
type Read = (PathBuf, Vec<PathBuf>, Result<(), RemoteError>);

impl Painter {
    /// [`Painter::mesh_from`], with the model taken from the game `before` where it has it.
    pub(crate) fn mesh_again(
        &mut self,
        name: &str,
        (folder, source): (&Path, &Source),
        before: Option<&Self>,
    ) -> Read {
        let kept = before.and_then(|before| self.keep_as(name, (folder, source), before));
        kept.unwrap_or_else(|| self.mesh_from(name, folder, source))
    }

    /// Keeps the model `name` as `before` keeps it; None for one it has not, and for a shape
    /// of the engine's own, which is made in no time.
    fn keep_as(&mut self, name: &str, (folder, source): (&Path, &Source), before: &Self) -> Option<Read> {
        let made = shapes::shape(name).is_some();
        // A program that cooks was given the model's own file.
        let cooks = cfg!(feature = "protocol") && source.raw(&folder.join(name)).is_ok();
        let parts = before.renderer.shared_model(name).filter(|_| !made && !cooks)?;
        let called = before.named.iter().find(|(known, _)| known == name)?.clone();
        let (mut beside, mut coming): (Vec<PathBuf>, Vec<PathBuf>) = Default::default();
        for (_, look) in parts.iter() {
            for named in look.pictures() {
                let from = before.arriving.of(named)?;
                if let super::Due::Beside(file, ..) | super::Due::Small { file, .. } = &from.due {
                    if beside.contains(file) {
                        continue;
                    }
                    beside.push(file.clone());
                    if matches!(from.due, super::Due::Small { .. }) {
                        coming.push(file.clone());
                    }
                }
                #[cfg(feature = "basis")]
                self.kinds.as_before(named, &before.kinds);
                #[cfg(feature = "protocol")]
                if let Some(due) = before.pictures.iter().find(|(known, _)| known == named) {
                    self.pictures.retain(|(known, _)| known != named);
                    self.pictures.push(due.clone());
                }
                let whole = self.renderer.reads_pixels(named);
                if let Some(at) = self.arriving.name_as(named, whole, &before.arriving) {
                    self.by_level(at, named);
                }
            }
        }
        self.renderer.set_model(name, parts);
        self.keep_rig_of(name, before);
        self.named.retain(|(known, _)| known != name);
        self.named.push(called);
        // A shape has its levels in it.
        if frost_assets::is_shape(name) {
            let levels = [1, 2].map(|level| super::super::levels::level_name(name, level));
            let levels = levels.map(|level| self.keep_as(&level, (folder, source), before).map(|_| level));
            self.renderer.set_levels(name, levels);
        }
        // One that arrived since the game before last looked.
        let here = self.pictures_here(&coming, source);
        Some((folder.join(format!("{name}.vmsh")), beside, here))
    }

    /// Whether the model `name` is the very one the game `before` has.
    pub(crate) fn shares_model(&self, name: &str, before: &Self) -> bool {
        let models = [self, before].map(|painter| painter.renderer.shared_model(name));
        matches!(models, [Some(own), Some(theirs)] if std::sync::Arc::ptr_eq(&own, &theirs))
    }

    /// Keeps the picture `name` a sprite or a sky shows as the game `before` has it, an atlas
    /// with its pages and its frames: false where one is still on its way, or yet to
    /// be made for the device.
    pub(crate) fn picture_again(&mut self, name: &str, before: &Self) -> bool {
        let pages = before.renderer.pages_of(name);
        let waits = before.on_its_way.borrow().iter().any(|(waiting, _)| pages.contains(waiting));
        #[cfg(feature = "basis")]
        let waits = waits || before.blocks_due.iter().any(|(waiting, _)| pages.contains(waiting));
        if waits || !self.renderer.keep_image_of(name, &before.renderer) {
            return false;
        }
        #[cfg(feature = "basis")]
        for page in &pages {
            self.kinds.as_before(page, &before.kinds);
        }
        true
    }

    /// Takes what the game `before`, which is let go, has on the graphics device: each picture
    /// this one names too, as fine as it is there, each mesh of a model they share, and the
    /// coats grown.
    pub(crate) fn take_over(&mut self, before: &mut Self) {
        // One that sharpens is seen as fine as it is from now on.
        for seen in std::mem::take(&mut before.arriving.sharpening) {
            before.renderer.swap_picture(&before.arriving.ledger.entries[seen.entry].name, seen.image);
        }
        let entries = &self.arriving.ledger.entries;
        let same = |name: &&str| before.arriving.ledger.entries.iter().any(|entry| entry.name == *name);
        let names = entries.iter().map(|entry| entry.name.as_str()).filter(same);
        self.renderer.take_over(&mut before.renderer, names);
        self.arriving.best = before.arriving.best;
        for (at, entry) in self.arriving.ledger.entries.iter_mut().enumerate() {
            let theirs = before.arriving.ledger.entries.iter().position(|known| known.name == entry.name);
            let Some(theirs) = theirs.filter(|_| self.renderer.has_model_picture(&entry.name)) else {
                continue;
            };
            let (from, theirs) = (&before.arriving.from[theirs], &before.arriving.ledger.entries[theirs]);
            (entry.size, entry.count, entry.floor) = (theirs.size, theirs.count, theirs.floor);
            (entry.blocks, entry.have) = (theirs.blocks, theirs.have);
            self.arriving.from[at].kept.clone_from(&from.kept);
        }
    }
}

impl Levels {
    /// Where the bytes of the picture `name` are.
    fn of(&self, name: &str) -> Option<&super::From> {
        let at = self.ledger.entries.iter().position(|entry| entry.name == name)?;
        self.from.get(at)
    }

    /// Names the picture `name` as `before` has it, with nothing of it on the device yet, and
    /// says where; None for one named already. `whole`: something reads its pixels here.
    fn name_as(&mut self, name: &str, whole: bool, before: &Self) -> Option<usize> {
        if self.ledger.entries.iter().any(|entry| entry.name == name) {
            return None;
        }
        let known = before.ledger.entries.iter().find(|entry| entry.name == name)?;
        let from = before.of(name)?.clone();
        let at = self.ledger.name(name, known.size, known.count, known.whole || whole, known.packed);
        let entry = &mut self.ledger.entries[at];
        (entry.whole, entry.here, entry.blocks) = (known.whole || whole, known.here, known.blocks);
        debug_assert_eq!(entry.have, NONE);
        self.from.push(from);
        Some(at)
    }
}
