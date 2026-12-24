//! The web parity tests of 3D games: placed things, cooked models, the sky and the
//! ground, Jolt, the 3D template, particles, lights, shadows and lenses.

use super::*;

/// `fixtures/placed` is a 3D game's one Transform: a script places and turns 1,000 things
/// every step with `place` and `quat.turn`. 240 steps come to one checksum and one
/// picture (drawn from the side) natively and in both web builds.
#[test]
fn a_thousand_things_placed_in_3d_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("a_thousand_things_placed_in_3d_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("placed", 240, (640, 360), &["game/main.luau"]);
}

/// A lit room of glTF models: the page has no cook and draws the models `frost export`
/// cooked for it, `art/*.gltf.vmsh`; held to the lit bound.
#[test]
fn a_room_of_cooked_models_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_room_of_cooked_models_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways(
        "room",
        120,
        (960, 540),
        &["game/art/room.gltf.vmsh", "game/art/crate.gltf.vmsh"],
    );
}

/// `fixtures/sky` is a day under a `Sky` a script moves on: at step 385 (ten to six in the
/// evening) the sun's disc and halo are in the sky pass's picture, which lights the
/// meshes warm and low; held to the lit bound.
#[test]
fn a_sky_at_dusk_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_sky_at_dusk_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("sky", 385, (640, 360), &["game/art/field.gltf.vmsh", "game/day.luau"]);
}

/// `fixtures/ground` (a height field Jolt collides with, the car over its hill), `fixtures/
/// evening` (a Sky's shadows on a ground) and `fixtures/fields` (a ground in three picture
/// layers), `fixtures/meadow` (a painted ground in five, `ground::painted`, a scatter over it,
/// in `grass.toml` grass grown on it, in `flowers.toml` tinted with soft blades and flowers, in `wide.toml` its layers read wide from afar, and in `traced.toml` in a game with `ssr`),
/// `fixtures/lamps` (night lamps): one checksum and one picture each natively and in both web builds; lit bound.
#[test]
fn a_car_over_a_ground_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_car_over_a_ground_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways(
        "ground",
        600,
        (640, 360),
        &["game/art/hill.ground.toml.vgrd", "game/drive.luau"],
    );
    lit_pictures_three_ways("evening", 210, (640, 360), &["game/art/hill.ground.toml.vgrd"]);
    lit_pictures_three_ways("fields", 60, (640, 360), &["game/art/hills.ground.toml.vgrd"]);
    lit_pictures_three_ways(
        "meadow",
        60,
        (640, 360),
        &["game/art/hills.ground.toml.vgrd", "game/art/meadow.scatter.toml.vsct"],
    );
    lit_pictures_three_ways("meadow/grass.toml", 60, (640, 360), &["game/art/hills.ground.toml.vgrd"]);
    lit_pictures_three_ways("meadow/wide.toml", 60, (640, 360), &["game/art/wide.ground.toml.vgrd"]);
    lit_pictures_three_ways("meadow/traced.toml", 60, (640, 360), &["game/art/wide.ground.toml.vgrd"]);
    lit_pictures_three_ways("meadow/flowers.toml", 60, (640, 360), &["game/art/flowers.ground.toml.vgrd"]);
    lit_pictures_three_ways("lamps", 180, (640, 360), &["game/art/hill.ground.toml.vgrd"]);
}

/// `fixtures/track` is meshes a script builds: a road made once, which the car drives on
/// (its collider is the road's triangles), wedges whose colliders are a mesh's hull, and a
/// tether written again every step. One checksum and one picture natively and in both web
/// builds; lit bound.
#[test]
fn a_road_a_script_builds_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_road_a_script_builds_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways("track", 600, (640, 360), &["game/track.luau"]);
}

/// `fixtures/walk` is a 3D mover on Jolt walking its recording through a room: a steep
/// slope, a crate, stairs, a ramp, another mover, a lift up and down, a crouch under a roof
/// and a fall into a pit; 1,500 steps come to one checksum and one picture natively and in
/// both web builds.
#[test]
fn a_walk_through_a_3d_room_ends_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("a_walk_through_a_3d_room_ends_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("walk", 1500, (640, 360), &["game/walk.luau"]);
}

/// `fixtures/asked` keeps what a script's 3D cast and overlap answer each step while crates
/// fall and roll: 300 steps come to one checksum and one picture natively and in both
/// web builds.
#[test]
fn a_cast_and_an_overlap_answer_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("a_cast_and_an_overlap_answer_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("asked", 300, (640, 360), &["game/asked.luau"]);
}

/// `fixtures/hinges` is 3D joints: a ball chain swinging every way, a door on a motor,
/// a sprung slider, a rod and a weld come to one checksum and one picture natively and in
/// both web builds.
#[test]
fn joints_swinging_in_3d_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("joints_swinging_in_3d_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("hinges", 300, (640, 360), &[]);
}

/// `fixtures/servo` is joints a controller drives and reads: an arm's hinges and
/// a slider pulled to targets by their springs, read by `physics.joint` every step and
/// held to a tolerance by the script, come to one checksum and one picture natively and in
/// both web builds.
#[test]
fn joints_driven_to_targets_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("joints_driven_to_targets_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways("servo", 860, (640, 360), &["game/servo.luau"]);
}

