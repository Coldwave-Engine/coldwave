//! The players that come with a downloaded `frost`: one for this system and two for
//! browsers, each with every part of the engine in it, in a folder beside the program;
//! and the same three again with 3D physics in place of 2D (a 3D game with a `[physics]`
//! table asks for that), so that a 2D game's player carries no Jolt. Each of those six
//! again with the reader of KTX2 pictures (a game that shows one asks for that) is a
//! download of its own ([`ktx2`]), so that no other game's player carries Basis Universal
//! and the download every game starts from carries no second set:
//!
//! ```text
//! frost
//! players/source.txt             the source number, then a line for each player
//! players/desktop/frost_player
//! players/gpu/frost_player.{js,wasm}
//! players/gl/frost_player.{js,wasm}
//! players/desktop3d/, gpu3d/, gl3d/  the same, with 3D physics
//! players/gpu3d-threads/, gl3d-threads/  the 3D web players with threads, for a game whose
//!                                physics asks for them (`export.rs`'s `THREADED`)
//! players/ktx2.txt               where the players with KTX2 pictures are fetched from
//! players-ktx2/desktop-ktx2/, gpu-ktx2/, gl3d-ktx2/, ...  those, when they are here
//! ```
//!
//! `source.txt` is what makes them usable: its first line is the number `frost` itself
//! was built with (`FROST_SOURCE`), so the player an export copies is the engine that ran
//! and tested the game. Each line after it names a player and the parts it was built
//! with, as `desktop wgpu,render,script,...`. With such a folder `frost export` compiles
//! nothing and needs no checkout, no Rust and no Emscripten SDK. A `frost` built by
//! `cargo` has no such folder and builds players from its checkout, as it always did.

use std::path::{Path, PathBuf};

use frost_platform::slashed;

use crate::run::RunError;

mod ktx2;

/// The folder's name, beside the program.
const FOLDER: &str = "players";
/// The file in it that says what the players are.
const STAMP: &str = "source.txt";
/// What the name of a threaded web player ends in, and the kind of one (`gpu-threads`).
const THREADS: &str = "-threads";

/// What the name of a player with the reader of KTX2 pictures ends in.
const KTX2: &str = "-ktx2";
/// What the names of a download's lighter players end in, after the kind (`gpu-lite`,
/// `desktop3d-luau`): players with fewer parts than every one, for a game that uses
/// fewer (`scripts/release` says which parts each has).
const LIGHTER: [&str; 2] = ["-lite", "-luau"];
/// What the name of a browser's player that plays through a relay ends in (`gpu3d-net`): the
/// network would make every other game's download larger.
const NET: &str = "-net";
/// What the name of a player for C# ends in when it has no Luau (`gpucs-noluau`): the one a
/// game whose scripts are all C# takes, by the rule that takes the fewest parts.
const NO_LUAU: &str = "-noluau";
/// What the name of the lighter player for C# ends in (`gpucs-lite`): no Luau, and the parts
/// of the lighter player with Luau (`gpu-luau`), for a game in C# alone that uses no more.
const SHARP_LITE: &str = "cs-lite";

/// The folder `name` beside the running program, when there is one: where a download
/// keeps what came with `frost`.
pub(crate) fn beside(name: &str) -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    // A link to the program on `PATH` is not where its folder is.
    let program = program.canonicalize().unwrap_or(program);
    Some(program.parent()?.join(name)).filter(|folder| folder.is_dir())
}

/// The checkout of the engine this `frost` was built in, or `None` for a `frost` that was
/// built to be given away and so names no folder of the machine that built it.
pub(crate) fn checkout() -> Option<PathBuf> {
    Some(env!("FROST_CHECKOUT")).filter(|root| !root.is_empty()).map(PathBuf::from)
}

/// A folder of players that came with a `frost`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shipped {
    /// Where it is.
    folder: PathBuf,
    /// The source number its players were built from.
    source: String,
    /// Each player's name and the parts it was built with.
    kinds: Vec<(String, String)>,
    /// Whether players this folder has not may be fetched (`frost export --fetch`).
    fetch: bool,
}

impl Shipped {
    /// The folder beside the running program, when there is one with a `source.txt`.
    pub(crate) fn beside() -> Option<Self> {
        Self::read(&beside(FOLDER)?)
    }

