//! `frost_assets` is layer 2 of Coldwave: a game's pictures read from their files, and the
//! cook, which makes each asset into what a player loads.
//!
//! An asset is named by its path from the project file's folder, as everywhere else. The
//! cook turns a source file and its importer's settings into a cooked blob, and keeps the
//! blob in a cache folder under a key: the SHA-256 of everything that went into it (the
//! source's bytes, the importer and its version, the cook's code, its settings and the
//! target profile). The same inputs give the same key and the same bytes on every machine
//! and every thread count, so a cache can be shared and a stale answer cannot be: a
//! changed input is another key. The cook's code is one number for this crate's source
//! and `Cargo.lock` (`build.rs`), not the engine's: a change elsewhere in the engine keeps
//! every blob, and a change to the cook, its version raised or not, never takes another
//! cook's.
//!
//! Importers are data: one TOML file each in `importers/`, read by [`Importer::all`].
//! A cook function is a pure function of its inputs: no clock, no thread count, no
//! absolute path, no map order.
//!
//! What is cooked today: pictures (`image`, PNG to [`Texture`], or, where a game asks, to
//! a KTX2 file of blocks: [`blocks`]) and models (`model`, glTF
//! 2.0 to [`Model`], the whole mesh, placed and welded, with its materials). Sounds, fonts
//! and tilemaps follow, each an importer of its own. A shipped player is built
//! without the `cook` feature and never cooks.

#[cfg(feature = "png")]
pub mod image;
pub mod sha256;

#[cfg(feature = "cook")]
pub mod aseprite;
pub mod atlas;
#[cfg(feature = "basis")]
mod basis;
pub mod blocks;
#[cfg(feature = "cook")]
mod cache;
#[cfg(feature = "cook")]
mod cook;
#[cfg(feature = "cook")]
mod gltf;
pub mod ground;
pub mod hull;
#[cfg(feature = "cook")]
mod importer;
#[cfg(feature = "cook")]
pub mod jpeg;
#[cfg(feature = "cook")]
mod key;
#[cfg(feature = "basis")]
pub mod ktx2;
pub mod mesh;
#[cfg(feature = "cook")]
mod meshopt;
#[cfg(feature = "cook")]
mod model;
#[cfg(feature = "cook")]
mod omissions;
#[cfg(feature = "pack")]
pub mod pack;
#[cfg(feature = "cook")]
pub use omissions::model_omissions;
pub mod pattern;
#[cfg(feature = "cook")]
pub mod picture;
pub mod rig;
pub mod scatter;
mod texture;

pub use atlas::Atlas;
pub use blocks::Faithful;
pub use ground::Ground;
pub use scatter::Scatter;

/// The code of the cook's refusal of a file, by its reason (as the end of a sentence about
/// the file): `E0530` a frame larger than the largest page, `E0532` an atlas's pattern, `E0527`
/// a model part left with no triangle, `E0534` a JPEG picture that cannot be read (the
/// file itself, or one inside it or named by it), `E0537` a packed buffer view that does not
/// unpack, `E0538` a KTX2 picture that cannot be read, `E0539` a KTX2 picture where the game
/// asks for a plain one and there is none, `E0595` a cooked file whose source is not there,
/// and `E0526` the rest.
pub fn refusal_code(reason: &str) -> &'static str {
    if reason.starts_with(atlas::TOO_LARGE) {
        "E0530"
    } else if reason.starts_with(atlas::PATTERN) {
        "E0532"
    } else if reason.starts_with(ALL_LEFT_OUT) {
        "E0527"
    } else if reason.contains(JPEG_REFUSED) {
        "E0534"
    } else if reason.contains(MESHOPT_REFUSED) {
        "E0537"
    } else if reason.contains(KTX2_ONLY) {
        "E0539"
    } else if reason.contains(KTX2_REFUSED) {
        "E0538"
    } else if reason.starts_with(NO_SOURCE) {
        "E0595"
    } else {
        "E0526"
    }
}

/// How the refusal of a cooked file with no source begins (`E0595`): a game that holds
/// only what a cook made (`NAME.vsct`, `.vgrd`, `.vmsh`, `.vatl`) plays, and cannot be
/// cooked again for an export or weighed.
pub const NO_SOURCE: &str = "it is a cooked file, and the file it was cooked from is not beside it";

/// What every refusal of a KTX2 picture has in it, after "it" or the picture's name
/// (`E0538`), known here to a program that reads none too.
pub const KTX2_REFUSED: &str = "is a KTX2 file ";
/// What the refusal of a KTX2 picture has in it where the game asks for plain pictures and
/// there is no plain one of it (`E0539`): [`ktx2_only`] writes it.
pub const KTX2_ONLY: &str = "is a KTX2 file only, and the game asks for plain pictures";

/// What [`ktx2_only`] calls the model in a refusal the cook makes, which knows no game's name
/// for it: whoever knows writes the name in its place.
pub const THIS_MODEL: &str = "<this model>";

/// Why `picture` is refused (`E0539`), as the end of a sentence about the file that names
/// it: what is wrong and both ways on. `plain` is how it gets a plain one, and `file` what to
/// write in the project's list to let it be: the model, or a sprite's picture.
pub fn ktx2_only(picture: &str, plain: &str, file: &str) -> String {
    format!(
        "{picture} {KTX2_ONLY} (`[pictures]` in the project file: `use = \"plain\"`, or this file in `plain`). Either {plain}, or let this one be KTX2: add \"{file}\" to `ktx2` under `[pictures]`"
    )
}

/// How a model's texture gets a plain picture, for [`ktx2_only`].
pub const PLAIN_IN_MODEL: &str = "give the texture a PNG or a JPEG too (the model as it was before it was packed, or packed again without KTX2: gltfpack without `-tc`)";

/// What every refusal of a model's packed buffer view has in it (`E0537`).
pub const MESHOPT_REFUSED: &str = "packed with EXT_meshopt_compression, cannot be unpacked: ";

/// What every refusal of a JPEG picture has in it, after "it" or the picture's name
/// (`E0534`): what `jpeg.rs` says, known here to a program with no cook too.
pub const JPEG_REFUSED: &str = "is a JPEG file ";
#[cfg(feature = "cook")]
pub use cache::{Cache, Since};
#[cfg(feature = "cook")]
pub use cook::{
    cook, cook_beside, cook_listed, cook_uncached, cook_uncached_listed, in_blocks, profile_in_blocks,
    profile_with, Cooked,
};
#[cfg(feature = "cook")]
pub use importer::Importer;
#[cfg(feature = "cook")]
pub use key::Key;
pub use mesh::{Extra, Model, Shared};
pub use texture::level_size;
#[cfg(feature = "cook")]
pub use texture::most_for;
pub use texture::Texture;

/// How the reason starts when the cook refuses a model one part of which has no triangle
/// with area left (`E0527` at the command line).
pub const ALL_LEFT_OUT: &str = "every triangle of part ";
