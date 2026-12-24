//! The orders on their way from the game to the mixer: what a request becomes, and the
//! ring it crosses to the sound device's thread in.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use frost_core::SoundRequest;

/// What the game tells the mixer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    /// A sound of the table once, at a gain and a speed, from a place left to right.
    Play(usize, f32, f32, f32),
    /// A sound of the table over and over, at a gain, in place of the music that plays.
    Music(usize, f32),
    Loop(u64, usize, frost_core::LoopState),
    /// A loop's new gain, speed, pan and cut-off, each when it is given.
    SetLoop(u64, [Option<f32>; 4]),
    StopLoop(u64),
    StopLoops,
    Crossfade(usize, f32, f32),
    /// Stop the music, after fading it out evenly over a number of seconds.
    StopMusic(f32),
    Volume(f32),
    PauseMusic,
    ResumeMusic,
    /// The music's own gain, to a level over a number of seconds.
    MusicVolume(f32, f32),
    /// The gain of the sounds played once.
    EffectsVolume(f32),
    /// Left and right summed to one channel, or as they are mixed.
    Mono(bool),
}

/// The most orders that can wait for the mixer. One given beyond that is dropped.
pub(crate) const WAITING: usize = 512;

/// The orders on their way from the game to the mixer: a ring of fixed size with one
/// writer and one reader, made of atomic numbers only. Neither side ever waits for the
/// other, and nothing is allocated after it is made.
pub(crate) struct Orders {
    /// Each order in six words, including a loop identity and fractional source position.
    slots: [[AtomicU64; 6]; WAITING],
    /// How many orders were ever written, and how many were ever read.
    written: AtomicUsize,
    read: AtomicUsize,
    /// What the game's thread does as the mixer next takes an order, in a test.
    #[cfg(test)]
    pub(crate) meanwhile: std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Orders {
    pub(crate) fn new() -> Self {
        let slots = std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0)));
        Self {
            slots,
            written: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            #[cfg(test)]
            meanwhile: Default::default(),
        }
    }

    /// Adds an order, from the game's thread. Returns whether there was room.
    pub(crate) fn give(&self, order: Order) -> bool {
        let written = self.written.load(Ordering::Relaxed);
        if written.wrapping_sub(self.read.load(Ordering::Acquire)) >= WAITING {
            return false;
        }
        let bits = |n: f32| u64::from(n.to_bits());
        let opt = |n: Option<f32>| bits(n.unwrap_or(f32::NAN));
        let packed = match order {
            Order::Play(c, v, p, pan) => [0, c as u64, bits(v), bits(p), bits(pan), 0],
            Order::Music(c, v) => [1, c as u64, bits(v), 0, 0, 0],
            Order::StopMusic(s) => [2, 0, bits(s), 0, 0, 0],
            Order::Volume(v) => [3, 0, bits(v), 0, 0, 0],
            Order::PauseMusic => [4, 0, 0, 0, 0, 0],
            Order::ResumeMusic => [5, 0, 0, 0, 0, 0],
            Order::MusicVolume(v, s) => [6, 0, bits(v), bits(s), 0, 0],
            Order::EffectsVolume(v) => [7, 0, bits(v), 0, 0, 0],
            Order::Loop(id, c, s) => [
                8 | (c as u64) << 8,
                id,
                bits(s.volume) | bits(s.gain) << 32,
                bits(s.pitch) | u64::from(s.times) << 32,
                bits(s.pan) | bits(s.cutoff) << 32,
                s.position.to_bits(),
            ],
            Order::SetLoop(id, [v, p, pan, cutoff]) => [9, id, opt(v), opt(p), opt(pan), opt(cutoff)],
            Order::StopLoop(id) => [10, id, 0, 0, 0, 0],
            Order::StopLoops => [11, 0, 0, 0, 0, 0],
            Order::Crossfade(c, v, s) => [12, c as u64, bits(v), bits(s), 0, 0],
            Order::Mono(on) => [13, u64::from(on), 0, 0, 0, 0],
        };
        for (slot, value) in self.slots[written % WAITING].iter().zip(packed) {
            slot.store(value, Ordering::Relaxed);
        }
        // The order is whole before the reader can see that it is there.
        self.written.store(written.wrapping_add(1), Ordering::Release);
        true
    }

    /// Whether an order waits, from the mixer's thread. One seen here was given after
    /// everything the game's thread did before it, as a new table given (`mixer/handoff.rs`).
    pub(crate) fn waiting(&self) -> bool {
        self.read.load(Ordering::Relaxed) != self.written.load(Ordering::Acquire)
    }

    /// Takes the oldest order, from the mixer's thread.
    pub(crate) fn take(&self) -> Option<Order> {
        #[cfg(test)]
        if let Some(meanwhile) = self.meanwhile.lock().unwrap().take() {
            meanwhile();
        }
        let read = self.read.load(Ordering::Relaxed);
        if read == self.written.load(Ordering::Acquire) {
            return None;
        }
        let [kind, id, v, p, pan, position] =
            self.slots[read % WAITING].each_ref().map(|n| n.load(Ordering::Relaxed));
        self.read.store(read.wrapping_add(1), Ordering::Release);
        let f = |n: u64| f32::from_bits(n as u32);
        let opt = |n| if f(n).is_nan() { None } else { Some(f(n)) };
        Some(match kind & 255 {
            0 => Order::Play(id as usize, f(v), f(p), f(pan)),
            1 => Order::Music(id as usize, f(v)),
            2 => Order::StopMusic(f(v)),
            3 => Order::Volume(f(v)),
            4 => Order::PauseMusic,
            5 => Order::ResumeMusic,
            6 => Order::MusicVolume(f(v), f(p)),
            7 => Order::EffectsVolume(f(v)),
            8 => Order::Loop(
                id,
                (kind >> 8) as usize,
                frost_core::LoopState {
                    volume: f(v),
                    gain: f(v >> 32),
                    pitch: f(p),
                    pan: f(pan),
                    position: f64::from_bits(position),
                    times: (p >> 32) as u32,
                    cutoff: f(pan >> 32),
                    // What another player hears is not given to a mixer.
                    player: None,
                },
            ),
            9 => Order::SetLoop(id, [opt(v), opt(p), opt(pan), opt(position)]),
            10 => Order::StopLoop(id),
            11 => Order::StopLoops,
            12 => Order::Crossfade(id as usize, f(v), f(p)),
            _ => Order::Mono(id != 0),
        })
    }
}

