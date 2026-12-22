//! The small mixer that feeds a sound device, a tape, or anything else that asks for
//! samples. It names no device and no library: it is plain arithmetic on floats, so it
//! builds wherever Rust does.
//!
//! The mixer does what the script API offers and nothing else: sounds played once at a
//! gain and a speed, one looping music track, loops with a handle (each through a
//! low-pass when it has a cut-off), a master gain, and a limiter on the sum when the game
//! asks for one. It runs in the device's
//! own thread, which asks for samples a few hundred at a time, and there it takes no
//! lock and asks for no memory: the game's orders cross in a ring of fixed size
//! ([`Orders`]), the sounds are a table made before the device is opened, and the voices
//! are a list whose room is made once.

use std::sync::Arc;

#[cfg(feature = "ogg")]
use crate::ogg::Stream;
use crate::orders::{Order, Orders};

/// A sound's samples as the mixer reads them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Data {
    rate: u32,
    channels: usize,
    samples: Arc<[f32]>,
    /// For a sound that is decoded as it plays: its Ogg Vorbis file, and no samples.
    file: Option<Arc<[u8]>>,
}

impl Data {
    /// A sound whose samples are all here.
    pub(crate) fn whole(rate: u32, channels: u16, samples: &[f32]) -> Self {
        Self { rate, channels: usize::from(channels), samples: samples.into(), file: None }
    }

    /// A sound that is decoded as it plays, from its Ogg Vorbis file.
    #[cfg(feature = "ogg")]
    pub(crate) fn stream(rate: u32, channels: u16, file: Arc<[u8]>) -> Self {
        Self { rate, channels: usize::from(channels), samples: [].into(), file: Some(file) }
    }
}

