//! The files of an exported game that a web page fetches while the game plays, and what
//! the game knows of each before it arrives (`docs/design/web-loading.md`).
//!
//! `frost export web` writes them into `later.toml` beside the project file, one of the
//! files the page fetches first (sealed in the pack with them). Each names a file, its
//! SHA-256 and its head: everything the world can read of it. A picture's head is its
//! size (a text's icon is measured by it); a sound's is what [`frost_audio::Clip::read`]
//! says of it (whether it is streamed decides whether `sound.play` of it is refused). A
//! model's level of detail (`NAME.lod1.glb`) has none: the world never reads it, and until
//! it is here the finer model is drawn. A model's own picture has its size, and a small level
//! of it is in the model until then (`parts/arriving.rs`).
//! It also names each coat of fur the recorded run shows ([`frost_render::CoatOf`]): a coat is
//! long work, so a game that knows of it grows it before it is seen.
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
    /// A model's level of detail: nothing.
    Level,
}

/// One file on its way: its name from the project's folder, its SHA-256 in hexadecimal
/// and its head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Waiting {
    pub(crate) name: String,
    pub(crate) sha256: String,
    pub(crate) head: Head,
}

/// What a coat of fur is known by: nothing in a build that draws none.
#[cfg(all(feature = "render", feature = "fur"))]
pub(crate) type Coat = frost_render::CoatOf;
#[cfg(not(all(feature = "render", feature = "fur")))]
pub(crate) type Coat = ();

/// What `later.toml` says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Later {
    /// The files on their way, in the order the page fetches them in.
    pub(crate) files: Vec<Waiting>,
    /// The coats the game shows at some time, those of its start first.
    pub(crate) coats: Vec<Coat>,
}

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
        let mut later = Self::default();
        let ours = root
            .get_ref()
            .get("later")
            .is_some_and(|value| matches!(value.get_ref(), DeValue::Integer(one) if one.as_str() == "1"));
        if !ours {
            return Ok(later);
        }
        #[cfg(all(feature = "render", feature = "fur"))]
        if let Some(DeValue::Array(coats)) = root.get_ref().get("coat").map(toml::Spanned::get_ref) {
            later.coats = coats.iter().filter_map(|coat| coat_in(coat.get_ref())).collect();
        }
        let Some(files) = root.get_ref().get("file") else { return Ok(later) };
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
            let head =
                match (numbers("picture").as_deref(), numbers("sound").as_deref()) {
                    (None, None) if file.contains_key("level") => Head::Level,
                    (Some(&[width, height]), None) => Head::Picture(width as u32, height as u32),
                    (None, Some(&[rate, channels, moments, ogg])) => {
                        Head::Sound(rate as u32, channels as u16, moments as usize, ogg == 1)
                    }
                    _ => return Err(
                        "a `file` has neither a `picture` of two numbers, nor a `sound` of four, nor `level`"
                            .to_owned(),
                    ),
                };
            let (Some(name), Some(sha256)) = (text("name"), text("sha256")) else {
                return Err("a `file` has no `name` or `sha256`".to_owned());
            };
            later.files.push(Waiting { name, sha256, head });
        }
        Ok(later)
    }

    /// The text of `later.toml`.
    #[cfg(feature = "protocol")]
    pub(crate) fn text(&self) -> String {
        let mut text = String::from(
            "# The files a web page fetches while the game plays, in that order, and what the game\n# knows of each before it arrives.\nlater = 1\n",
        );
        for Waiting { name, sha256, head } in &self.files {
            let head = match head {
                Head::Picture(width, height) => format!("picture = [{width}, {height}]"),
                Head::Sound(rate, channels, moments, ogg) => {
                    format!("sound = [{rate}, {channels}, {moments}, {}]", u8::from(*ogg))
                }
                Head::Level => "level = 1".to_owned(),
            };
            text += &format!("\n[[file]]\nname = {name:?}\nsha256 = \"{sha256}\"\n{head}\n");
        }
        #[cfg(all(feature = "render", feature = "fur"))]
        for frost_render::CoatOf { file, comb, density, length } in &self.coats {
            text += &format!(
                "\n[[coat]]\nfile = {file:?}\ncomb = {comb:?}\ndensity = {density:?}\nlength = {length:?}\n"
            );
        }
        text
    }

    /// The head of the file `name` when it is one on its way.
    pub(crate) fn head(&self, name: &str) -> Option<Head> {
        self.files.iter().find(|waiting| waiting.name == name).map(|waiting| waiting.head)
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
        self.files
            .iter()
            .any(|waiting| waiting.name == name && waiting.sha256 == frost_assets::sha256::sha256(bytes))
    }
}

