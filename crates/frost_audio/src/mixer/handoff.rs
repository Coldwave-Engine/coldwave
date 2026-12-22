//! New sounds for a mixer that is playing. The device is opened once: when the game's
//! sounds or its limit change (a sound saved again in `frost dev`, a project reloaded),
//! what the mixer plays from is made again on the game's thread and handed over whole,
//! and what plays on goes on: the music, the loops and the sounds of every clip that did
//! not change. Dropping the stream and opening another cut all of it off at once, a click
//! on the speakers and music that never came back.
//!
//! The device's thread takes the new table at the start of a fill with `try_lock`, which
//! never waits, and hands the old one back the same way, so it frees nothing: the game's
//! thread drops it at the next change. Until it is taken the orders wait in their ring,
//! so an order given after a change always meets the table it was given for.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::*;

/// What a mixer plays from: its sounds, a decoder for each one that is decoded as it
/// plays (and one for a crossfade), and its limiter. Made where memory may be asked for.
pub(crate) struct Fresh {
    pub(super) table: Arc<[Data]>,
    #[cfg(feature = "ogg")]
    pub(super) streams: Vec<Option<Stream>>,
    #[cfg(feature = "ogg")]
    pub(super) cross_streams: Vec<Option<Stream>>,
    limit: f32,
    limiter: Option<Limiter>,
}

impl Fresh {
    pub(crate) fn new(table: Arc<[Data]>, limit: f32, rate: u32) -> Self {
        #[cfg(feature = "ogg")]
        let decoders = || table.iter().map(|data| data.file.clone().and_then(Stream::open)).collect();
        Self {
            #[cfg(feature = "ogg")]
            streams: decoders(),
            #[cfg(feature = "ogg")]
            cross_streams: decoders(),
            limiter: (limit > 0.0).then(|| Limiter::new(limit, rate)),
            limit,
            table,
        }
    }
}

/// Where the game's thread leaves a new [`Fresh`] for a playing mixer and finds the one
/// it replaced.
#[derive(Default)]
pub(crate) struct Handoff {
    slot: Mutex<Slot>,
    /// The number of the newest one given, written once it is in the slot.
    given: AtomicU64,
}

#[derive(Default)]
struct Slot {
    /// The newest one given and not yet taken, with its number.
    given: Option<(u64, Fresh)>,
    /// The one the mixer replaced, for the game's thread to drop.
    spent: Option<Fresh>,
}

#[cfg(any(feature = "device", test))]
impl Handoff {
    /// Gives the mixer `fresh`, from the game's thread. One given before and not yet
    /// taken, and the one the mixer gave back, are dropped here.
    pub(crate) fn give(&self, fresh: Fresh) {
        let number = self.given.load(Ordering::Relaxed) + 1;
        let dropped = {
            let mut slot = self.slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (slot.given.replace((number, fresh)), slot.spent.take())
        };
        self.given.store(number, Ordering::Release);
        drop(dropped);
    }
}

impl Data {
    /// The same samples and file, not a copy of them: a clip the device did not replace.
    fn same(&self, other: &Self) -> bool {
        let file = match (&self.file, &other.file) {
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            (one, other) => one.is_none() && other.is_none(),
        };
        Arc::ptr_eq(&self.samples, &other.samples) && file
    }
}

impl Mixer {
    /// A mixer that takes new sounds from `handoff` as it plays.
    #[cfg(any(feature = "device", test))]
    pub(crate) fn handed(mut self, handoff: Arc<Handoff>) -> Self {
        self.handoff = Some(handoff);
        self
    }