    /// Reads the folder at `folder`, or `None` when it has no `source.txt` with a
    /// source number in it.
    pub(crate) fn read(folder: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(folder.join(STAMP)).ok()?;
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        let source = lines.next()?.to_owned();
        let kinds = lines
            .filter_map(|line| line.split_once(' '))
            .map(|(kind, parts)| (kind.to_owned(), parts.trim().to_owned()))
            .collect();
        Some(Self { folder: folder.to_owned(), source, kinds, fetch: false })
    }

    /// The same, with whether players it has not may be fetched (`--fetch`).
    pub(crate) fn fetching(self, fetch: bool) -> Self {
        Self { fetch, ..self }
    }

    /// Whether the players were built from the source this `frost` was: `ours` is
    /// `FROST_SOURCE`.
    pub(crate) fn of(&self, ours: &str) -> bool {
        self.source == ours
    }

    /// The error for players of another source than this `frost`.
    pub(crate) fn skew(&self, ours: &'static str) -> RunError {
        RunError::ShippedSkew { folder: self.folder.clone(), frost: ours, players: self.source.clone() }
    }

    /// The folder the files of the player `kind` are in, for a game that needs the
    /// parts `wanted` (a list with commas, the backend first): the player of that name,
    /// or else its player for 3D physics (`gpu3d`), or else either of those with .NET's
    /// door for a game in C# (`gpucs`, `gpu3dcs`; with no Luau, `gpucs-noluau`, for a game
    /// whose scripts are all C#), or else the first two with
    /// the network (`gpu-net`), or else any of those four with the
    /// reader of KTX2 pictures (`gpu-ktx2`, `gpu3d-ktx2cs`), whichever has every part. When
    /// none does, or none is listed, the error names what the game uses that the nearest
    /// one listed lacks. The players with the reader are a download of their own
    /// ([`ktx2`]): taken from where they are, fetched when that was allowed, and else the
    /// error says how to get them.
    pub(crate) fn kind(&self, kind: &'static str, wanted: &str) -> Result<PathBuf, RunError> {
        let found = self.among(ktx2::find(self).as_ref(), kind, wanted);
        let reader_only =
            matches!(&found, Err(RunError::ShippedLacks { missing, .. }) if missing.as_slice() == ["basis"]);
        match ktx2::Pin::read(&self.folder).filter(|_| reader_only) {
            None => found,
            Some(pin) if !self.fetch => Err(pin.asked()),
            Some(pin) => self.among(Some(&pin.fetch(self)?), kind, wanted),
        }
    }

    /// [`Self::kind`] among this folder's players and those of `more`: of those with every
    /// part the game uses, the one with the fewest parts, the first of [`Self::names`] when
    /// two have as many.
    fn among(&self, more: Option<&Self>, kind: &'static str, wanted: &str) -> Result<PathBuf, RunError> {
        let mut least: Option<Vec<String>> = None;
        let mut fewest: Option<(usize, PathBuf)> = None;
        for name in Self::names(kind) {
            let listed = |set: &&Self| set.kinds.iter().any(|(listed, _)| *listed == name);
            let Some(set) = [Some(self), more].into_iter().flatten().find(listed) else { continue };
            let Some((_, has)) = set.kinds.iter().find(|(listed, _)| *listed == name) else { continue };
            let missing: Vec<String> = wanted
                .split(',')
                .filter(|part| !has.split(',').any(|had| had == *part))
                .map(str::to_owned)
                .collect();
            if missing.is_empty() {
                let parts = has.split(',').count();
                if fewest.as_ref().is_none_or(|(least, _)| parts < *least) {
                    fewest = Some((parts, set.folder.join(&name)));
                }
            } else if least.as_ref().is_none_or(|least| missing.len() < least.len()) {
                least = Some(missing);
            }
        }
        match fewest {
            Some((_, folder)) => Ok(folder),
            None => Err(RunError::ShippedLacks {
                folder: self.folder.clone(),
                kind,
                missing: least.unwrap_or_default(),
            }),
        }
    }