/// Where a voice's samples come from.
enum Source<'a> {
    /// Samples that are all here, `channels` to a moment.
    Whole(&'a [f32], usize),
    /// A sound decoded as it plays. It goes round by itself, so the voice's place in
    /// it only ever grows.
    #[cfg(feature = "ogg")]
    Stream(&'a mut Stream),
}

/// How many moments of a streamed track are decoded ahead when it is stopped, for it
/// to fade out over: the decoder is then free for the track to start again at once.
#[cfg(feature = "ogg")]
const TAIL: usize = 1024;
/// The place in the table that means the tail.
#[cfg(feature = "ogg")]
const TAIL_CLIP: usize = usize::MAX;

/// The most sounds heard at once, and the most of one sound. One asked for beyond
/// either takes the place of the quietest playing (of that sound, or of them all), the
/// oldest of those as quiet: that one is eased out. Ten of one hit at once are no
/// better heard than four, and are what sums past full scale.
const VOICES: usize = 32;
const ALIKE: usize = 4;
/// Room for the voices: those heard, and those easing out, which take 10 ms to go. It
/// is more than all the orders that can wait at once would fill, so what is asked for
/// in one step never has one cut short: a tape and a page, which has no such room,
/// ease the same voices out. A device that asks for a few moments at a time can still
/// fill it, and then cuts the oldest of those easing out.
const ROOM: usize = VOICES + crate::orders::WAITING + 8;
/// How much of the way to its target a gain moves with each output moment at 48000 a
/// second: a change is as good as done in 5 ms, and makes no click.
const EASE: f32 = 0.02;
/// A gain under this is silence.
const QUIET: f32 = 1e-4;

/// One playing sound.
struct Voice {
    /// Which sound of the table it plays.
    clip: usize,
    /// Where it is, in moments of the sound.
    at: f64,
    /// Moments of the sound for each moment of output: its speed, and the two rates.
    pace: f64,
    gain: f32,
    /// The gain it is moving to: its own, or 0 once it was told to stop.
    target: f32,
    looped: bool,
    /// For a loop that ends by itself: how many more times it is heard through, this one
    /// counted. 0: it goes round until it is stopped.
    times: u32,
    persistent: bool,
    /// It is a sound played once, heard through the sounds' own gain; music is not.
    effect: bool,
    /// How much of its left and of its right is heard: where it is, left to right.
    sides: (f32, f32),
    /// A loop's low-pass, which passes everything while it has no cut-off.
    low: Low,
}

impl Voice {
    fn new(clip: usize, data: &Data, gain: f32, speed: f32, looped: bool, rate: u32) -> Self {
        let pace = f64::from(speed) * f64::from(data.rate) / f64::from(rate);
        Self {
            clip,
            at: 0.0,
            pace,
            gain,
            target: gain,
            looped,
            times: 0,
            persistent: false,
            effect: !looped,
            sides: (1.0, 1.0),
            low: Low::default(),
        }
    }

    /// Its left and right sample now, between the two moments it stands between, and a
    /// step on. `None` when it has played out.
    fn next(&mut self, source: Source, ease: f32) -> Option<(f32, f32)> {
        match &source {
            Source::Whole(samples, channels) => {
                let moments = samples.len() / channels;
                if self.at >= moments as f64 {
                    // A loop on its last time through has played out, as a sound played once.
                    if !self.looped || moments == 0 || self.times == 1 {
                        return None;
                    }
                    self.times = self.times.saturating_sub(1);
                    self.at %= moments as f64;
                }
            }
            #[cfg(feature = "ogg")]
            Source::Stream(_) => {}
        }
        self.gain += (self.target - self.gain) * ease;
        if !self.persistent && self.target == 0.0 && self.gain < QUIET {
            return None;
        }
        let first = self.at as usize;
        let (a, b) = match source {
            Source::Whole(samples, channels) => {
                let moments = samples.len() / channels;
                let at = |moment: usize| [samples[moment * channels], samples[(moment + 1) * channels - 1]];
                // Past the last moment a loop meets its start and a single sound meets silence.
                let second = match (first + 1 < moments, self.looped && self.times != 1) {
                    (true, _) => at(first + 1),
                    (false, true) => at(0),
                    (false, false) => [0.0; 2],
                };
                (at(first), second)
            }
            #[cfg(feature = "ogg")]
            Source::Stream(stream) => stream.pair(first),
        };
        let part = (self.at - first as f64) as f32;
        let (left, right) = (self.gain * self.sides.0, self.gain * self.sides.1);
        let out = ((a[0] + (b[0] - a[0]) * part) * left, (a[1] + (b[1] - a[1]) * part) * right);
        self.at += self.pace;
        Some(self.low.pass(out, ease))
    }
}

/// The quieter of two voices by the gain each was asked for, and the first when they
/// are as quiet, which is the older.
fn quieter<'a>(first: &'a mut Voice, second: &'a mut Voice) -> &'a mut Voice {
    if second.target < first.target {
        second
    } else {
        first
    }
}

/// Everything that sounds, summed into the device's samples.
pub(crate) struct Mixer {
    orders: Arc<Orders>,
    /// The sounds an order can name, by their place here.
    table: Arc<[Data]>,
    /// Sounds playing once, and music that was told to stop and is fading. Its room
    /// is made once, for [`ROOM`].
    voices: Vec<Voice>,
    music: Option<Voice>,
    loops: Vec<(u64, Voice)>,
    cross: Option<(Voice, u32, u32)>,
    incoming: Option<(u32, u32)>,
    #[cfg(feature = "ogg")]
    cross_streams: Vec<Option<Stream>>,
    /// A decoder for each sound of the table that is decoded as it plays, opened
    /// before the device asks for anything.
    #[cfg(feature = "ogg")]
    streams: Vec<Option<Stream>>,
    /// The last moments of a streamed track that was stopped, left and right, and how
    /// many of them there are.
    #[cfg(feature = "ogg")]
    tail: Vec<f32>,
    /// The music's own gain, the level it is moving to, and how far it moves with each
    /// moment of output: evenly, so a fade takes the time it was given.
    bus: f32,
    bus_target: f32,
    bus_step: f32,
    /// The music is held where it is. `held` is how much of it is still heard: it eases
    /// to nothing and back, so holding and letting go make no click.
    paused: bool,
    held: f32,
    /// For music that is fading out to a stop: how many moments of output it has
    /// left, and of how many. That part of it is heard.
    leaving: Option<(u32, u32)>,
    master: f32,
    master_target: f32,
    /// The gain of the sounds played once, and the level it is moving to.
    effects: f32,
    effects_target: f32,
    /// How much of the way left and right are to their mean, 0 as mixed and 1 one
    /// channel, and where it is moving to: it eases as a gain does, so the switch makes
    /// no click.
    mono: f32,
    mono_target: f32,
    /// The device's moments a second, and samples a moment.
    rate: u32,
    pub(crate) channels: usize,
    /// What holds the sum under the game's limit, for a game that has one, and that limit.
    limiter: Option<Limiter>,
    limit: f32,
    /// Where a playing device's mixer is handed new sounds, and the number of the last
    /// it took.
    handoff: Option<Arc<handoff::Handoff>>,
    taken: u64,
    /// How loud the sum has been: as it was heard, so under a limit, after it.
    pub(crate) loud: Loud,
}

/// How loud what a mixer made has been, before it was held to full scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Loud {
    /// The largest sample, as it was summed: over 1 it was cut off at 1.
    pub(crate) peak: f32,
    /// How many moments were made, how many of them were over full scale on a side,
    /// and which was the first of those.
    pub(crate) moments: u64,
    pub(crate) over: u64,
    pub(crate) first: u64,
}

