//! A crowd must retain palettes, not a copy of every vertex for every person.

use super::*;
use frost_core::Value;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[test]
fn four_hundred_distinct_poses_share_the_mesh_and_rig() {
    // The stress lab can give this same test its bought GLB without making that asset
    // a test dependency. The ordinary suite uses the engine's own eleven-joint figure.
    let path = std::env::var_os("FROST_SKIN_MODEL").map(PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/art/figure.gltf")
    });
    let name = path.file_name().unwrap().to_str().unwrap();
    let scene = format!("[camera]\nTransform = {{ y = 1, z = 10 }}\nCamera = {{ fov = 40 }}\n[person]\nTransform = {{}}\nMesh = {{ file = '{name}' }}\nPose = {{}}\n");
    let mut session = crate::Session::from_files(
        Path::new("game.toml"),
        [
            ("game.toml".into(), b"space = '3d'\nscene = 'scene.toml'\n".to_vec()),
            ("scene.toml".into(), scene.into_bytes()),
            (name.into(), std::fs::read(&path).unwrap()),
        ],
    )
    .unwrap();
    let game = &mut session.game;
    let clip = game.painter.rigged[0].rig.as_ref().unwrap().clips[0].name.clone();
    let mesh = game.world.component("Mesh").unwrap();
    let pose = game.world.component("Pose").unwrap();
    let transform = game.world.component("Transform").unwrap();
    let mut previous_bytes = 0;
    let mut previous_count = 0;
    let mut people = vec![game.world.named("person").unwrap()];
    let vertices = game.painter.renderer.model(name).unwrap()[0].0.positions.as_ptr();
    let models = game.painter.renderer.model_names();
    let rig = std::sync::Arc::as_ptr(game.painter.rigged[0].rig.as_ref().unwrap());
    for count in [1, 100, 400] {
        while people.len() < count {
            let entity = game.world.spawn();
            for component in [transform, mesh, pose] {
                game.world.insert(entity, component).unwrap();
            }
            game.world.set(entity, mesh, "file", Value::Str(name.into())).unwrap();
            people.push(entity);
        }
        // Distinct fades defeat pose sharing: the worst case is one palette per person.
        for (i, &entity) in people.iter().enumerate() {
            for field in ["clip", "from"] {
                game.world.set(entity, pose, field, Value::Str(clip.clone())).unwrap();
            }
            game.world.set(entity, pose, "blend", Value::F32((i + 1) as f32 / 401.0)).unwrap();
        }
        let checksum = game.world.checksum();
        let start = Instant::now();
        game.painter.pose_joints(&game.world, false);
        let elapsed = start.elapsed();
        let painter = &mut game.painter;
        assert_eq!(painter.slots.len(), count);
        assert_eq!(painter.drawn_as.len(), count);
        assert_eq!(painter.renderer.model_names(), models);
        assert_eq!(painter.renderer.model(name).unwrap()[0].0.positions.as_ptr(), vertices);
        assert_eq!(std::sync::Arc::as_ptr(painter.rigged[0].rig.as_ref().unwrap()), rig);
        assert!(painter.slots.iter().all(|slot| slot.shaped.is_none()), "no CPU mesh copies for drawing");
        assert_eq!(game.world.checksum(), checksum, "posing writes no simulation state");
        // Retained palette/pool capacity, the entity mapping, and the world columns.
        // Not RSS: the shared model, allocator metadata and GPU buffers are not counted.
        let bytes = painter.renderer.joints_mut().capacity() * size_of::<[f32; 4]>()
            + painter.slots.capacity() * size_of::<Slot>()
            + painter.drawn_as.capacity() * size_of::<(u32, usize)>()
            + painter.slots.iter().map(|slot| slot.name.capacity() * 2).sum::<usize>()
            + count * size_of::<(u32, u32, String)>()
            + game.world.bytes();
        if count > 1 {
            assert!((bytes - previous_bytes) / (count - previous_count) < 50_000, "{bytes} bytes at {count}");
        }
        println!(
            "{name}: {count} distinct poses, {bytes} retained bytes counted, {:.3} ms",
            elapsed.as_secs_f64() * 1000.0
        );
        (previous_bytes, previous_count) = (bytes, count);
    }
}