    /// The folders a player of `kind` may be in, the one every other game takes first:
    /// the kind with every part, for 3D physics, for C#, then the lighter ones (a
    /// download carries them so that a game that uses less ships less: the players for C#
    /// with no Luau and fewer parts among them), then each of the first four with the reader of KTX2
    /// pictures, and those for C# again with no Luau.
    fn names(kind: &str) -> Vec<String> {
        // The threaded web players are twins of the 3D ones with every part (`gpu3d-threads`
        // for the kind `gpu-threads`): a game with 3D physics on threads takes those.
        if let Some(base) = kind.strip_suffix(THREADS) {
            return vec![format!("{base}3d{THREADS}")];
        }
        let plain = [kind.to_owned(), format!("{kind}3d"), format!("{kind}cs"), format!("{kind}3dcs")];
        let lighter = LIGHTER.iter().flat_map(|tier| [format!("{kind}{tier}"), format!("{kind}3d{tier}")]);
        let sharp = [format!("{kind}{SHARP_LITE}"), format!("{kind}3d{SHARP_LITE}")];
        let net = [format!("{kind}{NET}"), format!("{kind}3d{NET}")];
        let ktx2 = [
            format!("{kind}{KTX2}"),
            format!("{kind}3d{KTX2}"),
            format!("{kind}{KTX2}cs"),
            format!("{kind}3d{KTX2}cs"),
        ];
        let csharp = [&plain[2..], &ktx2[2..]].concat().into_iter().map(|name| format!("{name}{NO_LUAU}"));
        plain.clone().into_iter().chain(lighter).chain(sharp).chain(net).chain(ktx2).chain(csharp).collect()
    }

    /// The parts the player in `folder` was built with, as the `source.txt` beside it says.
    pub(crate) fn parts(folder: &Path) -> Option<String> {
        let name = folder.file_name()?.to_string_lossy().into_owned();
        let set = Self::read(folder.parent()?)?;
        set.kinds.into_iter().find(|(listed, _)| *listed == name).map(|(_, parts)| parts)
    }

    /// What the player in `folder` is for besides its kind, for the line that says it was
    /// taken: `" for 3D physics"`, `" for C#"`, `" for KTX2 pictures"`, in that order,
    /// those of them that it is for.
    pub(crate) fn made_for(folder: &Path) -> String {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let three = if name.contains("3d") { " for 3D physics" } else { "" };
        let sharp = if name.trim_end_matches(NO_LUAU).ends_with("cs") || name.ends_with(SHARP_LITE) {
            " for C#"
        } else {
            ""
        };
        let ktx2 = if name.contains(KTX2) { " for KTX2 pictures" } else { "" };
        format!("{three}{sharp}{ktx2}")
    }

    /// The source number its players were built from.
    pub(crate) fn source(&self) -> &str {
        &self.source
    }

    /// Each player's name and the parts it was built with.
    pub(crate) fn kinds(&self) -> impl Iterator<Item = (&str, &str)> {
        self.kinds.iter().map(|(name, parts)| (name.as_str(), parts.as_str()))
    }

    /// Where the folder is, for a message.
    pub(crate) fn place(&self) -> String {
        slashed(&self.folder)
    }
}

/// What a part of the engine (a player's Cargo feature) is, in words a person who never
/// built one knows, for a player that lacks it.
pub(crate) fn plainly(part: &str) -> &str {
    match part {
        "physics" => "2D physics",
        "physics3d" => "3D physics",
        "threads" => "3D physics on a page's threads",
        "nav3d" => "3D navigation",
        "script" => "scripts",
        "audio" | "webaudio" => "sound",
        "ogg" => "Ogg Vorbis sounds",
        "basis" => "KTX2 pictures",
        "jpeg" => "JPEG pictures",
        "anim" => "animation",
        "ui" => "an interface (menus and controls)",
        "fonts" => "text styles",
        "screens" => "screens written in TSX",
        "pixel" => "pixel-perfect drawing",
        "order" => "order in a layer",
        "masks" => "masks that cut what is drawn",
        "terrain" => "terrains (a map's tiles picked by the cells round them)",
        "aseprite" => "Aseprite files",
        "lights2d" => "2D lights",
        "shadows2d" => "2D shadows",
        "normals2d" => "2D normal maps",
        "specks" => "an emitter's specks (particles)",
        "reader" => "the scene reader of large scenes",
        "adapt" => "quality that adapts through the game's tiers (`[tiers] adapt`)",
        "page" => "talking with the web page it runs in (`page.say`, `events(\"page\")`)",
        "timings" => "frame times shown over the game (`--timings`)",
        "pads" => "gamepads",
        "net" => "play over a network",
        "relayed" => "play through a relay",
        "csharp" => "C# compiled ahead of time",
        "csweb" => "C# with .NET's runtime beside the player",
        "fusion" => "C# compiled by Fusion",
        "fusion-native" => "C# compiled by Fusion to machine code",
        "render" => "drawing",
        "3d" => "3D drawing",
        "baked" => "baked light",
        "mirror" => "a flat mirror",
        "fur" => "fur on models (`Fur`)",
        "wgpu" => "the graphics of a desktop and WebGL2",
        "webgpu" => "WebGPU",
        other => other,
    }
}