impl Mixer {
    pub(crate) fn new(orders: Arc<Orders>, table: Arc<[Data]>, rate: u32, channels: usize) -> Self {
        let fresh = Fresh::new(table, 0.0, rate);
        Self {
            orders,
            #[cfg(feature = "ogg")]
            streams: fresh.streams,
            #[cfg(feature = "ogg")]
            tail: vec![0.0; TAIL * 2],
            #[cfg(feature = "ogg")]
            cross_streams: fresh.cross_streams,
            table: fresh.table,
            voices: Vec::with_capacity(ROOM),
            loops: Vec::with_capacity(32),
            cross: None,
            incoming: None,
            music: None,
            bus: 1.0,
            bus_target: 1.0,
            bus_step: 0.0,
            paused: false,
            held: 1.0,
            leaving: None,
            master: 1.0,
            master_target: 1.0,
            effects: 1.0,
            effects_target: 1.0,
            mono: 0.0,
            mono_target: 0.0,
            rate,
            channels,
            limiter: None,
            limit: 0.0,
            handoff: None,
            taken: 0,
            loud: Loud::default(),
        }
    }

    /// The same mixer with its sum held under `limit` of full scale (`[sound] limit`), or
    /// as it is for 0. Its room is made here, before the device asks for anything.
    pub(crate) fn limited(mut self, limit: f32) -> Self {
        self.limiter = (limit > 0.0).then(|| Limiter::new(limit, self.rate));
        self.limit = limit;
        self
    }

    /// Adds a voice, a sound played once or music on its way out. A sound makes room
    /// for itself among the sounds: see [`VOICES`].
    fn add(&mut self, voice: Voice) {
        if voice.effect {
            // One of no gain is not heard and takes no one's place.
            if voice.target <= 0.0 {
                return;
            }
            let heard = |other: &&mut Voice| other.effect && other.target > 0.0;
            let alike = |other: &&mut Voice| heard(other) && other.clip == voice.clip;
            let among = match self.voices.iter_mut().filter(alike).count() >= ALIKE {
                true => Some(self.voices.iter_mut().filter(alike).reduce(quieter)),
                false if self.voices.iter_mut().filter(heard).count() >= VOICES => {
                    Some(self.voices.iter_mut().filter(heard).reduce(quieter))
                }
                false => None,
            };
            if let Some(Some(out)) = among {
                out.target = 0.0;
            }
        }
        // Never more than there is room for, which was made before the device asked for
        // anything: one that is easing out is cut short.
        if self.voices.len() == ROOM {
            match self.voices.iter().position(|voice| voice.target == 0.0) {
                Some(gone) => drop(self.voices.remove(gone)),
                None => return,
            }
        }
        self.voices.push(voice);
    }

