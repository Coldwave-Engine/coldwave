//! Cooking one asset: its key, then the cache, then the importer's function when the
//! cache does not have it.

use crate::cache::Cache;
use crate::importer::Importer;
use crate::key::Key;
use crate::texture::Texture;

/// What cooking one file came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cooked {
    /// The importer that cooked it.
    pub importer: String,
    /// The key its blob is kept under.
    pub key: Key,
    /// The cooked bytes.
    pub blob: Vec<u8>,
    /// `true` when it was cooked now; `false` when the cache had it.
    pub fresh: bool,
}

/// Cooks the file at `path` (its name as the game gives it, which picks the importer),
/// whose bytes are `source`, for `profile`, through `cache`: the cache's blob when it has
/// the key, else the importer's work, then kept. `None` when no importer takes the file:
/// it is read as written. The error says what is wrong with the file, as the end of a
/// sentence about it.
pub fn cook(cache: &Cache, path: &str, source: &[u8], profile: &str) -> Option<Result<Cooked, String>> {
    let nothing =
        |uri: &str| Err(format!("it names the file \"{uri}\" beside it, which was not given to the cook"));
    cook_beside(cache, path, source, profile, &nothing)
}

/// [`cook`], for a file that names others beside it (a `.gltf`'s buffers): `beside` reads
/// one by the name the file gives it. Each is read before the key is made, and its hash is
/// part of the key, so a changed buffer cooks again.
pub fn cook_beside(
    cache: &Cache,
    path: &str,
    source: &[u8],
    profile: &str,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Option<Result<Cooked, String>> {
    cook_listed(cache, path, source, profile, beside, &[])
}

/// [`cook_beside`], for a file whose patterns match files beside it (an atlas's
/// pictures): `listed` is every file in its folder and below, by its path from that
/// folder, which the patterns are matched against.
pub fn cook_listed(
    cache: &Cache,
    path: &str,
    source: &[u8],
    profile: &str,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    listed: &[String],
) -> Option<Result<Cooked, String>> {
    let importer = Importer::of(path)?;
    let wanted = match importer.name.as_str() {
        "model" => crate::gltf::buffer_files(source),
        "atlas" => match crate::atlas::files(source, listed) {
            Ok(files) => files,
            Err(reason) => return Some(Err(reason)),
        },
        "ground" => match crate::ground::files(source) {
            Ok(files) => files,
            Err(reason) => return Some(Err(reason)),
        },
        "scatter" => match crate::scatter::files(source, beside) {
            Ok(files) => files,
            Err(reason) => return Some(Err(reason)),
        },
        _ => Vec::new(),
    };
    let mut read: Vec<(String, Vec<u8>)> = Vec::new();
    for uri in wanted {
        match beside(&uri) {
            Ok(bytes) => read.push((uri, bytes)),
            Err(reason) => return Some(Err(reason)),
        }
    }
    let named: Vec<(String, String)> =
        read.iter().map(|(uri, bytes)| (format!("file {uri}"), crate::sha256::sha256_known(bytes))).collect();
    let mut settings: Vec<(&str, &str)> =
        named.iter().map(|(name, hash)| (name.as_str(), hash.as_str())).collect();
    // A model cooked with its plain pictures is another blob: a setting of its key. So is a
    // picture or an atlas made into blocks, with how faithful they must be and the version
    // of what makes them.
    let (base, blocks) = in_blocks(profile);
    let (base, plain) = plainly(base);
    if plain {
        settings.push(("pictures", "plain"));
    }
    let faithful = blocks.map(|faithful| format!("{BLOCKS_MADE} {}", faithful.name()));
    if let Some(faithful) = &faithful {
        settings.push(("blocks", faithful));
    }
    let key = Key::of(&importer, base, &settings, source, &[]);
    if let Some(blob) = cache.get(&key) {
        return Some(Ok(Cooked { importer: importer.name, key, blob, fresh: false }));
    }
    let given = |uri: &str| {
        let found = read.iter().find(|(name, _)| name == uri).map(|(_, bytes)| bytes.clone());
        found.ok_or_else(|| format!("it names the file \"{uri}\" beside it, which was not read"))
    };
    let blob = make(&importer, source, profile, listed, &given);
    Some(blob.and_then(|blob| {
        cache.put(&key, &blob).map_err(|error| format!("the cache could not keep it: {error}"))?;
        Ok(Cooked { importer: importer.name, key, blob, fresh: true })
    }))
}

/// What a profile's name ends in, before the [`crate::Faithful`]'s name, when a 2D picture or
/// an atlas is to be made into blocks (`blocks.rs`).
const BLOCKS: &str = "+blocks=";

/// What a picture in blocks is made by, in its key: the encoder's settings in `encode.cpp`
/// and the rule of `blocks.rs`. Raised by hand when either changes what is made.
const BLOCKS_MADE: &str = "uastc-2";

/// `profile` for a 2D picture or an atlas made into blocks held by `faithful`, or as it is.
pub fn profile_in_blocks(profile: &str, faithful: Option<crate::Faithful>) -> String {
    match faithful {
        Some(faithful) => format!("{profile}{BLOCKS}{}", faithful.name()),
        None => profile.to_owned(),
    }
}

/// A profile's own name, and the blocks it asks for ([`profile_in_blocks`]).
pub fn in_blocks(profile: &str) -> (&str, Option<crate::Faithful>) {
    match profile.split_once(BLOCKS) {
        Some((base, faithful)) => (base, crate::Faithful::named(faithful)),
        None => (profile, None),
    }
}

/// What a profile's name ends in when a model is to be cooked with its plain pictures (PNG
/// or JPEG) where a texture of it names a KTX2 picture too: a game's `[pictures]` asks.
const PLAIN: &str = "+plain";

/// `profile` for a model cooked with its plain pictures (`plain`), or as it is.
pub fn profile_with(profile: &str, plain: bool) -> String {
    format!("{profile}{}", if plain { PLAIN } else { "" })
}

/// A profile's own name, and whether it asks for plain pictures ([`profile_with`]).
fn plainly(profile: &str) -> (&str, bool) {
    profile.strip_suffix(PLAIN).map_or((profile, false), |base| (base, true))
}

/// What `importer` makes of `source` for `profile`.
fn make(
    importer: &Importer,
    source: &[u8],
    profile: &str,
    listed: &[String],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let (profile, blocks) = in_blocks(profile);
    match importer.name.as_str() {
        "image" => image(source, blocks),
        "atlas" => crate::atlas::cook(source, listed, beside)
            .and_then(|atlas| crate::Atlas::in_blocks(atlas, blocks)),
        "ground" => crate::ground::cook(source, beside, crate::texture::most_for(profile)),
        "scatter" => crate::scatter::cook(source, beside),
        "aseprite" => crate::aseprite::cook(source, blocks),
        "model" => {
            let (profile, plain) = plainly(profile);
            let (most, packed) = (crate::texture::most_for(profile), crate::texture::packed_for(profile));
            crate::model::cook_as(source, (most, packed, plain), blocks, beside)
        }
        other => Err(format!("its importer \"{other}\" has no cook function in this program")),
    }
}

/// What [`cook_beside`] makes, made now and kept nowhere: for a program with no cache.
pub fn cook_uncached(
    path: &str,
    source: &[u8],
    profile: &str,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Option<Result<Vec<u8>, String>> {
    cook_uncached_listed(path, source, profile, beside, &[])
}

/// [`cook_uncached`], with the files `listed` beside it that its patterns match (see
/// [`cook_listed`]).
pub fn cook_uncached_listed(
    path: &str,
    source: &[u8],
    profile: &str,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    listed: &[String],
) -> Option<Result<Vec<u8>, String>> {
    let importer = Importer::of(path)?;
    Some(make(&importer, source, profile, listed, beside))
}

/// A PNG or a JPEG file as a 2D picture's [`Texture`]: the pixels the engine's reader
/// gives, kept, the same for every profile; or, asked for in `blocks`, the KTX2 file of its
/// blocks (VTEX format 3) where they are faithful to it. A KTX2 file is kept as it is.
fn image(source: &[u8], blocks: Option<crate::Faithful>) -> Result<Vec<u8>, String> {
    if crate::ktx2::is(source) {
        return Texture::ktx2_bytes(source, true, 0);
    }
    let (width, height, rgba) = crate::picture::decode(source)?;
    if let Some(faithful) = blocks {
        if let crate::blocks::Made::Blocks(file) = crate::blocks::make(width, height, &rgba, faithful)? {
            return Texture::ktx2_bytes(&file, true, 0);
        }
    }
    Ok(Texture::picture(width, height, rgba).to_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut file, width, height);
        encoder.set_color(::png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(rgba).unwrap();
        file
    }

    #[test]
    fn a_picture_is_cooked_once_and_found_in_the_cache_after() {
        let folder = frost_platform::test_folder().join(format!("frost_assets_cook_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let cache = Cache::at(&folder);
        let pixels = [9, 8, 7, 255, 1, 2, 3, 0];
        let source = png(2, 1, &pixels);
        let first = cook(&cache, "art/a.png", &source, "desktop").unwrap().unwrap();
        assert!(first.fresh);
        assert_eq!(Texture::from_bytes(&first.blob), Ok(Texture::picture(2, 1, pixels.to_vec())));
        let again = cook(&cache, "art/a.png", &source, "desktop").unwrap().unwrap();
        assert!(!again.fresh, "the second time the cache has it");
        assert_eq!((again.key, again.blob), (first.key.clone(), first.blob.clone()));
        let web = cook(&cache, "art/a.png", &source, "web").unwrap().unwrap();
        assert_ne!(web.key, first.key, "another profile is another key");
        assert_eq!(cook(&cache, "main.luau", b"function step() end", "desktop"), None);
        let broken = cook(&cache, "art/b.png", b"GIF89a", "desktop").unwrap();
        assert_eq!(broken, Err("it is not a PNG file".to_owned()));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn two_builds_of_the_cook_whose_code_differs_keep_two_blobs_whatever_the_version() {
        let folder =
            frost_platform::test_folder().join(format!("frost_assets_rebuilt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let cache = Cache::at(&folder);
        let source = png(1, 1, &[9, 8, 7, 255]);
        let cooked = |code| {
            crate::importer::CODE.set(code);
            cook(&cache, "art/a.png", &source, "desktop").unwrap().unwrap()
        };
        let (one, other) = (cooked("one"), cooked("other"));
        assert!(one.fresh && other.fresh, "neither build takes the other's blob");
        assert_ne!(one.key, other.key);
        assert!(!cooked("one").fresh, "a build takes its own");
        let blobs = std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .map(|entry| std::fs::read_dir(entry.path()).unwrap().count());
        assert_eq!(blobs.sum::<usize>(), 2, "two entries");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
