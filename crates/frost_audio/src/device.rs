//! The machine's sound device, reached through `cpal`: the thin part. The mixer that
//! feeds it is in `mixer.rs`. No type of `cpal` leaves this file.

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use frost_core::SoundRequest;

use crate::mixer::{Data, Fresh, Handoff, Mixer};
use crate::orders::{Order, Orders};

impl Mixer {
    /// Fills `out` in the device's own kind of sample, a block of floats at a time.
    /// `block` holds a whole number of moments.
    pub(crate) fn fill_as<T: FromSample<f32> + cpal::Sample>(&mut self, block: &mut [f32], out: &mut [T]) {
        for out in out.chunks_mut(block.len()) {
            let block = &mut block[..out.len()];
            self.fill(block);
            for (out, sample) in out.iter_mut().zip(block.iter()) {
                *out = T::from_sample(*sample);
            }
        }
    }
}

/// How many samples the mixer makes at a time for a device that does not take them as
/// 32-bit floats: they are made here and written over in the device's own kind.
const BLOCK: usize = 4096;

/// The machine's default sound device: the thin part. It opens the device in the
/// device's own rate, channels and kind of sample, and lets the mixer fill it.
pub(crate) struct Device {
    orders: Arc<Orders>,
    /// The sounds, and the names orders are given by, in the mixer's table order.
    names: Vec<String>,
    table: Vec<Data>,
    /// What the mixer holds its sum under (`[sound] limit`), 0 for no limit.
    limit: f32,
    /// The table or the limit changed since the device was opened with them, or it was
    /// never opened.
    changed: bool,
    /// The open device and its moments a second. Sound stops when it is dropped. `None`
    /// until the sounds are first ready.
    stream: Option<(cpal::Stream, u32)>,
    /// Where the open device's mixer is handed the sounds when they change.
    handoff: Arc<Handoff>,
    /// The output is held ([`Device::hold`]): a stream opened now starts held.
    held: bool,
    /// How many times a stream was opened: once, whatever changes after.
    opened: u32,
}

impl Device {
    /// Finds the default output device. The error is the reason there is none. Its stream
    /// is opened at the first request, with the sounds given by then: a stream opened with
    /// none would be dropped and opened again at once (a click, and tens of milliseconds,
    /// on a phone as a game starts).
    pub(crate) fn open() -> Result<Self, String> {
        let device = cpal::default_host().default_output_device().ok_or("it has no output device")?;
        device.default_output_config().map_err(|error| error.to_string())?;
        let orders = Arc::new(Orders::new());
        Ok(Self {
            orders,
            names: Vec::new(),
            table: Vec::new(),
            limit: 0.0,
            changed: true,
            stream: None,
            handoff: Arc::default(),
            held: false,
            opened: 0,
        })
    }

    /// How many times a stream was opened.
    #[cfg(test)]
    pub(crate) fn opened(&self) -> u32 {
        self.opened
    }

    /// Gives the device a sound under a name, in place of the one it had by that name.
    pub(crate) fn add(&mut self, name: &str, data: &Data) {
        match self.names.iter().position(|known| known == name) {
            Some(at) if self.table[at] == *data => return,
            Some(at) => self.table[at] = data.clone(),
            None => {
                self.names.push(name.to_owned());
                self.table.push(data.clone());
            }
        }
        self.changed = true;
    }

    /// Has the mixer hold its sum under `limit` of full scale, 0 for no limit: handed
    /// over with the sounds, as another table is.
    pub(crate) fn limit(&mut self, limit: f32) {
        self.changed |= self.limit != limit;
        self.limit = limit;
    }

    /// Holds the stream (the app is away: a phone gives it no time) or lets it go on.
    /// What was playing goes on from where it was held.
    pub(crate) fn hold(&mut self, held: bool) {
        self.held = held;
        if let Some((stream, _)) = &self.stream {
            let _ = if held { stream.pause() } else { stream.play() };
        }
    }

    /// Opens the stream with the sounds given so far, when it never was: what a game does
    /// once its sounds are known, before its first step. When they changed since, the
    /// open stream's mixer is handed them (`mixer/handoff.rs`): the device is never opened
    /// again, so what plays on is not cut off. The error says why it could not be opened.
    pub(crate) fn ready(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.changed) {
            return Ok(());
        }
        if let Some((_, rate)) = &self.stream {
            self.handoff.give(Fresh::new(self.table.as_slice().into(), self.limit, *rate));
            return Ok(());
        }
        self.opened += 1;
        let (stream, rate) = stream(&self.orders, &self.handoff, &self.table, self.limit)?;
        if self.held {
            let _ = stream.pause();
        }
        self.stream = Some((stream, rate));
        Ok(())
    }

    /// Does what a request asks.
    pub(crate) fn play(&mut self, request: &SoundRequest) {
        let _ = self.ready();
        if let Some(order) = Order::of(request, &self.names) {
            // With no room the order is dropped: 512 are waiting, which is seconds of sound.
            self.orders.give(order);
        }
    }
}