/// The coat of fur a `coat` of `later.toml` names.
#[cfg(all(feature = "render", feature = "fur"))]
fn coat_in(value: &toml::de::DeValue) -> Option<Coat> {
    use toml::de::DeValue;
    let coat = value.as_table()?;
    let text = |key: &str| coat.get(key)?.get_ref().as_str().map(str::to_owned);
    let number = |key: &str| match coat.get(key)?.get_ref() {
        DeValue::Float(number) => number.as_str().parse().ok(),
        _ => None,
    };
    let (density, length) = (number("density")?, number("length")?);
    Some(frost_render::CoatOf { file: text("file")?, comb: text("comb")?, density, length })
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
        self.needs().0
    }

    /// [`Self::first_need`], and the coats of fur the game shows from its start to the end of
    /// its recorded run, in that order: a game with fur is played to its end for them.
    fn needs(&self) -> (Vec<String>, Vec<Coat>) {
        let (mut named, mut coats) = (Vec::new(), Vec::new());
        // What loading asked for is heard by then (`Session::hear`), or still to be.
        let asked = self.sound_requests().iter().chain(&self.game.sounds.asked);
        self.named_now(&mut named, asked.map(|(_, request)| request));
        self.coats_now(&mut coats);
        let Some(replay) = self.replay() else { return (named, coats) };
        let Ok(mut played) = crate::Session::load(&self.path) else { return (named, coats) };
        let (scene, mut first) = (played.scenes_started(), true);
        for _ in 0..replay.steps {
            let made = played.sounds_made();
            if played.step_recorded().is_err() {
                break;
            }
            first &= played.scenes_started() == scene;
            if !first && !self.furred() {
                break;
            }
            played.coats_now(&mut coats);
            if first {
                let log = played.sound_requests();
                let new = (played.sounds_made() - made) as usize;
                let asked = log[log.len().saturating_sub(new)..].iter();
                played.named_now(&mut named, asked.map(|(_, request)| request));
            }
        }
        (named, coats)
    }

    /// The text of a `later.toml` for a game that is shipped whole: only the coats of fur its
    /// recorded run shows. None for a game with none.
    pub fn coats_file(&self) -> Option<String> {
        let later =
            Later { files: Vec::new(), coats: if self.furred() { self.needs().1 } else { Vec::new() } };
        (later != Later::default()).then(|| later.text())
    }

    /// Adds to `coats` each coat the things of the world ask for now, once.
    fn coats_now(&self, coats: &mut Vec<Coat>) {
        #[cfg(feature = "render")]
        for coat in self.game.painter.renderer.coats_shown(&self.game.world) {
            if !coats.contains(&coat) {
                coats.push(coat);
            }
        }
        #[cfg(not(feature = "render"))]
        let _ = coats;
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
    /// first. A model's level of detail waits too, and each picture larger than [`SMALL`]
    /// inside any other model, taken out of it into a file of its own among `shipped` with a
    /// small level left in its place (and the levels of detail lose their clips): after the pictures and sounds, first the levels, then
    /// the models' pictures, smallest first. No names when none waits; no text when it has no
    /// coat to name either.
    pub fn later_files(&self, shipped: &mut Vec<(String, Vec<u8>)>) -> (Vec<String>, String) {
        let (mut first, coats) = self.needs();
        // A material's or an effect's own pictures and a model's are read with what draws
        // them, never later.
        let graphs = self.game.read_as.iter().flat_map(|project| &project.render);
        first.extend(graphs.flat_map(frost_gfx::graph::Graph::own_pictures).cloned());
        #[cfg(feature = "render")]
        first.extend(self.game.painter.model_pictures().map(str::to_owned));
        let pictures =
            self.game.images.iter().filter(|name| lone_picture(name, shipped)).map(|name| (name, false));
        let sounds = self.game.sounds.names.iter().map(|name| (name, true));
        let mut later = Later { files: Vec::new(), coats };
        for (name, sound) in pictures.chain(sounds).filter(|(name, _)| !first.contains(name)) {
            let Some((_, bytes)) = shipped.iter().find(|(shipped, _)| shipped == name) else { continue };
            if later.head(name).is_some() || frost_assets::pack::deflated(bytes) <= SMALL {
                continue;
            }
            let Some(head) = head_of(sound, bytes) else { continue };
            let sha256 = frost_assets::sha256::sha256(bytes);
            later.files.push(Waiting { name: name.clone(), sha256, head });
        }
        #[cfg(feature = "render")]
        {
            // A level file a text of the game names may be a model of its own there.
            let texts: Vec<&str> =
                shipped.iter().filter_map(|(_, bytes)| std::str::from_utf8(bytes).ok()).collect();
            let mut levels = self.game.painter.level_files(&self.game.world);
            levels.retain(|level| !texts.iter().any(|text| text.contains(level.as_str())));
            let waits = |name: &str| {
                name.strip_suffix(".vmsh").is_some_and(|name| levels.iter().any(|level| level == name))
            };
            for (name, bytes) in shipped.iter_mut().filter(|(name, _)| waits(name)) {
                clips_out(bytes);
                if frost_assets::pack::deflated(bytes) <= SMALL {
                    continue;
                }
                let sha256 = frost_assets::sha256::sha256(bytes);
                later.files.push(Waiting { name: name.clone(), sha256, head: Head::Level });
            }
            let mut pictures = Vec::new();
            for (name, bytes) in shipped.iter_mut().filter(|(name, _)| !waits(name)) {
                if let Some(model) = name.strip_suffix(".vmsh") {
                    pictures.extend(pictures_out(model, bytes));
                }
            }
            pictures.sort_by_key(|(_, bytes, _)| bytes.len());
            for (name, bytes, (width, height)) in pictures {
                let sha256 = frost_assets::sha256::sha256(&bytes);
                later.files.push(Waiting { name: name.clone(), sha256, head: Head::Picture(width, height) });
                shipped.push((name, bytes));
            }
        }
        let names: Vec<String> = later.files.iter().map(|waiting| waiting.name.clone()).collect();
        let none = later == Later::default();
        (names, if none { String::new() } else { later.text() })
    }
}