    fn stop_music(&mut self) {
        self.cross = None;
        let incoming = self.incoming.take().map_or(1.0, |(left, total)| 1.0 - left as f32 / total as f32);
        if let Some(mut music) = self.music.take() {
            // It fades out among the sounds, from as loud as it was heard: what the
            // music's own gain, a hold and a stop that was fading had made of it.
            music.gain *= incoming
                * self.bus
                * self.held
                * self.leaving.map_or(1.0, |(left, of)| left as f32 / of as f32);
            music.target = 0.0;
            #[cfg(feature = "ogg")]
            if let Some(stream) = self.streams.get_mut(music.clip).and_then(Option::as_mut) {
                // Its next moments are decoded now and it fades out over them, one voice
                // among the sounds. A tail still fading from the stop before is cut.
                let first = music.at as usize;
                for (moment, tail) in self.tail.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    *tail = stream.pair(first + moment).0;
                }
                (music.clip, music.at, music.looped) = (TAIL_CLIP, music.at - first as f64, false);
                self.voices.retain(|voice| voice.clip != TAIL_CLIP);
            }
            self.add(music);
        }
        self.leaving = None;
    }

    /// Whether a moment now would be silence and change nothing: no voice, no music,
    /// and each gain where one more step of its easing leaves it.
    fn still(&self, ease: f32) -> bool {
        let rests = |gain: f32, target: f32| gain + (target - gain) * ease == gain;
        self.voices.is_empty()
            && self.loops.is_empty()
            && self.cross.is_none()
            && self.music.is_none()
            && self.bus == self.bus_target
            && rests(self.held, if self.paused { 0.0 } else { 1.0 })
            && rests(self.effects, self.effects_target)
            && rests(self.master, self.master_target)
            && rests(self.mono, self.mono_target)
            && self.limiter.as_ref().is_none_or(Limiter::still)
    }

    /// A voice for a sound of the table. `None` for a place the table does not have,
    /// and for a sound that is decoded as it plays unless it is to be the music: there
    /// is one decoder for it.
    fn voice(&self, clip: usize, gain: f32, speed: f32, looped: bool) -> Option<Voice> {
        let data = self.table.get(clip).filter(|data| looped || data.file.is_none())?;
        Some(Voice::new(clip, data, gain, speed, looped, self.rate))
    }

    /// Fills `out` with the next samples, each from -1 to 1: the channels of each moment
    /// side by side. Whatever sums to more than the range is held at its edge.
    pub(crate) fn fill(&mut self, out: &mut [f32]) {
        // New sounds come before the orders given after them, which wait while they cannot:
        // a table is looked for after an order is seen, so one given before it is taken first.
        self.take_fresh();
        while self.orders.waiting() && self.take_fresh() {
            let Some(order) = self.orders.take() else { break };
            match order {
                Order::Loop(id, clip, state) => self.start_loop(id, clip, state),
                Order::SetLoop(id, set) => self.set_loop(id, set),
                Order::StopLoop(id) => self.loops.retain(|(known, _)| *known != id),
                Order::StopLoops => self.loops.clear(),
                Order::Crossfade(clip, gain, seconds) => self.crossfade(clip, gain, seconds),
                Order::Play(clip, gain, speed, pan) => {
                    if let Some(mut voice) = self.voice(clip, gain, speed, false) {
                        // A side is whole until the sound is past the middle, so one
                        // in the middle is as it was recorded and none is louder.
                        voice.sides = ((1.0 - pan).clamp(0.0, 1.0), (1.0 + pan).clamp(0.0, 1.0));
                        self.add(voice);
                    }
                }
                Order::Music(clip, gain) => {
                    self.stop_music();
                    self.music = self.voice(clip, gain, 1.0, true);
                    #[cfg(feature = "ogg")]
                    if let Some(stream) = self.streams.get_mut(clip).and_then(Option::as_mut) {
                        stream.restart();
                    }
                    // Starting a track lets go of a hold: it is asked for to be heard.
                    (self.paused, self.held) = (false, 1.0);
                }
                // Over a time, the music fades evenly and is stopped at the end of it;
                // music that is fading so already goes on as it was. Held music, which
                // is not heard, stops at once.
                Order::StopMusic(seconds) if seconds > 0.0 && self.music.is_some() && !self.paused => {
                    let moments = ((seconds * self.rate as f32) as u32).max(1);
                    self.leaving.get_or_insert((moments, moments));
                }
                Order::StopMusic(_) => self.stop_music(),
                Order::Volume(gain) => self.master_target = gain,
                Order::EffectsVolume(gain) => self.effects_target = gain,
                Order::Mono(on) => self.mono_target = f32::from(u8::from(on)),
                Order::PauseMusic => {
                    self.cross = None;
                    self.incoming = None;
                    // A track on its way out is not kept for later.
                    if self.leaving.is_some() {
                        self.stop_music();
                    }
                    self.paused = true;
                }
                Order::ResumeMusic => self.paused = false,
                Order::MusicVolume(gain, seconds) => {
                    self.bus_target = gain;
                    // At once is still eased over the few milliseconds that hide a click.
                    let moments = (seconds * self.rate as f32).max(0.005 * self.rate as f32);
                    self.bus_step = (gain - self.bus).abs() / moments;
                }
            }
        }
        let ease = (EASE * 48000.0 / self.rate as f32).min(1.0);
        let table = &self.table;
        #[cfg(feature = "ogg")]
        let tail = &self.tail;
        let whole = |clip: usize| match clip {
            #[cfg(feature = "ogg")]
            TAIL_CLIP => Source::Whole(tail, 2),
            clip => Source::Whole(&table[clip].samples, table[clip].channels),
        };
        let mut rest = out.chunks_exact_mut(self.channels);
        while let Some(moment) = rest.next() {
            // Nothing sounds and no gain is still moving: every moment from here is
            // silence and leaves the mixer as it is, so the rest is not worked out.
            if self.still(ease) {
                moment.fill(0.0);
                self.loud.moments += 1 + rest.map(|moment| moment.fill(0.0)).count() as u64;
                break;
            }
            let (mut left, mut right) = (0.0, 0.0);
            self.effects += (self.effects_target - self.effects) * ease;
            let effects = self.effects;
            let mut hear = |voice: &mut Voice| match voice.next(whole(voice.clip), ease) {
                Some((l, r)) => {
                    // Music that was stopped fades among the sounds and is not one.
                    let through = if voice.effect { effects } else { 1.0 };
                    left += l * through;
                    right += r * through;
                    true
                }
                None => false,
            };
            self.voices.retain_mut(&mut hear);
            self.loops.retain_mut(|(_, voice)| hear(voice));
            if let Some((voice, left_in, total)) = &mut self.cross {
                #[cfg(feature = "ogg")]
                let source = match self.cross_streams[voice.clip].as_mut() {
                    Some(stream) => Source::Stream(stream),
                    None => whole(voice.clip),
                };
                #[cfg(not(feature = "ogg"))]
                let source = whole(voice.clip);
                if let Some((l, r)) = voice.next(source, ease) {
                    let gain = *left_in as f32 / *total as f32 * self.bus;
                    left += l * gain;
                    right += r * gain;
                }
                *left_in -= 1;
                if *left_in == 0 {
                    self.cross = None;
                }
            }
            // The music through its own gain. Held, it fades in a few milliseconds and
            // then stands still: it is not asked for its next moment.
            self.held += (if self.paused { 0.0 } else { 1.0 } - self.held) * ease;
            self.bus += (self.bus_target - self.bus).clamp(-self.bus_step, self.bus_step);
            if let Some(music) = self.music.as_mut().filter(|_| !self.paused || self.held >= QUIET) {
                #[cfg(feature = "ogg")]
                let source = match self.streams[music.clip].as_mut() {
                    Some(stream) => Source::Stream(stream),
                    None => whole(music.clip),
                };
                #[cfg(not(feature = "ogg"))]
                let source = whole(music.clip);
                let heard =
                    self.bus * self.held * self.leaving.map_or(1.0, |(left, of)| left as f32 / of as f32);
                if let Some((l, r)) = music.next(source, ease) {
                    let fade = self.incoming.map_or(1.0, |(left, total)| 1.0 - left as f32 / total as f32);
                    left += l * heard * fade;
                    right += r * heard * fade;
                    if let Some((left, _)) = &mut self.incoming {
                        *left -= 1;
                        if *left == 0 {
                            self.incoming = None;
                        }
                    }
                }
                if let Some((left, _)) = &mut self.leaving {
                    *left -= 1;
                }
            }
            if matches!(self.leaving, Some((0, _))) {
                // Faded out: nothing of it is left to hear, so it is let go as it is.
                (self.music, self.leaving) = (None, None);
            }
            self.master += (self.master_target - self.master) * ease;
            let (mut left, mut right) = (left * self.master, right * self.master);
            // One channel: each side moves to the mean of the two. All but there, it is
            // there, so both sides are then the same sample and, switched off, the mix
            // is as it was to the bit. A game that never asked is at 0, and its samples
            // are not touched.
            self.mono += (self.mono_target - self.mono) * ease;
            if (self.mono_target - self.mono).abs() < QUIET {
                self.mono = self.mono_target;
            }
            if self.mono != 0.0 {
                let mean = (left + right) / 2.0;
                let apart = 1.0 - self.mono;
                (left, right) = (mean + (left - mean) * apart, mean + (right - mean) * apart);
            }
            if let Some(limiter) = &mut self.limiter {
                (left, right) = limiter.pass(left, right);
            }
            let most = left.abs().max(right.abs());
            self.loud.peak = self.loud.peak.max(most);
            if most > 1.0 {
                if self.loud.over == 0 {
                    self.loud.first = self.loud.moments;
                }
                self.loud.over += 1;
            }
            self.loud.moments += 1;
            let (left, right) = (left.clamp(-1.0, 1.0), right.clamp(-1.0, 1.0));
            match moment {
                [only] => *only = (left + right) / 2.0,
                [first, second, rest @ ..] => {
                    (*first, *second) = (left, right);
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
    }
}

mod handoff;
mod limit;
mod loops;

pub(crate) use handoff::Fresh;
#[cfg(feature = "device")]
pub(crate) use handoff::Handoff;
use limit::Limiter;
use loops::Low;

#[cfg(test)]
mod tests;
