//! What a game's files cost a player who downloads them: `frost check --costs` and the end
//! of `frost export`.
//!
//! ```text
//! $ frost check --costs fixtures/ballast/game.toml
//! checked 27 files: no problems
//! the game's files are 304,702 bytes, 96,549 with gzip, as a web export ships them (from 304,702):
//!   sounds     12 files     244,230      71,685
//!   scripts     2 files      30,323       9,561
//!   pictures    7 files       9,495       8,721
//!   scenes      5 files      20,654       6,582
//! the 10 largest with gzip:
//!   sounds/theme.wav             203,567      56,489
//!   main.luau                     18,711       5,794
//!   sounds/win.wav                10,958       4,613
//!   art/hold.png                   5,022       4,216
//!   kit.luau                      11,612       3,767
//! what could be smaller (estimates; nothing was changed):
//!   sounds/theme.wav: 18.5 s of sound, 56,489 bytes with gzip; as Ogg Vorbis, which music.play plays, about 32,500, and the web player's Ogg decoder, 16,453 with gzip, once
//!   art/hold.png: the same pixels written with a palette are 3,162 bytes, not 5,022
//!   ...
//! ```
//!
//! The files are the ones `frost export` ships, as it ships them: the bytes its pack or
//! folder holds (`export::shipped_files`, the one function both use), each model cooked, each
//! picture as the export makes it (a picture in blocks as its KTX2 file), the project file as
//! it is exported (without `shots`, `replay` or a recording); a file whose shipped bytes are
//! not its source's says its source's size beside them. `frost export` says them for its
//! target's profile (`desktop`, `web`, or `phone` for iOS and Android); `frost check --costs`
//! for the web's, the download that counts most. Sizes are as shipped and compressed with
//! gzip at its best level, as a web host would; the page and the player are not here, since
//! they do not depend on the game's files (`frost export web` prints them). When some
//! of a web game comes while it plays, the report also says how much a page waits for before
//! its first picture and which five files are the most of it: what to mend when a page is slow
//! to start. A hint is given only where a known saving exists: a picture `frost`'s own writer makes smaller with every
//! pixel the same (that number is exact), a long WAV sound as Ogg Vorbis (that one is an
//! estimate from its length, its rate and its channels, and nothing is encoded), and, for a
//! model among the largest, its pictures that no mesh of it shows (exact) or that are more
//! than 1,024 on a side (an estimate). With
//! `--json` the same is one line of JSON, for the editor's Export view.

use std::fs;
use std::path::Path;

use frost_remote::Session;
use serde_json::{json, Value};

use crate::export::{grouped, gzip, project_named, shipped_files};
use crate::run::RunError;

/// How many of the largest files are named.
const LARGEST: usize = 10;

/// A sound at least this long is named for Ogg: `sound.play` plays an Ogg file of at
/// most ten seconds, and `music.play` any, so a longer one is music.
const MUSIC_SECONDS: f64 = 10.0;

/// What `frost_audio`'s Ogg decoder adds to the WebGPU player, with gzip: measured in
/// `DEPS.md` (stb_vorbis, 23 Nov 2026), 16,453 bytes.
const OGG_DECODER_GZIP: u64 = 16_453;

/// One file of the game.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cost {
    /// Its path inside the exported `game/` folder.
    pub(crate) path: String,
    pub(crate) kind: &'static str,
    /// Its bytes as shipped, and with gzip.
    pub(crate) bytes: u64,
    pub(crate) gzip: u64,
    /// What a page waits for of it before its first picture, with gzip: nothing of a file it
    /// fetches while it plays, and a model without the pictures that come then.
    pub(crate) first: u64,
    /// Its source file's bytes, as the game has it.
    pub(crate) source: u64,
    /// What pictures a model holds: how many, their bytes and the largest's size.
    pub(crate) holds: Option<String>,
    /// What could make it smaller, and the bytes that would take (with gzip for a sound).
    pub(crate) hint: Option<(String, u64)>,
}