/// The sides of the level a model keeps of a picture that waits, at most.
#[cfg(all(feature = "protocol", feature = "render"))]
const KEPT: u32 = 64;

/// Takes each picture larger than [`SMALL`] out of the cooked `model` (its name), whose bytes
/// are `cooked`: its small level stays there, with the name of the file it is now in, beside
/// the model. Gives each one's name from the project's folder, its bytes and its size. A
/// model this cannot read, or a picture, stays as it is.
#[cfg(all(feature = "protocol", feature = "render"))]
fn pictures_out(model: &str, cooked: &mut Vec<u8>) -> Vec<(String, Vec<u8>, (u32, u32))> {
    let mut out = Vec::new();
    let Ok(mut read) = frost_assets::Model::from_bytes(cooked) else { return out };
    let beside = model.rsplit_once('/').map_or(model, |(_, file)| file);
    for (at, image) in read.images.iter_mut().enumerate() {
        let whole = &image.cooked;
        let head = frost_assets::Texture::head(whole).filter(|_| whole.len() > SMALL);
        let small = frost_assets::Texture::small(whole, KEPT).ok().flatten();
        let (Some(head), Some(small)) = (head, small) else { continue };
        let whole = std::mem::replace(&mut image.cooked, small.into()).to_vec();
        image.file = format!("{beside}.{at}.vtex");
        out.push((format!("{model}.{at}.vtex"), whole, (head.width, head.height)));
    }
    if !out.is_empty() {
        *cooked = read.to_bytes();
    }
    out
}

