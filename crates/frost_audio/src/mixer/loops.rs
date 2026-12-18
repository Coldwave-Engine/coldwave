//! Persistent effect voices and music transitions, using the same sample reader.
use super::*;
impl Mixer {
    pub(super) fn start_loop(&mut self, id: u64, clip: usize, state: frost_core::LoopState) {
        // Streamed clips remain music-only: the request collector refuses them.
        if self.table.get(clip).is_none_or(|d| d.file.is_some()) {
            return;
        }
        if let Some(mut voice) = self.voice(clip, state.volume, state.pitch, true) {
            voice.persistent = true;
            voice.effect = true;
            voice.at = state.position;
            voice.gain = state.gain;
            voice.times = state.times;
            voice.sides = sides(state.pan);
            voice.low = Low::at(frost_core::low_pass(state.cutoff, self.rate));
            self.loops.retain(|(known, _)| *known != id);
            if self.loops.len() == 32 {
                self.loops.remove(0);
            }
            self.loops.push((id, voice));
        }
    }
    pub(super) fn set_loop(&mut self, id: u64, [volume, pitch, pan, cutoff]: [Option<f32>; 4]) {
        if let Some((_, voice)) = self.loops.iter_mut().find(|(known, _)| *known == id) {
            if let Some(cutoff) = cutoff {
                voice.low.turn(frost_core::low_pass(cutoff, self.rate));
            }
            if let Some(v) = volume {
                voice.target = v;
            }
            if let Some(p) = pitch {
                voice.pace = f64::from(p) * f64::from(self.table[voice.clip].rate) / f64::from(self.rate);
            }
            if let Some(p) = pan {
                voice.sides = sides(p);
            }
        }
    }
    pub(super) fn crossfade(&mut self, clip: usize, gain: f32, seconds: f32) {
        let old = self.music.take();
        let factor = self.held
            * self.leaving.map_or(1.0, |(l, n)| l as f32 / n as f32)
            * self.incoming.map_or(1.0, |(l, n)| 1.0 - l as f32 / n as f32);
        self.stop_music();
        let moments = (seconds * self.rate as f32).max(1.0) as u32;
        if let Some(mut old) = old {
            old.gain *= factor;
            old.target *= factor;
            #[cfg(feature = "ogg")]
            std::mem::swap(&mut self.streams[old.clip], &mut self.cross_streams[old.clip]);
            self.cross = Some((old, moments, moments));
        }
        self.music = self.voice(clip, gain, 1.0, true);
        #[cfg(feature = "ogg")]
        if let Some(stream) = self.streams.get_mut(clip).and_then(Option::as_mut) {
            stream.restart();
        }
        self.incoming = Some((moments, moments));
        self.paused = false;
        self.held = 1.0;
    }
}
fn sides(pan: f32) -> (f32, f32) {
    ((1.0 - pan).clamp(0.0, 1.0), (1.0 + pan).clamp(0.0, 1.0))
}

/// A loop's low-pass: what is over its cut-off is heard less, 12 dB less an octave, with
/// no peak at the cut-off. It is a state variable filter in its trapezoidal form, which
/// stays sound while its cut-off moves, so a script may move it every step; the cut-off
/// eases to where it was put as a gain does, and a sweep makes no step in the sound.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Low {
    /// The cut-off as its tangent (`frost_core::low_pass`), where it is and where it is
    /// moving to. Both 0: no filter, and the sound is passed as it is.
    turned: f32,
    target: f32,
    /// What the filter remembers of the left and of the right.
    kept: [[f32; 2]; 2],
}

impl Low {
    /// A filter that stands at a cut-off already: a loop started or put back with one.
    pub(super) fn at(turned: f32) -> Self {
        Self { turned, target: turned, kept: [[0.0; 2]; 2] }
    }

    /// Moves the cut-off. One put on a loop that had none starts where it is put, and 0
    /// takes the filter away with what it remembered.
    pub(super) fn turn(&mut self, turned: f32) {
        if turned == 0.0 || self.target == 0.0 {
            *self = Self::at(turned);
        } else {
            self.target = turned;
        }
    }

