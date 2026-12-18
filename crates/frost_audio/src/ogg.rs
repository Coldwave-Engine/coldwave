//! Ogg Vorbis sounds, decoded by stb_vorbis (`vorbis.rs` has the calls).
//!
//! A short sound is decoded whole when the game loads. One longer than
//! [`STREAMED_SECONDS`] is kept as its file and decoded as it plays, a chunk at a time
//! ([`Stream`]): three minutes of music are a few megabytes instead of sixty.

use std::sync::Arc;

use crate::error::AudioError;
use crate::vorbis::Decoder;

/// A sound longer than this many seconds is decoded as it plays.
pub(crate) const STREAMED_SECONDS: usize = 10;

/// An Ogg Vorbis file that was read.
pub(crate) struct Ogg {
    /// Samples of one channel in a second.
    pub(crate) rate: u32,
    /// 1 or 2.
    pub(crate) channels: u16,
    pub(crate) moments: usize,
    /// The samples from -1 to 1, the channels of each moment side by side. `None` for
    /// a sound that is decoded as it plays.
    pub(crate) samples: Option<Vec<f32>>,
    /// The file itself: a sound that is decoded as it plays is decoded from it, and so
    /// is what a page is handed.
    #[cfg(any(feature = "mixer", feature = "web", test))]
    pub(crate) file: Arc<[u8]>,
}

/// Opens a file, with the library's number for what is wrong as words.
fn open(file: Arc<[u8]>) -> Result<Decoder, AudioError> {
    Decoder::open(file).map_err(|error| {
        let reason = match error {
            4 => "it uses a kind of Vorbis from before 2001 (floor 0)".to_owned(),
            10 => "it ends too soon".to_owned(),
            // The first page of an Ogg file says what it holds: 34 is one that does
            // not say Vorbis.
            30..=34 => "it does not start as an Ogg Vorbis file does".to_owned(),
            other => format!("it is damaged (the decoder's error {other})"),
        };
        AudioError::NotOgg { reason }
    })
}

pub(crate) fn decode(file: &[u8]) -> Result<Ogg, AudioError> {
    let file: Arc<[u8]> = file.into();
    let mut decoder = open(file.clone())?;
    let (rate, channels, moments) = (decoder.rate(), decoder.channels(), decoder.moments());
    let unsupported = |holds: String| AudioError::UnsupportedOgg { holds };
    if !(1..=2).contains(&channels) {
        return Err(unsupported(format!("{channels} channels")));
    }
    if !(8000..=96000).contains(&rate) {
        return Err(unsupported(format!("{rate} samples a second")));
    }
    if moments == 0 {
        return Err(AudioError::NotOgg {
            reason: "it does not say how long it is, or holds no sound".to_owned(),
        });
    }
    let samples = match moments > STREAMED_SECONDS * rate as usize {
        true => None,
        false => {
            let mut samples = vec![0.0; moments * channels];
            let mut read = 0;
            while read < moments {
                match decoder.read(&mut samples[read * channels..]) {
                    0 => break,
                    more => read += more,
                }
            }
            if read < moments {
                return Err(AudioError::NotOgg { reason: "it ends too soon".to_owned() });
            }
            Some(samples)
        }
    };
    Ok(Ogg {
        rate,
        channels: channels as u16,
        moments,
        samples,
        #[cfg(any(feature = "mixer", feature = "web", test))]
        file,
    })
}

/// Decodes a file a third of a second or so at a time and hands each part on: the
/// sound's rate, channels and length in moments, then which moment the part starts at
/// and its samples. Nothing longer than a part is ever held.
#[cfg(any(feature = "web", test))]
pub(crate) fn pour(file: Arc<[u8]>, mut each: impl FnMut(u32, usize, usize, usize, &[f32])) {
    let Ok(mut decoder) = Decoder::open(file) else { return };
    let (rate, channels, moments) = (decoder.rate(), decoder.channels(), decoder.moments());
    let mut part = vec![0.0; 16384 * channels];
    let mut at = 0;
    while at < moments {
        let read = decoder.read(&mut part).min(moments - at);
        if read == 0 {
            break;
        }
        each(rate, channels, moments, at, &part[..read * channels]);
        at += read;
    }
}

