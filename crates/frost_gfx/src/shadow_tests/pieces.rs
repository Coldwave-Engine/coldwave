//! What is seen through is drawn in pieces round a coat by twins made for it: a game with no
//! fur draws with modules that have none of it, and one that takes its first fur while it runs
//! has them all made again.
use super::*;

#[test]
fn only_a_game_with_fur_has_see_through_twins_that_draw_a_piece() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_sky().compile().unwrap()).unwrap();
    let see_through = |device: &Recorder| -> Vec<(bool, bool)> {
        let lit = device.modes.iter().filter(|(.., mode)| mode.over);
        lit.map(|(.., mode)| (mode.pieces, mode.physical)).collect()
    };
    let glass = crate::Warm { over: true, sky: true, ..Default::default() };
    runner.warm(&mut device, glass);
    let plain = see_through(&device);
    assert!(!plain.is_empty() && plain.iter().all(|(pieces, _)| !pieces), "{plain:?}");
    device.modes.clear();
    runner.warm(&mut device, crate::Warm { fur: true, ..Default::default() });
    let round = |(pieces, _): &&(bool, bool)| *pieces;
    assert_eq!(see_through(&device).iter().filter(round).count(), plain.len(), "each again, with it");
    // Once: nothing is left to make.
    device.modes.clear();
    runner.warm(&mut device, glass);
    assert!(device.modes.is_empty(), "{:?}", device.modes);
}
