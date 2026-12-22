//! The files of an exported game that a web page fetches while the game plays, and what
//! the game knows of each before it arrives (`docs/design/web-loading.md`).
//!
//! `frost export web` writes them into `later.toml` beside the project file, one of the
//! files the page fetches first (sealed in the pack with them). Each names a file, its
//! SHA-256 and its head: everything the world can read of it. A picture's head is its
//! size (a text's icon is measured by it); a sound's is what [`frost_audio::Clip::read`]
//! says of it (whether it is streamed decides whether `sound.play` of it is refused).
//! A file whose bytes are not here yet is kept by its head, drawn or heard as nothing, and
//! taken in when it arrives the way a saved file is (`reloads.rs`): never in the world.

use std::borrow::Cow;
use std::path::Path;

use crate::parts::{Painter, Sounds};
use crate::source::Source;
use crate::RemoteError;

/// The file's name, beside the project file. Only a host's game reads it (a page's fetched
/// files or a pack): a game on disk or in memory has no files on their way.
pub const FILE: &str = "later.toml";

/// What the world can read of a file on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Head {
    /// A picture's width and height.
    Picture(u32, u32),
    /// A sound's rate, channels, length in moments and whether it is Ogg Vorbis.
    Sound(u32, u16, usize, bool),
}

/// One file on its way: its name from the project's folder, its SHA-256 in hexadecimal
/// and its head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Waiting {
    pub(crate) name: String,
    pub(crate) sha256: String,
    pub(crate) head: Head,
}

/// What `later.toml` says, in its order: the order the page fetches them in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Later(pub(crate) Vec<Waiting>);

impl Later {
    /// What a file named `later.toml` says when it is the export's: one that does not say
    /// `later = 1` at its top is a game's own file of that name, and says nothing here.
    pub(crate) fn read(text: &str) -> Self {
        Self::parse(text).unwrap_or_default()
    }

    /// Reads `later.toml`'s text: nothing for a file that is not the export's (no
    /// `later = 1`).
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        use toml::de::{DeTable, DeValue};
        let root = DeTable::parse(text).map_err(|error| error.to_string())?;
        let mut later = Vec::new();
        let ours = root
            .get_ref()
            .get("later")
            .is_some_and(|value| matches!(value.get_ref(), DeValue::Integer(one) if one.as_str() == "1"));
        if !ours {
            return Ok(Self(later));
        }
        let Some(files) = root.get_ref().get("file") else { return Ok(Self(later)) };
        let DeValue::Array(files) = files.get_ref() else { return Err("`file` is not a list".to_owned()) };
        let number = |value: &DeValue| match value {
            DeValue::Integer(number) => number.as_str().parse::<u64>().ok(),
            _ => None,
        };
        for file in files {
            let Some(file) = file.get_ref().as_table() else {
                return Err("a `file` is not a table".to_owned());
            };
            let text =
                |key: &str| file.get(key).and_then(|value| value.get_ref().as_str()).map(str::to_owned);
            let numbers = |key: &str| -> Option<Vec<u64>> {
                let DeValue::Array(list) = file.get(key)?.get_ref() else { return None };
                list.iter().map(|value| number(value.get_ref())).collect()
            };
            let head = match (numbers("picture").as_deref(), numbers("sound").as_deref()) {
                (Some(&[width, height]), None) => Head::Picture(width as u32, height as u32),
                (None, Some(&[rate, channels, moments, ogg])) => {
                    Head::Sound(rate as u32, channels as u16, moments as usize, ogg == 1)
                }
                _ => {
                    return Err(
                        "a `file` has neither a `picture` of two numbers nor a `sound` of four".to_owned()
                    )
                }
            };
            let (Some(name), Some(sha256)) = (text("name"), text("sha256")) else {
                return Err("a `file` has no `name` or `sha256`".to_owned());
            };
            later.push(Waiting { name, sha256, head });
        }
        Ok(Self(later))
    }

    /// The text of `later.toml`.
    #[cfg(feature = "protocol")]
    pub(crate) fn text(&self) -> String {
        let mut text = String::from(
            "# The files a web page fetches while the game plays, in that order, and what the game\n# knows of each before it arrives.\nlater = 1\n",
        );
        for Waiting { name, sha256, head } in &self.0 {
            let head = match head {
                Head::Picture(width, height) => format!("picture = [{width}, {height}]"),
                Head::Sound(rate, channels, moments, ogg) => {
                    format!("sound = [{rate}, {channels}, {moments}, {}]", u8::from(*ogg))
                }
            };
            text += &format!("\n[[file]]\nname = {name:?}\nsha256 = \"{sha256}\"\n{head}\n");
        }
        text
    }

    /// The head of the file `name` when it is one on its way.
    pub(crate) fn head(&self, name: &str) -> Option<Head> {
        self.0.iter().find(|waiting| waiting.name == name).map(|waiting| waiting.head)
    }

    /// The picture `name` as the loader `loaded` it from `file`, or, when that is one on its
    /// way that has not arrived, kept by its size ([`Painter::on_its_way`]). One that
    /// arrived and does not load (not the file exported, or one that does not decode) is
    /// the error it is.
    pub(crate) fn picture(
        &self,
        (painter, source): (&mut Painter, &Source),
        (name, file): (&str, &Path),
        loaded: Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        match (loaded, self.head(name)) {
            (Err(_), Some(Head::Picture(width, height))) if !source.arrived(file) => {
                painter.on_its_way(name, (width, height))
            }
            (loaded, _) => loaded,
        }
    }

    /// The sound `name` loaded from what was `read` of its `file`, or, when that is one on
    /// its way that has not arrived, kept by its head ([`Sounds::on_its_way`]).
    pub(crate) fn sound(
        &self,
        (sounds, source): (&mut Sounds, &Source),
        (name, file): (&str, &Path),
        read: Result<Cow<'_, [u8]>, RemoteError>,
    ) -> Result<(), RemoteError> {
        match (read, self.head(name)) {
            (Err(_), Some(Head::Sound(rate, channels, moments, ogg))) if !source.arrived(file) => {
                sounds.on_its_way(name, file, (rate, channels, moments, ogg))
            }
            (read, _) => read.and_then(|wav| sounds.load(name, file, wav.as_ref())),
        }
    }

    /// Whether `bytes` are the file `name` as the export wrote it. A file this does not name
    /// is not one of these.
    pub(crate) fn holds(&self, name: &str, bytes: &[u8]) -> bool {
        self.0
            .iter()
            .any(|waiting| waiting.name == name && waiting.sha256 == frost_assets::sha256::sha256(bytes))
    }
}

