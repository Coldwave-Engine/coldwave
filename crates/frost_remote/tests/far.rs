//! Far pictures: which models the engine draws from pictures of them where they are small in
//! the picture, with nothing said and by what is said; and what `frost check` says of them.

mod common;

use common::fixtures;
use frost_remote::Session;

/// The corners of [`many`]'s one triangle, a sliver: at 0, a 64th to the right, 2 up.
const CORNERS: &str = "AAAAAAAAAAAAAAAAAACAPAAAAAAAAAAAAAAAAAAAAEAAAAAA";

/// A model of `triangles` triangles, each the same one, two metres tall.
fn many(triangles: usize) -> String {
    let (count, long) = (triangles * 3, triangles * 6);
    let (bytes, indices) = (36 + long, "AAABAAIA".repeat(triangles));
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0.015625,2,0]}},{{"bufferView":1,"componentType":5123,"count":{count},"type":"SCALAR"}}],"bufferViews":[{{"buffer":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":{long}}}],"buffers":[{{"byteLength":{bytes},"uri":"data:application/octet-stream;base64,{CORNERS}{indices}"}}]}}"#
    )
}

/// A game of the models `named` drawn as `scene` says, its project's `[lods]` as `lods` says.
fn game(models: &[(&str, String)], scene: &str, lods: &str) -> Session {
    let camera = "[camera]\nTransform = { y = 1, z = 9 }\nCamera = {}\n";
    let mut files = vec![
        ("game.toml".to_owned(), format!("space = \"3d\"\nscene = \"s.toml\"\n{lods}")),
        ("s.toml".to_owned(), format!("{camera}{scene}")),
        ("wood.places".to_owned(), "0 0 -20\n4 0 -20\n".to_owned()),
    ];
    files.extend(models.iter().map(|(name, text)| ((*name).to_owned(), text.clone())));
    Session::from_files(std::path::Path::new("game.toml"), files).unwrap()
}

/// The models a session draws from far pictures, by the names an export ships them under.
fn far(session: &Session) -> Vec<String> {
    session.far_files().into_iter().map(|(_, name)| name).collect()
}

fn wood(said: &str) -> String {
    format!("kinds = [{{ model = \"tree.gltf\", places = \"wood.places\"{said} }}]\n")
}

const WOOD: &str = "[wood]\nTransform = {}\nScatter = { file = \"wood.scatter.toml\" }\n";

#[test]
fn a_strewn_model_of_many_triangles_has_far_pictures_with_nothing_said() {
    let strewn = |triangles: usize, said: &str, lods: &str| {
        let models = [("tree.gltf", many(triangles)), ("wood.scatter.toml", wood(said))];
        far(&game(&models, WOOD, lods))
    };
    let has = ["tree.gltf.vfar"];
    // More triangles than a frame of its pictures has pixels, and not one fewer.
    assert_eq!(strewn(4097, "", ""), has);
    assert_eq!(strewn(4096, "", ""), Vec::<String>::new());
    // What is said comes first: for the kind, and for every model.
    assert_eq!(strewn(4097, ", impostor = 0", ""), Vec::<String>::new());
    assert_eq!(strewn(4097, "", "[lods]\nimpostor = 0\n"), Vec::<String>::new());
    assert_eq!(strewn(12, ", impostor = 0.05", ""), has);
    assert_eq!(strewn(12, ", impostor = 0.05", "[lods]\nimpostor = 0\n"), has);
}

/// Of a wood of many light trees it is their number that makes the load: a million triangles
/// as they are drawn far off, at the model's last level.
#[test]
fn a_model_of_fewer_triangles_has_far_pictures_where_its_places_are_a_load() {
    let strewn = |triangles: usize, count: usize, last: Option<usize>| {
        let mut models = vec![
            ("tree.gltf", many(triangles)),
            (
                "wood.scatter.toml",
                "kinds = [{ model = \"tree.gltf\", places = \"many.places\" }]\n".to_owned(),
            ),
            ("many.places", (0..count).map(|n| format!("{n} 0 -20\n")).collect()),
        ];
        models.extend(last.map(|last| ("tree.lod1.gltf", many(last))));
        !far(&game(&models, WOOD, "")).is_empty()
    };
    assert!(strewn(2000, 500, None) && !strewn(2000, 499, None));
    assert!(!strewn(2000, 500, Some(1999)) && strewn(2100, 500, Some(2000)));
    assert!(!strewn(512, 3000, None), "too few to be worth a square");
}

#[test]
fn things_of_one_model_of_many_triangles_have_far_pictures_once_there_are_several() {
    let things = |count: usize| {
        let scene: String = (0..count)
            .map(|n| {
                format!("[tree{n}]\nTransform = {{ x = {n}, z = -20 }}\nMesh = {{ file = \"tree.gltf\" }}\n")
            })
            .collect();
        far(&game(&[("tree.gltf", many(5000))], &scene, ""))
    };
    assert_eq!(things(8), ["tree.gltf.vfar"]);
    assert_eq!(things(7), Vec::<String>::new(), "a few are drawn as they are");
}

/// Far pictures nobody asked for are no reason to refuse a game: that there are none is said,
/// and the model is drawn as it was. Ones a kind asks for by name are.
#[test]
fn a_model_no_far_pictures_can_be_made_of_is_said_by_frost_check() {
    // Stood in the file larger than its reach can be said.
    let flat =
        many(5000).replace(r#""nodes":[{"mesh":0}]"#, r#""nodes":[{"mesh":0,"scale":[1e25,1e25,1e25]}]"#);
    let models = |said: &str| [("tree.gltf", flat.clone()), ("wood.scatter.toml", wood(said))];
    let session = game(&models(""), WOOD, "");
    assert_eq!(far(&session), Vec::<String>::new());
    let warned = said(&session, "W0471");
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(warned[0].starts_with("W0471 tree.gltf: no far pictures could be made of it"), "{}", warned[0]);
    assert!(warned[0].contains("it reaches inf metres"), "{}", warned[0]);
    let mut files = vec![("game.toml".to_owned(), "space = \"3d\"\nscene = \"s.toml\"\n".to_owned())];
    files.push(("s.toml".to_owned(), WOOD.to_owned()));
    files.push(("wood.places".to_owned(), "0 0 0\n".to_owned()));
    files.extend(models(", impostor = 0.05").map(|(name, text)| (name.to_owned(), text)));
    let refused = Session::from_files(std::path::Path::new("game.toml"), files).map(drop).unwrap_err();
    assert!(refused.to_string().contains("its far pictures: it reaches inf metres"), "{refused}");
}

/// A game of one pine of the copse, eighty metres before the eye, as a kind whose far places
/// are all of them (`impostor = 1`), drawn with a material whose `fragment` is `body`.
fn far_pine(body: &str) -> Session {
    pine_said(body, ", impostor = 1")
}

/// The same, its kind saying `said`.
fn pine_said(body: &str, said: &str) -> Session {
    let fragment = format!(
        "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {{ {body} }}\n"
    );
    let files = [
        ("game.toml", "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"s.luau\"]\n[window]\nsize = [64, 64]\n[render]\nmaterials = { bark = { fragment = \"bark.wgsl\" } }\n".to_owned()),
        ("s.toml", "[camera]\nTransform = { y = 3 }\nCamera = { fov = 12 }\n[sky]\nSky = {}\n[numbers]\nMaterial = { of = \"bark\", p0 = 0.2, p1 = 0.7, p2 = 0.4 }\n[wood]\nTransform = {}\nScatter = { file = \"wood.scatter.toml\" }\n".to_owned()),
        ("s.luau", "local oak = \"oak.gltf\"\n".to_owned()),
        ("wood.scatter.toml", format!("kinds = [{{ model = \"pine.gltf\", places = \"wood.places\", material = \"bark\", p = [0.9, 0.2, 0.5, 1]{said} }}]\n")),
        ("wood.places", "0 0 -80\n".to_owned()),
        ("bark.wgsl", fragment),
        ("pine.gltf", pine()),
    ]
    .map(|(name, text)| (name.to_owned(), text));
    Session::from_files(std::path::Path::new("game.toml"), files).unwrap()
}

fn pine() -> String {
    std::fs::read_to_string(fixtures().join("../copse/art/pine.gltf")).unwrap()
}

/// What `frost check` says of [`far_pine`] under `code`.
fn said(session: &Session, code: &str) -> Vec<String> {
    let problems = session.problems().into_iter();
    problems.filter(|problem| problem.code == code).map(|problem| problem.message).collect()
}

/// An upgrade never draws a game worse: with nothing said a model whose material reads what a
/// far place has not, or moves its corners, is drawn as itself however far, strewn or a thing;
/// and `frost check` says it of a kind that asks for far pictures all the same.
#[test]
fn a_material_a_far_place_cannot_serve_has_none_unless_its_kind_asks() {
    let wgsl = |body: &str| {
        format!("fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {{ {body} }}\n")
    };
    let bark = "[render]\nmaterials = { bark = { fragment = \"bark.wgsl\" } }\n";
    let sways = "[render]\nmaterials = { bark = { vertex = \"bark.wgsl\", reach = 0.1 } }\n";
    let things: String = (0..8)
        .map(|n| format!("[tree{n}]\nTransform = {{ x = {n}, z = -20 }}\nMesh = {{ file = \"tree.gltf\", material = \"bark\" }}\n"))
        .collect();
    let has = ["tree.gltf.vfar"];
    let reads = wgsl("return textureSample(base_picture, paint_sampler, world.xz) * color;");
    let moves = "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> { return world; }\n";
    let cases = [
        (bark, wgsl("return color * (0.8 + 0.2 * chance(origin).x);"), true),
        (bark, wgsl("return color * fract(uv.x);"), false),
        (bark, reads.clone(), false),
        (sways, moves.to_owned(), false),
    ];
    for (render, text, shown) in cases {
        for (scene, said, far_said) in [
            (WOOD, ", material = \"bark\"", shown),
            (WOOD, ", material = \"bark\", impostor = 0.05", true),
            (things.as_str(), "", shown),
        ] {
            let models =
                [("tree.gltf", many(5000)), ("wood.scatter.toml", wood(said)), ("bark.wgsl", text.clone())];
            let session = game(&models, scene, render);
            assert_eq!(!far(&session).is_empty(), far_said, "{said:?} {text}");
        }
    }
    let kinds = |said: &str| {
        [("tree.gltf", many(12)), ("wood.scatter.toml", wood(said)), ("bark.wgsl", reads.clone())]
    };
    let asked = game(&kinds(", material = \"bark\", impostor = 0.05"), WOOD, bark);
    assert_eq!(far(&asked), has);
    let warned = said(&asked, "W0466");
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        warned[0].starts_with("W0466 wood.scatter.toml: `impostor` has tree.gltf drawn from far pictures, and its material `bark` reads its part's own `base_picture` (bark.wgsl), which a far place has not as its model has."),
        "{}",
        warned[0]
    );
    assert_eq!(said(&game(&kinds(", material = \"bark\""), WOOD, bark), "W0466"), Vec::<String>::new());
    // And the squares are no model a message says is loaded.
    let unlisted = said(&far_pine("return color;"), "E0439");
    assert_eq!(unlisted.len(), 1, "{unlisted:?}");
    assert!(unlisted[0].contains("Loaded: pine.gltf."), "{}", unlisted[0]);
}

/// The far pictures hold no glow and nothing seen through: a model with either has none
/// unless its kind asks.
#[test]
fn a_model_that_glows_or_is_see_through_is_itself_however_far() {
    let painted = |material: &str| {
        let part = many(5000).replace("\"indices\":1}", "\"indices\":1,\"material\":0}");
        part.replacen('{', &format!("{{\"materials\":[{{{material}}}],"), 1)
    };
    for (material, loses) in [
        ("\"doubleSided\":true", None),
        ("\"emissiveFactor\":[0,0.5,0]", Some("its model glows")),
        ("\"alphaMode\":\"BLEND\"", Some("its model is see-through in part")),
    ] {
        let strewn = |said: &str| {
            game(&[("tree.gltf", painted(material)), ("wood.scatter.toml", wood(said))], WOOD, "")
        };
        assert_eq!(far(&strewn("")).is_empty(), loses.is_some(), "{material}");
        let asked = strewn(", impostor = 0.05");
        assert_eq!(far(&asked), ["tree.gltf.vfar"]);
        let warned = said(&asked, "W0466");
        assert_eq!(warned.len(), usize::from(loses.is_some()), "{warned:?}");
        assert!(loses.is_none_or(|loses| warned[0].contains(loses)), "{warned:?}");
    }
}

/// The mean colour of the pixels a pine covers, drawn by a material whose `fragment` is
/// `body`, as itself or as a far place; None where nothing can draw.
fn tone(body: &str, impostor: u8) -> Option<[f64; 3]> {
    let picture = |body: &str| {
        let mut session = pine_said(body, &format!(", impostor = {impostor}"));
        session.step().unwrap();
        match session.capture() {
            Ok(frame) => Some(common::decode(&frame.png).2),
            Err(error) if error.to_string().starts_with("E0201") => {
                println!("SKIPPED: this machine has no graphics adapter");
                None
            }
            Err(error) => panic!("{error}"),
        }
    };
    // Where it is: its pixels change with its colour.
    let (black, white, drawn) =
        (picture("return vec4(0.0);")?, picture("return vec4(1.0);")?, picture(body)?);
    let at = |picture: &[u8], at: usize| -> [f64; 3] { std::array::from_fn(|c| f64::from(picture[at + c])) };
    let covered = (0..drawn.len()).step_by(4).filter(|n| at(&white, *n)[1] - at(&black, *n)[1] > 24.0);
    let (mut sum, mut count) = ([0.0; 3], 0.0);
    for n in covered {
        let one = at(&drawn, n);
        sum = std::array::from_fn(|c| sum[c] + one[c]);
        count += 1.0;
    }
    assert!(count > 100.0, "{count} pixels of a pine");
    Some(sum.map(|sum| sum / count))
}

/// Every input a material's functions may read, each on a far place what it is on its model:
/// one that is not is said by `frost_gfx::impostor::lost`, and its model has no far pictures.
#[test]
fn a_material_reads_on_a_far_place_what_it_reads_on_its_model() {
    let bodies = [
        "return color;",
        "return vec4(linear(corner_color.rgb), 1.0);",
        // Asked for all the same: its part's picture is white there, and the colour has it.
        "return vec4(textureSample(base_picture, paint_sampler, uv).rgb * linear(corner_color.rgb), 1.0);",
        "return vec4(vec3(corner_color.a), 1.0);",
        "return vec4(thing.xyz, 1.0);",
        "return vec4(p[0].xyz, 1.0);",
        "return vec4(chance(origin).xyz, 1.0);",
        "return vec4(0.5 + 0.5 * sin(origin), 1.0);",
        "return vec4(vec3(fract(uv2.y)), 1.0);",
        "return vec4(0.5 + 0.5 * normal, 1.0);",
        "return vec4(0.5 + 0.5 * face_normal, 1.0);",
        "return vec4(vec3(lit_rough), 1.0);",
        // Which way it is from its stem, and how high.
        "return vec4(0.5 + 0.5 * normalize(vec3((world - origin).xz, 0.5)), 1.0);",
        "return vec4(vec3(clamp((world.y - origin.y) / 8.0, 0.0, 1.0)), 1.0);",
        // A crown lit as one dome.
        "lit_normal = normalize(world - origin); return color;",
        "lit_normal = vec3(0.0, 1.0, 0.0); lit_rough = 0.3; return vec4(0.5, 0.5, 0.5, 1.0);",
    ];
    for body in bodies {
        let (Some(near), Some(far)) = (tone(body, 0), tone(body, 1)) else { return };
        println!("{near:.0?} {far:.0?} {body}");
        let most = near.iter().zip(far).map(|(near, far)| (near - far).abs()).fold(0.0, f64::max);
        assert!(most < 8.0, "{near:.1?} as a model, {far:.1?} as a far place: {body}");
    }
}

/// How much redder than green the middle of the picture is; None where nothing can draw.
fn warmth(session: &mut Session) -> Option<i64> {
    let (wide, tall, rgba) = match session.capture() {
        Ok(frame) => common::decode(&frame.png),
        Err(error) if error.to_string().starts_with("E0201") => {
            println!("SKIPPED: this machine has no graphics adapter");
            return None;
        }
        Err(error) => panic!("{error}"),
    };
    let middle = |at: usize, long: u32| (long * 3 / 8..long * 5 / 8).contains(&(at as u32));
    let pixels = rgba.as_chunks::<4>().0.iter().enumerate();
    let pixels =
        pixels.filter(|(at, _)| middle(at % wide as usize, wide) && middle(at / wide as usize, tall));
    Some(pixels.map(|(_, pixel)| i64::from(pixel[0]) - i64::from(pixel[1])).sum())
}

/// Far places are drawn from pictures of their kind's model: saved while the game plays, it
/// is taken in where the game stands, and they are drawn as it is now.
#[test]
fn a_changed_model_changes_its_far_places_where_the_game_stands() {
    let mut session = far_pine("return color;");
    session.step().unwrap();
    let Some(before) = warmth(&mut session) else { return };
    let stood = session.checksum();
    let leaves = "0.13,0.33,0.17,1.0";
    let model = pine().replace(' ', "");
    assert_eq!(model.matches(leaves).count(), 1);
    session.put_file("pine.gltf", model.replace(leaves, "0.9,0.1,0.05,1.0"));
    assert_eq!(
        session.file_changed(std::path::Path::new("pine.gltf"), std::time::SystemTime::now()),
        Ok(frost_remote::Changed::Swapped("pine.gltf".to_owned()))
    );
    assert_eq!(session.checksum(), stood);
    let after = warmth(&mut session).unwrap();
    assert!(before < 0 && after > 0, "green before: {before}, red after: {after}");
}
