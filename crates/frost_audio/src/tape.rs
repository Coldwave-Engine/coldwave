//! Sound written down instead of heard: the mixer of `mixer.rs`, run with no device.
//!
//! A [`Tape`] is given the same sounds and the same requests as the machine's sound
//! device and makes the samples that device would be handed, at one fixed rate and
//! with each request taking hold exactly where the caller puts it, so the same game
//! writes the same bytes every time. That makes sound a file a person can listen to
//! and a test can compare.

use std::sync::Arc;

use frost_core::SoundRequest;

use crate::mixer::Mixer;
use crate::orders::{Order, Orders};
use crate::Clip;

/// A recording of what a game asks to be heard: 16-bit stereo at [`Tape::RATE`].
pub struct Tape {
    orders: Arc<Orders>,
    names: Vec<String>,
    mixer: Mixer,
    /// Where the mixer makes its floats, before they are written as whole numbers.
    block: Vec<f32>,
    /// The sound so far: left and right of each moment, two bytes each, low byte first.
    samples: Vec<u8>,
}

impl Tape {
    /// Moments in a second: a fixed step of a sixtieth of a second is 800 of them.
    pub const RATE: u32 = 48_000;

    /// A tape of a game with these sounds, each under the name requests use, its sum held
    /// under `limit` of full scale (`[sound] limit`), 0 for no limit.
    pub fn new<'a>(sounds: impl Iterator<Item = (&'a str, &'a Clip)>, limit: f32) -> Self {
        let (names, table): (Vec<String>, Vec<_>) =
            sounds.map(|(name, clip)| (name.to_owned(), clip.data.clone())).unzip();
        let orders = Arc::new(Orders::new());
        let mixer = Mixer::new(orders.clone(), table.into(), Self::RATE, 2).limited(limit);
        Self { orders, names, mixer, block: vec![0.0; 4096], samples: Vec::new() }
    }

    /// Does what a request asks, from the next moment on. A sound that was not given
    /// is dropped, as the device drops it.
    pub fn play(&mut self, request: &SoundRequest) {
        if let Some(order) = Order::of(request, &self.names) {
            self.orders.give(order);
        }
    }

    /// Lets this many moments pass and writes down what is heard in them.
    pub fn run(&mut self, moments: usize) {
        let mut left = moments * 2;
        while left > 0 {
            let block = &mut self.block[..left.min(4096)];
            self.mixer.fill(block);
            // A float as 16 bits, as a sound device that takes whole numbers is given it:
            // full scale is 32,768, and what does not fit is the nearest that does.
            self.samples.extend(block.iter().flat_map(|sample| ((sample * 32_768.0) as i16).to_le_bytes()));
            left -= block.len();
        }
    }

    /// Lets go of what is written down so far, for whoever only wants to know how loud it
    /// was: the peak and the moments cut off go on being counted from the tape's start.
    pub fn forget(&mut self) {
        self.samples.clear();
    }

    /// The largest sample so far as the mixer summed it (under a limit, as the limiter
    /// left it), where 1 is full scale: what was over that is on the tape, and would be
    /// in a device, cut off at 1.
    pub fn peak(&self) -> f32 {
        self.mixer.loud.peak
    }

    /// How many moments so far were over full scale and were cut off, and which was
    /// the first of them, counted from the tape's start. `None` when there were none.
    pub fn clipped(&self) -> Option<(u64, u64)> {
        let loud = self.mixer.loud;
        (loud.over > 0).then_some((loud.over, loud.first))
    }

    /// Everything written down so far, as a WAV file.
    pub fn file(&self) -> Vec<u8> {
        let length = self.samples.len() as u32;
        let mut file = b"RIFF".to_vec();
        file.extend((36 + length).to_le_bytes());
        // PCM, two channels, the rate, bytes a second, bytes a moment, bits a sample.
        file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        file.extend(Self::RATE.to_le_bytes());
        file.extend((Self::RATE * 4).to_le_bytes());
        file.extend(b"\x04\0\x10\0data");
        file.extend(length.to_le_bytes());
        file.extend(&self.samples);
        file
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav;

    /// A WAV file of these 16-bit samples, mono, at the tape's rate.
    fn sound(samples: &[i16]) -> Clip {
        let data: Vec<u8> = samples.iter().flat_map(|sample| sample.to_le_bytes()).collect();
        Clip::read(&wav::tests::file(1, 1, Tape::RATE, 16, &data)).unwrap()
    }

    #[test]
    fn a_tape_is_a_wav_file_of_what_the_device_would_be_handed_from_where_each_request_was_made() {
        let (blip, hum) = (sound(&[16384, -16384, 8192]), sound(&[4096; 4]));
        let mut tape = Tape::new([("blip.wav", &blip), ("hum.wav", &hum)].into_iter(), 0.0);
        tape.run(2);
        tape.play(&SoundRequest::Play {
            name: "blip.wav".into(),
            volume: 0.5,
            pitch: 1.0,
            pan: 0.0,
            player: None,
        });
        tape.play(&SoundRequest::Play {
            name: "gone.wav".into(),
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            player: None,
        });
        tape.run(2);
        tape.play(&SoundRequest::Music { name: "hum.wav".into(), volume: 1.0 });
        tape.run(3);
        let file = tape.file();
        assert_eq!(file.len(), 44 + 7 * 4);
        // The engine's own reader takes it back: stereo, both sides alike.
        let read = wav::decode(&file).unwrap();
        assert_eq!((read.rate, read.channels), (48000, 2));
        let left: Vec<f32> = read.samples.iter().step_by(2).copied().collect();
        assert_eq!(
            left,
            [0.0, 0.0, 0.25, -0.25, 0.25, 0.125, 0.125],
            "silence, the blip, its end over the hum"
        );
        assert_eq!(read.samples[4..6], [0.25, 0.25]);
    }

    #[test]
    fn a_tape_that_forgets_its_samples_still_says_how_loud_it_was() {
        let (loud, hum) = (sound(&[24576; 3]), sound(&[8192; 8]));
        let mut tape = Tape::new([("loud.wav", &loud), ("hum.wav", &hum)].into_iter(), 0.0);
        for name in ["loud.wav", "loud.wav", "hum.wav"] {
            tape.play(&SoundRequest::Play {
                name: name.into(),
                volume: 1.0,
                pitch: 1.0,
                pan: 0.0,
                player: None,
            });
        }
        tape.run(5);
        tape.forget();
        tape.run(2);
        assert_eq!((tape.peak(), tape.clipped()), (1.75, Some((3, 0))));
        assert_eq!(tape.file().len(), 44 + 2 * 4);
    }

    #[test]
    fn silence_is_not_worked_out_and_a_gain_that_is_still_moving_is() {
        let tone = sound(&[16384; 4]);
        let heard = |quiet: usize| {
            let mut tape = Tape::new([("tone.wav", &tone)].into_iter(), 0.0);
            tape.play(&SoundRequest::Volume(0.5));
            tape.run(quiet);
            tape.play(&SoundRequest::Play {
                name: "tone.wav".into(),
                volume: 1.0,
                pitch: 1.0,
                pan: 0.0,
                player: None,
            });
            tape.run(1);
            (tape.peak(), tape.mixer.loud.moments)
        };
        // Ten moments on, the gain is on its way from 1 to 0.5: 0.5 + 0.5 x 0.98^11.
        let (moving, moments) = heard(10);
        assert!((moving - 0.5 * (0.5 + 0.5 * 0.98f32.powi(11))).abs() < 1e-6, "{moving}");
        assert_eq!(moments, 11);
        // A long silence on, it has come to rest as near 0.5 as its steps take it, and
        // every moment was counted.
        let (rested, moments) = heard(100_000);
        assert!((rested - 0.25).abs() < 1e-5, "{rested}");
        assert_eq!(moments, 100_001);
    }

    #[cfg(feature = "ogg")]
    #[test]
    fn the_same_requests_make_the_same_tape_and_a_streamed_track_is_on_it() {
        let theme = Clip::read(include_bytes!("../../../fixtures/music/theme.ogg")).unwrap();
        assert!(theme.streamed());
        let taped = || {
            let mut tape = Tape::new([("theme.ogg", &theme)].into_iter(), 0.0);
            tape.play(&SoundRequest::Music { name: "theme.ogg".into(), volume: 1.0 });
            tape.run(800);
            tape.play(&SoundRequest::PauseMusic);
            tape.run(1600);
            tape.file()
        };
        let (first, second) = (taped(), taped());
        assert!(first == second);
        let sample = |moment: usize| i16::from_le_bytes([first[44 + moment * 4], first[45 + moment * 4]]);
        // A 220 Hz note at 4000 of 32768 is at its peak a quarter of a wave in.
        assert!((sample(54) - 4000).abs() < 150, "{}", sample(54));
        // Held, it fades in a few milliseconds and is then silence.
        assert!((800..2400).map(sample).filter(|sample| *sample != 0).count() < 500);
        assert_eq!(sample(2399), 0);
    }
}
