//! `frost_audio` is layer 3 of Coldwave: it plays the sounds a game asks for.
//!
//! Sound is output. Gameplay asks with [`SoundRequest`]s (scripts write them with
//! `sound.play`, `music.play` and the rest); nothing here is read back by the game, and
//! nothing here is in the world or its checksum. A program with no sound device, or
//! built without this crate, plays the same game.
//!
//! - [`Clip::read`] reads a WAV file or, with the `ogg` feature, an Ogg Vorbis file, and
//!   says what is wrong with one that cannot be played ([`AudioError`], `E0901` to
//!   `E0905`). It needs no device, so a game's sounds are checked on every machine.
//!   An Ogg file longer than ten seconds is not decoded then: it is kept as it is and
//!   decoded as it plays, a chunk at a time ([`Clip::streamed`]), and can only be the
//!   music.
//! - [`Audio::open`] opens the output; [`Audio::add`] gives it the game's sounds by name
//!   and [`Audio::play`] a request.
//! - With the `mixer` feature (which `device` turns on), a `Tape` takes the same sounds
//!   and requests and writes what a device would be handed into a WAV file, with no
//!   device. The mixer names no device and no library, so it builds for any target.
//!
//! # Two outputs, one behaviour
//!
//! | Feature | Output |
//! | --- | --- |
//! | `device` | The machine's sound device, reached through `cpal` and fed by this crate's own small mixer |
//! | `web` | The browser: each request is told to the page (`frost_platform::tell_page`), whose script plays it with Web Audio from the sound files it fetched. An Ogg Vorbis file is decoded here and its samples handed to the page (`frost_platform::give_page`), so every browser plays what a desktop does |
//! | neither | Nothing is heard. Sounds are still read and checked |
//!
//! Both do exactly this, and the script API offers nothing else:
//!
//! - A sound plays once from its start, at a gain from 0 to 1 and a speed from 0.25 to 4
//!   (speed and pitch move together), over whatever else plays.
//! - One music track plays a sound over and over, whole, at a gain; starting a track
//!   replaces the one that plays; it can be stopped, at once or faded out evenly over
//!   a time. A track that is held, or held while it fades out, stops at once.
//! - The music can be held and let go on from where it was, and has a gain of its own,
//!   apart from each track's, that moves to a level at once or evenly over a time: a
//!   fade. Starting a track lets go of a hold.
//! - The sounds played once have a gain of their own too, and a master gain from 0 to 1
//!   scales everything.
//!
//! Scene-owned effect loops have handles, partial gain/speed/pan updates and sample-exact
//! wrapping. Music can crossfade to a new track. Both outputs do the same. That they do is tested: the page's code, run through an
//! `OfflineAudioContext`, is held to a `Tape` of the same requests (`frost_cli`'s web
//! test `music_is_held...`).
//!
//! A machine with no sound device is not an error: [`Audio::silent`] says why nothing
//! is heard and every call still works. In a browser nothing can be heard until the
//! person has pressed a key or clicked; the page handles that (see `frost_platform`'s
//! `web/index.html`).
//!
//! ```
//! use frost_audio::Clip;
//!
//! let error = Clip::read(b"not a sound").unwrap_err();
//! assert_eq!(error.code(), "E0901");
//! ```

#[cfg(feature = "device")]
mod device;
mod error;
#[cfg(feature = "mixer")]
mod mixer;
#[cfg(feature = "ogg")]
mod ogg;
#[cfg(feature = "mixer")]
mod orders;
#[cfg(feature = "mixer")]
mod tape;
#[cfg(all(test, feature = "device", feature = "ogg"))]
mod timing;
#[cfg(feature = "ogg")]
mod vorbis;
mod wav;

pub use error::AudioError;
pub use frost_core::SoundRequest;
#[cfg(feature = "mixer")]
pub use tape::Tape;

/// A sound, read from a file and ready to play.
#[derive(Clone, Debug)]
pub struct Clip {
    rate: u32,
    channels: u16,
    moments: usize,
    ogg: bool,
    streamed: bool,
    /// False for a sound [`Clip::on_its_way`].
    here: bool,
    /// An Ogg Vorbis sound's file: the page is handed its samples, decoded here.
    #[cfg(all(feature = "web", feature = "ogg"))]
    file: Option<std::sync::Arc<[u8]>>,
    /// The samples, in the form the device plays. The browser plays its own copy.
    #[cfg(feature = "mixer")]
    data: mixer::Data,
}