/// The kind of a file, by its name.
fn kind(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    match lower.rsplit_once('.').map(|(_, end)| end) {
        Some("png" | "jpg" | "jpeg" | "ktx2") => "pictures",
        Some("vmsh" | "vfar") => "models",
        Some("vatl") => "atlases",
        Some("vgrd") => "grounds",
        Some("vsct") => "scatters",
        Some("wav" | "ogg") => "sounds",
        Some("ttf" | "otf") => "fonts",
        Some("luau") => "scripts",
        Some("toml") => "scenes",
        _ => "other",
    }
}

/// The cost of each file the export of the game at `game` for `profile` would ship, in
/// its order, as it would ship it.
pub(crate) fn costs(session: &Session, game: &Path, profile: &str) -> Result<Vec<Cost>, RunError> {
    let names = project_named(session, game, false)?;
    let mut shipped = shipped_files(&names, false, "", (profile, session.pictures_chosen()))?;
    let ogg_already = session.ogg();
    let mut costs = Vec::new();
    for ((file, _), (path, bytes)) in names.iter().zip(&shipped) {
        let source = fs::metadata(file).map_or(bytes.len() as u64, |meta| meta.len());
        let kind = kind(path);
        let zipped = gzip(bytes);
        let (holds, hint) = match kind {
            "pictures" => (None, picture_hint(bytes)),
            "sounds" => (None, sound_hint(bytes, zipped, ogg_already)),
            "models" => model_pictures(bytes),
            _ => (None, None),
        };
        let (path, bytes) = (path.clone(), bytes.len() as u64);
        costs.push(Cost { path, kind, bytes, gzip: zipped, first: zipped, source, holds, hint });
    }
    // Divided as the export divides them (`export::files::copy_web`).
    if profile == "web" && !costs.iter().any(|cost| cost.path == frost_remote::LATER) {
        let (later, _) = session.later_files(&mut shipped);
        for (cost, (path, bytes)) in costs.iter_mut().zip(&shipped) {
            cost.first = match (later.contains(path), bytes.len() as u64 == cost.bytes) {
                (true, _) => 0,
                (_, true) => cost.gzip,
                (_, false) => gzip(bytes),
            };
        }
    }
    Ok(costs)
}

/// The profile an export to `target` cooks for: what its costs are said for.
pub(crate) fn profile_of(target: &str) -> &'static str {
    match target {
        "web" => "web",
        "ios" | "android" => "phone",
        _ => "desktop",
    }
}

/// What `frost check --costs` prints of the game, after an export to `target`: what its
/// files cost a download as the export shipped them, and what its pictures take of a
/// graphics device's memory (`pictures.rs`).
pub(crate) fn exported(session: &Session, game: &Path, target: &str) -> Result<String, RunError> {
    let profile = profile_of(target);
    Ok(text(&costs(session, game, profile)?, profile) + &crate::pictures::exported(session, game))
}

/// A picture `frost`'s own writer makes smaller with the same pixels.
fn picture_hint(file: &[u8]) -> Option<(String, u64)> {
    let (smaller, palette) = frost_remote::smaller_png(file)?;
    let how = if palette { "written with a palette" } else { "written again" };
    let text = format!(
        "the same pixels {how} are {} bytes, not {}",
        grouped(smaller as u64),
        grouped(file.len() as u64)
    );
    Some((text, smaller as u64))
}

/// A model's picture with a side longer than this is named: at half its sides it is still as
/// sharp as most of a frame.
const WIDE: u32 = 1024;

