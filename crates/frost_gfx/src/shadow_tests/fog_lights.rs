//! The light lamps give the fog through the real runner: a game that does not ask for it
//! makes no pipeline with it and its view's buffer as it was; one that asks has it in every
//! lit pipeline and the sky's, and draws that with no sky while a lamp lights the fog.
use super::*;
use crate::fog_cells::FOG_BYTES;
use crate::grid::TAIL_BYTES;
use crate::PointLight;

#[test]
fn only_a_game_that_asks_lights_its_fog_and_over_no_sky_only_while_a_lamp_does() {
    for asks in [false, true] {
        let mut graph = Graph::implicit_sky();
        graph.raster.fog_lights = asks;
        let mut device = Recorder::default();
        let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
        assert!(device.modes.iter().all(|(_, _, mode)| mode.fog_lights == asks));
        let view = runner.meshes.as_ref().unwrap().view;
        let room = if asks { TAIL_BYTES + FOG_BYTES } else { 0 };
        assert_eq!(device.buffers[&view].len() as u64, VIEW_BYTES + room);
        let mut batch = Batch::new(Color::rgb(0x102030), Camera::pixels(64.0, 64.0), &[]);
        batch.view.fog = Some([0.1, 0.1, 0.1, 0.05]);
        let mut sky_draws = |lights: usize, more: usize, fog: f32| {
            let lamp = PointLight { range: 3.0, color: [1.0; 3], fog, ..PointLight::default() };
            batch.view.count = lights as u32;
            batch.view.lights[..lights].fill(lamp);
            batch.view.more = vec![(99, lamp); more];
            device.recorded.clear();
            runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
            let pass = device.recorded.iter().find(|pass| pass.name == "meshes").unwrap();
            assert!(pass.clear.is_some(), "the frame is cleared all the same");
            pass.commands.iter().filter(|command| matches!(command, Command::Sky { .. })).count()
        };
        let lit = usize::from(asks);
        assert_eq!(sky_draws(1, 0, 0.0), 0, "no lamp lights the fog");
        assert_eq!(sky_draws(1, 0, 1.0), lit, "one does");
        assert_eq!(sky_draws(0, 1, 1.0), lit, "one past the strongest");
        assert_eq!(sky_draws(1, 0, 0.0), 0, "none again");
        if asks {
            assert_eq!(runner.meshes.as_ref().unwrap().view, view, "one buffer from the start");
        }
    }
}
