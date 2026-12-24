//! The session's side of sound: what gameplay asked to be heard is written down for
//! tests and agents, and played when the session has an output. A haptic is one more
//! request: handed to the system where a sound is to the mixer, and silent where a sound is.
//!
//! Sound is output only. Requests come out of the game after each step
//! (`Sounds::asked`) and never go back in: nothing here touches the world or its
//! checksum, and a session with no window opens no output at all.

use frost_core::{Haptic, PlayerId, SoundRequest};

use crate::session::Session;

/// The most requests kept for [`Session::sound_requests`].
const REQUESTS_KEPT: usize = 256;

/// The text a scene loaded at once has from which its game's player reads it with the scene
/// reader ([`Session::large_scenes`]): about a thousand things written as scenes are.
#[cfg(feature = "protocol")]
const LARGE_SCENE: usize = 64 * 1024;

/// What a session keeps about sound.
pub(crate) struct Heard {
    /// The output, once a window is open and the game has sounds.
    #[cfg(feature = "audio")]
    audio: Option<frost_audio::Audio>,
    /// What would be heard, written down, once [`Session::tape_sound`] asked for it.
    #[cfg(feature = "tape")]
    tape: Option<frost_audio::Tape>,
    /// A window is open, so sounds are meant to be heard and haptics felt.
    wanted: bool,
    /// The latest requests, oldest first, each with the step it was made in.
    log: Vec<(u64, SoundRequest)>,
    /// How many requests there have been since the game was loaded.
    made: u64,
    /// How many of them were haptics, of each kind.
    haptics: [u64; Haptic::ALL.len()],
    /// How many haptics of each kind were handed to the system since the session began.
    felt: [u64; Haptic::ALL.len()],
    /// The music playing now, as the requests say: its name, the step it was asked for in
    /// and whether it is paused. Kept apart from `log`, whose start a busy game lets go.
    music: Option<(SoundRequest, u64, bool)>,
    loops: Vec<(u64, String, frost_core::LoopState)>,
    /// The gains as the requests last set them: of everything, of the sounds played
    /// once, and of the music (where a fade is going to). Only a put back reads them.
    #[cfg(feature = "protocol")]
    levels: [f32; 3],
    /// Whether the requests last asked for one channel. Only a put back reads it.
    #[cfg(feature = "protocol")]
    mono: bool,
}

#[cfg(feature = "protocol")]
/// What a snapshot keeps of what was heard: put back with the game, the requests of the
/// future it came back from are gone and the music is the one playing then.
#[derive(Clone)]
pub(crate) struct KeptHeard {
    log: Vec<(u64, SoundRequest)>,
    made: u64,
    haptics: [u64; Haptic::ALL.len()],
    music: Option<(SoundRequest, u64, bool)>,
    loops: Vec<(u64, String, frost_core::LoopState)>,
    levels: [f32; 3],
    mono: bool,
}

#[cfg(feature = "protocol")]
impl KeptHeard {
    /// About how many bytes it takes.
    pub(crate) fn bytes(&self) -> usize {
        self.log.len() * std::mem::size_of::<(u64, SoundRequest)>()
            + self
                .loops
                .iter()
                .map(|(_, name, _)| std::mem::size_of::<(u64, String, frost_core::LoopState)>() + name.len())
                .sum::<usize>()
    }
}

impl Heard {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(feature = "audio")]
            audio: None,
            #[cfg(feature = "tape")]
            tape: None,
            wanted: false,
            log: Vec::new(),
            made: 0,
            haptics: [0; Haptic::ALL.len()],
            felt: [0; Haptic::ALL.len()],
            music: None,
            loops: Vec::new(),
            #[cfg(feature = "protocol")]
            levels: [1.0; 3],
            #[cfg(feature = "protocol")]
            mono: false,
        }
    }

    /// Gives the output and the tape what the player `shown` hears of `request`.
    fn play(&mut self, request: &SoundRequest, shown: PlayerId) {
        let heard = request.heard_by(shown);
        #[cfg(feature = "tape")]
        if let Some(tape) = self.tape.as_mut().filter(|_| heard) {
            tape.play(request);
        }
        #[cfg(feature = "audio")]
        if let Some(audio) = self.audio.as_mut().filter(|_| heard) {
            audio.play(request);
        }
        let _ = heard;
    }

    /// The world is shown to `to` from now on, and was to `from`: the loops only one of the
    /// two hears stop and start.
    pub(crate) fn turn(&mut self, from: PlayerId, to: PlayerId) {
        for (id, name, state) in self.loops.clone() {
            let request = SoundRequest::Loop { id, name, state };
            match (request.heard_by(from), request.heard_by(to)) {
                (true, false) => self.play(&SoundRequest::StopLoop(id), to),
                (false, true) => self.play(&request, to),
                _ => {}
            }
        }
    }
}