/// How many players of one kind are kept: several checkouts' gates' worth (the engine's
/// own tests use fourteen of a browser's in a gate), since the worktrees of a checkout
/// keep theirs in one place.
const KEEP: usize = 96;
/// A kept player used this short a while ago is not let go, whatever their number: an
/// export that found it may still be copying it.
const IN_USE: std::time::Duration = std::time::Duration::from_secs(3600);
/// The file in a kept player's folder whose time says when it was last used, and whose
/// text says the parts it was built with, for a person who looks.
const USED: &str = "used.txt";

/// The players a checkout has built, kept as finished files: one small folder for each
/// kind and key, `KIND-KEY`. The key is one number for everything the player was built
/// from (`export/key.rs`, which says why a player found under it is the player a build
/// would make), so a kept player is copied in place of a build by any export whose
/// player has the same inputs: the next gate's, and every other worktree's. That folder
/// is `frost-players` in the folder git keeps the checkout's history in (`.git`, which
/// every worktree of it shares), and `players/kept` of the build folder for a checkout
/// with no git. No variable moves it: a test that gives `frost` a cache of its own
/// (`FROST_CACHE`) for what it cooks and compiles would else have built every player
/// it exports again, at every run, in a folder no other export looks in (11 Dec 2026:
/// the C# tests, one of the gate's stages and two web tests did). The [`KEEP`] players
/// of a kind used last stay.
pub(crate) struct Kept {
    folder: PathBuf,
}

impl Kept {
    /// The kept players of the checkout at `root`, whose build folder is `base` (`target`).
    pub(crate) fn of(root: &Path, base: &Path) -> Self {
        Self::at(
            git_folder(root).map_or_else(|| base.join(FOLDER).join("kept"), |git| git.join("frost-players")),
        )
    }

    /// The kept players in `folder`.
    pub(crate) fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn set(&self, kind: &str, key: &str) -> PathBuf {
        self.folder.join(format!("{kind}-{key}"))
    }

    /// Waits for the turn to build the player of this kind and key, among every export
    /// that keeps its players here: the second to ask finds the first one's kept and
    /// builds nothing. Let go when the file is dropped; `None` when it cannot be taken,
    /// which costs only that.
    pub(crate) fn turn(&self, kind: &str, key: &str) -> Option<std::fs::File> {
        let locks = self.folder.join("locks");
        std::fs::create_dir_all(&locks).ok()?;
        let file = std::fs::File::create(locks.join(format!("{kind}-{key}"))).ok()?;
        file.lock().ok()?;
        Some(file)
    }

    /// The folder of the kept player of this kind and key, when every one of `files` is
    /// in it. Finding it is using it.
    pub(crate) fn find(&self, kind: &str, key: &str, files: &[String]) -> Option<PathBuf> {
        let set = self.set(kind, key);
        let whole = files.iter().all(|file| set.join(file).is_file());
        let used = set.join(USED);
        let touch =
            || std::fs::File::options().write(true).open(&used)?.set_modified(std::time::SystemTime::now());
        whole.then(touch).map(|_| set)
    }