    /// A moment through the filter.
    pub(super) fn pass(&mut self, (left, right): (f32, f32), ease: f32) -> (f32, f32) {
        if self.target == 0.0 {
            return (left, right);
        }
        self.turned += (self.target - self.turned) * ease;
        // Damped as a Butterworth filter is: the square root of two.
        let (g, k) = (self.turned, std::f32::consts::SQRT_2);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let (a2, a3) = (g * a1, g * g * a1);
        let one = |kept: &mut [f32; 2], sample: f32| {
            let v3 = sample - kept[1];
            let v1 = a1 * kept[0] + a2 * v3;
            let v2 = kept[1] + a2 * kept[0] + a3 * v3;
            *kept = [2.0 * v1 - kept[0], 2.0 * v2 - kept[1]];
            v2
        };
        (one(&mut self.kept[0], left), one(&mut self.kept[1], right))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::LoopState;
    fn mixer() -> Mixer {
        Mixer::new(Arc::new(Orders::new()), vec![Data::whole(48000, 1, &[0.2, -0.1, 0.3])].into(), 48000, 2)
    }
    #[test]
    fn loop_wraps_without_a_gap_and_silence_does_not_end_it() {
        let mut mix = mixer();
        mix.orders.give(Order::Loop(2, 0, LoopState::new(1.0, 1.0, 0.0)));
        let mut out = [0.0; 18];
        mix.fill(&mut out);
        assert_eq!(
            out,
            [0.2, 0.2, -0.1, -0.1, 0.3, 0.3, 0.2, 0.2, -0.1, -0.1, 0.3, 0.3, 0.2, 0.2, -0.1, -0.1, 0.3, 0.3]
        );
        mix.orders.give(Order::SetLoop(2, [Some(0.0), Some(1.25), None, None]));
        mix.fill(&mut [0.0; 4000]);
        assert_eq!(mix.loops.len(), 1);
        mix.orders.give(Order::SetLoop(2, [Some(1.0), None, Some(-1.0), None]));
        mix.fill(&mut out);
        assert!(out.iter().step_by(2).any(|n| *n != 0.0));
        assert!(out.iter().skip(1).step_by(2).all(|n| *n == 0.0));
        mix.orders.give(Order::StopLoop(2));
        mix.fill(&mut out);
        assert_eq!(out, [0.0; 18]);
    }
    #[test]
    fn a_loop_with_times_is_heard_that_often_and_ends_as_a_sound_played_once_does() {
        // Once: the samples of a sound played once, then nothing, and its voice is let go.
        let (mut once, mut played) = (mixer(), mixer());
        let state = LoopState { times: 1, ..LoopState::new(0.5, 0.75, -0.25) };
        once.orders.give(Order::Loop(2, 0, state));
        played.orders.give(Order::Play(0, 0.5, 0.75, -0.25));
        let (mut a, mut b) = ([1.0; 16], [1.0; 16]);
        once.fill(&mut a);
        played.fill(&mut b);
        assert_eq!(a, b);
        assert_eq!(a[8..], [0.0; 8], "four moments at three quarters of its speed, then silence");
        assert!(once.loops.is_empty());
        // What keeps the loop beside the mixer ends it at the same moment.
        let mut kept = state;
        assert!(kept.advance(48000, 3, 48000, 4));
        assert!(!kept.advance(48000, 3, 48000, 1));

        // Twice: round once with no gap, and changed on the way like any loop.
        let mut twice = mixer();
        twice.orders.give(Order::Loop(4, 0, LoopState { times: 2, ..LoopState::new(1.0, 1.0, 0.0) }));
        let mut out = [1.0; 16];
        twice.fill(&mut out[..4]);
        twice.orders.give(Order::SetLoop(4, [None, None, Some(1.0), None]));
        twice.fill(&mut out[4..]);
        assert_eq!(out, [0.2, 0.2, -0.1, -0.1, 0.0, 0.3, 0.0, 0.2, 0.0, -0.1, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0]);
        assert!(twice.loops.is_empty());
        let mut kept = LoopState { times: 2, ..LoopState::new(1.0, 1.0, 0.0) };
        assert!(kept.advance(48000, 3, 48000, 6));
        assert_eq!(kept.times, 1, "restored now, it has one time left");
        assert!(!kept.advance(48000, 3, 48000, 1));
        // Stopped before its end it is cut off there.
        let mut cut = mixer();
        cut.orders.give(Order::Loop(6, 0, LoopState { times: 1, ..LoopState::new(1.0, 1.0, 0.0) }));
        cut.fill(&mut out[..2]);
        cut.orders.give(Order::StopLoop(6));
        cut.fill(&mut out[2..]);
        assert_eq!((out[0], &out[2..]), (0.2, &[0.0; 14][..]));
    }
    #[test]
    fn restoring_a_fractional_loop_recovers_each_sample_and_its_gain() {
        let mut mix = mixer();
        let mut state = LoopState::new(0.8, 1.13, 0.2);
        mix.orders.give(Order::Loop(2, 0, state));
        mix.fill(&mut [0.0; 1600]);
        state.advance(48000, 3, 48000, 800);
        mix.orders.give(Order::SetLoop(2, [Some(0.1), Some(0.7), None, None]));
        state.volume = 0.1;
        state.pitch = 0.7;
        mix.fill(&mut [0.0; 14]);
        state.advance(48000, 3, 48000, 7);
        let mut restored = mixer();
        restored.orders.give(Order::Loop(2, 0, state));
        let (mut a, mut b) = ([0.0; 1600], [0.0; 1600]);
        mix.fill(&mut a);
        restored.fill(&mut b);
        assert_eq!(a, b);
    }
    /// How loud a looped tone of `hz` is heard once a mixer has played it for a tenth of
    /// a second, the loop started with `state` and then told `set`.
    fn heard(hz: usize, state: LoopState, set: Option<f32>) -> f32 {
        let tone: Vec<f32> = (0..48_000 / hz)
            .map(|n| (n as f32 * std::f32::consts::TAU * hz as f32 / 48_000.0).sin())
            .collect();
        let mut mix =
            Mixer::new(Arc::new(Orders::new()), vec![Data::whole(48_000, 1, &tone)].into(), 48_000, 2);
        mix.orders.give(Order::Loop(2, 0, state));
        mix.orders.give(Order::SetLoop(2, [None, None, None, set]));
        let mut out = [0.0; 9600];
        mix.fill(&mut out);
        out[4800..].iter().fold(0.0, |most, sample| most.max(sample.abs()))
    }

    #[test]
    fn a_loop_with_a_cut_off_is_heard_less_above_it_and_whole_below() {
        let plain = LoopState::new(1.0, 1.0, 0.0);
        let low = LoopState { cutoff: 1000.0, ..plain };
        // No cut-off, and one taken away: the sound as it is, to the bit.
        assert_eq!(heard(4000, plain, None), 1.0);
        assert_eq!(heard(4000, low, Some(0.0)), 1.0);
        // Two octaves over the cut-off is 24 dB down, the cut-off itself 3, and two
        // octaves under is whole: a loop started with it, and one told it after.
        for (state, set) in [(low, None), (plain, Some(1000.0))] {
            let (over, on, under) =
                (heard(4000, state, set), heard(1000, state, set), heard(250, state, set));
            assert!((over - 0.0625).abs() < 0.006, "{over}");
            assert!((on - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01, "{on}");
            assert!((under - 1.0).abs() < 0.005, "{under}");
        }
        // The cut-off is held under the highest a rate can carry.
        assert!((heard(4000, plain, Some(1.0e9)) - 1.0).abs() < 0.01);
    }

    #[test]
    fn a_cut_off_moved_every_step_opens_the_sound_with_no_step_in_it() {
        // A 2 kHz tone under a filter that a script opens from 380 Hz to 6 kHz over a
        // second, a step at a time, and the same tone under each cut-off held.
        let tone: Vec<f32> = (0..24).map(|n| (n as f32 * std::f32::consts::TAU / 24.0).sin()).collect();
        let table: Arc<[Data]> = vec![Data::whole(48_000, 1, &tone)].into();
        let mut mix = Mixer::new(Arc::new(Orders::new()), table, 48_000, 2);
        mix.orders.give(Order::Loop(2, 0, LoopState { cutoff: 380.0, ..LoopState::new(1.0, 1.0, 0.0) }));
        let (mut last, mut steepest, mut loudest) = (0.0f32, 0.0f32, Vec::new());
        for step in 0..60 {
            let cutoff = 380.0 + (6000.0 - 380.0) * step as f32 / 59.0;
            mix.orders.give(Order::SetLoop(2, [None, None, None, Some(cutoff)]));
            let mut out = [0.0; 1600];
            mix.fill(&mut out);
            for moment in out.as_chunks::<2>().0 {
                steepest = steepest.max((moment[0] - last).abs());
                last = moment[0];
            }
            loudest.push(out.iter().fold(0.0f32, |most, sample| most.max(sample.abs())));
        }
        // It opens: quiet at first (2 kHz is over two octaves above 380 Hz), nearly whole
        // at the end, louder step by step, and no moment is further from the one before
        // than the tone's own steepest rise.
        assert!(loudest[1] < 0.08 && loudest[59] > 0.95, "{loudest:?}");
        assert!(loudest[2..].windows(2).all(|pair| pair[1] >= pair[0] - 1e-3), "{loudest:?}");
        assert!(steepest <= 0.262, "{steepest}");
    }

    #[test]
    fn a_crossfade_sums_both_tracks_and_ends_on_the_requested_sample() {
        let table = vec![Data::whole(48000, 1, &[0.2]), Data::whole(48000, 1, &[-0.2])];
        let mut mix = Mixer::new(Arc::new(Orders::new()), table.into(), 48000, 2);
        mix.orders.give(Order::Music(0, 1.0));
        mix.fill(&mut [0.0; 2]);
        mix.orders.give(Order::Crossfade(1, 1.0, 0.5));
        let mut out = vec![0.0; 48002];
        mix.fill(&mut out);
        assert_eq!(out[0], 0.2);
        assert!(out[24000].abs() < 1e-6);
        assert_eq!(out[48000], -0.2);
        assert!(mix.cross.is_none());
        assert!(mix.loud.peak <= 0.2);
    }
    #[test]
    fn pitch_changes_between_web_blocks_keep_phase_and_crossfade_timing() {
        // Web Audio renders 128 frames at a time; a game's step is 800. A
        // playbackRate automation is k-rate, so it cannot change at three of
        // every four step boundaries. Source starts/stops are sample-timed.
        let samples: Vec<f32> =
            (0..4800).map(|n| (n as f32 * std::f32::consts::TAU / 120.0).sin() * 0.09).collect();
        let table: Arc<[Data]> = vec![Data::whole(48000, 1, &samples)].into();
        let make = || Mixer::new(Arc::new(Orders::new()), table.clone(), 48000, 2);
        let (mut native, mut web, mut delayed) = (make(), make(), make());
        for mix in [&mut native, &mut web, &mut delayed] {
            mix.orders.give(Order::Loop(2, 0, LoopState::new(0.3, 1.0, 0.5)));
            mix.orders.give(Order::Music(0, 0.2));
            mix.fill(&mut []);
        }
        let (mut offset, mut pitch) = (0.0, 1.0);
        let (mut worst, mut drift) = (0.0_f32, 0.0_f32);
        for step in 0..180 {
            let next_pitch = 0.5 + (step % 69) as f32 / 70.0;
            let volume = 0.1 + (step % 39) as f32 / 200.0;
            for mix in [&mut native, &mut web, &mut delayed] {
                mix.orders.give(Order::SetLoop(2, [Some(volume), None, None, None]));
                if step == 79 {
                    mix.orders.give(Order::Crossfade(0, 0.2, 1.0));
                }
                mix.fill(&mut []);
            }
            native.orders.give(Order::SetLoop(2, [None, Some(next_pitch), None, None]));
            // The page integrates the PREVIOUS pitch to the exact stop/start
            // time, preserving its gain graph. Keep fractional source position
            // across restarts rather than accumulating rounded offsets.
            if step > 0 {
                offset = (offset + 800.0 * f64::from(pitch)) % 4800.0;
            }
            web.loops[0].1.at = offset;
            web.orders.give(Order::SetLoop(2, [None, Some(next_pitch), None, None]));
            pitch = next_pitch;
            let mut expected = [0.0; 1600];
            native.fill(&mut expected);
            let mut heard = [0.0; 1600];
            let mut late = [0.0; 1600];
            let start = step * 800;
            let until_block = (128 - start % 128) % 128;
            delayed.fill(&mut late[..until_block * 2]);
            delayed.orders.give(Order::SetLoop(2, [None, Some(next_pitch), None, None]));
            delayed.fill(&mut late[until_block * 2..]);
            let mut at = 0;
            while at < 800 {
                let count = (128 - (start + at) % 128).min(800 - at);
                web.fill(&mut heard[at * 2..(at + count) * 2]);
                at += count;
            }
            for ((a, b), c) in expected.iter().zip(heard).zip(late) {
                worst = worst.max((a - b).abs());
                drift = drift.max((a - c).abs());
            }
        }
        assert!(drift > 0.01, "k-rate pitch must reproduce the old failure: {drift}");
        assert!(worst < 1e-6, "sample-timed sources and 128-frame blocks: {worst}");
        assert!(web.cross.is_none());
        assert!(web.incoming.is_none());
    }
    #[cfg(feature = "ogg")]
    #[test]
    fn a_streamed_track_can_crossfade_to_itself_with_two_independent_decoders() {
        let file: Arc<[u8]> = include_bytes!("../../../../fixtures/music/theme.ogg").as_slice().into();
        let data = crate::ogg::decode(&file).unwrap();
        let table: Arc<[Data]> = vec![Data::stream(data.rate, data.channels, file)].into();
        let make = || Mixer::new(Arc::new(Orders::new()), table.clone(), 48000, 2);
        let (mut mix, mut old, mut new) = (make(), make(), make());
        for m in [&mut mix, &mut old, &mut new] {
            m.orders.give(Order::Music(0, 0.4));
        }
        mix.fill(&mut [0.0; 3200]);
        old.fill(&mut [0.0; 3200]);
        mix.orders.give(Order::Crossfade(0, 0.4, 0.5));
        let (mut result, mut a, mut b) = (vec![0.0; 48000], vec![0.0; 48000], vec![0.0; 48000]);
        mix.fill(&mut result);
        old.fill(&mut a);
        new.fill(&mut b);
        for at in 0..result.len() {
            let t = (at / 2) as f32 / 24000.0;
            assert!((result[at] - (a[at] * (1.0 - t) + b[at] * t)).abs() < 1e-6, "sample {at}");
        }
        assert!(mix.cross.is_none());
    }
}
