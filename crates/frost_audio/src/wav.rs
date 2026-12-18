//! Reading a WAV file: uncompressed samples in a RIFF container.
//!
//! The kinds accepted are the ones every browser decodes too, so a sound that loads here
//! plays on the web: PCM of 8, 16 or 24 bits and 32-bit float, mono or stereo, at 8000 to
//! 96000 samples a second.

use crate::error::AudioError;

/// A decoded sound: samples from -1 to 1, the channels of each moment side by side.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wav {
    /// Samples of one channel in a second.
    pub(crate) rate: u32,
    /// 1 or 2.
    pub(crate) channels: u16,
    pub(crate) samples: Vec<f32>,
}

const PCM: u16 = 1;
const FLOAT: u16 = 3;
/// The format tag that says the real one is in the extension.
const EXTENSIBLE: u16 = 0xfffe;

pub(crate) fn decode(file: &[u8]) -> Result<Wav, AudioError> {
    let not = |reason: &str| AudioError::NotWav { reason: reason.to_owned() };
    let unsupported = |holds: String| AudioError::Unsupported { holds };
    if file.len() < 12 || &file[..4] != b"RIFF" || &file[8..12] != b"WAVE" {
        return Err(not("it does not start as a WAV file does"));
    }
    let number = |bytes: &[u8]| bytes.iter().rev().fold(0u32, |sum, byte| sum << 8 | u32::from(*byte));
    let (mut format, mut data) = (None, None);
    let mut rest = &file[12..];
    while rest.len() >= 8 {
        let length = number(&rest[4..8]) as usize;
        let body = rest.get(8..8 + length).ok_or_else(|| not("it ends in the middle of a part"))?;
        match &rest[..4] {
            b"fmt " => format = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        // Parts are padded to an even length.
        rest = rest.get(8 + length + length % 2..).unwrap_or(&[]);
    }
    let format = format.filter(|format| format.len() >= 16).ok_or_else(|| not("it has no format part"))?;
    let data = data.ok_or_else(|| not("it has no samples"))?;

    let mut kind = number(&format[0..2]) as u16;
    let (channels, rate, bits) =
        (number(&format[2..4]) as u16, number(&format[4..8]), number(&format[14..16]));
    if kind == EXTENSIBLE && format.len() >= 26 {
        kind = number(&format[24..26]) as u16;
    }
    if !matches!((kind, bits), (PCM, 8 | 16 | 24) | (FLOAT, 32)) {
        let name = match kind {
            PCM => "PCM".to_owned(),
            FLOAT => "float".to_owned(),
            other => format!("compressed (format {other})"),
        };
        return Err(unsupported(format!("{bits}-bit {name} samples")));
    }
    if !(1..=2).contains(&channels) {
        return Err(unsupported(format!("{channels} channels")));
    }
    if !(8000..=96000).contains(&rate) {
        return Err(unsupported(format!("{rate} samples a second")));
    }
    let width = bits as usize / 8;
    let whole = data.len() - data.len() % (width * usize::from(channels));
    let samples = data[..whole]
        .chunks_exact(width)
        .map(|sample| match (kind, width) {
            // 8-bit samples are unsigned, around 128.
            (PCM, 1) => (f32::from(sample[0]) - 128.0) / 128.0,
            (PCM, 2) => f32::from(i16::from_le_bytes([sample[0], sample[1]])) / 32768.0,
            (PCM, _) => (i32::from_le_bytes([0, sample[0], sample[1], sample[2]]) >> 8) as f32 / 8_388_608.0,
            _ => f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]).clamp(-1.0, 1.0),
        })
        .collect();
    Ok(Wav { rate, channels, samples })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A WAV file of the given kind with these sample bytes.
    pub(crate) fn file(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let mut file = b"RIFF".to_vec();
        file.extend((36 + data.len() as u32).to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16u32.to_le_bytes());
        file.extend(kind.to_le_bytes());
        file.extend(channels.to_le_bytes());
        file.extend(rate.to_le_bytes());
        let block = channels * bits / 8;
        file.extend((rate * u32::from(block)).to_le_bytes());
        file.extend(block.to_le_bytes());
        file.extend(bits.to_le_bytes());
        file.extend(b"data");
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(data);
        file
    }

    #[test]
    fn every_kind_of_sample_comes_out_from_minus_one_to_one() {
        let sixteen: Vec<u8> = [0i16, 16384, -32768, 32767].iter().flat_map(|x| x.to_le_bytes()).collect();
        let wav = decode(&file(PCM, 2, 44100, 16, &sixteen)).unwrap();
        assert_eq!((wav.rate, wav.channels), (44100, 2));
        assert_eq!(wav.samples, [0.0, 0.5, -1.0, 32767.0 / 32768.0]);

        assert_eq!(
            decode(&file(PCM, 1, 8000, 8, &[128, 0, 255, 192])).unwrap().samples,
            [0.0, -1.0, 127.0 / 128.0, 0.5]
        );
        let twenty_four = [0, 0, 0x40, 0, 0, 0x80, 0xff, 0xff, 0x7f];
        let wav = decode(&file(PCM, 1, 48000, 24, &twenty_four)).unwrap();
        assert_eq!(wav.samples, [0.5, -1.0, 8_388_607.0 / 8_388_608.0]);
        let floats: Vec<u8> = [0.25f32, -3.0].iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(
            decode(&file(FLOAT, 1, 96000, 32, &floats)).unwrap().samples,
            [0.25, -1.0],
            "held to the range"
        );
    }

    #[test]
    fn other_parts_are_skipped_and_half_a_moment_at_the_end_is_dropped() {
        let mut wav = file(PCM, 2, 22050, 16, &[1, 0, 2, 0, 3, 0]);
        // An odd-sized LIST part, with its padding byte, before the format.
        wav.splice(12..12, b"LIST\x03\0\0\0abc\0".iter().copied());
        let wav = decode(&wav).unwrap();
        assert_eq!(wav.samples.len(), 2, "one whole moment of two channels");
    }

    #[test]
    fn what_cannot_be_played_says_why() {
        let cases: [(Vec<u8>, &str); 8] = [
            (
                b"OggS\0\x02".to_vec(),
                "E0901: it is not a WAV file that can be read: it does not start as a WAV file does.",
            ),
            (
                b"RIFF\x04\0\0\0WAVE".to_vec(),
                "E0901: it is not a WAV file that can be read: it has no format part.",
            ),
            (
                file(PCM, 1, 44100, 16, &[0; 4])[..46].to_vec(),
                "E0901: it is not a WAV file that can be read: it ends in the middle of a part.",
            ),
            (
                file(PCM, 1, 44100, 16, &[])[..36].to_vec(),
                "E0901: it is not a WAV file that can be read: it has no samples.",
            ),
            (
                file(85, 2, 44100, 16, &[]),
                "E0902: it holds 16-bit compressed (format 85) samples, which the engine does not play.",
            ),
            (file(PCM, 1, 44100, 32, &[]), "E0902: it holds 32-bit PCM samples"),
            (file(PCM, 6, 44100, 16, &[]), "E0902: it holds 6 channels"),
            (file(PCM, 1, 4000, 16, &[]), "E0902: it holds 4000 samples a second"),
        ];
        for (bytes, says) in cases {
            let message = decode(&bytes).unwrap_err().to_string();
            assert!(message.starts_with(says), "{message}");
        }
    }
}
