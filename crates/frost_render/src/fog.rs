//! Interior fog: no sky, sun or ambient contribution. A player's own wins, else the lowest
//! entity, like Sky.
use frost_core::{ComponentId, Eyes, Schema, Value};

pub(crate) fn schema() -> Schema {
    Schema::new("Fog").color("color", 0).field("density", Value::F32(0.0))
}

pub(crate) fn read(eyes: &Eyes, fog: ComponentId) -> Option<[f32; 4]> {
    let world = eyes.world();
    let row = world.row(eyes.one(fog)?, fog)?;
    let density = world.column_f32(fog, "density")?.at(row);
    if !density.is_finite() || density <= 0.0 {
        return None;
    }
    let color = world.column_i32(fog, "color")?.at(row) as u32;
    let channel = |shift: u32| ((color >> shift) & 255_u32) as f32 / 255.0;
    Some([channel(16), channel(8), channel(0), density])
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::World;
    use frost_gfx::Camera;

    #[test]
    fn lowest_fog_wins_and_sky_suppresses_it_even_when_sky_has_no_haze() {
        let mut world = World::new();
        let mut renderer = crate::Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
        let fog = world.component("Fog").unwrap();
        let a = world.spawn();
        let b = world.spawn();
        // Rows are deliberately in the opposite order to entities.
        for (entity, density) in [(b, 0.5), (a, 0.058)] {
            world.insert(entity, fog).unwrap();
            world.set(entity, fog, "color", Value::I32(0x336699)).unwrap();
            world.set(entity, fog, "density", Value::F32(density)).unwrap();
        }
        let camera = Camera::pixels(64.0, 64.0);
        let view = renderer.frame_lighting(&world, camera).unwrap();
        assert_eq!(view.fog, Some([0.2, 0.4, 0.6, 0.058]));
        assert!(view.sky.is_none() && view.haze.is_none());
        assert_eq!(view.sun_color, [0.0; 3]);
        assert_eq!(view.ambient, [0.0; 3]);
        world.set(a, fog, "density", Value::F32(0.0)).unwrap();
        assert!(renderer.frame_lighting(&world, camera).unwrap().fog.is_none());
        world.set(a, fog, "density", Value::F32(0.058)).unwrap();
        let sky = world.component("Sky").unwrap();
        let day = world.spawn();
        world.insert(day, sky).unwrap();
        let view = renderer.frame_lighting(&world, camera).unwrap();
        assert!(view.sky.is_some() && view.haze.is_none() && view.fog.is_none());
        world.set(day, sky, "haze_far", Value::F32(20.0)).unwrap();
        let view = renderer.frame_lighting(&world, camera).unwrap();
        assert_eq!(view.haze, Some([0.0, 20.0]));
        assert!(view.fog.is_none());
    }

    #[test]
    fn a_skys_ground_fog_reaches_the_view_past_its_haze_and_none_by_default() {
        let mut world = World::new();
        let mut renderer = crate::Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
        let sky = world.component("Sky").unwrap();
        let day = world.spawn();
        world.insert(day, sky).unwrap();
        let camera = Camera::pixels(64.0, 64.0);
        assert_eq!(renderer.frame_lighting(&world, camera).unwrap().ground_fog, None);
        world.set(day, sky, "fog", Value::F32(0.02)).unwrap();
        world.set(day, sky, "haze", Value::F32(40.0)).unwrap();
        assert_eq!(renderer.frame_lighting(&world, camera).unwrap().ground_fog, Some([0.02, 50.0, 40.0]));
        world.set(day, sky, "fog_height", Value::F32(8.0)).unwrap();
        assert_eq!(renderer.frame_lighting(&world, camera).unwrap().ground_fog, Some([0.02, 8.0, 40.0]));
        for thick in [0.0, -1.0, f32::NAN] {
            world.set(day, sky, "fog", Value::F32(thick)).unwrap();
            assert_eq!(renderer.frame_lighting(&world, camera).unwrap().ground_fog, None, "{thick}");
        }
    }
}
