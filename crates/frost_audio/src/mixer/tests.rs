//! Tests of the mixer in `mixer.rs`: what it makes of orders, sample for sample.

use super::*;

/// A mixer with stereo output at 48000 moments a second over one mono sound of these
/// samples at the same rate, which is sound 0, and the way to give it orders.
fn mixer(samples: &[f32]) -> (Arc<Orders>, Mixer) {
    mixer_of(&[Data { rate: 48000, channels: 1, samples: samples.into(), file: None }], 2)
}

fn mixer_of(table: &[Data], channels: usize) -> (Arc<Orders>, Mixer) {
    let orders = Arc::new(Orders::new());
    (orders.clone(), Mixer::new(orders, table.into(), 48000, channels))
}

fn filled(mixer: &mut Mixer, moments: usize) -> Vec<f32> {
    let mut out = vec![9.0; moments * mixer.channels];
    mixer.fill(&mut out);
    out
}

/// The left side only.
fn left(mixer: &mut Mixer, moments: usize) -> Vec<f32> {
    filled(mixer, moments).iter().step_by(2).copied().collect()
}

#[test]
fn a_sound_plays_once_at_its_gain_on_both_sides_and_then_there_is_silence() {
    let (orders, mut mixer) = mixer(&[0.5, -0.5, 0.25]);
    assert_eq!(filled(&mut mixer, 2), [0.0; 4], "nothing was asked for");
    orders.give(Order::Play(0, 0.5, 1.0, 0.0));
    orders.give(Order::Play(1, 1.0, 1.0, 0.0));
    assert_eq!(
        filled(&mut mixer, 5),
        [0.25, 0.25, -0.25, -0.25, 0.125, 0.125, 0.0, 0.0, 0.0, 0.0],
        "and a sound the table does not have is nothing"
    );
    assert!(mixer.voices.is_empty(), "a sound that played out is let go");
}

#[test]
fn a_sound_past_four_of_its_kind_or_thirty_two_in_all_takes_the_place_of_the_quietest_oldest() {
    let long = Data { rate: 48000, channels: 1, samples: vec![0.1; 48000].into(), file: None };
    let table: Vec<Data> = vec![long; 40];
    let (orders, mut mixer) = mixer_of(&table, 2);
    let heard = |mixer: &Mixer| -> Vec<(usize, f32)> {
        mixer
            .voices
            .iter()
            .filter(|voice| voice.target > 0.0)
            .map(|voice| (voice.clip, voice.target))
            .collect()
    };
    // Four of one sound, and a fifth: the quietest goes, the older of two as quiet.
    for gain in [0.5, 0.25, 0.25, 0.75, 1.0] {
        orders.give(Order::Play(0, gain, 1.0, 0.0));
    }
    let eased = left(&mut mixer, 1000);
    assert_eq!(heard(&mixer), [(0, 0.5), (0, 0.25), (0, 0.75), (0, 1.0)]);
    // It is eased out, not cut: its first moment is all but whole, and 10 ms on it
    // is gone from the sum and from the mixer.
    assert!((eased[0] - 0.2745).abs() < 1e-5, "{}", eased[0]);
    assert!((eased[999] - 0.25).abs() < 1e-5, "{}", eased[999]);
    assert_eq!(mixer.voices.len(), 4);
    // A sound of no gain is not heard and takes no one's place.
    orders.give(Order::Play(0, 0.0, 1.0, 0.0));
    left(&mut mixer, 1);
    assert_eq!(heard(&mixer).len(), 4);
    // Thirty-two in all: the next of another sound takes the quietest of them all.
    for clip in 1..29 {
        orders.give(Order::Play(clip, 0.5, 1.0, 0.0));
    }
    left(&mut mixer, 1);
    assert_eq!(heard(&mixer).len(), 32);
    orders.give(Order::Play(39, 0.125, 1.0, 0.0));
    left(&mut mixer, 1);
    let now = heard(&mixer);
    assert_eq!(now.len(), 32);
    assert!(!now.contains(&(0, 0.25)) && now.contains(&(39, 0.125)), "{now:?}");
    // Music is not one of them. All the orders that can wait at once ease a voice
    // out each and none of those is cut short: there is room for them.
    orders.give(Order::Music(30, 1.0));
    let pile = |orders: &Orders| (0..600).filter(|_| orders.give(Order::Play(31, 1.0, 1.0, 0.0))).count();
    let (piled, before) = (pile(&orders), mixer.voices.len());
    assert_eq!(piled, crate::orders::WAITING - 1, "all that can wait, after the music");
    left(&mut mixer, 1);
    assert_eq!(mixer.voices.len(), before + piled);
    assert_eq!(heard(&mixer).iter().filter(|(clip, _)| *clip == 31).count(), 4);
    // Only as many again before those are gone fill it, and then the oldest of
    // the ones easing out are cut.
    pile(&orders);
    left(&mut mixer, 1);
    assert_eq!(mixer.voices.len(), ROOM);
    assert_eq!(heard(&mixer).len(), 32);
    assert!(mixer.music.is_some());
    assert_eq!(mixer.voices.capacity(), ROOM, "no room was made in the device's thread");
}

