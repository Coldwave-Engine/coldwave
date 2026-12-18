//! Cached pictures must equal a fresh renderer after every kind of world edit.
use crate::Renderer;
use frost_core::{Entity, Space, Value, World};
use frost_gfx::{Camera, MeshData, View3};

fn picture(renderer: &mut Renderer, world: &World) -> Vec<frost_gfx::MeshDraw> {
    let camera = Camera { left: -1.0, right: 1.0, bottom: -1.0, top: 1.0 };
    renderer.batch(world, camera);
    renderer.solid(world, camera, camera);
    renderer.draws.clone()
}
fn fresh(renderer: &mut Renderer, world: &World) -> Vec<frost_gfx::MeshDraw> {
    *renderer.solid.as_ref().unwrap().kept.borrow_mut() = super::kept::Kept::default();
    renderer.places = Default::default();
    picture(renderer, world)
}
fn set(world: &mut World, entity: Entity, component: &str, field: &str, value: Value) {
    let c = world.component(component).unwrap();
    if world.row(entity, c).is_none() {
        world.insert(entity, c).unwrap();
    }
    world.set(entity, c, field, value).unwrap();
}
fn verify(renderer: &mut Renderer, world: &World) {
    let checksum = world.checksum();
    let cached = picture(renderer, world);
    assert_eq!(cached, fresh(renderer, world));
    assert_eq!(world.checksum(), checksum, "rendering writes no world state");
}

#[test]
fn instances_follow_writes_removals_reparenting_slot_reuse_and_snapshot_restore() {
    let mut world = World::new();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    if world.component("Parent").is_none() {
        world.declare(frost_core::parent_schema()).unwrap();
    }
    r.set_mesh("box", MeshData::default());
    let root = world.spawn();
    world.name(root, "root").unwrap();
    set(&mut world, root, "Transform", "x", Value::F32(10.0));
    let mut children = Vec::new();
    for _ in 0..3 {
        let e = world.spawn();
        set(&mut world, e, "Transform", "x", Value::F32(1.0));
        set(&mut world, e, "Mesh", "file", Value::Str("box".into()));
        set(&mut world, e, "Parent", "of", Value::Str("root".into()));
        children.push(e);
    }
    let original = world.clone();
    verify(&mut r, &world);
    picture(&mut r, &world);
    assert!(!r.solid.as_ref().unwrap().kept.borrow().changes.has(children[0]));
    set(&mut world, children[0], "Transform", "x", Value::F32(5.0));
    picture(&mut r, &world);
    assert!(r.solid.as_ref().unwrap().kept.borrow().changes.has(children[0]));
    assert!(!r.solid.as_ref().unwrap().kept.borrow().changes.has(children[1]));
    verify(&mut r, &world);
    for (component, field, value) in [
        ("Transform", "x", Value::F32(20.0)),
        ("Opacity", "alpha", Value::F32(0.4)),
        ("Tint", "color", Value::I32(0xff0040)),
        ("Emission", "strength", Value::F32(2.0)),
    ] {
        set(&mut world, root, component, field, value);
        verify(&mut r, &world);
    }
    for (component, field, value) in [
        ("Mesh", "p0", Value::F32(3.0)),
        ("Mesh", "material", Value::Str("other".into())),
        ("Mesh", "blend", Value::Str("add".into())),
        ("Opacity", "alpha", Value::F32(0.0)),
        ("Opacity", "alpha", Value::F32(1.0)),
        ("Parent", "of", Value::Str(String::new())),
    ] {
        set(&mut world, children[0], component, field, value);
        verify(&mut r, &world);
    }
    let opacity = world.component("Opacity").unwrap();
    assert!(world.remove(root, opacity));
    verify(&mut r, &world);
    let mesh = world.component("Mesh").unwrap();
    assert!(world.remove(children[1], mesh));
    verify(&mut r, &world);
    world.despawn(children[0]);
    let replacement = world.spawn();
    set(&mut world, replacement, "Transform", "x", Value::F32(-20.0));
    set(&mut world, replacement, "Mesh", "file", Value::Str("box".into()));
    verify(&mut r, &world);
    verify(&mut r, &original);
    let mut restored = original.clone();
    set(&mut restored, root, "Transform", "x", Value::F32(-10.0));
    verify(&mut r, &restored);
    // Replacing a model changes its part count without writing the world.
    r.set_model("box", vec![(MeshData::default(), Default::default()); 2]);
    verify(&mut r, &restored);
    assert_eq!(r.draws.len(), 6);
}