impl Session {
    /// How many times a scene has been started since the game was loaded, by a script
    /// or a client: a step in which it went up is one where the world was replaced.
    pub fn scenes_started(&self) -> u64 {
        self.game.scenes_started
    }

    /// Whether the world is drawn pixel-perfect (`[window] pixel`): a player for a game
    /// that is not is built without the shader text that draws it.
    #[cfg(feature = "protocol")]
    pub fn pixel(&self) -> bool {
        self.game.pixel
    }

    /// Whether a scene gives a thing a `Mask`: a player for a game whose scenes have none
    /// is built without the shader text that cuts one. A mask only a script makes is not
    /// seen here: such a game puts one in a scene, even hidden.
    #[cfg(feature = "protocol")]
    pub fn masked(&self) -> bool {
        self.game.masked.0
    }

    /// Whether the project has terrain sets (`[terrains]`): a player for a game with none is
    /// built without the reader of their keys and the rule that draws them.
    #[cfg(feature = "protocol")]
    pub fn terrained(&self) -> bool {
        #[cfg(feature = "terrain")]
        return self.game.terrained;
        #[cfg(not(feature = "terrain"))]
        false
    }

    /// Whether the game names an Aseprite file as a picture: a player for a game with none
    /// is built without taking such a name as an atlas's (the `aseprite` feature).
    #[cfg(feature = "protocol")]
    pub fn aseprite(&self) -> bool {
        self.game.images.iter().any(|name| frost_assets::aseprite::is(name))
    }

    /// Whether the game loads a large scene: 64 KB of text or more at once
    /// (a scene with what it includes, or every streamed cell). A player for a game with
    /// none is built without the scene reader: a small scene loads in microseconds either
    /// way, and the reader would only make the download larger.
    #[cfg(feature = "protocol")]
    pub fn large_scenes(&self) -> bool {
        self.game.largest >= LARGE_SCENE
    }

    /// Whether a scene gives a thing an `Order` (or a `Mask`, which sorts as a group): a
    /// player for a game with neither is built without the code that ranks things.
    #[cfg(feature = "protocol")]
    pub fn ordered(&self) -> bool {
        self.game.masked != (false, false)
    }

    /// Whether the game has an interface: its project has a `[ui]` table or a scene has
    /// a `Node`. A player for a game with none is built without it.
    pub fn interfaced(&self) -> bool {
        self.game.interfaced
    }

    /// Whether any of the game's sounds is an Ogg Vorbis file: a player for a game
    /// with none is built without the decoder.
    pub fn ogg(&self) -> bool {
        self.game.sounds.ogg()
    }

    /// The sounds the game loaded: their paths as the project lists them under
    /// `sounds`, which are the names scripts play them by.
    pub fn sounds(&self) -> &[String] {
        &self.game.sounds.names
    }

    /// What gameplay asked to be heard, oldest first: the latest 256 requests, each with
    /// the number of the step it was made in (0 for one made while the game loaded).
    /// They are written down whether or not anything can be heard, so a run with no
    /// window and no sound device can be checked for its sounds. A reset starts the
    /// list again.
    pub fn sound_requests(&self) -> &[(u64, SoundRequest)] {
        &self.heard.log
    }

    /// How many requests the game has made since it was loaded. Those beyond the latest
    /// 256 are no longer in [`Session::sound_requests`]: a busy game fills the list in
    /// seconds, so whoever wants every request reads it every few steps.
    pub fn sounds_made(&self) -> u64 {
        self.heard.made
    }

    /// How many haptics of each kind the game has asked for since it was loaded, in the
    /// order of [`Haptic::ALL`].
    pub fn haptics_made(&self) -> [u64; Haptic::ALL.len()] {
        self.heard.haptics
    }

    /// How many haptics of each kind a phone would have buzzed since the session began:
    /// those handed to the system, the strongest of a step. None are with no window, nor
    /// for a step a seek plays again.
    pub fn haptics_felt(&self) -> [u64; Haptic::ALL.len()] {
        self.heard.felt
    }