#[test]
fn a_sound_to_one_side_keeps_that_side_whole_and_loses_the_other_evenly() {
    let stereo = Data { rate: 48000, channels: 2, samples: [0.5, 0.25].into(), file: None };
    let (orders, mut mixer) = mixer_of(&[stereo], 2);
    for (pan, heard) in [(0.0, [0.5, 0.25]), (-0.5, [0.5, 0.125]), (0.5, [0.25, 0.25]), (1.0, [0.0, 0.25])] {
        orders.give(Order::Play(0, 1.0, 1.0, pan));
        assert_eq!(filled(&mut mixer, 1), heard, "at {pan}");
    }
    // One channel is on both sides, and a place past an edge is the edge.
    let (orders, mut mono) =
        mixer_of(&[Data { rate: 48000, channels: 1, samples: [0.5].into(), file: None }], 2);
    orders.give(Order::Play(0, 1.0, 1.0, -3.0));
    assert_eq!(filled(&mut mono, 1), [0.5, 0.0]);
}

#[test]
fn speed_and_the_two_rates_set_the_pace_and_samples_between_moments_are_blended() {
    let samples: Arc<[f32]> = [0.0, 0.4, 0.8, 0.4].as_slice().into();
    let table = [
        Data { rate: 48000, channels: 1, samples: samples.clone(), file: None },
        Data { rate: 24000, channels: 1, samples, file: None },
        // Stereo: the left side rises, the right side is steady.
        Data { rate: 48000, channels: 2, samples: [0.1, -0.5, 0.2, -0.5].as_slice().into(), file: None },
    ];
    let (orders, mut mixer) = mixer_of(&table, 2);
    orders.give(Order::Play(0, 1.0, 2.0, 0.0));
    assert_eq!(left(&mut mixer, 3), [0.0, 0.8, 0.0], "twice as fast, an octave up");
    orders.give(Order::Play(0, 1.0, 0.5, 0.0));
    assert_eq!(left(&mut mixer, 4), [0.0, 0.2, 0.4, 0.6], "half as fast: every other one is between two");
    filled(&mut mixer, 8);
    // A sound recorded at half the device's rate takes twice the moments.
    orders.give(Order::Play(1, 1.0, 1.0, 0.0));
    assert_eq!(left(&mut mixer, 3), [0.0, 0.2, 0.4]);
    filled(&mut mixer, 8);
    orders.give(Order::Play(2, 1.0, 1.0, 0.0));
    assert_eq!(filled(&mut mixer, 3), [0.1, -0.5, 0.2, -0.5, 0.0, 0.0], "each side is its own");
}