impl Clip {
    /// Reads a sound file. A WAV file: uncompressed PCM of 8, 16 or 24 bits or 32-bit
    /// float, mono or stereo, at 8000 to 96000 samples a second. Or, in a program built
    /// with the `ogg` feature, an Ogg Vorbis file, mono or stereo, at the same rates.
    pub fn read(file: &[u8]) -> Result<Self, AudioError> {
        if file.starts_with(b"OggS") {
            return Self::read_ogg(file);
        }
        let wav = wav::decode(file)?;
        Ok(Self {
            rate: wav.rate,
            channels: wav.channels,
            moments: wav.samples.len() / usize::from(wav.channels),
            ogg: false,
            streamed: false,
            here: true,
            #[cfg(all(feature = "web", feature = "ogg"))]
            file: None,
            #[cfg(feature = "mixer")]
            data: mixer::Data::whole(wav.rate, wav.channels, &wav.samples),
        })
    }

    #[cfg(feature = "ogg")]
    fn read_ogg(file: &[u8]) -> Result<Self, AudioError> {
        let ogg = ogg::decode(file)?;
        Ok(Self {
            rate: ogg.rate,
            channels: ogg.channels,
            moments: ogg.moments,
            ogg: true,
            streamed: ogg.samples.is_none(),
            here: true,
            #[cfg(all(feature = "web", feature = "ogg"))]
            file: Some(ogg.file.clone()),
            #[cfg(feature = "mixer")]
            data: match &ogg.samples {
                Some(samples) => mixer::Data::whole(ogg.rate, ogg.channels, samples),
                None => mixer::Data::stream(ogg.rate, ogg.channels, ogg.file),
            },
        })
    }

    #[cfg(not(feature = "ogg"))]
    fn read_ogg(_: &[u8]) -> Result<Self, AudioError> {
        Err(AudioError::NoOgg)
    }

    /// A sound whose file is on its way (a web page fetches it while the game plays),
    /// known by what [`Clip::read`] would say of it: its rate, channels, length in moments
    /// and whether it is Ogg Vorbis, and so whether it is [`Clip::streamed`]. It has no
    /// samples: it plays nothing, and [`Clip::here`] is false, until the file read in its
    /// place.
    pub fn on_its_way(rate: u32, channels: u16, moments: usize, ogg: bool) -> Result<Self, AudioError> {
        #[cfg(feature = "ogg")]
        let streamed = ogg && moments > ogg::STREAMED_SECONDS * rate as usize;
        #[cfg(not(feature = "ogg"))]
        let streamed = match ogg {
            true => return Err(AudioError::NoOgg),
            false => false,
        };
        Ok(Self {
            rate,
            channels,
            moments,
            ogg,
            streamed,
            here: false,
            #[cfg(all(feature = "web", feature = "ogg"))]
            file: None,
            #[cfg(feature = "mixer")]
            data: mixer::Data::whole(rate, channels, &[]),
        })
    }

    /// Whether the sound's samples are here: false for one [`Clip::on_its_way`].
    pub fn here(&self) -> bool {
        self.here
    }

    /// Whether the sound was read from an Ogg Vorbis file: a program that plays it is
    /// built with the `ogg` feature.
    pub fn ogg(&self) -> bool {
        self.ogg
    }

    /// Whether the sound is decoded as it plays and not when it is read: an Ogg file
    /// longer than ten seconds. Such a sound can be the music and cannot be played as
    /// a sound over others; whoever collects requests is the one to refuse that.
    pub fn streamed(&self) -> bool {
        self.streamed
    }

    /// How long the sound is, in seconds.
    pub fn seconds(&self) -> f32 {
        self.moments as f32 / self.rate as f32
    }

    /// Number of source moments, for exact loop wrap on a restore.
    pub fn moments(&self) -> usize {
        self.moments
    }

    /// Samples of one channel in a second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// 1 for mono, 2 for stereo.
    pub fn channels(&self) -> u16 {
        self.channels
    }
}

/// The sound output of one running game.
pub struct Audio {
    clips: Vec<(String, Clip)>,
    #[cfg(feature = "device")]
    device: Option<device::Device>,
    /// The Ogg Vorbis sounds the page was handed, by name, each with the file it was
    /// decoded from.
    #[cfg(all(feature = "web", feature = "ogg"))]
    given: Vec<(String, std::sync::Arc<[u8]>)>,
    silent: Option<String>,
}