    /// The music playing now: its name, the step it was asked for in, and whether it is
    /// paused. `None` before any is asked for and once it is stopped. Said however long
    /// ago it started, unlike the request in [`Session::sound_requests`].
    pub fn music(&self) -> Option<(&str, u64, bool)> {
        match &self.heard.music {
            Some((
                SoundRequest::Music { name, .. } | SoundRequest::Crossfade { name, .. },
                since,
                paused,
            )) => Some((name.as_str(), *since, *paused)),
            _ => None,
        }
    }

    #[cfg(feature = "protocol")]
    /// What a snapshot keeps of what was heard.
    pub(crate) fn heard_kept(&self) -> KeptHeard {
        let heard = &self.heard;
        KeptHeard {
            log: heard.log.clone(),
            made: heard.made,
            haptics: heard.haptics,
            music: heard.music.clone(),
            loops: heard.loops.clone(),
            levels: heard.levels,
            mono: heard.mono,
        }
    }

    #[cfg(feature = "protocol")]
    /// The game was put back to a snapshot: the requests and the music are what they were
    /// then. The music stops, the three gains and the one channel or two are what the
    /// requests had last set them to (a fade under way is at its end), and the music then
    /// playing starts again (paused if it was).
    pub(crate) fn heard_put_back(&mut self, kept: &KeptHeard) {
        let [all, effects, music] = kept.levels;
        let mut again = vec![
            SoundRequest::StopLoops,
            SoundRequest::StopMusic { seconds: 0.0 },
            SoundRequest::Volume(all),
            SoundRequest::EffectsVolume(effects),
            SoundRequest::MusicVolume { volume: music, seconds: 0.0 },
            SoundRequest::Mono(kept.mono),
        ];
        if let Some((asked, _, paused)) = &kept.music {
            again.push(asked.clone());
            if *paused {
                again.push(SoundRequest::PauseMusic);
            }
        }
        again.extend(kept.loops.iter().map(|(id, name, state)| SoundRequest::Loop {
            id: *id,
            name: name.clone(),
            state: *state,
        }));
        let shown = self.shown_player();
        again.iter().for_each(|request| self.heard.play(request, shown));
        let heard = &mut self.heard;
        (heard.log, heard.made, heard.music) = (kept.log.clone(), kept.made, kept.music.clone());
        (heard.levels, heard.mono, heard.haptics) = (kept.levels, kept.mono, kept.haptics);
        heard.loops.clone_from(&kept.loops);
    }

    /// Why nothing is heard, when the session has a window and the game has sounds and
    /// still nothing can be: this machine has no sound device, or the program was built
    /// with no sound output. `None` when sound works or is not wanted. The game runs the
    /// same either way.
    pub fn silent(&self) -> Option<&str> {
        #[cfg(feature = "audio")]
        return self.heard.audio.as_ref().and_then(|audio| audio.silent());
        #[cfg(not(feature = "audio"))]
        None
    }

    /// Holds the sound output while the program is away, or while a phone's game waits
    /// for its insets (`Settling`), or lets it go on (`away` false).
    pub fn hold_sound(&mut self, away: bool) {
        #[cfg(feature = "audio")]
        if let Some(audio) = &mut self.heard.audio {
            audio.hold(away);
        }
        #[cfg(not(feature = "audio"))]
        let _ = away;
    }

    /// Opens the sound output if a window is open, the game has sounds and there is no
    /// output yet, and gives the output the game's sounds.
    pub(crate) fn open_sound(&mut self) {
        self.heard.wanted = true;
        self.give_sounds();
        #[cfg(feature = "audio")]
        let shown = self.shown_player();
        // on_scene ran before the window opened. Persistent effects must reach the
        // new output even when subsequent steps only adjust their handles.
        #[cfg(feature = "audio")]
        if let Some(audio) = &mut self.heard.audio {
            for (id, name, state) in &self.heard.loops {
                let request = SoundRequest::Loop { id: *id, name: name.clone(), state: *state };
                if request.heard_by(shown) {
                    audio.play(&request);
                }
            }
        }
    }