#[test]
fn sounds_are_summed_held_to_the_range_and_scaled_by_the_master_gain() {
    let (orders, mut mixer) = mixer(&[0.75; 400]);
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    assert_eq!(filled(&mut mixer, 1), [1.0, 1.0], "1.5 is held at 1, not wrapped");
    orders.give(Order::Volume(0.5));
    let eased = filled(&mut mixer, 399);
    assert!(eased[0] > 0.9, "the master gain moves, it does not jump: {}", eased[0]);
    assert!((eased[797] - 0.75).abs() < 0.01, "and arrives: {}", eased[797]);
    let (orders, mut mixer) =
        mixer_of(&[Data { rate: 48000, channels: 1, samples: [-0.75; 4].as_slice().into(), file: None }], 2);
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    assert_eq!(filled(&mut mixer, 1), [-1.0, -1.0], "the same at the other edge");
}

#[test]
fn music_goes_round_with_no_gap_at_the_seam_a_new_track_replaces_it_and_a_stop_fades_it_out() {
    let (orders, mut mixer) = mixer(&[0.5, -0.5, 0.25]);
    orders.give(Order::Music(0, 1.0));
    assert_eq!(left(&mut mixer, 7), [0.5, -0.5, 0.25, 0.5, -0.5, 0.25, 0.5]);

    // Between its last moment and its first, a loop that is not on a whole moment
    // blends the two: no step to silence at the seam.
    let (slow, mut slower) =
        mixer_of(&[Data { rate: 24000, channels: 1, samples: [0.5, -0.5].as_slice().into(), file: None }], 2);
    slow.give(Order::Music(0, 1.0));
    assert_eq!(left(&mut slower, 6), [0.5, 0.0, -0.5, 0.0, 0.5, 0.0]);

    let table = [
        mixer.table[0].clone(),
        Data { rate: 48000, channels: 1, samples: [0.25; 2].as_slice().into(), file: None },
    ];
    let (orders, mut mixer) = mixer_of(&table, 2);
    orders.give(Order::Music(0, 1.0));
    filled(&mut mixer, 3);
    orders.give(Order::Music(1, 1.0));
    filled(&mut mixer, 600);
    assert!(mixer.voices.is_empty(), "the track that was replaced has faded and is let go");
    assert_eq!(filled(&mut mixer, 1), [0.25, 0.25], "only the new track is heard");
    orders.give(Order::StopMusic(0.0));
    let fading = filled(&mut mixer, 600);
    assert!(fading[0] > 0.2 && fading[0] < 0.25, "no click: {}", fading[0]);
    assert_eq!((fading[1198], mixer.music.is_none(), mixer.voices.len()), (0.0, true, 0));
}

#[test]
fn held_music_stands_still_and_goes_on_from_where_it_was_while_sounds_play_on() {
    let ramp: Vec<f32> = (0..2000).map(|at| at as f32 / 4000.0).collect();
    let table = [
        Data { rate: 48000, channels: 1, samples: ramp.as_slice().into(), file: None },
        Data { rate: 48000, channels: 1, samples: [0.125; 4000].as_slice().into(), file: None },
    ];
    let (orders, mut mixer) = mixer_of(&table, 2);
    orders.give(Order::Music(0, 1.0));
    assert_eq!(left(&mut mixer, 3), [0.0, 0.00025, 0.0005]);
    orders.give(Order::PauseMusic);
    // It fades in a few milliseconds, with no click, and then stands still.
    let fading = left(&mut mixer, 600);
    assert!(fading[0] > 0.0007 && fading[599] == 0.0, "{} {}", fading[0], fading[599]);
    let stood = mixer.music.as_ref().unwrap().at;
    assert!(stood < 600.0, "it did not play on to moment 603 unheard: {stood}");
    orders.give(Order::Play(1, 1.0, 1.0, 0.0));
    assert_eq!(left(&mut mixer, 1000)[999], 0.125, "a sound is heard over held music");
    assert_eq!(mixer.music.as_ref().unwrap().at, stood);

    orders.give(Order::ResumeMusic);
    let back = left(&mut mixer, 600);
    // From the moment it was held at, eased in: by the end the ramp and the sound.
    let now = (stood as f32 + 599.0) / 4000.0;
    assert!((back[599] - (now + 0.125)).abs() < 1e-4, "{} against {}", back[599], now + 0.125);

    // A new track lets go of a hold at once.
    orders.give(Order::PauseMusic);
    left(&mut mixer, 600);
    orders.give(Order::Music(1, 1.0));
    assert_eq!(left(&mut mixer, 1)[0], 0.125 + 0.125, "the track and the sound still playing");
}