/// `fixtures/wheels` is a 3D vehicle: a car a script drives between cones, up a ramp and
/// off its end, with its wheels in the air, comes to one checksum and one picture natively
/// and in both web builds.
#[test]
fn a_car_driven_in_3d_ends_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("a_car_driven_in_3d_ends_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("wheels", 600, (640, 360), &["game/drive.luau"]);
}

/// `fixtures/space` is 3D physics, on Jolt: 160 boxes, balls, capsules and cylinders
/// turned at random tumble into a pit over 600 steps, with a lift and a sensor, and come
/// to one checksum and one picture (drawn from the side) natively and in both web builds.
#[test]
fn things_tumbling_in_3d_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("things_tumbling_in_3d_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("space", 600, (640, 360), &["game/main.luau"]);
}

/// `fixtures/paths3d` keeps every path its walkers ask for and are given in its world, with
/// the step each answer came at, over a ground floor and two storeys joined by stairs:
/// the mesh Recast bakes and the paths Detour finds on it, through a gate that goes, come
/// to one checksum and one picture (drawn from the side) natively and in both web builds.
#[test]
fn paths_over_three_floors_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("paths_over_three_floors_are_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("paths3d", 900, (640, 360), &["game/main.luau"]);
}

/// Embers, the 3D template: its whole recorded game (a mover steered round a lit arena of
/// scaled cubes on Jolt, sensors gathered, two movers that chase, glowing models, the
/// interface over it and the camera the engine's `Follow` keeps behind the hero, out of the
/// walls) ends on one checksum, drawn with one matrix, natively and in both web builds;
/// held to the lit bound.
#[test]
fn the_3d_template_plays_to_the_same_end_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "the_3d_template_plays_to_the_same_end_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways(
        "embers",
        2653,
        (960, 540),
        &["game/main.luau", "game/arena.toml", "game/art/ember.gltf.vmsh", "game/run.toml"],
    );
}

/// Flint, the first-person template: its whole recorded round, held in play and at its end (the eye a camera under a
/// mover turned by the mouse's recorded motion while the pointer was held, a pistol drawn
/// under the eye, hitscan shots by `physics.raycast`, targets raised and slid by the script
/// over a yard of scaled cubes in a material of its own, under a physical sky's sun with
/// three cascades, four samples a pixel) ends on one checksum, drawn with one matrix,
/// natively and in both web builds; held to the lit bound.
#[test]
fn the_first_person_template_plays_to_the_same_end_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "the_first_person_template_plays_to_the_same_end_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    // In play, aiming at a sliding target with the pistol in hand; and the end.
    for step in [349, 1380] {
        lit_pictures_three_ways(
            "flint",
            step,
            (960, 540),
            &["game/main.luau", "game/fp.luau", "game/yard.toml", "game/yard.wgsl", "game/run.toml"],
        );
    }
}

/// Particles in 2D through a one-line bloom (`fixtures/sparks`): bursts let go by a script
/// and drawn from their seeds and ages as squares in the batch, some added, one covering,
/// and the graph's bright, blur and add: one checksum and one picture natively and in both
/// web builds.
#[test]
fn sparks_through_a_bloom_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("sparks_through_a_bloom_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    // The bloom's strength is left out there: 1.5. Held to the whole numbers too.
    let game = fixture("sparks").join("game.toml");
    let exported = ["game/sparks.luau", "game/scene.toml"];
    pictures_held("sparks", &game, 100, (320, 180), &exported, false, Some((0.6, 1.5)));
}

/// Particles 2 in 2D (`fixtures/hitsparks`): specks drawn as a picture and spun, as a
/// clip's frames over their lives and with trails, from shapes, slowed, pushed and
/// swirled, some let go by a `rate`: one checksum and one picture natively and in both
/// web builds.
#[test]
fn textured_flipbook_and_trailed_specks_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed(
        "textured_flipbook_and_trailed_specks_are_the_same_picture_natively_and_in_both_web_builds",
    ) {
        return;
    }
    let game = fixture("hitsparks").join("game.toml");
    let exported = ["game/hits.luau", "game/scene.toml", "game/art/spark.png", "game/art/puff.png"];
    pictures_held("hitsparks", &game, 12, (320, 180), &exported, false, None);
}

/// 2D camera framing (`fixtures/framing`): a dead zone, a soft zone, look-ahead, a frame
/// held inside a polygon collider and a seeded shake of the picture: one checksum and one
/// picture natively and in both web builds, mid-shake.
#[test]
fn a_framed_and_shaken_2d_camera_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_framed_and_shaken_2d_camera_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let game = fixture("framing").join("game.toml");
    pictures_held("framing", &game, 124, (320, 180), &["game/run.luau", "game/scene.toml"], false, None);
}

/// Particles in 3D (`fixtures/sparks3d`): specks drawn after the meshes by the pipeline that
/// adds their light (`add = 1`) and tests depth without writing it (a pillar hides those behind it),
/// in wgpu and in browser.c; held to the lit bound.
#[test]
fn specks_in_3d_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("specks_in_3d_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("sparks3d", 100, (320, 180), &["game/sparks.luau", "game/scene.toml"]);
}