/// What pictures the cooked model `file` holds, and what they could be.
fn model_pictures(file: &[u8]) -> (Option<String>, Option<(String, u64)>) {
    let Ok(model) = frost_assets::Model::from_bytes(file) else { return (None, None) };
    // Each picture's size and bytes, and whether a mesh shows a material that names it.
    let drawn: Vec<u32> =
        model.meshes.iter().flat_map(|mesh| &mesh.primitives).filter_map(|part| part.material).collect();
    let shown = |at: usize| {
        let named = |material: &u32| {
            model.materials.get(*material as usize).is_some_and(|m| m.pictures.contains(&Some(at as u32)))
        };
        drawn.iter().any(named)
    };
    type Held = (u32, u32, u64, bool);
    let pictures: Vec<Held> = (model.images.iter().enumerate())
        .filter_map(|(at, image)| {
            let head = frost_assets::Texture::head(&image.cooked)?;
            Some((head.width, head.height, image.cooked.len() as u64, shown(at)))
        })
        .collect();
    let Some(largest) = pictures.iter().max_by_key(|(w, h, ..)| u64::from(*w) * u64::from(*h)) else {
        return (None, None);
    };
    let sum = |of: &dyn Fn(&Held) -> bool| {
        let of = pictures.iter().filter(|picture| of(picture));
        of.fold((0, 0), |(count, bytes), picture| (count + 1, bytes + picture.2))
    };
    let some = |count: usize| format!("{count} picture{}", if count == 1 { "" } else { "s" });
    let (all, bytes) = sum(&|_| true);
    let holds = format!("{}, {} bytes, up to {} by {}", some(all), grouped(bytes), largest.0, largest.1);
    let (unseen, idle) = sum(&|picture| !picture.3);
    let (wide, heavy) = sum(&|picture| picture.3 && picture.0.max(picture.1) > WIDE);
    let mut said = Vec::new();
    if unseen > 0 {
        said.push(format!(
            "{} that no mesh of it shows, {} bytes: take the materials that name them out of the file",
            some(unseen),
            grouped(idle)
        ));
    }
    if wide > 0 {
        said.push(format!(
            "{} over {} on a side, {} bytes: at half the sides about {}",
            some(wide),
            grouped(u64::from(WIDE)),
            grouped(heavy),
            grouped(heavy / 4)
        ));
    }
    let left = file.len() as u64 - idle - (heavy - heavy / 4);
    (Some(holds), (!said.is_empty()).then(|| (said.join("; "), left)))
}

/// What a WAV file's header says: channels, samples a second, bits a sample, and the
/// bytes of sound.
fn wav(file: &[u8]) -> Option<(u16, u32, u16, u32)> {
    if file.get(..4)? != b"RIFF" || file.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut format, mut data) = (12, None, None);
    while at + 8 <= file.len() {
        let size = u32::from_le_bytes(file[at + 4..at + 8].try_into().ok()?);
        let body = file.get(at + 8..)?;
        match &file[at..at + 4] {
            b"fmt " if body.len() >= 16 => {
                let word = |from: usize| u16::from_le_bytes([body[from], body[from + 1]]);
                let rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
                format = Some((word(2), rate, word(14)));
            }
            b"data" => data = Some(size.min(body.len() as u32)),
            _ => {}
        }
        // Chunks are padded to an even size.
        at += 8 + size as usize + (size as usize & 1);
    }
    let (channels, rate, bits) = format?;
    Some((channels, rate, bits, data?))
}

/// A long WAV sound as Ogg Vorbis, when that would download less: an estimate from
/// libvorbis's nominal rate at quality 3 (112 kbit/s for two channels at 44.1 kHz),
/// scaled by the sound's own rate and channels, plus the player's decoder when the game
/// has no Ogg sound yet. For Ballast's music the estimate is 32 KB; ffmpeg's encoder gave
/// 52 KB at quality 3 and 10 KB at quality 0, from the sound made two channels.
fn sound_hint(file: &[u8], zipped: u64, ogg_already: bool) -> Option<(String, u64)> {
    let (channels, rate, bits, data) = wav(file)?;
    let per_second = f64::from(rate) * f64::from(channels) * f64::from(bits.max(8)) / 8.0;
    if per_second <= 0.0 {
        return None;
    }
    let seconds = f64::from(data) / per_second;
    if seconds < MUSIC_SECONDS {
        return None;
    }
    let kbits = 112.0 * (f64::from(rate) / 44_100.0) * (f64::from(channels.min(2)) / 2.0);
    let ogg = (seconds * kbits * 1000.0 / 8.0 / 500.0).round() as u64 * 500;
    let decoder = if ogg_already { 0 } else { OGG_DECODER_GZIP };
    if ogg + decoder >= zipped {
        return None;
    }
    let once = match ogg_already {
        true => String::new(),
        false => format!(", and the web player's Ogg decoder, {} with gzip, once", grouped(OGG_DECODER_GZIP)),
    };
    let text = format!(
        "{seconds:.1} s of sound, {} bytes with gzip; as Ogg Vorbis, which music.play plays, about {}{once}",
        grouped(zipped),
        grouped(ogg)
    );
    Some((text, ogg))
}