/// How many moments a stream decodes at a time: a twentieth of a second, more or less.
#[cfg(any(feature = "mixer", test))]
const CHUNK: usize = 2048;

/// A sound decoded as it plays, over and over: it gives its moments in order and goes
/// round from its last to its first with nothing between. After it is opened it asks
/// for no memory and takes no lock, so the sound device's own thread can read it.
#[cfg(any(feature = "mixer", test))]
#[derive(Debug)]
pub(crate) struct Stream {
    decoder: Decoder,
    /// The moments decoded last: `held` of them, the first of which is moment `start`
    /// counted from when the stream was started, never back to 0 when it goes round.
    chunk: Vec<f32>,
    start: usize,
    held: usize,
}

#[cfg(any(feature = "mixer", test))]
impl Stream {
    /// A stream over a file. `None` for one that cannot be read, which [`decode`]
    /// would have refused.
    pub(crate) fn open(file: Arc<[u8]>) -> Option<Self> {
        let decoder = Decoder::open(file).ok()?;
        let chunk = vec![0.0; CHUNK * decoder.channels()];
        Some(Self { decoder, chunk, start: 0, held: 0 })
    }

    /// Starts it again from its first moment.
    pub(crate) fn restart(&mut self) {
        self.decoder.seek(0);
        (self.start, self.held) = (0, 0);
    }

    /// The left and right sample of `moment` and of the one after it. Moments are
    /// asked for in order: one before the chunk that is held, or in a file that
    /// gives nothing, is silence.
    pub(crate) fn pair(&mut self, moment: usize) -> ([f32; 2], [f32; 2]) {
        while moment + 1 >= self.start + self.held {
            let end = self.start + self.held;
            self.more();
            if self.start + self.held == end {
                return ([0.0; 2], [0.0; 2]);
            }
        }
        let Some(first) = moment.checked_sub(self.start) else { return ([0.0; 2], [0.0; 2]) };
        let channels = self.decoder.channels();
        let at = |moment: usize| {
            let moment = &self.chunk[moment * channels..][..channels];
            [moment[0], moment[channels - 1]]
        };
        (at(first), at(first + 1))
    }

