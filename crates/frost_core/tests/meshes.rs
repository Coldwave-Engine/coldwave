//! The meshes scripts build, kept in the world: the checksum covers them (and a world with
//! none has the checksum it had before there were any), a copy shares them until one side
//! writes, a rewrite writes into the mesh's own lists, and the world's bytes carry them.

use frost_core::bytes::{Reader, Writer};
use frost_core::{Built, World};

/// A square of two triangles, a metre a side, lying flat.
fn square() -> Built {
    Built {
        points: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        triangles: vec![[0, 2, 1], [0, 3, 2]],
        colors: vec![0xff0000, 0x00ff00, 0x0000ff, 0xffffff],
        ..Built::default()
    }
}

#[test]
fn a_mesh_is_in_the_checksum_and_a_world_with_none_keeps_its_checksum() {
    let mut world = World::new();
    let before = world.checksum();
    world.make_mesh("floor", square()).unwrap();
    let made = world.checksum();
    assert_ne!(made, before);
    // Another corner's colour is another world.
    let mut other = World::new();
    other
        .make_mesh("floor", Built { colors: vec![0xff0000, 0x00ff00, 0x0000ff, 0xfffffe], ..square() })
        .unwrap();
    assert_ne!(other.checksum(), made);
    // A mesh with no corners takes it away, and the world is the one it was.
    world.make_mesh("floor", Built::default()).unwrap();
    assert_eq!(world.checksum(), before);
    assert!(world.mesh("floor").is_none());
}

#[test]
fn a_copy_shares_a_mesh_until_one_writes_and_a_rewrite_asks_for_no_memory() {
    let mut world = World::new();
    world.make_mesh("rope", square()).unwrap();
    let lists = world.mesh("rope").unwrap().points.as_ptr();
    let copy = world.clone();
    assert_eq!(copy.mesh("rope").unwrap().points.as_ptr(), lists, "a snapshot copies no corner");
    let moved = [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0]];
    world.rewrite_mesh("rope", &moved, &[]).unwrap();
    // The copy still holds the mesh as it was; the world's own was copied once to write.
    assert_eq!(copy.mesh("rope").unwrap().points, square().points);
    assert_eq!(world.mesh("rope").unwrap().points, moved);
    assert_ne!(world.checksum(), copy.checksum());
    // With no copy sharing it, a rewrite writes into the same list.
    drop(copy);
    let own = world.mesh("rope").unwrap().points.as_ptr();
    world.rewrite_mesh("rope", &square().points, &[]).unwrap();
    assert_eq!(world.mesh("rope").unwrap().points.as_ptr(), own);
    assert_eq!(world.mesh("rope").unwrap(), &square());
}

#[test]
fn a_rewrite_keeps_the_count_and_a_refusal_changes_nothing() {
    let mut world = World::new();
    world.make_mesh("rope", square()).unwrap();
    let (checksum, version) = (world.checksum(), world.mesh_version("rope"));
    let said = world.rewrite_mesh("rope", &[[0.0; 3]; 3], &[]).unwrap_err();
    assert!(said.contains("has 4 corners, and its rewrite gives 3 corners"), "{said}");
    let said = world.rewrite_mesh("rope", &[[f32::NAN, 0.0, 0.0]; 4], &[]).unwrap_err();
    assert!(said.contains("not finite"), "{said}");
    let said = world.make_mesh("rope", Built { triangles: vec![[0, 1, 4]], ..square() }).unwrap_err();
    assert!(said.contains("names corner 5 of its 4"), "{said}");
    assert!(world.make_mesh("x.gltf", square()).is_err());
    assert_eq!((world.checksum(), world.mesh_version("rope")), (checksum, version));
    for at in 1..frost_core::MESHES {
        world.make_mesh(&format!("m{at}"), square()).unwrap();
    }
    let said = world.make_mesh("one more", square()).unwrap_err();
    assert!(said.contains("at most 256 meshes"), "{said}");
}

#[test]
fn the_world_s_bytes_carry_its_meshes() {
    let mut world = World::new();
    world.make_mesh("floor", square()).unwrap();
    world
        .make_mesh("wall", Built { normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![[0.5, 0.25]; 4], ..square() })
        .unwrap();
    let mut bytes = Writer::new();
    world.write_into(&mut bytes);
    let read = World::read_from(&mut Reader::new(&bytes.into_bytes()), &World::new()).unwrap();
    assert_eq!(read.checksum(), world.checksum());
    assert_eq!(read.mesh("wall"), world.mesh("wall"));
    assert_eq!(read.meshes().map(|(name, _)| name).collect::<Vec<_>>(), ["floor", "wall"]);
}
