//! What `frost film` hands ffmpeg: a process for each segment, its frames written raw
//! (RGB, eight bits) to its standard input by a thread of its own, so encoding goes on
//! while the card draws; then each film's segments joined with no new encoding and the
//! sound laid under them. ffmpeg is someone else's program, found and named, never linked
//! or installed: `FROST_FFMPEG`, else `ffmpeg` on PATH.

use frost_platform::slashed;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::JoinHandle;

/// The ffmpeg this machine has, or the sentence that says how to get one (`E0592`).
pub(super) fn ffmpeg() -> Result<PathBuf, String> {
    if let Some(named) = std::env::var_os("FROST_FFMPEG") {
        let named = PathBuf::from(named);
        return match named.is_file() {
            true => Ok(named),
            false => Err(format!("E0592: FROST_FFMPEG names {}, and there is no program there. Name ffmpeg's program, or leave FROST_FFMPEG out to use the one on PATH.", slashed(&named))),
        };
    }
    crate::export::mobile::on_path("ffmpeg").ok_or_else(|| {
        "E0592: `frost film` encodes with ffmpeg, and there is none on PATH. Install it (macOS: `brew install ffmpeg`; Debian and Ubuntu: `sudo apt install ffmpeg`; Windows: `winget install ffmpeg`) or name it with FROST_FFMPEG. `--frames` writes the pictures as PNG files instead, and needs nothing.".to_owned()
    })
}

/// ffmpeg's first line: its version, for `film.txt`.
pub(super) fn version(ffmpeg: &Path) -> String {
    let said = Command::new(ffmpeg)
        .arg("-version")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned());
    said.unwrap_or_default().lines().next().unwrap_or("ffmpeg (no version said)").to_owned()
}

/// How the pictures are encoded: `x264` (libx264, the same bits on every machine),
/// `videotoolbox` (a Mac's hardware H.264) or `prores` (ProRes 4444, a master to edit).
pub(super) fn codec_args(codec: &str) -> Vec<&'static str> {
    match codec {
        "videotoolbox" => vec!["-c:v", "h264_videotoolbox", "-q:v", "80", "-pix_fmt", "yuv420p"],
        "prores" => vec!["-c:v", "prores_ks", "-profile:v", "4", "-pix_fmt", "yuva444p10le"],
        _ => vec!["-c:v", "libx264", "-preset", "fast", "-crf", "14", "-pix_fmt", "yuv420p"],
    }
}

/// The file a codec's film is written in: ProRes in a QuickTime file, H.264 in MP4.
pub(super) fn extension(codec: &str) -> &'static str {
    match codec {
        "prores" => "mov",
        _ => "mp4",
    }
}

/// A segment's encoder: ffmpeg, and the thread that writes it each frame.
pub(super) struct Encoder {
    frames: Option<SyncSender<Vec<u8>>>,
    writer: Option<JoinHandle<std::io::Result<()>>>,
    /// What ffmpeg says, read as it says it, so a full pipe never stops it.
    said: Option<JoinHandle<String>>,
    child: Child,
    pub(super) file: PathBuf,
}

impl Encoder {
    /// Starts ffmpeg writing `file` from raw frames of `size` at `fps`.
    pub(super) fn start(
        ffmpeg: &Path,
        file: &Path,
        size: (u32, u32),
        fps: f64,
        codec: &str,
    ) -> Result<Self, String> {
        let mut child = Command::new(ffmpeg)
            .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s"])
            .arg(format!("{}x{}", size.0, size.1))
            .arg("-r")
            .arg(fps.to_string())
            .args(["-i", "-"])
            .args(codec_args(codec))
            .args(["-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-an"])
            .arg(file)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("ffmpeg ({}) did not start: {error}", slashed(ffmpeg)))?;
        let mut err = child.stderr.take().expect("piped");
        let said = std::thread::spawn(move || {
            let mut said = String::new();
            let _ = std::io::Read::read_to_string(&mut err, &mut said);
            said
        });
        let mut input = child.stdin.take().expect("piped");
        let (frames, taken) = sync_channel::<Vec<u8>>(2);
        let writer = std::thread::spawn(move || -> std::io::Result<()> {
            for frame in taken {
                input.write_all(&frame)?;
            }
            Ok(())
        });
        Ok(Self {
            frames: Some(frames),
            writer: Some(writer),
            said: Some(said),
            child,
            file: file.to_owned(),
        })
    }

    /// Hands it the next frame; waits only while two are still being written.
    pub(super) fn frame(&mut self, rgb: Vec<u8>) -> Result<(), String> {
        let sender = self.frames.as_ref().expect("not finished");
        if sender.send(rgb).is_err() {
            return Err(self.failed());
        }
        Ok(())
    }

    /// Ends its input and waits for the file.
    pub(super) fn finish(mut self) -> Result<PathBuf, String> {
        self.frames = None;
        let wrote =
            self.writer.take().expect("once").join().map_err(|_| "the frame writer stopped".to_owned())?;
        let status = self.child.wait().map_err(|error| error.to_string())?;
        if wrote.is_err() || !status.success() {
            return Err(self.failed());
        }
        let _ = self.said.take().map(JoinHandle::join);
        Ok(self.file)
    }

    fn failed(&mut self) -> String {
        self.frames = None;
        let _ = self.child.wait();
        let said = self.said.take().and_then(|said| said.join().ok()).unwrap_or_default();
        format!("E0594: ffmpeg could not write {}: {}", slashed(&self.file), said.trim())
    }
}