/// The head of a file an export ships as `bytes`: a picture's size (a PNG's, or a KTX2
/// file's, one the game gives or one the export cooked into blocks), a sound's facts.
/// None for one that cannot wait: a picture or a sound this program cannot read.
#[cfg(feature = "protocol")]
pub(crate) fn head_of(sound: bool, bytes: &[u8]) -> Option<Head> {
    if sound {
        #[cfg(feature = "audio")]
        return frost_audio::Clip::read(bytes)
            .ok()
            .map(|clip| Head::Sound(clip.rate(), clip.channels(), clip.moments(), clip.ogg()));
        #[cfg(not(feature = "audio"))]
        return None;
    }
    #[cfg(feature = "render")]
    return frost_assets::picture::size(bytes).ok().map(|(width, height)| Head::Picture(width, height));
    #[cfg(not(feature = "render"))]
    {
        let _ = bytes; // a build without pictures reads no head from them
        None
    }
}

/// A file this small or smaller, deflated as a web host sends it with gzip, is fetched
/// first whatever the first scene needs: under Lighthouse's mobile profile (150 ms a round
/// trip, 1.6 Mbit/s) one round trip carries 30.7 KB, so a file under that costs a page
/// less sent with the first files than fetched later on a request of its own, and waiting
/// for it would save nothing a person notices (docs/design/web-loading.md).
#[cfg(feature = "protocol")]
pub const SMALL: usize = 32_000;

#[cfg(feature = "protocol")]
impl crate::Session {
    /// The pictures and sounds the game's first scene needs, as the project names them:
    /// every picture the world names (its sprites, tilemaps, cookies, skies, emitters and
    /// texts' icons) and every sound asked for, at step 0 after the first scene's
    /// `on_scene`, and, in a game with a recorded run, at every step of that run until its
    /// first scene ends: what the first scene draws, and plays on a player's input. Asked of
    /// a game just loaded; the run is played in a game loaded again from its files.
    pub fn first_need(&self) -> Vec<String> {
        let mut named = Vec::new();
        // What loading asked for is heard by then (`Session::hear`), or still to be.
        let asked = self.sound_requests().iter().chain(&self.game.sounds.asked);
        self.named_now(&mut named, asked.map(|(_, request)| request));
        let Some(replay) = self.replay() else { return named };
        let Ok(mut played) = crate::Session::load(&self.path) else { return named };
        let scene = played.scenes_started();
        for _ in 0..replay.steps {
            let made = played.sounds_made();
            if played.step_recorded().is_err() || played.scenes_started() != scene {
                break;
            }
            let log = played.sound_requests();
            let new = (played.sounds_made() - made) as usize;
            played.named_now(
                &mut named,
                log[log.len().saturating_sub(new)..].iter().map(|(_, request)| request),
            );
        }
        named
    }