    /// Decodes the next chunk, keeping the last moment of this one as its first. At
    /// the end of the file it goes on from the start.
    fn more(&mut self) {
        let channels = self.decoder.channels();
        if self.held > 0 {
            self.chunk.copy_within((self.held - 1) * channels..self.held * channels, 0);
            (self.start, self.held) = (self.start + self.held - 1, 1);
        }
        let mut ended = false;
        while self.held < CHUNK {
            match self.decoder.read(&mut self.chunk[self.held * channels..]) {
                // Twice with nothing between: the file has no sound in it.
                0 if ended => break,
                0 => {
                    self.decoder.seek(0);
                    ended = true;
                }
                more => {
                    self.held += more;
                    ended = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of four notes that ends where it starts: 44100 moments, stereo.
    const TUNE: &[u8] = include_bytes!("../../../fixtures/music/tune.ogg");
    /// Eleven seconds of it, which is long enough to be streamed.
    const LONG: &[u8] = include_bytes!("../../../fixtures/music/theme.ogg");

    fn whole(file: &[u8]) -> Vec<f32> {
        let mut decoder = Decoder::open(file.into()).unwrap();
        let mut samples = vec![0.0; decoder.moments() * decoder.channels()];
        let read = decoder.read(&mut samples);
        assert_eq!(read, decoder.moments());
        samples
    }

    #[test]
    fn a_short_file_is_decoded_whole_and_a_long_one_is_kept_to_be_streamed() {
        let tune = decode(TUNE).unwrap();
        assert_eq!((tune.rate, tune.channels, tune.moments), (44100, 2, 44100));
        let samples = tune.samples.unwrap();
        assert_eq!(samples.len(), 88200);
        // It is the tune: 220 Hz at 12000 of 32768, so a quarter of a wave in is its peak.
        let peak = samples[2 * 50];
        assert!((peak - 12000.0 / 32768.0).abs() < 0.02, "{peak}");
        assert!(samples.iter().all(|sample| sample.abs() < 0.4));

        let long = decode(LONG).unwrap();
        assert_eq!((long.rate, long.channels, long.moments), (44100, 2, 11 * 44100));
        assert!(long.samples.is_none());
        assert_eq!(&*long.file, LONG);
    }

    #[test]
    fn a_seek_lands_on_the_exact_moment_anywhere_in_the_file() {
        let all = whole(LONG);
        let mut decoder = Decoder::open(LONG.into()).unwrap();
        // The start, inside the first page, far in, the last moments, and back again.
        for moment in [0, 1, 777, 44100, 300_001, 11 * 44100 - 5, 123_456, 0] {
            assert!(decoder.seek(moment), "{moment}");
            let mut got = [0.0; 2000];
            let read = decoder.read(&mut got);
            assert_eq!(read, 1000.min(11 * 44100 - moment), "{moment}");
            assert_eq!(got[..read * 2], all[moment * 2..][..read * 2], "from moment {moment}");
        }
        assert!(!decoder.seek(11 * 44100 + 1), "past the end");
    }

    #[test]
    fn a_stream_gives_the_file_s_moments_and_goes_round_with_no_gap() {
        for file in [TUNE, LONG] {
            let all = whole(file);
            let moments = all.len() / 2;
            let of = |moment: usize| [all[moment % moments * 2], all[moment % moments * 2 + 1]];
            let mut stream = Stream::open(file.into()).unwrap();
            // Two and a half times round: every moment is the file's own, and after
            // the last comes the first.
            for moment in 0..moments * 5 / 2 {
                assert_eq!(stream.pair(moment), (of(moment), of(moment + 1)), "moment {moment}");
            }
            // Started again, it is at its first moment.
            stream.restart();
            assert_eq!(stream.pair(0), (of(0), of(1)));
            // A reader that takes more than one moment at a time skips, as a higher rate does.
            assert_eq!(stream.pair(5000), (of(5000), of(5001)));
        }
        // The tune was made to end where it starts: the step across the seam is no
        // bigger than a step inside it.
        let all = whole(TUNE);
        let step = |a: usize, b: usize| (all[a * 2] - all[b * 2]).abs();
        let inside = (1..44100).map(|at| step(at, at - 1)).fold(0.0, f32::max);
        assert!(step(0, 44099) <= inside, "{} against {inside}", step(0, 44099));
    }

    /// FNV-1a over the samples' bits, a number at a time: what the page reckons of what
    /// it is handed (`web/audio.js`).
    fn hash(samples: &[f32]) -> u32 {
        samples.iter().fold(2166136261, |hash, sample| (hash ^ sample.to_bits()).wrapping_mul(16777619))
    }

    #[test]
    fn a_file_is_poured_in_parts_that_are_the_whole_of_it_in_order() {
        for (file, said) in [(TUNE, "tune.ogg 44100 13c45327"), (LONG, "theme.ogg 485100 b5ac08bf")] {
            let all = whole(file);
            let (mut poured, mut parts) = (Vec::new(), 0);
            pour(file.into(), |rate, channels, moments, at, part| {
                assert_eq!((rate, channels, moments, at), (44100, 2, all.len() / 2, poured.len() / 2));
                assert!(part.len() <= 32768);
                poured.extend_from_slice(part);
                parts += 1;
            });
            assert_eq!(parts, all.len().div_ceil(32768));
            assert!(poured == all);
            // The web test requires a browser to have been handed the same numbers:
            // `music_is_held_let_go_and_faded_by_the_browser_s_audio_as_asked`.
            let name = said.split(' ').next().unwrap();
            assert_eq!(format!("{name} {} {:08x}", all.len() / 2, hash(&all)), said);
        }
    }

    #[test]
    fn what_is_wrong_with_a_file_is_said_with_a_code() {
        let about = |file: &[u8]| {
            let error = decode(file).err().unwrap();
            (error.code(), error.about())
        };
        let (code, said) = about(b"OggS and then nothing an Ogg file has");
        assert_eq!(code, "E0903");
        assert!(said.starts_with("it is not an Ogg Vorbis file that can be read: "), "{said}");
        let (code, said) = about(&TUNE[..4000]);
        assert_eq!(code, "E0903", "{said}");
        // An Ogg file whose first page says Opus.
        let mut opus = TUNE.to_vec();
        opus[28..36].copy_from_slice(b"OpusHead");
        let (code, said) = about(&opus);
        assert_eq!(code, "E0903");
        assert!(said.contains("not Opus"), "{said}");
    }
}