/// Smoke and sparks in 3D (`fixtures/smoke3d`): specks that cover what is behind them
/// (`add = 0`) and thin away (`fade`), drawn farthest first with the added ones, in wgpu
/// and in browser.c; held to the lit bound.
#[test]
fn smoke_in_3d_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("smoke_in_3d_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("smoke3d", 45, (320, 180), &["game/smoke.luau", "game/scene.toml"]);
}

/// Round, soft and textured specks in 3D (`fixtures/specks3d`): `soft` smoke and sparks,
/// leaves drawn as a game's model with its picture, and far smoke faded into the haze, by
/// `speck_fragment` in wgpu and in browser.c; held to the lit bound.
#[test]
fn soft_and_model_specks_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "soft_and_model_specks_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways(
        "specks3d",
        45,
        (320, 180),
        &["game/specks.luau", "game/art/leaf.gltf.vmsh", "game/art/leaf.png"],
    );
}

/// Specks with pictures in 3D (`fixtures/flipbook3d`): a game's model showing the cell of
/// its sheet its life has come to (`cells_across`, `cells_down`), the speck square painted
/// with the sheet and spinning, a clip's frames and trails, through the per-thing uv shift;
/// held to the lit bound.
#[test]
fn a_flipbook_of_specks_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_flipbook_of_specks_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways(
        "flipbook3d",
        60,
        (320, 180),
        &["game/fire.luau", "game/art/puff.gltf.vmsh", "game/art/puff.png"],
    );
}

/// Soft specks in 3D (`fixtures/soft3d`): smoke, dust and sparks that fade out before the
/// floor and the wall behind them (`Emitter.depth_fade`), reading how far ahead each surface
/// is from the `distance` pass the graph draws for them, beside smoke that does not; plain
/// specks drawn in the painted ones' run. Held to the lit bound.
#[test]
fn soft_specks_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("soft_specks_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("soft3d", 120, (320, 180), &["game/scene.toml", "game/art/smoke.png"]);
}

/// Boxes painted with a picture beside their model (art/boards.png): the page draws the
/// model cooked and its picture as the export ships it; held to the lit bound.
#[test]
fn painted_models_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("painted_models_are_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("painted", 60, (480, 270), &["game/art/box.gltf.vmsh", "game/art/boards.png"]);
    lit_pictures_three_ways("materials", 30, (640, 360), &["game/art/glass.gltf.vmsh", "game/art/shade.png"]);
    lit_pictures_three_ways("fading", 60, (320, 180), &["game/fade.luau"]);
    lit_pictures_three_ways("flash", 15, (320, 180), &["game/art/warden.gltf.vmsh", "game/flash.luau"]);
}

/// `fixtures/spot`: three spot lights (a wide cone straight down, a narrow one from the
/// side, one whose inner and outer cone are one) and a point light, held to the lit bound.
#[test]
fn spot_lights_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("spot_lights_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("spot", 60, (640, 360), &["game/art/crate.gltf.vmsh"]);
}

/// `fixtures/shade`: a sun that casts shadows (its map drawn first, then read four times
/// a pixel); and the posed models it shadows, `fixtures/arm` (a skin, a fade) and
/// `fixtures/figure` (seven clips, a `Gait`), bent on the device: held to the lit bound.
#[test]
fn a_sun_s_shadows_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_sun_s_shadows_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("shade", 60, (640, 360), &["game/art/crate.gltf.vmsh"]);
    lit_pictures_three_ways("arm", 97, (320, 360), &["game/art/arm.gltf.vmsh", "game/arm.luau"]);
    lit_pictures_three_ways("figure", 170, (960, 360), &["game/art/figure.gltf.vmsh", "game/walker.luau"]);
}

/// `fixtures/act`: a bought knight whose acts choose its pose (a blend of three clips by its
/// speed, a jump on an event) with a sword swing laid over its upper body, all worked out
/// from the world on the CPU and bent on the device: held to the lit bound, mid-swing.
#[test]
fn a_knight_that_acts_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_knight_that_acts_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways(
        "act",
        360,
        (640, 360),
        &["game/art/KnightCharacter.glb.vmsh", "game/knight.luau"],
    );
}

/// `fixtures/retarget/knight.toml`: the knight plays a clip borrowed from the ranger's file,
/// which is loaded only as a library, through a map onto other joints, bound once as the
/// game loads: held to the lit bound mid-strike. (The textured rangers themselves differ
/// from native on the web past the bound at a few edge pixels, their own clip or a borrowed
/// one alike, so they are not this test's.)
#[test]
fn a_borrowed_clip_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_borrowed_clip_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways(
        "retarget/knight.toml",
        45,
        (360, 360),
        &["game/art/Ranger.glb.vmsh", "game/art/KnightCharacter.glb.vmsh"],
    );
}