/// Joins `parts` (each a segment, the same size and codec) with no new encoding and lays
/// `sound` (a WAV file) under them, into `out`.
pub(super) fn join(ffmpeg: &Path, parts: &[PathBuf], sound: Option<&Path>, out: &Path) -> Result<(), String> {
    let list = out.with_extension("parts.txt");
    let lines: String =
        parts.iter().map(|part| format!("file '{}'\n", slashed(part).replace('\'', "'\\''"))).collect();
    std::fs::write(&list, lines).map_err(|error| format!("{}: {error}", slashed(&list)))?;
    let mut command = Command::new(ffmpeg);
    command.args(["-v", "error", "-y", "-f", "concat", "-safe", "0", "-i"]).arg(&list);
    if let Some(sound) = sound {
        command.arg("-i").arg(sound).args(["-c:a", "aac", "-b:a", "192k"]);
    }
    command.args(["-c:v", "copy", "-movflags", "+faststart"]).arg(out);
    let done = command.output().map_err(|error| error.to_string())?;
    let _ = std::fs::remove_file(&list);
    match done.status.success() {
        true => Ok(()),
        false => Err(format!(
            "E0594: ffmpeg could not write {}: {}",
            slashed(out),
            String::from_utf8_lossy(&done.stderr).trim()
        )),
    }
}

/// 48,000 moments a second, two channels of 16 bits: the tape's (`frost_audio::Tape`).
const RATE: f64 = 48_000.0;

/// One film's sound: for each segment, the tape's stretch under it at rate 1, silence
/// under a hold or a slowed cut (a cut's sound is never stretched), each with 20 ms fades
/// at its edges so no cut clicks, at `volume`. `segments` is `(from step, rate 1, frames)`.
pub(super) fn sound(tape: &[u8], segments: &[(f64, bool, u32)], fps: f64, volume: f32) -> Vec<u8> {
    let samples: Vec<[i16; 2]> = tape
        .get(44..)
        .unwrap_or(&[])
        .as_chunks::<4>()
        .0
        .iter()
        .map(|m| [i16::from_le_bytes([m[0], m[1]]), i16::from_le_bytes([m[2], m[3]])])
        .collect();
    let fade = (RATE * 0.02) as usize;
    let mut out: Vec<[i16; 2]> = Vec::new();
    for &(from, heard, frames) in segments {
        let length = (f64::from(frames) * RATE / fps).round() as usize;
        let first = (from * RATE / 60.0).round() as usize;
        for at in 0..length {
            let edge = at.min(length - 1 - at).min(fade) as f32 / fade.max(1) as f32;
            let sample = if heard { samples.get(first + at).copied().unwrap_or([0, 0]) } else { [0, 0] };
            out.push(
                sample
                    .map(|n| (f32::from(n) * volume * edge.min(1.0)).round().clamp(-32768.0, 32767.0) as i16),
            );
        }
    }
    let length = (out.len() * 4) as u32;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + length).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 4).to_le_bytes());
    file.extend(b"\x04\0\x10\0data");
    file.extend(length.to_le_bytes());
    out.iter().for_each(|m| m.iter().for_each(|n| file.extend(n.to_le_bytes())));
    file
}

#[cfg(test)]
mod tests {
    use super::sound;

    /// A cut at rate 1 takes the tape's stretch under it; a hold is silent; the edges fade.
    #[test]
    fn each_cut_takes_the_sound_under_it() {
        let mut tape = vec![0u8; 44];
        for at in 0..48_000u32 {
            let n = (at % 1000) as i16;
            tape.extend(n.to_le_bytes());
            tape.extend(n.to_le_bytes());
        }
        // Steps 30 to 45 at 60 frames a second: 15 frames, a quarter of a second.
        let wav = sound(&tape, &[(30.0, true, 15), (0.0, false, 6)], 60.0, 1.0);
        let samples: Vec<i16> =
            wav[44..].as_chunks::<4>().0.iter().map(|m| i16::from_le_bytes([m[0], m[1]])).collect();
        assert_eq!(samples.len(), 12_000 + 4_800);
        // Past the fade: moment 24,000 + 5,123 of the tape.
        assert_eq!(samples[5_123], ((24_000 + 5_123) % 1000) as i16);
        assert_eq!(samples[0], 0, "faded in");
        assert!(samples[12_000..].iter().all(|n| *n == 0), "a hold is silent");
    }
}
