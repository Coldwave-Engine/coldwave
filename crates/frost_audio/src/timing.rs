//! A measurement, not a check: what streamed music costs in the sound device's own
//! thread on this machine. It opens the default device, so it runs only when asked:
//!
//! ```text
//! cargo test --release -p frost_audio --features device,ogg -- --ignored --nocapture streamed_music_costs
//! ```
//!
//! Nothing is meant to be heard: the track plays 60 dB down. This is the one place
//! outside `device.rs` that names `cpal`, to put a clock around the mixer in the
//! thread a game's sound is made in.

use std::sync::mpsc::sync_channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::mixer::{Data, Mixer};
use crate::ogg::Stream;
use crate::orders::{Order, Orders};

/// The middle, the 99th of a hundred and the longest of some times, in microseconds.
fn spread(mut times: Vec<Duration>) -> (f64, f64, f64) {
    times.sort();
    let at = |part: usize| times[(times.len() - 1) * part / 100].as_secs_f64() * 1e6;
    (at(50), at(99), at(100))
}

#[test]
#[ignore = "opens the sound device and takes thirteen seconds: a measurement, run by hand"]
fn streamed_music_costs_this_much_of_a_device_callback() {
    let file: Arc<[u8]> = include_bytes!("../../../fixtures/music/theme.ogg").as_slice().into();
    let Some(device) = cpal::default_host().default_output_device() else {
        println!("SKIPPED streamed_music_costs: this machine has no sound device");
        return;
    };
    let supported = device.default_output_config().unwrap();
    if supported.sample_format() != cpal::SampleFormat::F32 {
        println!("SKIPPED streamed_music_costs: the device takes {} samples", supported.sample_format());
        return;
    }
    let config = supported.config();
    let (rate, channels) = (config.sample_rate, usize::from(config.channels));
    let orders = Arc::new(Orders::new());
    let table = [Data::stream(44100, 2, file.clone())];
    let mut mixer = Mixer::new(orders.clone(), table.as_slice().into(), rate, channels);
    orders.give(Order::Music(0, 0.001));
    // A second decoder of the same file, asked for one whole chunk in every callback:
    // the decode alone, in the device's thread.
    let mut stream = Stream::open(file).unwrap();
    let mut next = 0;
    // Room for every callback of the run, made before the device asks for anything.
    let (times, taken) = sync_channel::<(usize, Duration, Duration)>(1 << 16);
    let callback = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
        let started = Instant::now();
        mixer.fill(out);
        let filled = started.elapsed();
        let started = Instant::now();
        stream.pair(next);
        let decoded = started.elapsed();
        next += 2047;
        let _ = times.try_send((out.len() / channels, filled, decoded));
    };
    let playing = device.build_output_stream(config, callback, |_| {}, None).unwrap();
    playing.play().unwrap();
    // The track is eleven seconds: long enough to go round once.
    std::thread::sleep(Duration::from_secs(13));
    drop(playing);

    let all: Vec<_> = taken.try_iter().collect();
    let moments: Vec<usize> = all.iter().map(|(moments, ..)| *moments).collect();
    let (least, most) = (*moments.iter().min().unwrap(), *moments.iter().max().unwrap());
    let budget = least as f64 / f64::from(rate) * 1e6;
    println!(
        "device: {rate} moments a second, {channels} channels, {} callbacks of {least} to {most} moments",
        all.len()
    );
    println!("budget: {budget:.0} us, the time the smallest callback's moments last");
    let (median, ninety_nine, worst) = spread(all.iter().map(|(_, _, decoded)| *decoded).collect());
    println!(
        "decode of one chunk of 2,048 moments: median {median:.0} us, 99th {ninety_nine:.0} us, worst {worst:.0} us ({:.1}% of the budget)",
        worst / budget * 100.0
    );
    let (median, ninety_nine, worst) = spread(all.iter().map(|(_, filled, _)| *filled).collect());
    println!(
        "the mixer's whole callback (it decodes a chunk in about one of {:.1}): median {median:.0} us, 99th {ninety_nine:.0} us, worst {worst:.0} us ({:.1}% of the budget)",
        2047.0 * f64::from(rate) / 44100.0 / least as f64,
        worst / budget * 100.0
    );
}
