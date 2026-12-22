//! A moment of a game as bytes (`VMOM`): what a host sends a player who joins a game
//! under way, and what a save of a run or a snapshot kept on disk could be one day.
//!
//! ```text
//! "VMOM"  version u32 (1)
//! then sections, each:  tag u32 ("HEAD", "WRLD", ...)  length u64  bytes
//!   HEAD  the engine's version, the files' hash, the step, players, 2D or 3D, the
//!         pointer width, and each other section's tag with the FNV-1a hash of its bytes
//!   WRLD  the world (`World::write_into`): stores, entities, names, events, `state`, random
//!   TIME  the clock, the input held and played, the input's history, the scene and the
//!         scene asked for, tuning, saves, the step that failed
//!   CSUM  last completed checksum, only when an edit or failed step changed the world since
//!   BOX2  Box2D's image as it saves it, and the records beside it (a 2D game with physics)
//!   JOLT  Jolt's state as it saves it, and the records beside it (a 3D game with physics)
//! ```
//!
//! Little-endian throughout. Not in it, as in a snapshot: scripts' locals, the log, the
//! sound being heard.
//!
//! The bytes may come from another machine, so reading them trusts nothing that can be
//! checked: the magic and version, the engine's version, the pointer width, the files'
//! hash (`E0541`: another game), each section's length against the bytes that are left and
//! its hash against `HEAD`'s, the world's components against this game's, every count
//! against the bytes left before anything of that size is made, and every slot, row and
//! name against the lists they index. A moment that fails any of it is refused (`E0566`:
//! it does not fit this game; `E0567`: it is not a moment this engine reads) before the
//! game is touched. Box2D's image and Jolt's state are then read by C and C++ that check
//! their headers, sizes and the bodies they name but trust the rest: a moment is only
//! ever taken from the host the player chose to join (`docs/multiplayer.md`).

use frost_core::bytes::{BytesError, Reader, Writer};
use frost_core::{FixedTime, InputFrame, PlayerId, World};

use super::Kept;
use crate::error::RemoteError;
use crate::session::Session;

/// The first four bytes.
const MAGIC: &[u8; 4] = b"VMOM";
/// The version of the form: one more for any change to what is written.
const VERSION: u32 = 1;

fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

/// FNV-1a over a section's bytes: what `HEAD` holds of each other section, to find one
/// that was cut or changed on the way.
fn hash(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xCBF2_9CE4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3))
}

/// `E0566`: the moment does not fit this game.
fn unfit(problem: impl std::fmt::Display) -> RemoteError {
    RemoteError::Net { code: "E0566", problem: format!("the moment does not fit this game: {problem}.") }
}

/// `E0567`: the bytes are not a moment this engine reads.
fn unread(problem: impl std::fmt::Display) -> RemoteError {
    RemoteError::Net {
        code: "E0567",
        problem: format!("the bytes are not a moment this engine reads: {problem}."),
    }
}

/// Whether the game is 3D: its `Transform` has a `z`.
fn deep(world: &World) -> bool {
    world.component("Transform").is_some_and(|transform| world.field(transform, "z").is_some())
}