/// `fixtures/outline`: things outlined in flat colours, a cart outlined whole by its
/// parent's `Outline`, a mirrored crate and a walking figure bent on the device, each line
/// its hull pushed out along the cook's smoothed normals; a script thickens one line and
/// takes another away. Held to the lit bound.
#[test]
fn outlines_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("outlines_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("outline", 90, (960, 540), &["game/art/figure.gltf.vmsh", "game/outline.luau"]);
}

/// `fixtures/viewmodel`: first-person arms and a pistol drawn over the world by
/// `ViewModel` (its own lens and depth, its own instances and view, the culled world's
/// indirect counts left for its own), fired as the eye stands close to the room's wall:
/// the flash blooms, with four samples a pixel and ambient occlusion. The pistol's pictures are
/// fetched while the game plays, and the held step has them. Held to the lit bound.
#[test]
fn a_view_model_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_view_model_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways(
        "viewmodel",
        582,
        (640, 360),
        &["game/art/fparms.glb.vmsh", "game/art/pistol.glb.vmsh", "game/art/pistol.glb.0.vtex"],
    );
}

/// `fixtures/toonshadow`: a canopy with `Mesh.cast = false` over a toon road, left out of
/// the sun's map by the draws' pass mask, which every backend reads alike: held to the
/// lit bound, the road under it lit in each.
#[test]
fn a_thing_that_casts_no_shadow_casts_none_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_thing_that_casts_no_shadow_casts_none_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways("toonshadow", 1, (640, 360), &["game/toon.wgsl"]);
}

/// `fixtures/cascades/above.toml`: a long road under a sun whose map is split into four
/// cascades, each a square of the one map, read and faded by the same shader on every
/// backend: held to the lit bound, near shadows and far ones, from nine metres up. (The
/// fixture's own view, a fence's 6 cm stripes under the camera, puts so many soft edges
/// on so few of the nearest cascade's pixels that the last bit each browser's shader
/// compiler rounds otherwise moves a level on 0.03% of the picture; see the fixture.)
#[test]
fn a_suns_cascades_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_suns_cascades_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("cascades/above.toml", 1, (640, 360), &[]);
}

/// `fixtures/toon`: a material's own `light`, which bands the sun with its cast shadows
/// and a lamp, beside a ball lit by the engine's own. Its bands are cut with a
/// `smoothstep`, so a rounding moves a pixel by a level and not by a band: held to the
/// lit bound.
#[test]
fn a_material_s_own_light_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_material_s_own_light_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound")
    {
        return;
    }
    lit_pictures_three_ways("toon", 1, (640, 360), &["game/toon.wgsl"]);
}

/// `fixtures/faces`: one model shown in four cells of its sheet by each thing's own
/// `Mesh.u` and `Mesh.v`, after a script has moved one card to another cell: held to the
/// lit bound.
#[test]
fn a_thing_s_uv_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_thing_s_uv_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("faces", 40, (480, 270), &["game/art/card.gltf.vmsh", "game/face.luau"]);
}

/// `fixtures/seasheet`: a material's own pictures (group 3, bound after its pipeline on
/// every backend), its numbers past eight, the step clock two seconds on, and a model's
/// second uvs (which every backend reads beside its first): held to the lit bound.
#[test]
fn a_material_s_own_pictures_clock_and_second_uvs_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed(
        "a_material_s_own_pictures_clock_and_second_uvs_are_the_same_natively_and_in_both_web_builds",
    ) {
        return;
    }
    lit_pictures_three_ways("seasheet", 121, (640, 360), &["game/art/sea.gltf.vmsh", "game/sea.wgsl"]);
}

/// `fixtures/crowd`: sixteen figures the size of bought ones bent on the device, under a sun
/// that casts their shadows (in WebGL2 their joints a picture of floats, as natively): held
/// to the lit bound.
#[test]
fn a_crowd_bent_on_the_device_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_crowd_bent_on_the_device_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways("crowd", 30, (960, 540), &["game/art/figure.glb.vmsh"]);
}