    fn give_sounds(&mut self) {
        #[cfg(feature = "audio")]
        if self.heard.wanted && !self.game.sounds.names.is_empty() {
            let audio = self.heard.audio.get_or_insert_with(frost_audio::Audio::open);
            audio.limit(self.game.sounds.limit);
            for (name, clip) in self.game.sounds.names.iter().zip(&self.game.sounds.clips) {
                audio.add(name, clip.clone());
            }
            // The stream opened now, as the game is loaded and before its first step, not
            // at its first sound in play.
            audio.ready();
        }
    }

    /// Sound `at` was read again in place: the output is given it as it is now, and
    /// what plays it from then on plays the new one.
    pub(crate) fn sound_swapped(&mut self, at: usize) {
        #[cfg(feature = "audio")]
        if let Some(audio) = &mut self.heard.audio {
            audio.add(&self.game.sounds.names[at], self.game.sounds.clips[at].clone());
        }
        #[cfg(not(feature = "audio"))]
        let _ = at;
    }

    /// The game was loaded again: what was playing stops, the list starts again, and the
    /// output is given the sounds as they are now.
    pub(crate) fn sound_restarted(&mut self) {
        self.heard.log.clear();
        self.heard.made = 0;
        self.heard.haptics = [0; Haptic::ALL.len()];
        self.heard.music = None;
        self.heard.loops.clear();
        #[cfg(feature = "protocol")]
        {
            (self.heard.levels, self.heard.mono) = ([1.0; 3], false);
        }
        #[cfg(feature = "audio")]
        if let Some(audio) = &mut self.heard.audio {
            audio.hush();
        }
        #[cfg(feature = "tape")]
        if let Some(tape) = &mut self.heard.tape {
            frost_audio::Audio::HUSH.iter().for_each(|request| tape.play(request));
        }
        self.give_sounds();
    }

    /// Starts writing down what would be heard, with no sound device: from here on
    /// every step is 800 moments of 16-bit stereo sound at 48,000 moments a second,
    /// made by the mixer a sound device is fed by, and what a step asks for is heard
    /// from the first of its moments (step N from moment 800 × (N - 1)). What the game
    /// has asked for so far is on the tape from its start. The same run writes the
    /// same bytes. A reset does not rewind the tape.
    #[cfg(feature = "tape")]
    pub fn tape_sound(&mut self) {
        let sounds = &self.game.sounds;
        let mut tape =
            frost_audio::Tape::new(sounds.names.iter().map(String::as_str).zip(&sounds.clips), sounds.limit);
        let shown = self.shown_player();
        let hears = |request: &&SoundRequest| request.heard_by(shown);
        for request in self.heard.log.iter().map(|(_, request)| request).filter(hears) {
            if !matches!(
                request,
                SoundRequest::Loop { .. }
                    | SoundRequest::SetLoop { .. }
                    | SoundRequest::StopLoop(_)
                    | SoundRequest::StopLoops
            ) {
                tape.play(request);
            }
        }
        for (id, name, state) in &self.heard.loops {
            let request = SoundRequest::Loop { id: *id, name: name.clone(), state: *state };
            if hears(&&request) {
                tape.play(&request);
            }
        }
        self.heard.tape = Some(tape);
    }

    /// The sound of every step since [`Session::tape_sound`], as a WAV file. `None`
    /// when that was never called.
    #[cfg(feature = "tape")]
    pub fn taped_sound(&self) -> Option<Vec<u8>> {
        self.heard.tape.as_ref().map(frost_audio::Tape::file)
    }

    /// Lets go of the sound on the tape so far and keeps how loud it was: a play of half an
    /// hour is otherwise a hundred megabytes that no one hears.
    #[cfg(all(feature = "tape", feature = "protocol"))]
    pub(crate) fn forget_tape(&mut self) {
        self.heard.tape.iter_mut().for_each(frost_audio::Tape::forget);
    }

    /// The largest sample on the tape as it was summed, where 1 is full scale. `None`
    /// when [`Session::tape_sound`] was never called.
    #[cfg(feature = "tape")]
    pub fn taped_peak(&self) -> Option<f32> {
        self.heard.tape.as_ref().map(frost_audio::Tape::peak)
    }