#[test]
fn asking_for_lighting_never_builds_geometry_or_changes_its_last_order() {
    let mut world = World::new();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    r.set_mesh("box", MeshData::default());
    let e = world.spawn();
    set(&mut world, e, "Transform", "z", Value::F32(-5.0));
    set(&mut world, e, "Mesh", "file", Value::Str("box".into()));
    let camera = Camera::pixels(100.0, 100.0);
    let lighting = r.frame_lighting(&world, camera).unwrap();
    assert!(r.draws.is_empty());
    assert!(r.placed.is_empty());
    r.batch(&world, camera);
    let drawn = r.solid(&world, camera, camera);
    // How large a unit of the frame is, an outline's measure, is the drawing's alone.
    assert_eq!(lighting, View3 { frame_pixel: [0.0; 4], ..drawn });
    assert_eq!(r.draws.len(), 1);
    let before = r.draws.clone();
    r.frame_lighting(&world, camera);
    assert_eq!(r.draws, before);
}

#[test]
fn sparse_geometry_only_rebuilds_changed_mesh_rows_and_removes_hidden_parts() {
    let mut world = World::new();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    r.set_mesh("box", MeshData::default());
    let entities: Vec<_> = (0..1000)
        .map(|i| {
            let e = world.spawn();
            set(&mut world, e, "Transform", "x", Value::F32(i as f32));
            set(&mut world, e, "Mesh", "file", Value::Str("box".into()));
            e
        })
        .collect();
    picture(&mut r, &world);
    picture(&mut r, &world);
    assert!(r.solid.as_ref().unwrap().kept.borrow().pending.is_empty());
    set(&mut world, entities[500], "Transform", "x", Value::F32(-1.0));
    picture(&mut r, &world);
    assert_eq!(r.solid.as_ref().unwrap().kept.borrow().pending, [500]);
    verify(&mut r, &world);
    for alpha in [0.0, 1.0, 0.0, 0.5] {
        set(&mut world, entities[500], "Opacity", "alpha", Value::F32(alpha));
        verify(&mut r, &world);
    }
}

#[test]
fn unchanged_skin_addresses_reuse_rows_and_changed_or_removed_ones_rebuild() {
    let mut world = World::new();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    r.set_mesh("box", MeshData::default());
    let e = world.spawn();
    set(&mut world, e, "Transform", "z", Value::F32(-5.0));
    set(&mut world, e, "Mesh", "file", Value::Str("box".into()));
    for skin in [1, 5, 0] {
        r.set_posed(if skin == 0 { Vec::new() } else { vec![(e.index(), skin, String::new())] });
        verify(&mut r, &world);
        assert_eq!(r.draws[0].skin, skin);
        picture(&mut r, &world);
        assert!(r.solid.as_ref().unwrap().kept.borrow().pending.is_empty());
    }
}

#[test]
fn moving_surfaces_and_new_transforms_keep_the_cold_draw_bytes() {
    let mut world = World::new();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    if world.component("Parent").is_none() {
        world.declare(frost_core::parent_schema()).unwrap();
    }
    r.set_mesh("box", MeshData::default());
    let root = world.spawn();
    world.name(root, "root").unwrap();
    set(&mut world, root, "Transform", "sx", Value::F32(-1.3));
    set(&mut world, root, "Emission", "strength", Value::F32(1.7));
    set(&mut world, root, "Emission", "color", Value::I32(0x7318ba));
    let e = world.spawn();
    set(&mut world, e, "Parent", "of", Value::Str("root".into()));
    set(&mut world, e, "Mesh", "file", Value::Str("box".into()));
    // A row which previously lacked a Transform must become visible.
    picture(&mut r, &world);
    set(&mut world, e, "Transform", "z", Value::F32(-5.0));
    set(&mut world, e, "Emission", "strength", Value::F32(2.4));
    set(&mut world, e, "Mesh", "p2", Value::F32(0.7));
    verify(&mut r, &world);
    for i in 0..20 {
        set(&mut world, root, "Transform", "x", Value::F32(i as f32 * 0.13));
        set(&mut world, e, "Transform", "qy", Value::F32(i as f32 * 0.01));
        if i == 5 {
            set(&mut world, root, "Tint", "color", Value::I32(0x123456));
        }
        if i == 10 {
            set(&mut world, root, "Emission", "strength", Value::F32(3.0));
        }
        verify(&mut r, &world);
    }
}

#[test]
fn reenabling_far_cuts_rebuilds_membership_changed_while_lods_were_off() {
    let mut world = World::new();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    r.set_mesh("box", MeshData::default());
    let mut entities = Vec::new();
    for _ in 0..3 {
        let e = world.spawn();
        set(&mut world, e, "Transform", "z", Value::F32(-5.0));
        set(&mut world, e, "Mesh", "file", Value::Str("box".into()));
        entities.push(e);
    }
    let e = entities[0];
    set(&mut world, e, "Mesh", "far", Value::F32(100.0));
    picture(&mut r, &world);
    set(&mut world, e, "Mesh", "far", Value::F32(0.0));
    picture(&mut r, &world);
    world.despawn(entities[1]);
    picture(&mut r, &world);
    set(&mut world, e, "Mesh", "far", Value::F32(100.0));
    let cached = picture(&mut r, &world);
    r.lods.cache = Default::default();
    assert_eq!(cached, fresh(&mut r, &world));
}