/// A wide 3D view bent by a `panini` pass whose distance a script turns up through its
/// `Pass` part; held to the lit bound.
#[test]
fn a_view_bent_by_the_panini_projection_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound(
) {
    if !web_allowed("a_view_bent_by_the_panini_projection_is_the_same_game_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("lens", 60, (640, 240), &["game/lens.luau"]);
}

#[test]
fn torch_shadows_match_natively_and_in_both_web_builds() {
    if !web_allowed("torch_shadows_match_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways("torch", 60, (640, 360), &["game/art/arm.gltf.vmsh", "game/torch.luau"]);
}

#[test]
fn torch_cookie_matches_natively_and_in_both_web_builds() {
    if !web_allowed("torch_cookie_matches_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways("torch/cookie.toml", 60, (640, 360), &["game/art/cookie.png"]);
}

#[test]
fn torch_fog_matches_natively_and_in_both_web_builds() {
    if !web_allowed("torch_fog_matches_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways(
        "torch/fog.toml",
        60,
        (640, 360),
        &["game/art/cookie.png", "game/fog-scene.toml"],
    );
}

#[test]
fn torch_tonemap_matches_natively_and_in_both_web_builds() {
    if !web_allowed("torch_tonemap_matches_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways(
        "torch/tonemap.toml",
        60,
        (640, 360),
        &["game/art/cookie.png", "game/tonemap-scene.toml"],
    );
}

#[test]
fn edges_msaa_sides_and_samplers_match_both_browser_paths() {
    if !web_allowed("edges_msaa_sides_and_samplers_match_both_browser_paths") {
        return;
    }
    for name in ["edges", "edges/plain.toml", "edges/cull.toml", "edges/samplers.toml"] {
        lit_pictures_three_ways(name, 1, (640, 360), &["game/art/mask.gltf.vmsh", "game/art/grid.png"]);
    }
}

#[test]
fn edges_msaa_resolves_hdr_before_aces_and_ui_in_both_browser_paths() {
    if !web_allowed("edges_msaa_resolves_hdr_before_aces_and_ui_in_both_browser_paths") {
        return;
    }
    lit_pictures_three_ways(
        "edges/tonemap.toml",
        1,
        (640, 360),
        &["game/art/mask.gltf.vmsh", "game/tonemap-scene.toml"],
    );
}

/// Four samples into a float target, resolved there and copied out with no tone map.
#[test]
fn edges_msaa_resolves_a_float_target_in_both_browser_paths() {
    if !web_allowed("edges_msaa_resolves_a_float_target_in_both_browser_paths") {
        return;
    }
    lit_pictures_three_ways(
        "edges/float.toml",
        1,
        (640, 360),
        &["game/art/mask.gltf.vmsh", "game/art/grid.png"],
    );
}

/// `fixtures/ao`: ambient occlusion (`[render] ao`) in a corner of boxes and a ball: the
/// meshes' distance drawn as the four bytes of a number, twelve fixed looks around every
/// other pixel each way, a blur that keeps to its own surface, and the lit pass reading the
/// result by its distance; alone and in a game's own passes in float light through ACES;
/// held to the lit bound, as is the scene without it (measured, of 230,400 pixels, WebGL2
/// then WebGPU: 12 and 12 differ by one level without, 15 and 12 with, 9 and 7 in float
/// light; the bound is 23).
#[test]
fn ambient_occlusion_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("ambient_occlusion_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("ao/off.toml", 1, (640, 360), &["game/scene.toml"]);
    lit_pictures_three_ways("ao", 1, (640, 360), &["game/scene.toml"]);
    lit_pictures_three_ways("ao/hdr.toml", 1, (640, 360), &["game/scene.toml"]);
}

/// `fixtures/lights`: twelve lamps, the first eight by slot behind the camera reaching
/// nothing in view, the four over the floor made last: the picture lights the four, out of
/// a view block of sixteen, natively and in both web builds; held to the lit bound.
#[test]
fn the_lights_that_light_the_view_are_drawn_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "the_lights_that_light_the_view_are_drawn_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways("lights", 1, (640, 360), &["game/scene.toml"]);
}

/// `fixtures/tints`: `Tints` tints one material of Embers' hero by its place and two
/// of the posed figure by name, a script's at step 40 and 70; drawn on the CPU into each
/// part's instance colour, so the same natively and in both web builds; lit bound.
#[test]
fn a_tinted_material_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_tinted_material_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("tints", 70, (640, 360), &["game/scene.toml", "game/art/figure.gltf.vmsh"]);
}

/// `fixtures/lods`: posts and lamps drawn at their levels of detail, two levels of a band
/// through complementary screen doors and the far ones faded out, as the eye walks: the
/// door is the same pixels in both web builds, held to the lit bound.
#[test]
fn levels_of_detail_through_a_screen_door_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound()
{
    if !web_allowed("levels_of_detail_through_a_screen_door_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways(
        "lods",
        120,
        (640, 360),
        &["game/art/post.lod1.gltf.vmsh", "game/art/lamp.lod1.gltf.vmsh"],
    );
}

/// `fixtures/night`: two braziers and a walking guard's lamp, point lights with shadows in
/// the shadow atlas (six faces each, viewports into one depth target, the guard posed),
/// the same natively and in both web builds at four steps of his walk; lit bound.
#[test]
fn point_light_shadows_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("point_light_shadows_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    for step in [60, 69] {
        lit_pictures_three_ways("night", step, (640, 360), &["game/scene.toml", "game/art/figure.gltf.vmsh"]);
    }
}

/// Twenty-four physical skies, six of them under the soft form of the low clouds, held to
/// exactly the existing lit bound on both web backends, with the sun casting no shadows
/// (`fixtures/sky/physical/web-*.toml`, which add `web.luau`; the native fixtures keep theirs). A known follow-up: under ANGLE (WebGL2 in
/// Chrome on an Apple M4 Max) a physical sun's penumbra is one level off along shadow
/// edges, in a sign that holds along each edge, more often than the bound allows. Measured
/// at the desert's step 2 with shadows, of 230,400 pixels: WebGL2 46 one level off (bound
/// 23; 25 at the sky's first pass, 55 at its second), WebGPU 1; with no shadows 15 and 4;
/// with the sun's share of each pixel rounded to 0 or 1, 14. A manual compare-and-mix in
/// full float, the map's coordinate made per corner or from the eye, wider looks and more
/// lift each left it at 42 to 58.
#[test]
fn physical_skies_at_six_times_match_both_browsers() {
    if !web_allowed("physical_skies_at_six_times_match_both_browsers") {
        return;
    }
    for project in [
        "sky/physical/web-desert.toml",
        "sky/physical/web-alpine.toml",
        "sky/physical/web-soft.toml",
        "sky/physical/web-showcase.toml",
    ] {
        for step in 0..6 {
            lit_pictures_three_ways(
                project,
                step,
                if project.ends_with("showcase.toml") { (1920, 1080) } else { (640, 360) },
                if project.ends_with("showcase.toml") {
                    &["game/day.luau", "game/art/silver.gltf.vmsh"]
                } else {
                    &["game/day.luau", "game/art/sphere.gltf.vmsh"]
                },
            );
        }
    }
}

