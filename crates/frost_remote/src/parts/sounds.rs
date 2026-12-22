//! The game's sounds: the files the project lists, read, and what gameplay asked to be
//! heard. Playing them is the session's (`sound.rs`), which may have no output at all.

use std::path::Path;

use frost_core::SoundRequest;

use crate::error::RemoteError;

/// A sound longer than this many seconds is warned of in a game meant for a browser.
#[cfg(feature = "audio")]
const WEB_SECONDS: f32 = 180.0;

/// The game's sounds: what was loaded, and what gameplay asked to be heard and nobody
/// has taken yet. Playing them is the session's, which may have no output at all.
pub(crate) struct Sounds {
    /// The sounds' names, as the project lists them.
    pub(crate) names: Vec<String>,
    /// The sounds, read and ready, in the order of `names`.
    #[cfg(feature = "audio")]
    pub(crate) clips: Vec<frost_audio::Clip>,
    /// Requests with the step each was made in (0 for one made while loading).
    pub(crate) asked: Vec<(u64, SoundRequest)>,
    /// What the sum of everything heard is held under (`[sound] limit`), 0 for no limit.
    #[cfg(feature = "audio")]
    pub(crate) limit: f32,
    /// The sounds on their way a step has asked for, each said once.
    #[cfg(feature = "audio")]
    told: Vec<String>,
}

impl Sounds {
    pub(crate) fn new() -> Self {
        Self {
            names: Vec::new(),
            #[cfg(feature = "audio")]
            clips: Vec::new(),
            asked: Vec::new(),
            #[cfg(feature = "audio")]
            limit: 0.0,
            #[cfg(feature = "audio")]
            told: Vec::new(),
        }
    }

    /// Reads a sound file the project lists under `name`.
    pub(crate) fn load(&mut self, name: &str, file: &Path, wav: &[u8]) -> Result<(), RemoteError> {
        #[cfg(feature = "audio")]
        {
            let clip = frost_audio::Clip::read(wav).map_err(|error| RemoteError::Sound {
                path: file.to_owned(),
                code: error.code(),
                about: error.about(),
            })?;
            self.names.push(name.to_owned());
            self.clips.push(clip);
            Ok(())
        }
        #[cfg(not(feature = "audio"))]
        {
            let _ = (file, wav);
            Err(RemoteError::NoAudio { sound: name.to_owned() })
        }
    }