    /// Takes the newest table given, if there is one. False when one was given and could
    /// not be taken now: the orders then wait for the next fill.
    pub(super) fn take_fresh(&mut self) -> bool {
        if self.handoff.as_ref().is_none_or(|handoff| handoff.given.load(Ordering::Acquire) == self.taken) {
            return true;
        }
        let Some(handoff) = self.handoff.clone() else { return true };
        let Ok(mut slot) = handoff.slot.try_lock() else { return false };
        let Some((number, mut fresh)) = slot.given.take() else { return true };
        let (old, new) = (self.table.clone(), fresh.table.clone());
        // A clip of the place a voice plays is the same clip in the new table: the stopped
        // music's tail is the mixer's own.
        let kept = |clip: usize| {
            #[cfg(feature = "ogg")]
            if clip == TAIL_CLIP {
                return true;
            }
            matches!((old.get(clip), new.get(clip)), (Some(old), Some(new)) if old.same(new))
        };
        // What plays a clip that changed stops; the rest goes on where it is, with the
        // decoders of the clips that did not change.
        self.voices.retain(|voice| kept(voice.clip));
        self.loops.retain(|(_, voice)| kept(voice.clip));
        if self.music.as_ref().is_some_and(|music| !kept(music.clip)) {
            (self.music, self.leaving, self.incoming) = (None, None, None);
        }
        if self.cross.as_ref().is_some_and(|(voice, ..)| !kept(voice.clip)) {
            self.cross = None;
        }
        #[cfg(feature = "ogg")]
        for (clip, (new, old)) in fresh.streams.iter_mut().zip(&mut self.streams).enumerate() {
            if kept(clip) {
                std::mem::swap(new, old);
            }
        }
        #[cfg(feature = "ogg")]
        for (clip, (new, old)) in fresh.cross_streams.iter_mut().zip(&mut self.cross_streams).enumerate() {
            if kept(clip) {
                std::mem::swap(new, old);
            }
        }
        #[cfg(feature = "ogg")]
        {
            std::mem::swap(&mut self.streams, &mut fresh.streams);
            std::mem::swap(&mut self.cross_streams, &mut fresh.cross_streams);
        }
        std::mem::swap(&mut self.table, &mut fresh.table);
        // The same limit keeps its limiter, and what is on its way through it.
        if fresh.limit != self.limit {
            std::mem::swap(&mut self.limiter, &mut fresh.limiter);
            self.limit = fresh.limit;
        }
        slot.spent = Some(fresh);
        self.taken = number;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(samples: &[f32]) -> Data {
        Data::whole(48000, 1, samples)
    }

    fn left(mixer: &mut Mixer, moments: usize) -> Vec<f32> {
        let mut out = vec![9.0; moments * 2];
        mixer.fill(&mut out);
        out.iter().step_by(2).copied().collect()
    }

    #[test]
    fn new_sounds_reach_a_playing_mixer_and_what_plays_on_is_not_cut() {
        // Music going round, a long sound that will be replaced, and one that will not.
        let music: Vec<f32> = (0..480).map(|n| (n as f32 * 0.05).sin() * 0.5).collect();
        let table = [data(&music), data(&[0.25; 48000]), data(&[0.125; 48000])];
        let orders = Arc::new(Orders::new());
        let handoff = Arc::new(Handoff::default());
        let mut mixer = Mixer::new(orders.clone(), table.as_slice().into(), 48000, 2).handed(handoff.clone());
        // The music and the third sound alone, with no change of sounds, beside it.
        let beside = Arc::new(Orders::new());
        let mut plain = Mixer::new(beside.clone(), table.as_slice().into(), 48000, 2);
        for orders in [&orders, &beside] {
            orders.give(Order::Music(0, 1.0));
            orders.give(Order::Play(2, 1.0, 1.0, 0.0));
        }
        orders.give(Order::Play(1, 1.0, 1.0, 0.0));
        left(&mut mixer, 100);
        left(&mut plain, 100);

        // Sound 1 saved again, a fourth given; the first and third are the same clips.
        let new = [table[0].clone(), data(&[-0.5; 4]), table[2].clone(), data(&[0.0625; 48000])];
        handoff.give(Fresh::new(new.as_slice().into(), 0.0, 48000));
        orders.give(Order::Play(3, 1.0, 1.0, 0.0));
        let heard = left(&mut mixer, 200);
        let was = left(&mut plain, 200);
        // The music and the third go on to the sample; the replaced sound stopped, and
        // the new one, ordered after the handoff, plays from its table.
        for (at, (heard, was)) in heard.iter().zip(&was).enumerate() {
            assert!((heard - (was + 0.0625)).abs() < 1e-6, "{at}: {heard} {was}");
        }
        assert_eq!((mixer.table.len(), mixer.taken), (4, 1));
        assert_eq!(
            handoff.slot.lock().unwrap().spent.as_ref().map(|old| old.table.len()),
            Some(3),
            "the old table is handed back"
        );
        handoff.give(Fresh::new(new.as_slice().into(), 0.0, 48000));
        assert!(handoff.slot.lock().unwrap().spent.is_none(), "and dropped on the game's side");
    }

    #[test]
    fn orders_wait_for_a_table_that_cannot_be_taken_yet() {
        let orders = Arc::new(Orders::new());
        let handoff = Arc::new(Handoff::default());
        let mut mixer =
            Mixer::new(orders.clone(), [data(&[0.5; 8])].as_slice().into(), 48000, 2).handed(handoff.clone());
        handoff.give(Fresh::new([data(&[0.5; 8]), data(&[0.25; 8])].as_slice().into(), 0.0, 48000));
        orders.give(Order::Play(1, 1.0, 1.0, 0.0));
        {
            let _game = handoff.slot.lock().unwrap();
            assert_eq!(left(&mut mixer, 2), [0.0, 0.0], "the order waits: its sound is not here yet");
        }
        assert_eq!(left(&mut mixer, 2), [0.25, 0.25], "then meets the table it was given for");
    }

    /// The game's thread gives a table and then an order while a fill is reading orders
    /// (as the device's thread is between two): that order plays from the table given
    /// before it, never from the one the fill began with.
    #[test]
    fn an_order_given_while_a_fill_reads_orders_meets_the_table_given_before_it() {
        let orders = Arc::new(Orders::new());
        let handoff = Arc::new(Handoff::default());
        let first = data(&[0.5; 8]);
        let mut mixer =
            Mixer::new(orders.clone(), [first.clone()].as_slice().into(), 48000, 2).handed(handoff.clone());
        orders.give(Order::Play(0, 1.0, 1.0, 0.0));
        let (game, given) = (handoff.clone(), orders.clone());
        *orders.meanwhile.lock().unwrap() = Some(Box::new(move || {
            game.give(Fresh::new([first, data(&[0.25; 8])].as_slice().into(), 0.0, 48000));
            given.give(Order::Play(1, 1.0, 1.0, 0.0));
        }));
        assert_eq!(left(&mut mixer, 2), [0.75, 0.75], "the second sound, of the table given before it");
    }

    #[test]
    fn a_new_limit_is_a_new_limiter_and_the_same_limit_keeps_its_own() {
        let orders = Arc::new(Orders::new());
        let handoff = Arc::new(Handoff::default());
        let table: Arc<[Data]> = [data(&[0.75; 4800])].as_slice().into();
        let mut mixer = Mixer::new(orders.clone(), table.clone(), 48000, 2).handed(handoff.clone());
        orders.give(Order::Play(0, 1.0, 1.0, 0.0));
        orders.give(Order::Play(0, 1.0, 1.0, 0.0));
        assert_eq!(left(&mut mixer, 1), [1.0], "1.5 with no limit is cut at full scale");
        handoff.give(Fresh::new(table.clone(), 0.5, 48000));
        let held = left(&mut mixer, 1000);
        assert!(held.iter().all(|moment| *moment <= 0.5), "held under the new limit");
        assert!(held[999] > 0.49);
        handoff.give(Fresh::new(table, 0.5, 48000));
        assert_eq!(left(&mut mixer, 1), [0.5], "the same limit's limiter goes on as it was");
    }
}