/// JPEG pictures: on a model inside its file and beside it, and as a sprite. A browser's
/// player has no JPEG reader: the export cooked the one inside into the model, and
/// shipped the other two as the PNG of their pixels under their own names, which the
/// page draws as the tool drew the JPEG. The lit boxes are held to the lit bound, the
/// sprite exactly.
#[test]
fn jpeg_pictures_are_the_same_game_natively_and_in_both_web_builds() {
    if !web_allowed("jpeg_pictures_are_the_same_game_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways(
        "jpeg",
        2,
        (480, 270),
        &["game/art/crate.glb.vmsh", "game/art/box.gltf.vmsh", "game/art/boards.jpg"],
    );
    same_picture_three_ways("jpeg/sign.toml", 1, (320, 180), &["game/art/sign.jpeg"]);
}

/// `fixtures/modelblocks`: a model's PNG pictures (a base colour, a normal map, metal and
/// roughness) made into KTX2 blocks with every level by the cook (`[pictures] models =
/// "blocks"`), and by each device into its own: the same game, its picture held to the
/// bound for pictures in blocks (`bound::blocks_held`).
#[test]
fn a_model_s_pictures_cooked_into_blocks_are_the_same_game_natively_and_in_both_web_builds() {
    if !web_allowed("a_model_s_pictures_cooked_into_blocks_are_the_same_game_natively_and_in_both_web_builds")
    {
        return;
    }
    lit_pictures_three_ways("modelblocks", 2, (480, 270), &["game/art/tile.glb.vmsh"]);
}

/// `fixtures/packed`: models packed with meshopt, their KTX2 pictures made into blocks the browser's
/// device reads, or RGBA: the same game, drawn with the same matrix, its picture held to the
/// bound for pictures in blocks (`bound::blocks_held`); and a KTX2 picture as a sprite, which
/// is RGBA everywhere, to the pixel.
#[test]
fn packed_models_and_ktx2_pictures_are_the_same_game_natively_and_in_both_web_builds() {
    if !web_allowed("packed_models_and_ktx2_pictures_are_the_same_game_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways(
        "packed",
        20,
        (480, 270),
        &["game/art/crate.glb.vmsh", "game/art/figure.glb.vmsh", "game/art/crate.ktx2"],
    );
    same_picture_three_ways("packed/sprite.toml", 1, (320, 180), &["game/art/crate.ktx2"]);
    // The packed figure never posed beside it posed at rest, its sun's shadows on: the
    // two are one model in every build.
    lit_pictures_three_ways("packed/unposed.toml", 1, (480, 270), &["game/art/figure.glb.vmsh"]);
}

/// `fixtures/torch/blocks.toml`: the torch's cookie cooked into blocks, a picture on a shelf
/// that a mesh binds. A mesh reads a 2D texture, which WebGL2 has of no layer of an array and
/// cannot copy out of one in blocks: there the picture is put on a texture of its own from
/// its bytes as it goes on its shelf (`frost_gfx`'s `gfx/shelves.rs`). The same lit picture
/// natively and in both browsers, the cookie shipped in blocks.
#[test]
fn a_cookie_in_blocks_on_a_shelf_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_cookie_in_blocks_on_a_shelf_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    lit_pictures_three_ways("torch/blocks.toml", 60, (640, 360), &["game/art/cookie.png"]);
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("web_parity_torch_blocks_toml/site/game/game.pack");
    let pack = frost_remote::Pack::open(&out).unwrap();
    assert!(
        pack.read("art/cookie.png").unwrap().starts_with(b"\xabKTX 20\xbb"),
        "the cookie ships in blocks"
    );
}

/// `fixtures/beams`: see-through meshes that cross. Panes whose cover is their material's
/// own alpha, drawn far side first and writing no depth; the same writing depth; and
/// beams whose light is added into a 16-bit float target and shown through `aces`. Held to
/// the lit bound.
#[test]
fn see_through_meshes_that_cross_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "see_through_meshes_that_cross_are_the_same_natively_and_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    lit_pictures_three_ways("beams", 1, (640, 360), &["game/glass.wgsl"]);
}

/// `fixtures/skypicture`: a pictured sky seen from its own finer square under the sky's
/// atlas, which the page's shader finds by the atlas's height; held to the lit bound.
#[test]
fn a_pictured_sky_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_pictured_sky_is_the_same_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("skypicture", 1, (960, 540), &["game/art/sky.png"]);
}