impl Order {
    /// A request as an order, its sound by its place in `names`, which is the mixer's
    /// table. `None` for a sound that is not there, and for what is felt and not heard.
    pub(crate) fn of(request: &SoundRequest, names: &[String]) -> Option<Self> {
        let place = |name: &String| names.iter().position(|known| known == name);
        match request {
            SoundRequest::Loop { id, name, state } => place(name).map(|c| Order::Loop(*id, c, *state)),
            SoundRequest::SetLoop { id, volume, pitch, pan, cutoff } => {
                Some(Order::SetLoop(*id, [*volume, *pitch, *pan, *cutoff]))
            }
            SoundRequest::StopLoop(id) => Some(Order::StopLoop(*id)),
            SoundRequest::StopLoops => Some(Order::StopLoops),
            SoundRequest::Crossfade { name, volume, seconds } => {
                place(name).map(|c| Order::Crossfade(c, *volume, *seconds))
            }
            SoundRequest::Play { name, volume, pitch, pan, .. } => {
                place(name).map(|at| Order::Play(at, *volume, *pitch, *pan))
            }
            SoundRequest::Music { name, volume } => place(name).map(|at| Order::Music(at, *volume)),
            SoundRequest::StopMusic { seconds } => Some(Order::StopMusic(*seconds)),
            SoundRequest::Volume(volume) => Some(Order::Volume(*volume)),
            SoundRequest::PauseMusic => Some(Order::PauseMusic),
            SoundRequest::ResumeMusic => Some(Order::ResumeMusic),
            SoundRequest::MusicVolume { volume, seconds } => Some(Order::MusicVolume(*volume, *seconds)),
            SoundRequest::EffectsVolume(volume) => Some(Order::EffectsVolume(*volume)),
            SoundRequest::Mono(on) => Some(Order::Mono(*on)),
            SoundRequest::Haptic(..) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn orders_cross_in_the_order_given_and_the_ring_drops_what_it_has_no_room_for() {
        let orders = Orders::new();
        assert_eq!(orders.take(), None);
        let given = [
            Order::Play(7, 0.25, 1.5, -0.5),
            Order::Music(300, 0.5),
            Order::StopMusic(2.5),
            Order::Volume(0.75),
            Order::EffectsVolume(0.5),
            Order::Mono(true),
            Order::Mono(false),
            Order::Loop(
                1 << 40,
                300,
                frost_core::LoopState {
                    volume: 0.3,
                    gain: 0.2,
                    pitch: 1.25,
                    pan: -0.5,
                    position: 12345.75,
                    times: 3,
                    cutoff: 380.0,
                    player: None,
                },
            ),
            Order::SetLoop(1 << 40, [None, Some(2.0), Some(0.0), Some(6000.0)]),
            Order::StopLoop(1 << 40),
            Order::StopLoops,
            Order::Crossfade(300, 0.4, 2.0),
        ];
        for order in given {
            assert!(orders.give(order));
        }
        assert_eq!(std::array::from_fn(|_| orders.take()), given.map(Some));
        assert_eq!(orders.take(), None);

        // Round the ring more than once, and then full.
        for round in 0..3 * WAITING {
            assert!(orders.give(Order::Play(round, 1.0, 1.0, 0.0)));
            assert_eq!(orders.take(), Some(Order::Play(round, 1.0, 1.0, 0.0)));
        }
        for at in 0..WAITING {
            assert!(orders.give(Order::Play(at, 1.0, 1.0, 0.0)));
        }
        assert!(!orders.give(Order::StopMusic(0.0)), "no room: the order is dropped");
        assert_eq!(orders.take(), Some(Order::Play(0, 1.0, 1.0, 0.0)), "and the oldest is still first");
    }

    #[test]
    fn orders_given_from_one_thread_arrive_whole_and_in_order_in_another() {
        let orders = Arc::new(Orders::new());
        let writer = orders.clone();
        let wrote = std::thread::spawn(move || {
            for at in 0..20_000 {
                while !writer.give(Order::Play(at, at as f32, 2.0 * at as f32, 0.0)) {
                    std::thread::yield_now();
                }
            }
        });
        let mut next = 0;
        while next < 20_000 {
            if let Some(order) = orders.take() {
                assert_eq!(order, Order::Play(next, next as f32, 2.0 * next as f32, 0.0));
                next += 1;
            }
        }
        wrote.join().unwrap();
    }
}