    /// Keeps the player just built in `built` with the parts `features`, and lets go of
    /// the players of this kind that are more than [`KEEP`], those used longest ago
    /// first. Returns the kept folder. The player is copied into a folder of another name
    /// that then takes its own, so no export finds half of one.
    pub(crate) fn keep(
        &self,
        kind: &str,
        key: &str,
        features: &str,
        built: &Path,
        files: &[String],
    ) -> std::io::Result<PathBuf> {
        let set = self.set(kind, key);
        let making = frost_platform::beside(&set);
        let _ = std::fs::remove_dir_all(&making);
        std::fs::create_dir_all(&making)?;
        for file in files {
            std::fs::copy(built.join(file), making.join(file))?;
        }
        std::fs::write(making.join(USED), features)?;
        // One left from a build that lost a file since is in the way of the whole one.
        let _ = std::fs::remove_dir_all(&set);
        std::fs::rename(&making, &set)?;
        self.let_go(kind);
        Ok(set)
    }

    /// Removes the players of `kind` that are more than [`KEEP`], but none used within
    /// [`IN_USE`]. One that cannot be removed costs its room and nothing else.
    fn let_go(&self, kind: &str) {
        let used = |set: &PathBuf| std::fs::metadata(set.join(USED)).and_then(|file| file.modified()).ok();
        let start = format!("{kind}-");
        // `gl-KEY` is a player of the kind `gl`, and `gl-neutral-KEY` is not: a key has no `-`.
        let of_kind = |set: &PathBuf| {
            let name = set.file_name().unwrap_or_default().to_string_lossy().into_owned();
            name.strip_prefix(&start).is_some_and(|key| !key.contains('-'))
        };
        let mut sets: Vec<PathBuf> = std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|set| set.is_dir() && of_kind(set))
            .collect();
        // The newest first; one with no time last.
        sets.sort_by_key(|set| std::cmp::Reverse(used(set)));
        let idle = |set: &PathBuf| used(set).and_then(|at| at.elapsed().ok()).is_none_or(|age| age > IN_USE);
        for gone in sets.iter().skip(KEEP).filter(|set| idle(set)) {
            let _ = std::fs::remove_dir_all(gone);
            if let Some(name) = gone.file_name() {
                let _ = std::fs::remove_file(self.folder.join("locks").join(name));
            }
        }
    }
}