    /// Keeps the sound `name`, whose file is on its way (`later.rs`), by what its file
    /// says of it (rate, channels, length in moments, Ogg Vorbis or not): refused or
    /// allowed as the file will be, heard as nothing until it is read in its place
    /// ([`Self::swap`], as a saved sound is).
    pub(crate) fn on_its_way(
        &mut self,
        name: &str,
        file: &Path,
        (rate, channels, moments, ogg): (u32, u16, usize, bool),
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "audio")]
        {
            let clip = frost_audio::Clip::on_its_way(rate, channels, moments, ogg).map_err(|error| {
                RemoteError::Sound { path: file.to_owned(), code: error.code(), about: error.about() }
            })?;
            self.names.push(name.to_owned());
            self.clips.push(clip);
            Ok(())
        }
        #[cfg(not(feature = "audio"))]
        {
            let _ = (file, rate, channels, moments, ogg);
            Err(RemoteError::NoAudio { sound: name.to_owned() })
        }
    }

    /// Reads sound `at` again from its file, saved while the game runs. `None` when the
    /// new one would be played another way (one long enough to be streamed, or one no
    /// longer so: `sound.play` of it is refused or allowed), which the game is loaded
    /// again for, so it is refused or allowed from its first step as on every machine.
    pub(crate) fn swap(&mut self, at: usize, file: &Path, wav: &[u8]) -> Option<Result<(), RemoteError>> {
        #[cfg(feature = "audio")]
        {
            let clip = match frost_audio::Clip::read(wav) {
                Ok(clip) => clip,
                Err(error) => {
                    let (code, about) = (error.code(), error.about());
                    return Some(Err(RemoteError::Sound { path: file.to_owned(), code, about }));
                }
            };
            if clip.streamed() != self.clips[at].streamed() {
                return None;
            }
            self.clips[at] = clip;
            Some(Ok(()))
        }
        #[cfg(not(feature = "audio"))]
        {
            let _ = (at, file, wav);
            None
        }
    }

    /// Whether any of the sounds is an Ogg Vorbis file.
    pub(crate) fn ogg(&self) -> bool {
        #[cfg(feature = "audio")]
        return self.clips.iter().any(|clip| clip.ogg());
        #[cfg(not(feature = "audio"))]
        false
    }

    /// What is probably a mistake in the sounds of a game meant for a browser: one
    /// longer than [`WEB_SECONDS`], each as its place in `names` and a warning that
    /// starts with its code. A page decodes every sound whole before the game starts
    /// (the engine does, for an Ogg file), and holds it as 32-bit numbers.
    pub(crate) fn long_for_web(&self) -> Vec<(usize, String)> {
        #[cfg(feature = "audio")]
        return self
            .clips
            .iter()
            .enumerate()
            .filter(|(_, clip)| clip.seconds() > WEB_SECONDS)
            .map(|(at, clip)| {
                let megabytes = clip.seconds() * clip.rate() as f32 * f32::from(clip.channels()) * 4.0 / 1e6;
                let (minutes, seconds) = (clip.seconds() as u32 / 60, clip.seconds() as u32 % 60);
                (at, format!(
                    "W0437 {}: this sound is {minutes} min {seconds} s long, and the project has a `[web]` table. In a browser every sound is decoded whole when the game loads, and this one is about {megabytes:.0} MB of the tab's memory (21 MB for a minute of stereo at 44,100). A desktop streams it and is not affected. Keep a track for the web under 3 minutes: loop a shorter one, or save it in mono or at 22,050 samples a second, which halves it.",
                    self.names[at]
                ))
            })
            .collect();
        #[cfg(not(feature = "audio"))]
        Vec::new()
    }

    /// Notes what gameplay asked for in `step`. A request for a sound that was not
    /// loaded, or to play over others one that can only be the music, is refused, on every machine alike, whether or not anything is heard.
    pub(crate) fn ask(&mut self, requests: Vec<SoundRequest>, step: u64) -> Result<(), RemoteError> {
        for request in requests {
            if let SoundRequest::Play { name, .. }
            | SoundRequest::Music { name, .. }
            | SoundRequest::Loop { name, .. }
            | SoundRequest::Crossfade { name, .. } = &request
            {
                if !self.names.contains(name) {
                    return Err(RemoteError::NoSound { sound: name.clone(), loaded: self.names.clone() });
                }
            }
            // A sound on its way plays nothing: said once, the first time a step asks for it.
            #[cfg(feature = "audio")]
            if let SoundRequest::Play { name, .. }
            | SoundRequest::Music { name, .. }
            | SoundRequest::Loop { name, .. }
            | SoundRequest::Crossfade { name, .. } = &request
            {
                let at = self.names.iter().position(|known| known == name);
                if at.is_some_and(|at| !self.clips[at].here()) && !self.told.contains(name) {
                    println!("{name} has not arrived yet: it plays nothing until it does");
                    self.told.push(name.clone());
                }
            }
            #[cfg(feature = "audio")]
            if let SoundRequest::Play { name, .. } | SoundRequest::Loop { name, .. } = &request {
                let clip = self.names.iter().position(|known| known == name).map(|at| &self.clips[at]);
                if let Some(clip) = clip.filter(|clip| clip.streamed()) {
                    return Err(RemoteError::Streamed {
                        sound: name.clone(),
                        seconds: clip.seconds() as u32,
                    });
                }
            }
            self.asked.push((step, request));
        }
        Ok(())
    }
}