    /// The warning for a tape that was over full scale: no machine can play that, so
    /// it was cut off there, which is heard as a crackle. `None` for a tape that never
    /// was, and with no tape.
    #[cfg(feature = "tape")]
    pub fn taped_too_loud(&self) -> Option<String> {
        let tape = self.heard.tape.as_ref()?;
        let (moments, first) = tape.clipped()?;
        let step = first / (u64::from(frost_audio::Tape::RATE) / 60) + 1;
        Some(format!(
            "W0438 the sound of this run is over full scale in {moments} of its moments (48,000 a second), first in step {step}, and {:.2} times full scale at its loudest. It is cut off there, which is heard as a crackle. Play fewer sounds at once, or turn them down: a sound's `volume`, `sound.effects`, `music.volume`. `frost run --wav` writes the sound to listen to.",
            tape.peak()
        ))
    }

    /// How many moments of the tape were over full scale, and the step the first was
    /// in: what [`Session::taped_too_loud`] says, for `game.playtest`. `None` for a tape
    /// that never was. Only with the protocol, so a player's items are as they were.
    #[cfg(all(feature = "tape", feature = "protocol"))]
    pub(crate) fn taped_clipped(&self) -> Option<(u64, u64)> {
        let (moments, first) = self.heard.tape.as_ref()?.clipped()?;
        Some((moments, first / (u64::from(frost_audio::Tape::RATE) / 60) + 1))
    }

    /// Whether the sound of the steps is being written down ([`Session::tape_sound`]).
    #[cfg(feature = "protocol")]
    pub(crate) fn sound_taped(&self) -> bool {
        #[cfg(feature = "tape")]
        return self.heard.tape.is_some();
        #[cfg(not(feature = "tape"))]
        false
    }

    /// The game was put back to a step of its recording in place of being loaded: what
    /// was playing stops, and `asked`, what the recording asked for up to there with
    /// the step of each, is asked again in order, as the steps of a load would have.
    #[cfg(feature = "protocol")]
    pub(crate) fn sound_again(&mut self, asked: Vec<(u64, frost_core::SoundRequest)>) {
        self.sound_restarted();
        // Reconstruct output positions at fixed-step boundaries, without playing the
        // intermediate requests into a live device or the tape.
        #[cfg(feature = "audio")]
        let audio = self.heard.audio.take();
        #[cfg(feature = "tape")]
        let tape = self.heard.tape.take();
        let mut asked = asked.into_iter().peekable();
        for step in 0..=self.steps() {
            while asked.peek().is_some_and(|(at, _)| *at <= step) {
                self.game.sounds.asked.push(asked.next().unwrap());
            }
            self.hear();
            if step > 0 {
                self.advance_loops();
            }
        }
        #[cfg(feature = "audio")]
        {
            self.heard.audio = audio;
        }
        #[cfg(feature = "tape")]
        {
            self.heard.tape = tape;
        }
        self.heard_put_back(&self.heard_kept());
    }

    /// Runs `aside` with the tape set aside: the steps it runs and the sounds they ask
    /// for are not on the tape, which goes on afterwards from where it was. For a
    /// stretch of the game that is played a second time, as a test of a restore does.
    pub fn off_the_tape<T>(&mut self, aside: impl FnOnce(&mut Self) -> T) -> T {
        #[cfg(feature = "tape")]
        let tape = self.heard.tape.take();
        let done = aside(self);
        #[cfg(feature = "tape")]
        {
            self.heard.tape = tape;
        }
        done
    }

    /// A step was run: each loop is a sixtieth of a second on, and one that was heard its
    /// last time (`times`) is let go, as the mixer lets its voice go.
    fn advance_loops(&mut self) {
        #[cfg(all(feature = "audio", any(feature = "protocol", feature = "tape")))]
        {
            let sounds = &self.game.sounds;
            self.heard.loops.retain_mut(|(_, name, state)| {
                match sounds.names.iter().position(|n| n == name) {
                    Some(at) => {
                        state.advance(sounds.clips[at].rate(), sounds.clips[at].moments(), 48000, 800)
                    }
                    None => true,
                }
            });
        }
    }

    pub(crate) fn tape_step(&mut self) {
        self.advance_loops();
        #[cfg(feature = "tape")]
        if let Some(tape) = &mut self.heard.tape {
            tape.run(frost_audio::Tape::RATE as usize / 60);
        }
    }

