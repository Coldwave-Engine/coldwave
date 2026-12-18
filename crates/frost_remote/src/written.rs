//! Where each thing the scene the game is in writes is written: the file and the line its
//! table starts on, by name (`world.entities`' `file` and `line`, which order the Things
//! tree). Recorded as the scene is loaded (`frost_scene::Loaded`), and kept while its texts
//! are the same: a scene started is another name, recorded as it loads; a scene's text
//! taken in (`held.rs`) is put in by [`Game::rewrite_scene`] with what its load placed. Read
//! from the texts only for a scene the game is in that it did not load itself (one put back
//! by a snapshot). A list asks it once and then looks each thing up by its name.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::path::Path;
use std::sync::Arc;

use crate::game::{Game, Parts};

/// The places of one scene's things, by name.
pub(crate) struct Written {
    /// The scene it was read from, as the project names it.
    scene: String,
    /// The files, from the project file's folder, with `/` between their parts.
    files: Vec<String>,
    /// Each name's file (its place in `files`) and line, where it is first written: the
    /// included scenes' things first, as they are loaded.
    places: HashMap<String, (usize, usize), BuildHasherDefault<Names>>,
}

/// The hash of a thing's name in [`Written`]'s table: FNV-1a, a few instructions a byte. The
/// standard hasher (SipHash) was most of the table's making, a million names a load in a
/// large game; these are the game's own, from its files.
struct Names(u64);

impl Default for Names {
    fn default() -> Self {
        Names(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Names {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

impl Written {
    fn read(scene: &str, parts: Option<&Parts>, folder: &Path) -> Written {
        let (mut files, mut places) = (Vec::new(), HashMap::default());
        for (file, text) in parts.into_iter().flatten() {
            let at = files.len();
            files.push(frost_platform::slashed(file.strip_prefix(folder).unwrap_or(file)));
            for (name, line) in frost_scene::lines(text).unwrap_or_default() {
                places.entry(name).or_insert((at, line));
            }
        }
        Written { scene: scene.to_owned(), files, places }
    }

    /// What the load of a scene's parts placed, each thing by the name it was given as it
    /// was loaded into `world` (`load_parts`, just before): no text is read again.
    pub(crate) fn placed(
        scene: &str,
        parts: &Parts,
        placed: &[frost_scene::Loaded],
        world: &frost_core::World,
        folder: &Path,
    ) -> Written {
        let mut files = Vec::with_capacity(parts.len());
        let things = placed.iter().map(|loaded| loaded.things.len()).sum();
        let mut places = HashMap::with_capacity_and_hasher(things, BuildHasherDefault::default());
        for ((file, _), loaded) in parts.iter().zip(placed) {
            let at = files.len();
            files.push(frost_platform::slashed(file.strip_prefix(folder).unwrap_or(file)));
            for (entity, line) in &loaded.things {
                let name = world.name_of(*entity).expect("a scene's things are named as they are loaded");
                places.entry(name.to_owned()).or_insert((at, *line));
            }
        }
        Written { scene: scene.to_owned(), files, places }
    }

    /// The file and the line a thing of this name is written on, if the scene writes one.
    pub(crate) fn place(&self, name: &str) -> Option<(&str, usize)> {
        self.places.get(name).map(|(file, line)| (self.files[*file].as_str(), *line))
    }
}

impl Game {
    /// Where each thing the scene the game is in writes is written, read once for the
    /// scene's texts and kept until they change.
    pub(crate) fn written(&mut self) -> Arc<Written> {
        if let Some(kept) = self.written.as_ref().filter(|kept| kept.scene == self.scene_now) {
            return Arc::clone(kept);
        }
        let folder = self.files.first().and_then(|path| path.parent()).unwrap_or(Path::new(""));
        let parts = self.scenes.iter().find(|(name, _)| *name == self.scene_now).map(|(_, parts)| parts);
        let read = Arc::new(Written::read(&self.scene_now, parts, folder));
        self.written = Some(Arc::clone(&read));
        read
    }

    /// Puts in the texts of the game's scene `at`, a file of it saved, with where their
    /// load placed its things: what was kept of the old texts goes with them.
    pub(crate) fn rewrite_scene(&mut self, at: usize, parts: Parts, written: Written) {
        self.scenes[at].1 = parts;
        self.written = Some(Arc::new(written));
    }
}