/// The folder git keeps the history of the checkout at `root` in, which every worktree of
/// it shares: its `.git`, or for a worktree the folder that its `.git` file names keeps as
/// `commondir`. `None` with no git.
fn git_folder(root: &Path) -> Option<PathBuf> {
    let dot = root.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    let text = std::fs::read_to_string(&dot).ok()?;
    let own = root.join(text.strip_prefix("gitdir:")?.trim());
    let common = std::fs::read_to_string(own.join("commondir")).ok();
    let folder = common.map_or_else(|| own.clone(), |up| own.join(up.trim()));
    folder.is_dir().then_some(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, stamp: Option<&str>) -> PathBuf {
        let folder =
            frost_platform::test_folder().join(format!("frost-players-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        if let Some(stamp) = stamp {
            std::fs::write(folder.join(STAMP), stamp).unwrap();
        }
        folder
    }

    #[test]
    fn missing_phone_players_name_the_target_and_a_checkout_command() {
        for target in ["ios", "android"] {
            let text = RunError::NoPhonePlayer { target }.to_string();
            assert!(text.starts_with("E0510: "));
            let name = if target == "ios" { "iOS" } else { "Android" };
            assert!(text.contains(&format!("no {name} player")));
            assert!(text.contains(&format!(
                "or in a Coldwave checkout run `cargo run -p frost_cli -- export {target}"
            )));
            assert!(text.contains("help: take a download made with phone players"));
            assert!(!text.contains("no `players` folder"));
        }
    }

    #[test]
    fn a_folder_of_players_says_its_source_and_what_each_player_has() {
        let stamp =
            "00ff00ff00ff00ff\ndesktop wgpu,render,script,pads\ngpu webgpu,render,webaudio,ogg\n\ngl wgpu,render,script\n";
        let at = folder("read", Some(stamp));
        let shipped = Shipped::read(&at).unwrap();
        assert!(shipped.of("00ff00ff00ff00ff") && !shipped.of("1111111111111111"));
        assert_eq!(shipped.kind("desktop", "wgpu,render,script,pads").unwrap(), at.join("desktop"));
        assert_eq!(shipped.kind("gpu", "webgpu,render,webaudio,ogg").unwrap(), at.join("gpu"));

        // A player without a part the game uses is refused by what the game uses, in
        // words, then by the parts' names; not copied.
        let lacking = shipped.kind("gl", "wgpu,render,script,physics,ui").unwrap_err().to_string();
        assert!(
            lacking.starts_with("E0518: this game uses 2D physics and an interface (menus and controls), and the gl player that came with frost does not have them: it was built without physics, ui (in "),
            "{lacking}"
        );
        let other = Shipped { kinds: Vec::new(), ..shipped.clone() };
        let unlisted = other.kind("gl", "wgpu,render").unwrap_err().to_string();
        assert!(unlisted.starts_with("E0518: there is no gl player in "), "{unlisted}");
        assert!(unlisted.contains("source.txt has no line for one"), "{unlisted}");

        // A game with 3D physics takes the kind's player for it; any other game the kind's own.
        let mut both = shipped.clone();
        both.kinds.push(("gl3d".to_owned(), "wgpu,render,script,physics3d".to_owned()));
        assert_eq!(both.kind("gl", "wgpu,render,script,physics3d").unwrap(), at.join("gl3d"));
        assert_eq!(both.kind("gl", "wgpu,render,script").unwrap(), at.join("gl"));
        // Neither has 2D and 3D physics, and the one that lacks least is said.
        let lacking = both.kind("gl", "wgpu,render,script,physics3d,ui").unwrap_err().to_string();
        assert!(lacking.contains("it was built without ui (in "), "{lacking}");

        // A game in C# that runs in .NET's runtime beside the player takes the player with
        // the door to it, of the kind's own or of 3D physics; a game marked for Fusion, and
        // one in Luau, the players they always took.
        both.kinds.push(("glcs".to_owned(), "wgpu,render,script,csweb".to_owned()));
        both.kinds.push(("gl3dcs".to_owned(), "wgpu,render,script,physics3d,csweb".to_owned()));
        assert_eq!(both.kind("gl", "wgpu,render,script,csweb").unwrap(), at.join("glcs"));
        assert_eq!(both.kind("gl", "wgpu,render,script,physics3d,csweb").unwrap(), at.join("gl3dcs"));
        assert_eq!(both.kind("gl", "wgpu,render,script").unwrap(), at.join("gl"));
        assert_eq!(both.kind("gl", "wgpu,render,script,physics3d").unwrap(), at.join("gl3d"));
        let lacking = shipped.kind("gl", "wgpu,render,script,csweb").unwrap_err().to_string();
        assert!(lacking.contains("this game uses C# with .NET's runtime beside the player"), "{lacking}");
        // With the same players without Luau beside them, a game whose scripts are all C#
        // (no `script` asked) takes those, by the fewest parts; one that mixes in Luau, and
        // a game in Luau, the players they took before.
        both.kinds.push(("glcs-noluau".to_owned(), "wgpu,render,csweb".to_owned()));
        both.kinds.push(("gl3dcs-noluau".to_owned(), "wgpu,render,physics3d,csweb".to_owned()));
        assert_eq!(both.kind("gl", "wgpu,render,csweb").unwrap(), at.join("glcs-noluau"));
        assert_eq!(both.kind("gl", "wgpu,render,physics3d,csweb").unwrap(), at.join("gl3dcs-noluau"));
        assert_eq!(both.kind("gl", "wgpu,render,script,csweb").unwrap(), at.join("glcs"));
        assert_eq!(both.kind("gl", "wgpu,render,script,physics3d,csweb").unwrap(), at.join("gl3dcs"));
        assert_eq!(both.kind("gl", "wgpu,render,script").unwrap(), at.join("gl"));
        assert_eq!(Shipped::made_for(&at.join("gl3dcs-noluau")), " for 3D physics for C#");
        // One that uses no more than the lighter player for C# has takes that; one that uses
        // more, the player it took before.
        both.kinds.push(("glcs-lite".to_owned(), "render,csweb".to_owned()));
        both.kinds.push(("gl3dcs-lite".to_owned(), "render,physics3d,csweb".to_owned()));
        assert_eq!(both.kind("gl", "render,csweb").unwrap(), at.join("glcs-lite"));
        assert_eq!(both.kind("gl", "render,physics3d,csweb").unwrap(), at.join("gl3dcs-lite"));
        assert_eq!(both.kind("gl", "wgpu,render,csweb").unwrap(), at.join("glcs-noluau"));
        assert_eq!(Shipped::made_for(&at.join("glcs-lite")), " for C#");
        assert_eq!(Shipped::made_for(&at.join("gl-lite")), "");
        // A game with a KTX2 picture takes the player with their reader, of the kind's own or
        // of 3D physics; every other game the players it always took.
        both.kinds.push(("gl-ktx2".to_owned(), "wgpu,render,script,basis".to_owned()));
        both.kinds.push(("gl3d-ktx2".to_owned(), "wgpu,render,script,physics3d,basis".to_owned()));
        assert_eq!(both.kind("gl", "wgpu,render,basis").unwrap(), at.join("gl-ktx2"));
        assert_eq!(both.kind("gl", "wgpu,render,script,physics3d,basis").unwrap(), at.join("gl3d-ktx2"));
        assert_eq!(both.kind("gl", "wgpu,render,script").unwrap(), at.join("gl"));
        assert_eq!(both.kind("gl", "wgpu,render,script,physics3d").unwrap(), at.join("gl3d"));
        let said = ["gl", "gl3d", "gl-ktx2", "gl3d-ktx2cs"].map(|name| Shipped::made_for(&at.join(name)));
        assert_eq!(
            said,
            ["", " for 3D physics", " for KTX2 pictures", " for 3D physics for C# for KTX2 pictures"]
        );
        // A game played through a relay takes the player with the network, and no other does.
        both.kinds.push(("gl-net".to_owned(), "wgpu,render,script,net,relayed".to_owned()));
        assert_eq!(both.kind("gl", "wgpu,render,script,net,relayed").unwrap(), at.join("gl-net"));
        assert_eq!(both.kind("gl", "wgpu,render,script").unwrap(), at.join("gl"));
        // A download from before those players says what the game uses and both ways on.
        let lacking = shipped.kind("gl", "wgpu,render,basis").unwrap_err().to_string();
        assert!(lacking.starts_with("E0518: this game uses KTX2 pictures, and the gl player"), "{lacking}");
        assert!(lacking.contains("`use = \"plain\"` under `[pictures]`"), "{lacking}");

        // Another source is E0517, with both numbers and what to do.
        let skew = shipped.skew("1111111111111111").to_string();
        assert!(skew.starts_with("E0517: "), "{skew}");
        assert!(skew.contains("00ff00ff00ff00ff") && skew.contains("1111111111111111"), "{skew}");
        assert!(skew.contains("--any-engine"), "{skew}");
        std::fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn a_folder_with_no_stamp_is_no_folder_of_players() {
        let at = folder("bare", None);
        assert_eq!(Shipped::read(&at), None);
        std::fs::write(at.join(STAMP), "\n\n").unwrap();
        assert_eq!(Shipped::read(&at), None);
        std::fs::remove_dir_all(&at).unwrap();
        // The `frost` these tests run from was built by cargo: nothing came with it.
        assert_eq!(Shipped::beside(), None);
    }

    #[test]
    fn built_players_are_kept_by_their_key_and_those_used_longest_ago_go() {
        let base = folder("kept", None);
        let built = base.join("built");
        std::fs::create_dir_all(&built).unwrap();
        let files = ["frost_player.js".to_owned(), "frost_player.wasm".to_owned()];
        let kept = Kept::at(base.join("players"));
        assert_eq!(kept.find("gpu", "00aa", &files), None, "nothing is kept yet");

        // Each kept player holds the files as they were when it was built.
        let aged = |set: &Path, age: u64| {
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            std::fs::File::options().write(true).open(set.join(USED)).unwrap().set_modified(then).unwrap();
        };
        let build = |kind: &str, key: &str, age: u64| {
            for file in &files {
                std::fs::write(built.join(file), format!("{kind} {key} {file}")).unwrap();
            }
            let set = kept.keep(kind, key, "webgpu,render", &built, &files).unwrap();
            aged(&set, age);
            set
        };
        let day = 86_400;
        let first = build("gpu", "00aa", 3 * day);
        let before = std::fs::metadata(first.join(USED)).unwrap().modified().unwrap();
        let found = kept.find("gpu", "00aa", &files).unwrap();
        assert_eq!(found, first);
        assert_eq!(
            std::fs::read_to_string(found.join("frost_player.wasm")).unwrap(),
            "gpu 00aa frost_player.wasm"
        );
        assert_eq!(
            std::fs::read_to_string(found.join(USED)).unwrap(),
            "webgpu,render",
            "its parts, for a person"
        );
        // Finding it was using it: it is the newest again.
        let used = std::fs::metadata(found.join(USED)).unwrap().modified().unwrap();
        assert!(used > before, "finding the player must refresh its use time: {before:?} -> {used:?}");
        aged(&first, 3 * day);
        // A STALE REUSE IS A PLAYER FOUND UNDER A KEY THAT IS NOT ITS OWN: another key (any
        // changed input is one, `export/key.rs`) finds nothing, and so does another kind.
        assert_eq!(kept.find("gpu", "00ab", &files), None, "another key is another player");
        assert_eq!(kept.find("gl", "00aa", &files), None, "and so is another kind");
        // A kept player that lost a file is not a player, and is made whole by the next build.
        std::fs::remove_file(first.join("frost_player.js")).unwrap();
        assert_eq!(kept.find("gpu", "00aa", &files), None);
        assert_eq!(build("gpu", "00aa", 3 * day), first);
        assert!(kept.find("gpu", "00aa", &files).is_some());
        aged(&first, 3 * day);

        // KEEP more players of the kind: the KEEP used last stay. Other kinds are not
        // counted, one whose name starts the same among them.
        let other = build("gl", "00aa", 5 * day);
        let neutral = build("gpu-neutral", "00aa", 5 * day);
        let sets: Vec<PathBuf> =
            (0..=KEEP).map(|n| build("gpu", &format!("{n:04x}"), 2 * day - n as u64 * 10)).collect();
        assert!(!first.exists() && !sets[0].exists(), "the two used longest ago went");
        assert!(sets[1..].iter().all(|set| set.is_dir()) && other.is_dir() && neutral.is_dir());
        // One used within the hour may be an export's to copy still: with every one of
        // them that fresh, none goes for one more, and the first that is idle again does.
        sets[1..].iter().for_each(|set| aged(set, 600));
        let more = build("gpu", "more", 0);
        assert!(more.is_dir() && sets[1..].iter().all(|set| set.is_dir()), "none in use went");
        aged(&sets[1], 2 * day);
        let last = build("gpu", "last", 0);
        assert!(last.is_dir() && !sets[1].exists() && sets[2].is_dir(), "the idle one went");

        // Two exports that want one player take turns at building it.
        let turn = kept.turn("gpu", "00aa").unwrap();
        let waiting = std::fs::File::create(base.join("players/locks/gpu-00aa")).unwrap();
        assert!(waiting.try_lock().is_err(), "the turn is taken");
        drop(turn);
        // The next one waits for it, as an export does, and has it soon. Not at once: a program
        // that another test is starting holds a copy of every open file until it runs.
        let (has, had) = std::sync::mpsc::channel();
        std::thread::spawn(move || has.send(waiting.lock().is_ok()));
        assert_eq!(had.recv_timeout(std::time::Duration::from_secs(30)), Ok(true), "the turn is let go");
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn every_worktree_of_a_checkout_keeps_its_players_in_one_place() {
        let at = folder("shared", None);
        let (main, linked, plain) = (at.join("main"), at.join("linked"), at.join("plain"));
        let own = main.join(".git/worktrees/linked");
        for made in [&own, &linked, &plain] {
            std::fs::create_dir_all(made).unwrap();
        }
        // A worktree's `.git` is a file naming its own folder, which names the shared one.
        std::fs::write(linked.join(".git"), format!("gitdir: {}\n", own.to_string_lossy())).unwrap();
        std::fs::write(own.join("commondir"), "../..\n").unwrap();
        let store = |root: &Path| Kept::of(root, &root.join("target")).folder;
        assert_eq!(store(&main), main.join(".git/frost-players"));
        let linked_store = store(&linked);
        assert_eq!(linked_store.file_name(), store(&main).file_name());
        assert_eq!(
            linked_store.parent().unwrap().canonicalize().unwrap(),
            main.join(".git").canonicalize().unwrap(),
            "the worktree's players are the main checkout's"
        );
        // A checkout with no git keeps them in its build folder.
        assert_eq!(store(&plain), plain.join("target/players/kept"));
        std::fs::remove_dir_all(&at).unwrap();
    }
}