    /// Takes what the game asked for since the last call: writes it down and plays it.
    pub(crate) fn hear(&mut self) {
        let (mut strongest, shown) = (None, self.shown_player());
        for (step, request) in self.game.sounds.asked.drain(..) {
            #[cfg(feature = "protocol")]
            if self.frames.listening {
                self.frames.heard(step, &request);
            }
            self.heard.play(&request, shown);
            let music = &mut self.heard.music;
            match &request {
                SoundRequest::Haptic(kind, _) => {
                    self.heard.haptics[*kind as usize] += 1;
                    if request.heard_by(shown) {
                        strongest = strongest.max(Some(*kind));
                    }
                }
                SoundRequest::Loop { id, name, state } => {
                    self.heard.loops.retain(|(known, _, _)| known != id);
                    if self.heard.loops.len() == 32 {
                        self.heard.loops.remove(0);
                    }
                    self.heard.loops.push((*id, name.clone(), *state));
                }
                SoundRequest::SetLoop { id, volume, pitch, pan, cutoff } => {
                    if let Some((_, _, state)) = self.heard.loops.iter_mut().find(|(known, _, _)| known == id)
                    {
                        if let Some(c) = cutoff {
                            state.cutoff = *c;
                        }
                        if let Some(v) = volume {
                            state.volume = *v;
                        }
                        if let Some(p) = pitch {
                            state.pitch = *p;
                        }
                        if let Some(p) = pan {
                            state.pan = *p;
                        }
                    }
                }
                SoundRequest::StopLoop(id) => self.heard.loops.retain(|(known, _, _)| known != id),
                SoundRequest::StopLoops => self.heard.loops.clear(),
                SoundRequest::Music { .. } | SoundRequest::Crossfade { .. } => {
                    *music = Some((request.clone(), step, false))
                }
                SoundRequest::StopMusic { .. } => *music = None,
                SoundRequest::PauseMusic => music.iter_mut().for_each(|music| music.2 = true),
                SoundRequest::ResumeMusic => music.iter_mut().for_each(|music| music.2 = false),
                _ => {}
            }
            #[cfg(feature = "protocol")]
            match &request {
                SoundRequest::Volume(gain) => self.heard.levels[0] = *gain,
                SoundRequest::EffectsVolume(gain) => self.heard.levels[1] = *gain,
                SoundRequest::MusicVolume { volume, .. } => self.heard.levels[2] = *volume,
                SoundRequest::Mono(on) => self.heard.mono = *on,
                _ => {}
            }
            if self.heard.log.len() == REQUESTS_KEPT {
                self.heard.log.remove(0);
            }
            self.heard.log.push((step, request));
            self.heard.made += 1;
        }
        // One of them all, since Android and a browser drop one buzz for the next; and only
        // in a step of the game's own: on a seek's way a hand would feel all of them at once.
        // The steps a tool holds a player to (`--hold`, a page's `frost.replay`) are its own.
        let felt = self.heard.wanted && self.run == frost_profile::Run::Played;
        if let Some(kind) = strongest.filter(|_| felt) {
            self.heard.felt[kind as usize] += 1;
            frost_platform::haptic(kind);
        }
    }
}

#[cfg(test)]
mod tests;

/// The new requests' shared protocol and recording fields.
#[cfg(feature = "protocol")]
pub(crate) fn loop_json(request: &SoundRequest) -> Option<serde_json::Value> {
    use serde_json::json;
    Some(match request {
        SoundRequest::Loop { id, name, state: s } => {
            let mut said = json!({"how":"loop", "handle":id, "name":name, "volume":s.volume, "pitch":s.pitch, "pan":s.pan, "position":s.position, "gain":s.gain});
            // Said only of a loop that ends by itself, so a loop's line is as it was.
            if s.times > 0 {
                said["times"] = json!(s.times);
            }
            // And of a loop with a cut-off.
            if s.cutoff > 0.0 {
                said["cutoff"] = json!(s.cutoff);
            }
            // And of one that is one player's.
            if let Some(player) = s.player {
                said["player"] = json!(player.0);
            }
            said
        }
        SoundRequest::SetLoop { id, volume, pitch, pan, cutoff } => {
            let mut said = json!({"how":"setloop", "handle":id, "volume":volume, "pitch":pitch, "pan":pan});
            if let Some(cutoff) = cutoff {
                said["cutoff"] = json!(cutoff);
            }
            said
        }
        SoundRequest::StopLoop(id) => json!({"how":"stoploop", "handle":id}),
        SoundRequest::StopLoops => json!({"how":"stoploops"}),
        SoundRequest::Crossfade { name, volume, seconds } => {
            json!({"how":"crossfade", "name":name, "volume":volume, "seconds":seconds})
        }
        _ => return None,
    })
}