/// Reads one section's value, all of its bytes.
fn whole<T>(
    bytes: &[u8],
    read: impl FnOnce(&mut Reader<'_>) -> Result<T, BytesError>,
) -> Result<T, BytesError> {
    let mut r = Reader::new(bytes);
    let value = read(&mut r)?;
    r.done()?;
    Ok(value)
}

impl Session {
    /// The game as it stands between two steps, as bytes: see the top of this file.
    pub fn moment(&self) -> Vec<u8> {
        self.moment_of(&self.game.keep())
    }

    /// A moment kept of this session's game (a rollback's confirmed one), as bytes.
    pub(crate) fn moment_of(&self, kept: &Kept) -> Vec<u8> {
        let game = &self.game;
        let mut world = Writer::new();
        kept.world.write_into(&mut world);
        let mut time = Writer::new();
        time.put(&kept.time);
        time.put(&kept.input.values().to_vec());
        time.put(&kept.played.values().to_vec());
        let history: Vec<_> =
            kept.history.iter().map(|(steps, values, ..)| (*steps, values.clone())).collect();
        time.put(&history);
        time.put(&kept.scenes_started);
        time.put(&kept.scene);
        time.put(&kept.asked);
        kept.tuning.write_into(&mut time);
        time.put(&kept.saves);
        time.put(&kept.failed);
        let mut sections = vec![(tag(b"WRLD"), world.into_bytes()), (tag(b"TIME"), time.into_bytes())];
        if kept.sound_cursors != [0; 2] {
            let mut ids = Writer::new();
            ids.put(&kept.sound_cursors[0]);
            ids.put(&kept.sound_cursors[1]);
            sections.push((tag(b"SNDI"), ids.into_bytes()));
        }
        if let Some(sum) = kept.completed_checksum.filter(|sum| {
            *sum != crate::game::Game::sum_with_scene(kept.world.checksum(), kept.asked.as_deref())
        }) {
            let mut checksum = Writer::new();
            checksum.put(&sum);
            sections.push((tag(b"CSUM"), checksum.into_bytes()));
        }
        if kept.input.pads() != 0
            || kept.played.pads() != 0
            || kept.history.iter().any(|(_, _, pads, _)| *pads != 0)
        {
            let mut hints = Writer::new();
            hints.put(&kept.input.pads());
            hints.put(&kept.played.pads());
            hints.put(&kept.history.iter().map(|(_, _, pads, _)| *pads).collect::<Vec<_>>());
            sections.push((tag(b"HINT"), hints.into_bytes()));
        }
        // Pointer captures, once any was asked or granted: what the game asked (world
        // state), then what the device held, as `HINT` keeps the pads.
        if kept.world.capture_mask() != 0
            || kept.input.captured_mask() != 0
            || kept.played.captured_mask() != 0
            || kept.history.iter().any(|(.., captured)| *captured != 0)
        {
            let mut captures = Writer::new();
            captures.put(&kept.world.capture_mask());
            captures.put(&kept.input.captured_mask());
            captures.put(&kept.played.captured_mask());
            captures.put(&kept.history.iter().map(|(.., captured)| *captured).collect::<Vec<_>>());
            sections.push((tag(b"CAPT"), captures.into_bytes()));
        }
        if let Some(activity) = kept.activity.written() {
            sections.push((tag(b"ACTV"), activity));
        }
        let (flat, solid) = kept.physics.sections();
        sections.extend(flat.map(|bytes| (tag(b"BOX2"), bytes)));
        sections.extend(solid.map(|bytes| (tag(b"JOLT"), bytes)));
        let mut head = Writer::new();
        head.put(&env!("CARGO_PKG_VERSION").to_owned());
        head.put(&crate::net::files_hash(self));
        head.put(&kept.time.steps());
        head.put(&game.players);
        head.put(&u8::from(deep(&game.world)));
        head.put(&((usize::BITS / 8) as u8));
        let hashes: Vec<(u32, u64)> = sections.iter().map(|(tag, bytes)| (*tag, hash(bytes))).collect();
        head.put(&hashes);
        sections.insert(0, (tag(b"HEAD"), head.into_bytes()));
        let mut out = Writer::new();
        out.raw(MAGIC);
        out.put(&VERSION);
        for (tag, bytes) in &sections {
            out.put(tag);
            out.len_of(bytes.len());
            out.raw(bytes);
        }
        out.into_bytes()
    }

    /// Makes the game the moment `bytes` holds, taken of a game of the same files: see
    /// the top of this file. Everything that can be checked is checked before the game
    /// is touched; the physics, put back last, may still refuse (`E0566`), and the
    /// session is then not whole: a caller drops it.
    pub fn put_moment(&mut self, bytes: &[u8]) -> Result<(), RemoteError> {
        let kept = self.read_moment(bytes)?;
        self.game.try_put_back(&kept).map_err(unfit)?;
        Ok(())
    }

    fn read_moment(&self, bytes: &[u8]) -> Result<Kept, RemoteError> {
        let mut r = Reader::new(bytes);
        let magic = r.raw(4).map_err(unread)?;
        if magic != MAGIC {
            return Err(unread("it does not begin with VMOM"));
        }
        let version: u32 = r.take().map_err(unread)?;
        if version != VERSION {
            return Err(unread(format!("it is of version {version}, and this engine reads {VERSION}")));
        }
        let mut sections: Vec<(u32, &[u8])> = Vec::new();
        while r.left() > 0 {
            let at: u32 = r.take().map_err(unread)?;
            let length = r.count(1).map_err(|error| unread(format!("a section's length: {error}")))?;
            let bytes = r.raw(length).map_err(unread)?;
            if sections.iter().any(|(known, _)| *known == at) {
                return Err(unread("a section comes twice"));
            }
            sections.push((at, bytes));
        }
        let Some(((first, head), rest)) = sections.split_first() else {
            return Err(unread("it has no sections"));
        };
        if *first != tag(b"HEAD") {
            return Err(unread("its first section is not HEAD"));
        }
        let (engine, files, step, players, space, width, hashes) = whole(head, |r| {
            let engine: String = r.take()?;
            let (files, step, players, space, width): (u64, u64, u8, u8, u8) =
                (r.take()?, r.take()?, r.take()?, r.take()?, r.take()?);
            let hashes: Vec<(u32, u64)> = r.take()?;
            Ok((engine, files, step, players, space, width, hashes))
        })
        .map_err(|error| unread(format!("HEAD: {error}")))?;
        if engine != env!("CARGO_PKG_VERSION") {
            return Err(unread(format!(
                "it was written by engine {engine}, and this is {}",
                env!("CARGO_PKG_VERSION")
            )));
        }
        if usize::from(width) != (usize::BITS / 8) as usize {
            return Err(unread(format!(
                "it was written on a machine of {}-bit pointers, and this one's are {}-bit: a moment is read only between machines of one width until that is measured",
                u32::from(width) * 8,
                usize::BITS
            )));
        }
        if hashes.len() != rest.len()
            || rest
                .iter()
                .any(|(at, bytes)| !hashes.iter().any(|(listed, sum)| listed == at && *sum == hash(bytes)))
        {
            return Err(unread(
                "a section was cut or changed on the way: its hash is not the one HEAD holds",
            ));
        }
        if files != crate::net::files_hash(self) {
            return Err(RemoteError::Net {
                code: "E0541",
                problem: "the moment is of a game whose files are not these, file for file.".to_owned(),
            });
        }
        if players != self.game.players || space != u8::from(deep(&self.game.world)) {
            return Err(unfit("it has another number of players, or is 2D where this game is 3D"));
        }
        let section = |name: &[u8; 4]| rest.iter().find(|(at, _)| *at == tag(name)).map(|(_, bytes)| *bytes);
        let known = [
            tag(b"WRLD"),
            tag(b"TIME"),
            tag(b"BOX2"),
            tag(b"JOLT"),
            tag(b"HINT"),
            tag(b"CAPT"),
            tag(b"ACTV"),
            tag(b"CSUM"),
            tag(b"SNDI"),
        ];
        if rest.iter().any(|(at, _)| !known.contains(at)) {
            return Err(unread("it has a section this engine does not know"));
        }
        let (Some(world), Some(time)) = (section(b"WRLD"), section(b"TIME")) else {
            return Err(unread("it has no WRLD or no TIME"));
        };
        let world = whole(world, |r| World::read_from(r, &self.game.world)).map_err(unfit)?;
        let mut kept = self.read_time(time, world, (section(b"BOX2"), section(b"JOLT")))?;
        if let Some(hints) = section(b"HINT") {
            let (input, played, history): (u16, u16, Vec<u16>) =
                whole(hints, |r| Ok((r.take()?, r.take()?, r.take()?))).map_err(unfit)?;
            if history.len() != kept.history.len() {
                return Err(unfit("HINT has another history length"));
            }
            for player in 0..kept.input.players().min(16) {
                kept.input.set_pad(PlayerId(player), input & (1 << player) != 0);
                kept.played.set_pad(PlayerId(player), played & (1 << player) != 0);
            }
            for (run, pads) in kept.history.iter_mut().zip(history) {
                run.2 = pads;
            }
        }
        let (asked, input, played, history): (u16, u16, u16, Vec<u16>) = match section(b"CAPT") {
            Some(captures) => {
                whole(captures, |r| Ok((r.take()?, r.take()?, r.take()?, r.take()?))).map_err(unfit)?
            }
            None => (0, 0, 0, vec![0; kept.history.len()]),
        };
        if history.len() != kept.history.len() {
            return Err(unfit("CAPT has another history length"));
        }
        kept.world.set_capture_mask(asked);
        for player in 0..kept.input.players().min(16) {
            kept.input.set_captured(PlayerId(player), input & (1 << player) != 0);
            kept.played.set_captured(PlayerId(player), played & (1 << player) != 0);
        }
        for (run, captured) in kept.history.iter_mut().zip(history) {
            run.3 = captured;
        }
        // With none written it is the world's own, worked out when the game is put back
        // and only for a game whose scripts read it.
        kept.completed_checksum =
            section(b"CSUM").map(|sum| whole(sum, |r| r.take())).transpose().map_err(unfit)?;
        if let Some(ids) = section(b"SNDI") {
            kept.sound_cursors = whole(ids, |r| Ok([r.take()?, r.take()?])).map_err(unfit)?;
        }
        if let Some(activity) = section(b"ACTV") {
            kept.activity =
                whole(activity, |reader| crate::activity::Live::read(reader, step)).map_err(unfit)?;
        }
        if kept.time.steps() != step {
            return Err(unfit("HEAD's step is not its clock's"));
        }
        Ok(kept)
    }

    /// The rest of the moment, `TIME` and the physics, around the world read already.
    fn read_time(
        &self,
        time: &[u8],
        world: World,
        (flat, solid): (Option<&[u8]>, Option<&[u8]>),
    ) -> Result<Kept, RemoteError> {
        let game = &self.game;
        let frame = |values: Vec<f32>| -> Result<InputFrame, String> {
            let mut frame = game.input.clone();
            for player in 0..frame.players() {
                frame.set_pad(PlayerId(player), false);
            }
            let players = usize::from(frame.players().max(1));
            if values.len() != frame.values().len() {
                return Err("its input has another number of actions".to_owned());
            }
            let each = frame.values().len() / players;
            for (player, values) in values.chunks(each.max(1)).enumerate().filter(|_| each > 0) {
                frame.set_player(PlayerId(player as u8), values);
            }
            Ok(frame)
        };
        let actions = game.input.values().len();
        let read = whole(time, |r| {
            let clock: FixedTime = r.take()?;
            let (input, played): (Vec<f32>, Vec<f32>) = (r.take()?, r.take()?);
            let history: Vec<(u64, Vec<f32>)> = r.take()?;
            let (scenes_started, scene, asked): (u64, String, Option<String>) =
                (r.take()?, r.take()?, r.take()?);
            let tuning = game.tuning.read_from(r).map_err(BytesError)?;
            let saves: crate::saves::Slots = r.take()?;
            let failed: Option<u64> = r.take()?;
            Ok((clock, input, played, history, scenes_started, scene, asked, tuning, saves, failed))
        })
        .map_err(|error| unfit(format!("TIME: {error}")))?;
        let (clock, input, played, history, scenes_started, scene, asked, tuning, saves, failed) = read;
        let (input, played) = (frame(input).map_err(unfit)?, frame(played).map_err(unfit)?);
        if history.iter().any(|(_, values)| values.len() != actions) {
            return Err(unfit("its input's history has another number of actions"));
        }
        let named = |name: &str| game.scenes.iter().any(|(known, _)| known == name);
        if !named(&scene) || asked.as_deref().is_some_and(|asked| !named(asked)) {
            return Err(unfit(format!("it is in the scene \"{scene}\", which this game has not")));
        }
        let physics = game.physics.read_kept(flat, solid).map_err(unfit)?;
        Ok(Kept {
            world,
            completed_checksum: None,
            sound_cursors: [0; 2],
            physics,
            time: clock,
            input,
            played,
            history: history.into_iter().map(|(steps, values)| (steps, values, 0, 0)).collect(),
            activity: crate::activity::Live::default(),
            scenes_started,
            scene,
            asked,
            tuning,
            #[cfg(feature = "protocol")]
            tracked_since: None,
            saves,
            display: None,
            haptics_off: None,
            failed,
            edits: game.edits.len(),
            code: game.code.clone(),
            #[cfg(feature = "protocol")]
            heard: None,
            bytes: time.len(),
        })
    }
}