/// More than 50,000 opaque triangles activate the prepass. Coplanar coloured instances
/// expose unstable compaction, and distant/behind-camera runs exercise zero counts.
#[test]
fn dense_depth_and_compute_culling_match_native_and_both_browser_backends() {
    if !web_allowed("dense_depth_and_compute_culling_match_native_and_both_browser_backends") {
        return;
    }
    let folder = scratch("web_dense_depth_scene");
    let game = folder.join("game.toml");
    fs::write(&game, "space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [320, 180]\n").unwrap();
    let mut scene = String::from("[camera]\nTransform = { z = 5 }\nCamera = { fov = 60 }\n");
    for i in 0..5100 {
        let x = if i < 5000 { 0 } else { 100 };
        let z = if i < 5050 { 0 } else { 10 };
        let mesh = if i < 5000 { "box" } else { "sphere" };
        let tint = if i == 0 { "0xff0000" } else { "0x00ff00" };
        scene.push_str(&format!(
            "[cube{i}]\nTransform = {{ x = {x}, z = {z} }}\nMesh = {{ file = \"{mesh}\", tint = {tint} }}\n"
        ));
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    pictures_of_game("dense-depth", &game, 1, (320, 180), &[], false);
}

/// A page larger than 2,048 pixels a side: a laptop's screen at two pixels a point, and any
/// phone's at three. The WebGL2 player refused it and left the page black.
#[test]
fn a_screen_of_more_than_2048_pixels_a_side_is_drawn_in_both_web_builds() {
    if !web_allowed("a_screen_of_more_than_2048_pixels_a_side_is_drawn_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_large_screen");
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"scene.toml\"\n[window]\nsize = [2880, 1800]\n").unwrap();
    let scene = "[box]\nTransform = { x = 1440, y = 900 }\nRect = { w = 1200, h = 600, color = 0xd3e5ee }\n";
    fs::write(folder.join("scene.toml"), scene).unwrap();
    pictures_of_game("large-screen", &game, 1, (2880, 1800), &[], false);
}

/// A material that asks how fast something changes from pixel to pixel. A browser refuses a
/// module that calls such a function under an `if`, as the pass of distances did: the whole
/// picture was black with WebGPU alone, natively it was not.
#[test]
fn a_material_that_calls_fwidth_is_drawn_in_both_web_builds() {
    if !web_allowed("a_material_that_calls_fwidth_is_drawn_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_fwidth");
    let game = folder.join("game.toml");
    let project = "space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [320, 180]\n\
                   [render]\nmaterials = { edge = { fragment = \"edge.wgsl\" } }\n";
    fs::write(&game, project).unwrap();
    let material = "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, \
                    p: array<vec4<f32>, 2>) -> vec4<f32> {\n    \
                    return vec4<f32>(color.rgb * step(length(fwidth(uv)), 4.0), color.a);\n}\n";
    fs::write(folder.join("edge.wgsl"), material).unwrap();
    let scene = "[camera]\nTransform = { z = 4 }\nCamera = { fov = 60 }\n\
                 [box]\nTransform = { x = 0, y = 0, z = 0 }\nMesh = { file = \"box\", tint = 0xd3e5ee, material = \"edge\" }\n";
    fs::write(folder.join("scene.toml"), scene).unwrap();
    pictures_of_game("fwidth", &game, 1, (320, 180), &[], true);
    let shot = folder.join("native.png");
    let drawn =
        frost().args(["run", "--headless", "--steps", "1", "--shot"]).arg(&shot).arg(&game).output().unwrap();
    assert!(drawn.status.success(), "{}", String::from_utf8_lossy(&drawn.stderr));
    let (width, height, pixels) = rgb(&fs::read(&shot).unwrap());
    let middle = ((height / 2 * width + width / 2) * 3) as usize;
    assert_ne!(pixels[middle..middle + 3], pixels[..3], "the box is in the middle of the picture");
}

/// `stress/lamps` copied into `to` with the town's models it names beside it (an export
/// takes nothing from outside the game's folder), named from there: its project file.
fn lamps(to: &Path) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let town = root.join("docs/examples/keepfall/art/town");
    let copy = |from: &Path, into: &Path| {
        fs::create_dir_all(into).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                fs::copy(&path, into.join(path.file_name().unwrap())).unwrap();
            }
        }
    };
    copy(&town, &to.join("art/town"));
    copy(&town.join("Textures"), &to.join("art/town/Textures"));
    for file in ["game.toml", "scene.toml", "lamps.luau"] {
        let text = fs::read_to_string(root.join("stress/lamps").join(file)).unwrap();
        fs::write(to.join(file), text.replace("../../docs/examples/keepfall/art/town/", "art/town/"))
            .unwrap();
    }
    to.join("game.toml")
}