impl Audio {
    /// Opens the output. This never fails: with no sound device, or in a program built
    /// with no output, the result plays nothing and [`Audio::silent`] says why.
    pub fn open() -> Self {
        #[cfg(feature = "device")]
        let (device, silent) = match device::Device::open() {
            Ok(device) => (Some(device), None),
            Err(reason) => (None, Some(no_device(&reason))),
        };
        #[cfg(all(not(feature = "device"), feature = "web"))]
        let silent = None;
        #[cfg(all(not(feature = "device"), not(feature = "web")))]
        let silent = Some("this program was built with no sound output".to_owned());
        Self {
            clips: Vec::new(),
            #[cfg(feature = "device")]
            device,
            #[cfg(all(feature = "web", feature = "ogg"))]
            given: Vec::new(),
            silent,
        }
    }

    /// Opens the output's stream with the sounds given so far, or hands an open one the
    /// sounds when they changed: what a game does at the end of its load, before its first
    /// step, so a stream (tens of milliseconds on some devices) is never opened while it
    /// plays, and one that plays is never opened again. A device whose stream
    /// cannot be opened is said, once, as a machine with none is, and plays nothing.
    pub fn ready(&mut self) {
        #[cfg(feature = "device")]
        if let Some(Err(reason)) = self.device.as_mut().map(device::Device::ready) {
            self.device = None;
            self.silent = Some(no_device(&reason));
        }
    }

    /// Holds everything heard under `limit` of full scale (a game's `[sound] limit`), 0
    /// for no limit: told before [`Audio::ready`], which hands it to the mixer with the sounds.
    /// A browser's page has no limiter yet and plays the sum as it is.
    pub fn limit(&mut self, limit: f32) {
        #[cfg(feature = "device")]
        if let Some(device) = &mut self.device {
            device.limit(limit);
        }
        #[cfg(not(feature = "device"))]
        let _ = limit;
    }

    /// Why nothing is heard, when nothing is. `None` when the output works.
    pub fn silent(&self) -> Option<&str> {
        self.silent.as_deref()
    }

    /// Holds the output while the program is away (a phone's app sent to the background)
    /// and lets it go on when it is back, from where it was. The browser's page holds its
    /// own audio, so on the web this does nothing.
    pub fn hold(&mut self, held: bool) {
        #[cfg(feature = "device")]
        if let Some(device) = &mut self.device {
            device.hold(held);
        }
        #[cfg(not(feature = "device"))]
        let _ = held;
    }

    /// Gives the output a sound under the name requests use. A name given twice keeps
    /// the later sound.
    pub fn add(&mut self, name: &str, clip: Clip) {
        #[cfg(feature = "device")]
        if let Some(device) = &mut self.device {
            device.add(name, &clip.data);
        }
        // The page decodes WAV files itself. An Ogg Vorbis file is decoded here, so that
        // it is the same samples in every browser, and handed over a part at a time,
        // once: a game that starts again adds the sounds it had.
        #[cfg(all(feature = "web", feature = "ogg"))]
        if let Some(file) =
            clip.file.as_ref().filter(|file| !self.given.contains(&(name.to_owned(), (*file).clone())))
        {
            ogg::pour(file.clone(), |rate, channels, moments, at, part| {
                frost_platform::give_page(&format!("pcm\t{rate}\t{channels}\t{moments}\t{at}\t{name}"), part);
            });
            self.given.retain(|(known, _)| known != name);
            self.given.push((name.to_owned(), file.clone()));
        }
        // A WAV sound that was on its way and is here, taken in by the engine, which held it
        // to the export's SHA-256: only now may the page decode its own copy.
        #[cfg(feature = "web")]
        if let Some(line) = arrived(&self.clips, name, &clip) {
            frost_platform::tell_page(&line);
        }
        self.clips.retain(|(known, _)| known != name);
        self.clips.push((name.to_owned(), clip));
    }

    /// Does what a request asks. A request that names a sound that was not added is
    /// dropped; whoever collects requests is the one to refuse it.
    pub fn play(&mut self, request: &SoundRequest) {
        let known = match request {
            SoundRequest::Play { name, .. }
            | SoundRequest::Music { name, .. }
            | SoundRequest::Loop { name, .. }
            | SoundRequest::Crossfade { name, .. } => self.clips.iter().any(|(known, _)| known == name),
            // Felt, not heard.
            SoundRequest::Haptic(..) => false,
            _ => true,
        };
        #[cfg(feature = "device")]
        if let Some(device) = self.device.as_mut().filter(|_| known) {
            device.play(request);
        }
        #[cfg(feature = "web")]
        if known {
            let rate = match request {
                SoundRequest::Loop { name, .. } => {
                    self.clips.iter().find(|(n, _)| n == name).map_or(48000, |(_, c)| c.rate())
                }
                _ => 48000,
            };
            frost_platform::tell_page(&told(request, rate));
        }
        #[cfg(not(any(feature = "device", feature = "web")))]
        let _ = known;
    }