#[test]
fn the_music_s_own_gain_moves_evenly_over_its_time_and_leaves_sounds_alone() {
    let table = [
        Data { rate: 48000, channels: 1, samples: [0.5; 8].as_slice().into(), file: None },
        Data { rate: 48000, channels: 1, samples: [0.25; 48000].as_slice().into(), file: None },
    ];
    let (orders, mut mixer) = mixer_of(&table, 2);
    orders.give(Order::Music(0, 1.0));
    // To nothing over a tenth of a second: 4800 moments, a straight line.
    orders.give(Order::MusicVolume(0.0, 0.1));
    let fade = left(&mut mixer, 4800);
    assert!((fade[0] - 0.5).abs() < 0.001 && (fade[2399] - 0.25).abs() < 0.001, "{} {}", fade[0], fade[2399]);
    assert!(fade[4799].abs() < 1e-4, "{}", fade[4799]);
    assert_eq!(left(&mut mixer, 10), [0.0; 10], "and it stays there");
    // The level outlasts the track, and a sound does not go through it.
    orders.give(Order::Music(0, 1.0));
    orders.give(Order::Play(1, 1.0, 1.0, 0.0));
    assert_eq!(left(&mut mixer, 2), [0.25, 0.25]);
    // At once is a few milliseconds, not a step.
    orders.give(Order::MusicVolume(1.0, 0.0));
    let up = left(&mut mixer, 240);
    assert!(up[0] > 0.25 && up[0] < 0.26, "no click: {}", up[0]);
    assert!((up[239] - 0.75).abs() < 1e-4, "there in 5 ms: {}", up[239]);
    // The master gain scales both.
    orders.give(Order::Volume(0.5));
    assert!((left(&mut mixer, 2000)[1999] - 0.375).abs() < 1e-4);
    // The sounds' own gain scales the sound and leaves the music alone, eased.
    orders.give(Order::EffectsVolume(0.5));
    let eased = left(&mut mixer, 2000);
    assert!(eased[0] > 0.37 && (eased[1999] - 0.3125).abs() < 1e-4, "{} {}", eased[0], eased[1999]);
    // Music that was stopped fades as loud as it was: it is no sound.
    orders.give(Order::EffectsVolume(0.0));
    left(&mut mixer, 2000);
    orders.give(Order::StopMusic(0.0));
    assert!(left(&mut mixer, 1)[0] > 0.2);
}

#[test]
fn a_stop_over_a_time_fades_the_music_evenly_and_then_lets_it_go() {
    let table = [
        Data { rate: 48000, channels: 1, samples: [0.5; 8].as_slice().into(), file: None },
        Data { rate: 48000, channels: 1, samples: [0.25; 48000].as_slice().into(), file: None },
    ];
    let (orders, mut mixer) = mixer_of(&table, 2);
    orders.give(Order::Music(0, 1.0));
    orders.give(Order::Play(1, 1.0, 1.0, 0.0));
    // A tenth of a second: 4800 moments, a straight line, under a sound that is
    // left alone.
    orders.give(Order::StopMusic(0.1));
    let fade = left(&mut mixer, 4800);
    assert_eq!(fade[0], 0.75);
    assert!(
        (fade[2400] - 0.5).abs() < 1e-4 && (fade[4799] - 0.25).abs() < 2e-4,
        "{} {}",
        fade[2400],
        fade[4799]
    );
    assert!(mixer.music.is_none() && mixer.voices.len() == 1, "the track is let go, with no tail");
    assert_eq!(left(&mut mixer, 2), [0.25; 2]);

    // A second stop over a time changes nothing; one at once cuts the fade short.
    orders.give(Order::Music(0, 1.0));
    orders.give(Order::StopMusic(0.1));
    left(&mut mixer, 2400);
    orders.give(Order::StopMusic(60.0));
    assert!((left(&mut mixer, 1200)[1199] - 0.375).abs() < 2e-4);
    orders.give(Order::StopMusic(0.0));
    let cut = left(&mut mixer, 600);
    assert!(cut[0] < 0.375 && cut[599] == 0.25, "{} {}", cut[0], cut[599]);
    assert_eq!(mixer.leaving, None);

    // The next track is heard whole, and the music's own volume was never moved.
    orders.give(Order::Music(0, 1.0));
    assert_eq!((left(&mut mixer, 1)[0], mixer.bus), (0.75, 1.0));
    // Held while it fades, it stops; held already, a stop over a time is at once.
    orders.give(Order::StopMusic(1.0));
    left(&mut mixer, 100);
    orders.give(Order::PauseMusic);
    left(&mut mixer, 600);
    assert!(mixer.music.is_none() && mixer.paused);
    orders.give(Order::Music(0, 1.0));
    orders.give(Order::PauseMusic);
    left(&mut mixer, 600);
    orders.give(Order::StopMusic(1.0));
    left(&mut mixer, 1);
    assert!(mixer.music.is_none());
}