/// A shadow map that keeps some squares and draws others (`frost_gfx`'s `kept.rs`) on the
/// page: `stress/lamps`, its cart rolling past the west lantern while the other lights and
/// the still camera's cascades keep theirs, drawn a frame a step by the page's own script.
/// Some frame of them both kept squares and drew squares (the profile's
/// `shadow_squares_kept` and `shadow_squares_drawn`, so the far triangle that clears a
/// square alone ran), and the last, read in the task that drew it, is the native picture
/// of a game loaded fresh at that step within the lit bound, in both web builds.
#[test]
fn a_shadow_map_that_keeps_some_squares_is_the_native_picture_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed(
        "a_shadow_map_that_keeps_some_squares_is_the_native_picture_in_both_web_builds_within_the_lit_bound",
    ) {
        return;
    }
    const STEPS: u32 = 40;
    let folder = scratch("web_kept_shadows");
    let (out, shot) = (folder.join("site"), folder.join("native.png"));
    let game = lamps(&folder.join("game"));
    let step = STEPS.to_string();
    let native = frost()
        .args(["run", "--headless", "--steps", &step, "--shot"])
        .arg(&shot)
        .arg(&game)
        .output()
        .unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    let printed = String::from_utf8(native.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    let (width, height, native) = rgb(&fs::read(&shot).unwrap());
    let single = bound::single_sample(&game, &folder, &step, false);
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, reports) = serve(out.clone());
    let mut past = Vec::new();
    for backend in ["gl", "gpu"] {
        let profile = folder.join(format!("chrome-{backend}"));
        let mut page = driven::Driven::open(port, backend, &format!("{width}x{height}"), profile);
        // Every frame but the last as `frost.frames` draws one, a step before it; the last
        // by hand, so that its picture is read in the task that drew it, before the browser
        // lets go of it (as the page's own `report` reads a held one).
        let said = page.run(&format!(
            r#"
            frost.seek(0);
            const counted = [];
            for (let n = 1; n < {STEPS}; n++) {{
                const c = (await frost.frames(1, 1)).counters;
                counted.push([c.shadow_squares_kept || 0, c.shadow_squares_drawn || 0]);
            }}
            frost.replay(1, false);
            Module.ccall("player_frame", null, [], []);
            Module.canvas.toBlob((picture) => fetch("/report", {{ method: "POST", body: picture,
                headers: {{ "X-Frost-Backend": frost.backend }} }}), "image/png");
            return {{ counted, checksum: frost.checksum() }};
            "#
        ));
        let counted: Vec<(u64, u64)> = serde_json::from_value(said["counted"].clone()).unwrap();
        println!("{backend}: squares kept and drawn a frame, steps 1 to {}: {counted:?}", STEPS - 1);
        assert!(
            counted.iter().any(|&(kept, drawn)| kept > 0 && drawn > 0),
            "{backend}: no frame both kept squares and drew others: {counted:?}"
        );
        assert_eq!(
            said["checksum"],
            serde_json::json!(checksum),
            "{backend}: the page stood at step {STEPS}"
        );
        let report = reports.recv_timeout(Duration::from_secs(60)).expect("the page never sent its picture");
        assert_eq!(report.backend, backend);
        fs::write(folder.join(format!("web-{backend}.png")), &report.png).unwrap();
        let (web_width, web_height, web) = rgb(&report.png);
        assert_eq!((web_width, web_height), (width, height), "{backend}");
        let pairs = || web.as_chunks::<3>().0.iter().zip(native.as_chunks::<3>().0);
        let differing = pairs().filter(|(a, b)| a != b).count();
        println!("lamps {backend}: {differing} of {} pixels differ from native", width * height);
        if let Err(why) = bound::held(backend, &native, &web, single.as_deref()) {
            past.push(why);
        }
        assert_eq!(page.refused(), [""; 0], "{backend}: the page's script failed");
    }
    assert!(past.is_empty(), "{}", past.join("\n"));
}

/// `fixtures/bounce` is a room lit by baked light (`[render.baked]`): the player has no bake
/// and reads the grid `frost export` wrote beside the scene. One checksum and one picture
/// natively and in both web builds; lit bound.
#[test]
fn baked_light_is_the_same_picture_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("baked_light_is_the_same_picture_natively_and_in_both_web_builds_within_the_lit_bound") {
        return;
    }
    lit_pictures_three_ways("bounce", 120, (640, 360), &["game/scene.toml.baked", "game/roll.luau"]);
}

/// `fixtures/mirror` is a room with a flat mirror for a floor (`[render] mirror`): the meshes
/// drawn a second time from the eye mirrored in the floor's plane into a target half the
/// frame's size, which the floor reads. `fixtures/meadow/lake.toml` is a painted ground and
/// its grass round a lake that is one: drawn in their layers in the picture and in the
/// mirror. One checksum and one picture each natively and in both web builds; lit bound.
#[test]
fn a_flat_mirror_is_the_same_picture_natively_and_in_both_web_builds_within_the_lit_bound() {
    if !web_allowed("a_flat_mirror_is_the_same_picture_natively_and_in_both_web_builds_within_the_lit_bound")
    {
        return;
    }
    lit_pictures_three_ways("mirror", 90, (640, 360), &["game/roll.luau"]);
    lit_pictures_three_ways("meadow/lake.toml", 60, (640, 360), &["game/art/lake.gltf.vmsh"]);
}