    /// The requests that put sound in the state a game starts in.
    pub const HUSH: [SoundRequest; 6] = [
        SoundRequest::StopLoops,
        SoundRequest::StopMusic { seconds: 0.0 },
        SoundRequest::Volume(1.0),
        SoundRequest::EffectsVolume(1.0),
        SoundRequest::MusicVolume { volume: 1.0, seconds: 0.0 },
        SoundRequest::Mono(false),
    ];

    /// Stops the music, puts the master gain, the music's and the sounds' back to 1 and the
    /// two channels back as they are mixed: the state a game starts in.
    /// Sounds that are playing once play out.
    pub fn hush(&mut self) {
        #[cfg(any(feature = "device", feature = "web"))]
        for request in Self::HUSH {
            #[cfg(feature = "device")]
            if let Some(device) = &mut self.device {
                device.play(&request);
            }
            #[cfg(feature = "web")]
            frost_platform::tell_page(&told(&request, 48000));
        }
    }
}

/// What [`Audio::silent`] says of a sound device there is none of, or whose output could
/// not be opened.
#[cfg(any(feature = "device", test))]
fn no_device(reason: &str) -> String {
    format!("this machine gave no sound device ({reason})")
}

/// A request as the line the page's script reads: `sound`, what to do, the numbers, and
/// the name last, with tabs between.
#[cfg(any(feature = "web", test))]
fn told(request: &SoundRequest, rate: u32) -> String {
    match request {
        SoundRequest::Loop { id, name, state: s } => format!(
            "sound\tloop\t{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{name}",
            s.volume,
            s.pitch,
            s.pan,
            s.position / f64::from(rate),
            s.gain,
            s.times
        ),
        // The page has no filter yet: a loop's cut-off is not told.
        SoundRequest::SetLoop { id, volume, pitch, pan, .. } => {
            let n = |v: &Option<f32>| v.map(|v| v.to_string()).unwrap_or_default();
            format!("sound\tsetloop\t{id}\t{}\t{}\t{}", n(volume), n(pitch), n(pan))
        }
        SoundRequest::StopLoop(id) => format!("sound\tstoploop\t{id}"),
        SoundRequest::StopLoops => "sound\tstoploops".to_owned(),
        SoundRequest::Crossfade { name, volume, seconds } => {
            format!("sound\tcrossfade\t{volume}\t{seconds}\t{name}")
        }
        SoundRequest::Play { name, volume, pitch, pan, .. } => {
            format!("sound\tplay\t{volume}\t{pitch}\t{pan}\t{name}")
        }
        SoundRequest::Music { name, volume } => format!("sound\tmusic\t{volume}\t{name}"),
        SoundRequest::StopMusic { seconds } => format!("sound\tstop\t{seconds}"),
        SoundRequest::Volume(volume) => format!("sound\tvolume\t{volume}"),
        SoundRequest::EffectsVolume(volume) => format!("sound\teffects\t{volume}"),
        SoundRequest::Mono(on) => format!("sound\tmono\t{}", u8::from(*on)),
        SoundRequest::Haptic(..) => unreachable!("let go of by `Audio::play`"),
        SoundRequest::PauseMusic => "sound\tpause".to_owned(),
        SoundRequest::ResumeMusic => "sound\tresume".to_owned(),
        SoundRequest::MusicVolume { volume, seconds } => format!("sound\tfade\t{volume}\t{seconds}"),
    }
}