/// The kinds in the order of their bytes with gzip, the largest first: kind, files,
/// bytes, gzip.
fn kinds(costs: &[Cost]) -> Vec<(&'static str, usize, u64, u64)> {
    let mut kinds: Vec<(&'static str, usize, u64, u64)> = Vec::new();
    for cost in costs {
        match kinds.iter_mut().find(|(kind, ..)| *kind == cost.kind) {
            Some(kind) => *kind = (kind.0, kind.1 + 1, kind.2 + cost.bytes, kind.3 + cost.gzip),
            None => kinds.push((cost.kind, 1, cost.bytes, cost.gzip)),
        }
    }
    kinds.sort_by(|a, b| b.3.cmp(&a.3).then(a.0.cmp(b.0)));
    kinds
}

/// The largest files with gzip, the largest first.
fn largest(costs: &[Cost]) -> Vec<&Cost> {
    let mut sorted: Vec<&Cost> = costs.iter().collect();
    sorted.sort_by(|a, b| b.gzip.cmp(&a.gzip).then(a.path.cmp(&b.path)));
    sorted.truncate(LARGEST);
    sorted
}

/// The report as the lines `frost check --costs` and `frost export` print, for `profile`.
pub(crate) fn text(costs: &[Cost], profile: &str) -> String {
    let (bytes, zipped) = costs.iter().fold((0, 0), |(a, b), cost| (a + cost.bytes, b + cost.gzip));
    let source: u64 = costs.iter().map(|cost| cost.source).sum();
    let mut text = format!(
        "the game's files are {} bytes, {} with gzip, as {} ships them (from {}):\n",
        grouped(bytes),
        grouped(zipped),
        shipper(profile),
        grouped(source)
    );
    for (kind, files, bytes, zipped) in kinds(costs) {
        let files = format!("{files} file{}", if files == 1 { "" } else { "s" });
        text += &format!("  {kind:<9} {files:>9} {:>11} {:>11}\n", grouped(bytes), grouped(zipped));
    }
    text += &format!("the {} largest with gzip:\n", LARGEST.min(costs.len()));
    for cost in largest(costs) {
        let from = match cost.source == cost.bytes {
            true => String::new(),
            false => format!("  from {}", grouped(cost.source)),
        };
        let holds = cost.holds.as_ref().map_or(String::new(), |holds| format!("  {holds}"));
        let (bytes, zipped) = (grouped(cost.bytes), grouped(cost.gzip));
        text += &format!("  {:<24} {bytes:>11} {zipped:>11}{from}{holds}\n", cost.path);
    }
    text += &waited(costs);
    // Every model has something to say of its pictures; the largest are worth the reading.
    let worth = |cost: &&Cost| cost.kind != "models" || largest(costs).contains(cost);
    let hinted: Vec<&Cost> = costs.iter().filter(|cost| cost.hint.is_some()).filter(worth).collect();
    if !hinted.is_empty() {
        text += "what could be smaller (estimates; nothing was changed):\n";
        for cost in hinted {
            text += &format!("  {}: {}\n", cost.path, cost.hint.as_ref().map_or("", |(hint, _)| hint));
        }
    }
    text
}

/// What a page waits for before its first picture, when some of the game comes later: how
/// much, and the five files that are the most of it.
fn waited(costs: &[Cost]) -> String {
    let (first, all) = costs.iter().fold((0, 0), |(a, b), cost| (a + cost.first, b + cost.gzip));
    if first == all {
        return String::new();
    }
    let mut sorted: Vec<&Cost> = costs.iter().filter(|cost| cost.first > 0).collect();
    sorted.sort_by(|a, b| b.first.cmp(&a.first).then(a.path.cmp(&b.path)));
    let mut text = format!(
        "a page waits for {} of that before its first picture, and fetches the rest while it plays; the most of it:\n",
        grouped(first)
    );
    for cost in sorted.iter().take(5) {
        text += &format!("  {:<24} {:>11} {:>11}\n", cost.path, "", grouped(cost.first));
    }
    text
}

/// Who ships the files for `profile`, in a sentence.
fn shipper(profile: &str) -> &'static str {
    match profile {
        "web" => "a web export",
        "phone" => "a phone's export",
        _ => "a desktop export",
    }
}