/// A mixer at the rate of the test files, over the eleven-second one, which is
/// streamed, and a short steady sound; and the file's samples, left side only.
#[cfg(feature = "ogg")]
fn streaming() -> (Arc<Orders>, Mixer, Vec<f32>) {
    let file: Arc<[u8]> = include_bytes!("../../../../fixtures/music/theme.ogg").as_slice().into();
    let mut stream = Stream::open(file.clone()).unwrap();
    let all = (0..11 * 44100).map(|moment| stream.pair(moment).0[0]).collect();
    let table = [
        Data::stream(44100, 2, file),
        Data { rate: 44100, channels: 1, samples: [0.125; 4000].as_slice().into(), file: None },
    ];
    let orders = Arc::new(Orders::new());
    (orders.clone(), Mixer::new(orders, table.as_slice().into(), 44100, 2), all)
}

#[cfg(feature = "ogg")]
#[test]
fn streamed_music_is_the_file_s_own_samples_and_goes_round_with_no_gap() {
    let (orders, mut mixer, all) = streaming();
    orders.give(Order::Music(0, 1.0));
    // Once round and on into the second time, in the uneven blocks a device asks for.
    let mut heard = Vec::new();
    for block in [1, 441, 512, 4096, 100_000, 11 * 44100, 3000] {
        heard.extend(left(&mut mixer, block));
    }
    for (moment, sample) in heard.iter().enumerate() {
        assert_eq!(*sample, all[moment % all.len()], "moment {moment}");
    }
    // Right is the file's right: half as loud as its left.
    let both = filled(&mut mixer, 1000);
    let (l, r) =
        both.as_chunks::<2>().0.iter().fold((0.0, 0.0), |(l, r), now| (l + now[0].abs(), r + now[1].abs()));
    assert!((r / l - 0.5).abs() < 0.01, "{l} {r}");
}

#[cfg(feature = "ogg")]
#[test]
fn a_streamed_track_fades_out_when_stopped_and_starts_again_from_its_first_moment_at_once() {
    let (orders, mut mixer, all) = streaming();
    orders.give(Order::Music(0, 1.0));
    left(&mut mixer, 30_000);
    // Started again while it plays: the new one from moment 0, over the old one's
    // fading tail, which goes on from where the old one was.
    orders.give(Order::Music(0, 1.0));
    let both = left(&mut mixer, 600);
    let ease = EASE * 48000.0 / 44100.0;
    let fading = all[30_000] * (1.0 - ease);
    assert!((both[0] - (all[0] + fading)).abs() < 1e-6, "{} {}", both[0], all[0] + fading);
    assert_eq!(both[599], all[599], "the tail has faded and only the track is heard");
    assert!(mixer.voices.is_empty());

    // Stopped: it fades among the sounds and is gone, and its decoder is not asked again.
    orders.give(Order::StopMusic(0.0));
    let out = left(&mut mixer, 600);
    assert!((out[0] - all[600] * (1.0 - ease)).abs() < 1e-6 && out[599] == 0.0, "{} {}", out[0], out[599]);
    assert!(mixer.music.is_none() && mixer.voices.is_empty());

    // As a sound over others it is not played: there is one decoder for it.
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    assert_eq!(left(&mut mixer, 4), [0.0; 4]);
    // Held, it stands still, and goes on from there.
    orders.give(Order::Music(0, 1.0));
    left(&mut mixer, 1000);
    orders.give(Order::PauseMusic);
    left(&mut mixer, 2000);
    let stood = mixer.music.as_ref().unwrap().at as usize;
    assert!(stood < 1600, "{stood}");
    orders.give(Order::ResumeMusic);
    let on = left(&mut mixer, 2000);
    assert!((on[1999] - all[stood + 1999]).abs() < 1e-5, "{} {}", on[1999], all[stood + 1999]);
}