/// Takes the clips out of `cooked`, a model that is only another's level of detail: a pose
/// plays the near model's, and nothing reads a level's own. A model this cannot read stays.
#[cfg(all(feature = "protocol", feature = "render"))]
fn clips_out(cooked: &mut Vec<u8>) {
    let Ok(mut read) = frost_assets::Model::from_bytes(cooked) else { return };
    if read.rig.as_mut().is_some_and(|rig| !std::mem::take(&mut rig.clips).is_empty()) {
        *cooked = read.to_bytes();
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
        let files = vec![
            Waiting { name: "art/a b.png".into(), sha256: "ab".repeat(32), head: Head::Picture(2048, 1152) },
            Waiting {
                name: "music/m.ogg".into(),
                sha256: "cd".repeat(32),
                head: Head::Sound(44100, 2, 4_233_600, true),
            },
        ];
        #[cfg(feature = "render")]
        let coats = ["", "art/moth.comb.png"].map(|comb| frost_render::CoatOf {
            file: "art/a \"b\".glb".into(),
            comb: comb.into(),
            density: 1.0,
            length: 0.08,
        });
        let later = Later {
            files,
            #[cfg(feature = "render")]
            coats: coats.to_vec(),
        };
        assert_eq!(Later::parse(&later.text()).unwrap(), later);
        assert_eq!(later.head("music/m.ogg"), Some(Head::Sound(44100, 2, 4_233_600, true)));
        assert_eq!(later.head("art/other.png"), None);
        assert!(Later::parse("later = 1\n[[file]]\nname = \"a.png\"\nsha256 = \"00\"\n").is_err());
        // A game's own file of that name says nothing here.
        assert_eq!(Later::read("file = \"example\"\n"), Later::default());
    }

    /// A figure that walks, small enough to be drawn at its level of detail: another colour,
    /// so the picture tells which is drawn. What an export ships of the level has no clip,
    /// the figure keeps its own, and the pictures are the same as with every clip there.
    #[test]
    #[cfg(feature = "render")]
    fn a_level_of_detail_ships_without_its_clips_and_is_drawn_the_same() {
        let art = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/art");
        let near = std::fs::read_to_string(art.join("figure.gltf")).unwrap();
        let level = near.replace("     0.22,", "     0.9,");
        assert_ne!(level, near);
        let cooked = |name: &str, text: &str| {
            let none = |other: &str| Err(format!("{other} is not there"));
            let file = std::path::Path::new(name);
            let bytes = crate::cooking::model_shipped(file, text.as_bytes(), &none, "web").unwrap();
            (format!("{name}.vmsh"), bytes)
        };
        let project = "space = \"3d\"\nscene = \"scene.toml\"\n[lods]\nsizes = [0.95, 0.01]\n";
        let scene = "[camera]\nTransform = { y = 1, z = 6 }\nCamera = { fov = 40 }\n\
                     [air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n\
                     [walker]\nTransform = { turn = { y = 40 } }\nMesh = { file = \"figure.gltf\" }\nPose = { clip = \"walk\" }\n";
        let files = vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
            cooked("figure.gltf", &near),
            cooked("figure.lod1.gltf", &level),
        ];
        let game = |files: Vec<(String, Vec<u8>)>| {
            crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap()
        };
        let mut shipped = files.clone();
        game(files.clone()).later_files(&mut shipped);
        let clips = |files: &[(String, Vec<u8>)], at: usize| {
            frost_assets::Model::from_bytes(&files[at].1).unwrap().rig.unwrap().clips.len()
        };
        assert_eq!((clips(&files, 2), clips(&files, 3)), (7, 7));
        assert_eq!((clips(&shipped, 2), clips(&shipped, 3)), (7, 0));
        assert!(shipped[3].1.len() < files[3].1.len());

        let walked = |files: Vec<(String, Vec<u8>)>| {
            let mut session = game(files);
            let mut drawn = Vec::new();
            for _ in 0..3 {
                (0..9).for_each(|_| session.step().unwrap());
                drawn.push(session.picture());
            }
            drawn
        };
        let before = walked(files.clone());
        if let Err(error) = &before[0] {
            assert!(error.to_string().starts_with("E0201"), "{error}");
            println!("SKIPPED: {error}");
            return;
        }
        let pictures = |drawn: Vec<Result<_, crate::RemoteError>>| -> Vec<_> {
            drawn.into_iter().map(Result::unwrap).collect()
        };
        let before = pictures(before);
        assert!(before[0] != before[1] && before[1] != before[2], "it walks");
        assert!(before != pictures(walked(files[..3].to_vec())), "the level is what is drawn");
        assert!(before == pictures(walked(shipped)), "the level is drawn as with its clips");
    }
}