/// The report as one JSON object: `bytes`, `gzip`, `first` (of the gzip, what a page waits for
/// before its first picture; each file has its own too) and `source` (the source files' bytes),
/// `kinds` (`{kind, files, bytes, gzip}`, the largest first), `files` (`{path, kind, bytes,
/// gzip, source}`, in the export's order, as shipped, with `holds` for a model's pictures and
/// `hint` and `hint_bytes` where there is one) and `largest` (the paths of the ten
/// largest with gzip).
pub(crate) fn json(costs: &[Cost]) -> Value {
    let (bytes, zipped) = costs.iter().fold((0, 0), |(a, b), cost| (a + cost.bytes, b + cost.gzip));
    let source: u64 = costs.iter().map(|cost| cost.source).sum();
    let kinds: Vec<Value> = kinds(costs)
        .into_iter()
        .map(|(kind, files, bytes, gzip)| json!({"kind": kind, "files": files, "bytes": bytes, "gzip": gzip}))
        .collect();
    let files: Vec<Value> = costs
        .iter()
        .map(|cost| {
            let mut file = json!({
                "path": cost.path, "kind": cost.kind, "bytes": cost.bytes, "gzip": cost.gzip, "first": cost.first, "source": cost.source
            });
            if let Some(holds) = &cost.holds {
                file["holds"] = json!(holds);
            }
            if let Some((hint, hint_bytes)) = &cost.hint {
                file["hint"] = json!(hint);
                file["hint_bytes"] = json!(hint_bytes);
            }
            file
        })
        .collect();
    let largest: Vec<&str> = largest(costs).iter().map(|cost| cost.path.as_str()).collect();
    let first: u64 = costs.iter().map(|cost| cost.first).sum();
    json!({"bytes": bytes, "gzip": zipped, "first": first, "source": source, "kinds": kinds, "files": files, "largest": largest})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A WAV header and `seconds` of silence, one byte a sample.
    fn silence(rate: u32, channels: u16, seconds: u32) -> Vec<u8> {
        let data = rate * u32::from(channels) * seconds;
        let mut file = b"RIFF".to_vec();
        file.extend((36 + data).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend(1u16.to_le_bytes());
        file.extend(channels.to_le_bytes());
        file.extend(rate.to_le_bytes());
        file.extend((rate * u32::from(channels)).to_le_bytes());
        file.extend(channels.to_le_bytes());
        file.extend(8u16.to_le_bytes());
        file.extend(b"data");
        file.extend(data.to_le_bytes());
        file.extend(std::iter::repeat_n(128u8, data as usize));
        file
    }

    #[test]
    fn a_file_is_of_the_kind_its_name_says() {
        let kinds =
            ["art/a.PNG", "s/b.wav", "s/c.ogg", "f.ttf", "main.luau", "room.toml", "notes.txt"].map(kind);
        assert_eq!(kinds, ["pictures", "sounds", "sounds", "fonts", "scripts", "scenes", "other"]);
    }

    #[test]
    fn a_wav_header_gives_its_length_and_only_long_sounds_are_named_for_ogg() {
        assert_eq!(wav(&silence(11_025, 1, 2)), Some((1, 11_025, 8, 22_050)));
        assert_eq!(wav(b"RIFF....WAVEjunk"), None);
        assert_eq!(wav(b"OggS"), None);
        // Two seconds: an effect, which `sound.play` would refuse as a long Ogg file.
        assert_eq!(sound_hint(&silence(11_025, 1, 2), 50_000, false), None);
        // Twenty seconds at 11,025 a second, one channel: 14 kbit/s is 35,000 bytes.
        let (text, bytes) = sound_hint(&silence(11_025, 1, 20), 60_000, false).unwrap();
        assert_eq!(bytes, 35_000);
        assert!(text.starts_with("20.0 s of sound, 60,000 bytes with gzip; as Ogg Vorbis"), "{text}");
        assert!(text.contains("Ogg decoder, 16,453 with gzip, once"), "{text}");
        // Not named when it would not download less, decoder and all.
        assert_eq!(sound_hint(&silence(11_025, 1, 20), 50_000, false), None);
        assert!(sound_hint(&silence(11_025, 1, 20), 50_000, true).is_some(), "the decoder is there already");
    }

    #[test]
    fn a_model_s_pictures_are_counted_and_one_that_no_mesh_shows_is_named() {
        let fixture = |name: &str| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name);
        let game = fixture("viewmodel/game.toml");
        let costs = costs(&Session::load(&game).unwrap(), &game, "web").unwrap();
        let model = costs.iter().find(|cost| cost.kind == "models" && cost.holds.is_some()).unwrap();
        let shipped = project_named(&Session::load(&game).unwrap(), &game, false).unwrap();
        let shipped =
            shipped_files(&shipped, false, "", ("web", &frost_remote::Pictures::default())).unwrap();
        let bytes = &shipped.iter().find(|(path, _)| *path == model.path).unwrap().1;
        assert!(model.holds.as_ref().unwrap().contains(" bytes, up to "), "{model:?}");
        // A page waits for the model without the pictures that come while it plays, and the
        // files it waits for are the ones the export puts before them.
        assert!(0 < model.first && model.first < model.gzip, "{model:?}");
        assert!(costs.iter().filter(|cost| cost.kind != "models").all(|cost| cost.first == cost.gzip));
        let said = text(&costs, "web");
        let first: u64 = costs.iter().map(|cost| cost.first).sum();
        assert!(said.contains(&format!("a page waits for {} of that", grouped(first))), "{said}");
        assert_eq!(json(&costs)["first"], first);
        // The same model with no mesh painted: every picture in it is there for nothing.
        let mut read = frost_assets::Model::from_bytes(bytes).unwrap();
        read.meshes.iter_mut().flat_map(|mesh| &mut mesh.primitives).for_each(|part| part.material = None);
        let (holds, hint) = model_pictures(&read.to_bytes());
        assert_eq!(holds, model.holds);
        assert!(hint.unwrap().0.contains("that no mesh of it shows"));
    }

    #[test]
    fn ballast_is_reported_by_kind_with_its_largest_files_and_what_could_be_smaller() {
        let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ballast/game.toml");
        let costs = costs(&Session::load(&game).unwrap(), &game, "web").unwrap();
        assert_eq!(costs[0].path, "game.toml", "the project file first");
        assert!(!costs.iter().any(|cost| cost.path.starts_with("shots/") || cost.path == "run.toml"));
        let text = text(&costs, "web");
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("the game's files are "), "{text}");
        assert!(lines[1].trim_start().starts_with("sounds"), "sounds are the most: {text}");
        let largest = lines.iter().position(|line| *line == "the 10 largest with gzip:").unwrap();
        assert!(lines[largest + 1].trim_start().starts_with("sounds/theme.wav"), "{text}");
        let theme = costs.iter().find(|cost| cost.path == "sounds/theme.wav").unwrap();
        assert!(theme.hint.as_ref().unwrap().0.contains("as Ogg Vorbis, which music.play plays"), "{text}");
        let hold = costs.iter().find(|cost| cost.path == "art/hold.png").unwrap();
        assert!(
            hold.hint.as_ref().unwrap().0.starts_with("the same pixels written with a palette are "),
            "{text}"
        );
        assert!(text.contains("what could be smaller (estimates; nothing was changed):"), "{text}");

        let json = json(&costs);
        let sum = |key: &str| {
            costs.iter().map(|cost| if key == "bytes" { cost.bytes } else { cost.gzip }).sum::<u64>()
        };
        assert_eq!((json["bytes"].as_u64(), json["gzip"].as_u64()), (Some(sum("bytes")), Some(sum("gzip"))));
        assert_eq!(json["kinds"][0]["kind"], "sounds");
        assert_eq!(json["largest"][0], "sounds/theme.wav");
        assert_eq!(json["largest"].as_array().unwrap().len(), 10);
        let file =
            json["files"].as_array().unwrap().iter().find(|file| file["path"] == "sounds/theme.wav").unwrap();
        assert!(file["hint"].is_string() && file["hint_bytes"].is_u64(), "{file}");
    }
}