#[test]
fn one_or_six_channels_are_filled() {
    let table = [Data { rate: 48000, channels: 1, samples: [0.01; 8].into(), file: None }];
    let (orders, mut six) = mixer_of(&table, 6);
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    assert_eq!(filled(&mut six, 1), [0.01, 0.01, 0.0, 0.0, 0.0, 0.0]);
    let (orders, mut one) = mixer_of(&table, 1);
    orders.give(Order::Play(0, 1.0, 1.0, 0.0));
    assert_eq!(filled(&mut one, 1), [0.01]);
}

#[test]
fn one_channel_is_the_mean_of_both_sides_eased_there_and_back_and_never_asked_is_the_mix_as_it_was() {
    let bits = |heard: Vec<f32>| heard.into_iter().map(f32::to_bits).collect::<Vec<u32>>();
    // A sound all the way to the left: 0.5 on the left and nothing on the right.
    let (orders, mut plain) = mixer(&[0.5; 48000]);
    orders.give(Order::Play(0, 1.0, 1.0, -1.0));
    let as_mixed = filled(&mut plain, 2000);
    assert_eq!(as_mixed[..2], [0.5, 0.0]);
    // Told to stay two channels, a mixer makes the same bits as one told nothing.
    let (orders, mut told) = mixer(&[0.5; 48000]);
    orders.give(Order::Play(0, 1.0, 1.0, -1.0));
    orders.give(Order::Mono(false));
    assert_eq!(bits(filled(&mut told, 2000)), bits(as_mixed));

    let (orders, mut mixer) = mixer(&[0.5; 48000]);
    orders.give(Order::Play(0, 1.0, 1.0, -1.0));
    orders.give(Order::Mono(true));
    let eased = filled(&mut mixer, 2000);
    // No click: the first moment is a fiftieth of the way, and the sum of the sides stays.
    assert!((eased[0] - 0.495).abs() < 1e-6 && (eased[1] - 0.005).abs() < 1e-6, "{:?}", &eased[..2]);
    assert!(eased.as_chunks::<2>().0.iter().all(|[left, right]| (left + right - 0.5).abs() < 1e-6));
    assert_eq!(eased[3998..], [0.25, 0.25], "there, both sides are one sample");
    // And back, eased the same way.
    orders.give(Order::Mono(false));
    let back = filled(&mut mixer, 2000);
    assert!((back[0] - 0.255).abs() < 1e-6 && (back[1] - 0.245).abs() < 1e-6, "{:?}", &back[..2]);
    assert_eq!(bits(back[3998..].to_vec()), bits(vec![0.5, 0.0]), "and back, the mix as it was");
    // The sides are summed before the sample is cut off at full scale: 1.5 on the left
    // and nothing on the right is 0.75 on each, and nothing was over.
    orders.give(Order::Mono(true));
    filled(&mut mixer, 2000);
    orders.give(Order::Volume(3.0));
    let loud = filled(&mut mixer, 2000);
    assert!((loud[3998] - 0.75).abs() < 1e-5 && (loud[3999] - 0.75).abs() < 1e-5, "{:?}", &loud[3998..]);
    assert_eq!(mixer.loud.over, 0, "{:?}", mixer.loud);
}