/// The line that tells a page the WAV sound `name`, which `clips` has on its way, is here
/// as `clip`: the page decodes its own copy of the file only once told (`web/audio.js`).
/// None for one that was here already, or an Ogg file, whose samples the page is handed.
#[cfg(any(feature = "web", test))]
fn arrived(clips: &[(String, Clip)], name: &str, clip: &Clip) -> Option<String> {
    let waited = clips.iter().any(|(known, old)| known == name && !old.here());
    (waited && clip.here() && !clip.ogg()).then(|| format!("sound\there\t{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_told_of_a_wav_on_its_way_only_once_it_is_here() {
        let waiting = Clip::on_its_way(22050, 1, 2205, false).unwrap();
        let clips = vec![("hit.wav".to_owned(), waiting.clone())];
        let here = Clip::read(&tone()).unwrap();
        assert_eq!(arrived(&clips, "hit.wav", &here).as_deref(), Some("sound\there\thit.wav"));
        // Not a stand-in for a stand-in, nor a sound that was here, nor another's.
        assert_eq!(arrived(&clips, "hit.wav", &waiting), None);
        assert_eq!(arrived(&[("hit.wav".to_owned(), here.clone())], "hit.wav", &here), None);
        assert_eq!(arrived(&clips, "other.wav", &here), None);
    }

    /// A tenth of a second of a quiet 440 Hz tone, mono, 16 bits.
    fn tone() -> Vec<u8> {
        let samples =
            (0..2205).map(|at| ((at as f32 * 440.0 * std::f32::consts::TAU / 22050.0).sin() * 3000.0) as i16);
        let data: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
        wav::tests::file(1, 1, 22050, 16, &data)
    }

    #[test]
    fn a_device_that_cannot_be_opened_is_said_as_one_there_is_none_of() {
        assert_eq!(
            no_device("it has no output device"),
            "this machine gave no sound device (it has no output device)"
        );
        // An output that is opened and readied says nothing (or, on a machine with no
        // device or a build with none, says why at once and stays so).
        let mut audio = Audio::open();
        let before = audio.silent().map(str::to_owned);
        audio.add("tone", Clip::read(&tone()).unwrap());
        audio.ready();
        assert_eq!(audio.silent().map(str::to_owned), before, "a working output stays working");
    }

    #[test]
    fn a_clip_knows_its_length_and_a_bad_file_is_refused_with_no_device() {
        let clip = Clip::read(&tone()).unwrap();
        assert_eq!((clip.rate(), clip.channels()), (22050, 1));
        assert!((clip.seconds() - 0.1).abs() < 1e-6);
        assert_eq!(Clip::read(b"RIFFxxxxWAVE").unwrap_err().code(), "E0901");
    }

    #[test]
    fn the_output_opens_or_says_why_it_is_silent_and_takes_every_request_either_way() {
        let mut audio = Audio::open();
        match audio.silent() {
            Some(reason) => println!("SILENT the_output_opens: {reason}"),
            None => println!("OPEN the_output_opens: a sound output was opened"),
        }
        audio.add("tone.wav", Clip::read(&tone()).unwrap());
        // Nothing here is meant to be heard: every gain is 0.
        let requests = [
            SoundRequest::Volume(0.0),
            SoundRequest::Play { name: "tone.wav".into(), volume: 0.0, pitch: 2.0, pan: 0.0, player: None },
            SoundRequest::Play { name: "gone.wav".into(), volume: 0.0, pitch: 1.0, pan: 0.0, player: None },
            SoundRequest::Music { name: "tone.wav".into(), volume: 0.0 },
            SoundRequest::Music { name: "tone.wav".into(), volume: 0.0 },
            SoundRequest::StopMusic { seconds: 0.0 },
            SoundRequest::StopMusic { seconds: 0.5 },
        ];
        for request in &requests {
            audio.play(request);
        }
        audio.hush();
    }

    #[test]
    fn a_request_is_told_to_the_page_as_one_line_with_the_name_last() {
        let lines = [
            SoundRequest::Play {
                name: "sfx/hit one.wav".into(),
                volume: 0.25,
                pitch: 2.0,
                pan: 0.0,
                player: None,
            },
            SoundRequest::Music { name: "theme.wav".into(), volume: 1.0 },
            SoundRequest::StopMusic { seconds: 0.0 },
            SoundRequest::StopMusic { seconds: 2.5 },
            SoundRequest::Volume(0.5),
            SoundRequest::EffectsVolume(0.75),
            SoundRequest::Mono(true),
            SoundRequest::PauseMusic,
            SoundRequest::ResumeMusic,
            SoundRequest::MusicVolume { volume: 0.25, seconds: 1.5 },
        ]
        .map(|request| told(&request, 48000));
        assert_eq!(
            lines,
            [
                "sound\tplay\t0.25\t2\t0\tsfx/hit one.wav",
                "sound\tmusic\t1\ttheme.wav",
                "sound\tstop\t0",
                "sound\tstop\t2.5",
                "sound\tvolume\t0.5",
                "sound\teffects\t0.75",
                "sound\tmono\t1",
                "sound\tpause",
                "sound\tresume",
                "sound\tfade\t0.25\t1.5"
            ]
        );
    }
}