/// Opens the default output device with a mixer over `table` and starts it. Gives the
/// stream and its moments a second.
fn stream(
    orders: &Arc<Orders>,
    handoff: &Arc<Handoff>,
    table: &[Data],
    limit: f32,
) -> Result<(cpal::Stream, u32), String> {
    let device = cpal::default_host().default_output_device().ok_or("it has no output device")?;
    let supported = device.default_output_config().map_err(|error| error.to_string())?;
    let config = supported.config();
    let rate = config.sample_rate;
    let mixer = Mixer::new(orders.clone(), table.into(), rate, usize::from(config.channels))
        .limited(limit)
        .handed(handoff.clone());
    let stream = match supported.sample_format() {
        SampleFormat::F32 => {
            let mut mixer = mixer;
            device.build_output_stream(config, move |out: &mut [f32], _| mixer.fill(out), |_| {}, None)
        }
        SampleFormat::I16 => converted::<i16>(&device, config, mixer),
        SampleFormat::U16 => converted::<u16>(&device, config, mixer),
        SampleFormat::I32 => converted::<i32>(&device, config, mixer),
        SampleFormat::U8 => converted::<u8>(&device, config, mixer),
        other => return Err(format!("its device takes {other} samples, which the engine does not make")),
    };
    let stream = stream.map_err(|error| error.to_string())?;
    stream.play().map_err(|error| error.to_string())?;
    Ok((stream, rate))
}

/// A stream for a device that takes another kind of sample than 32-bit floats: the
/// mixer fills a block of floats, made once, and each is written over in the device's kind.
fn converted<T: SizedSample + FromSample<f32> + 'static>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut mixer: Mixer,
) -> Result<cpal::Stream, cpal::Error> {
    // A whole number of moments, so a block never ends inside one.
    let mut block = vec![0.0; BLOCK - BLOCK % mixer.channels.max(1)];
    let fill = move |out: &mut [T], _: &cpal::OutputCallbackInfo| mixer.fill_as(&mut block, out);
    device.build_output_stream(config, fill, |_| {}, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_opens_one_stream_with_its_sounds_before_it_plays_and_a_reload_opens_none() {
        // What a starting game does: the output is found, its sounds given, then a reload
        // (a phone's insets applied before the first step) hushes it, then it plays.
        let Ok(mut device) = Device::open() else { return }; // a machine with no sound device
        assert_eq!(device.opened(), 0, "nothing is opened before a request");
        let beep = Data::whole(48000, 1, &[0.0; 64]);
        device.add("beep", &beep);
        device.hold(true);
        device.ready().unwrap();
        assert_eq!(device.opened(), 1, "ready once the sounds are known, before a step");
        device.play(&frost_core::SoundRequest::StopMusic { seconds: 0.0 });
        assert_eq!(device.opened(), 1, "the first request opens nothing more");
        device.add("beep", &beep);
        device.play(&frost_core::SoundRequest::StopMusic { seconds: 0.0 });
        device.hold(false);
        device.play(&frost_core::SoundRequest::Play {
            name: "beep".into(),
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            player: None,
        });
        assert_eq!(device.opened(), 1, "the same sounds again open nothing");
        device.add("boop", &Data::whole(48000, 1, &[0.0; 32]));
        device.ready().unwrap();
        device.limit(0.8);
        device.ready().unwrap();
        assert_eq!(device.opened(), 1, "new sounds and a new limit are handed to the open stream");
    }

    #[test]
    fn a_device_that_takes_whole_numbers_is_given_them_block_after_block() {
        let orders = Arc::new(Orders::new());
        let table = [Data::whole(48000, 1, &[0.5, -0.5, 1.0, -1.0, 0.0, 0.25])];
        let mut mixer = Mixer::new(orders.clone(), table.into(), 48000, 2);
        orders.give(Order::Play(0, 1.0, 1.0, 0.0));
        // A block of two moments, so six moments take three blocks.
        let (mut block, mut signed) = ([0.0; 4], [7i16; 12]);
        mixer.fill_as(&mut block, &mut signed);
        assert_eq!(signed, [16384, 16384, -16384, -16384, 32767, 32767, -32768, -32768, 0, 0, 8192, 8192]);

        orders.give(Order::Play(0, 1.0, 1.0, 0.0));
        let mut unsigned = [7u16; 8];
        mixer.fill_as(&mut block, &mut unsigned);
        assert_eq!(unsigned, [49152, 49152, 16384, 16384, 65535, 65535, 0, 0], "silence is the middle");
    }

    #[test]
    fn the_device_keeps_a_sound_it_already_has_and_notes_one_that_changed() {
        // No device is opened here: only the table the next one would be opened with.
        let mut device = Device {
            orders: Arc::new(Orders::new()),
            names: Vec::new(),
            table: Vec::new(),
            limit: 0.0,
            changed: false,
            stream: None,
            handoff: Arc::default(),
            held: false,
            opened: 0,
        };
        let sound = |sample: f32| Data::whole(8000, 1, &[sample]);
        device.add("a.wav", &sound(0.5));
        assert!(std::mem::take(&mut device.changed));
        device.add("a.wav", &sound(0.5));
        assert!(!device.changed, "the same sound again changes nothing");
        device.add("a.wav", &sound(0.25));
        device.add("b.wav", &sound(0.5));
        assert!(device.changed);
        assert_eq!(
            (device.names.as_slice(), device.table[0].clone()),
            (["a.wav".to_owned(), "b.wav".to_owned()].as_slice(), sound(0.25))
        );
    }
}