    /// Adds to `named` each picture the world names now and each sound `asked` names, once.
    fn named_now<'a>(
        &self,
        named: &mut Vec<String>,
        asked: impl Iterator<Item = &'a frost_core::SoundRequest>,
    ) {
        let sounds = asked.filter_map(|request| match request {
            frost_core::SoundRequest::Play { name, .. }
            | frost_core::SoundRequest::Music { name, .. }
            | frost_core::SoundRequest::Loop { name, .. }
            | frost_core::SoundRequest::Crossfade { name, .. } => Some(name.clone()),
            _ => None,
        });
        for name in self.game.painter.image_names(&self.game.world).into_iter().chain(sounds) {
            if !named.contains(&name) {
                named.push(name);
            }
        }
    }

    /// Which of the files a web export ships (`shipped`, each by its name from the project's
    /// folder) a page fetches while the game plays, in that order, and the text of
    /// [`FILE`] that says so: the one rule of what waits. A file waits when it is one of
    /// the project's lone pictures (a PNG, a JPEG or a KTX2 file with no 2D normal map beside it, that no
    /// material or model reads) or its sounds, the first scene does not need it
    /// ([`Self::first_need`]) and it is larger than [`SMALL`]; every other file is fetched
    /// first. No names when none waits.
    pub fn later_files(&self, shipped: &[(String, Vec<u8>)]) -> (Vec<String>, String) {
        let mut first = self.first_need();
        // A material's or an effect's own pictures and a model's are read with what draws
        // them, never later.
        let graphs = self.game.read_as.iter().flat_map(|project| &project.render);
        first.extend(graphs.flat_map(frost_gfx::graph::Graph::own_pictures).cloned());
        #[cfg(feature = "render")]
        first.extend(self.game.painter.model_pictures().map(str::to_owned));
        let pictures =
            self.game.images.iter().filter(|name| lone_picture(name, shipped)).map(|name| (name, false));
        let sounds = self.game.sounds.names.iter().map(|name| (name, true));
        let mut later = Later::default();
        for (name, sound) in pictures.chain(sounds).filter(|(name, _)| !first.contains(name)) {
            let Some((_, bytes)) = shipped.iter().find(|(shipped, _)| shipped == name) else { continue };
            if later.head(name).is_some() || frost_assets::pack::deflated(bytes) <= SMALL {
                continue;
            }
            let Some(head) = head_of(sound, bytes) else { continue };
            let sha256 = frost_assets::sha256::sha256(bytes);
            later.0.push(Waiting { name: name.clone(), sha256, head });
        }
        let names = later.0.iter().map(|waiting| waiting.name.clone()).collect();
        (names, later.text())
    }
}

/// Whether the picture `name` is one that can wait: a PNG, a JPEG or a KTX2 file (not an
/// atlas), neither a 2D normal map (`_n`) nor a picture with one among `shipped`.
#[cfg(feature = "protocol")]
fn lone_picture(name: &str, shipped: &[(String, Vec<u8>)]) -> bool {
    let Some((stem, kind)) = name.rsplit_once('.') else { return false };
    let picture = ["png", "jpg", "jpeg", "ktx2"].iter().any(|ending| kind.eq_ignore_ascii_case(ending));
    let normal = format!("{stem}_n.png");
    picture && !stem.ends_with("_n") && !shipped.iter().any(|(shipped, _)| *shipped == normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_toml_reads_back_what_it_wrote() {
        let later = Later(vec![
            Waiting { name: "art/a b.png".into(), sha256: "ab".repeat(32), head: Head::Picture(2048, 1152) },
            Waiting {
                name: "music/m.ogg".into(),
                sha256: "cd".repeat(32),
                head: Head::Sound(44100, 2, 4_233_600, true),
            },
        ]);
        assert_eq!(Later::parse(&later.text()).unwrap(), later);
        assert_eq!(later.head("music/m.ogg"), Some(Head::Sound(44100, 2, 4_233_600, true)));
        assert_eq!(later.head("art/other.png"), None);
        assert!(Later::parse("later = 1\n[[file]]\nname = \"a.png\"\nsha256 = \"00\"\n").is_err());
        // A game's own file of that name says nothing here.
        assert_eq!(Later::read("file = \"example\"\n"), Later::default());
    }
}
