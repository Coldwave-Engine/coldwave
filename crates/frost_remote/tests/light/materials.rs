use super::*;

// White, texture-free crate; the odd frame puts the centre ray exactly along +Z's normal.
fn white(scene: &str, material: Value) -> Server {
    model_game(scene, material, |_| {})
}

fn model_game(scene: &str, material: Value, change: impl FnOnce(&mut Value)) -> Server {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/lens/art/crate.gltf");
    let mut model: Value = serde_json::from_slice(&std::fs::read(fixture).unwrap()).unwrap();
    for paint in model["materials"].as_array_mut().unwrap() {
        *paint = material.clone();
    }
    change(&mut model);
    let project = b"space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"white.gltf\"]\n[window]\nsize = [321, 181]\nbackground = 0x000000\n";
    let scene = format!("[cam]\nTransform = {{ y = 0.5, z = 5 }}\nCamera = {{}}\n{scene}");
    let files = [
        ("game.toml".to_owned(), project.to_vec()),
        ("s.toml".to_owned(), scene.into_bytes()),
        ("white.gltf".to_owned(), serde_json::to_vec(&model).unwrap()),
        (
            "checker.png".to_owned(),
            std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/materials/art/checker.png"),
            )
            .unwrap(),
        ),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

fn paint() -> Value {
    json!({"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 0, "roughnessFactor": 1}})
}

fn centre(server: &mut Server) -> Value {
    let answer = ask(server, "frame.at", json!({"x": 160, "y": 90}));
    assert!(answer["result"]["drawn"].is_object(), "{answer}");
    answer["result"]["drawn"].clone()
}

fn pixel(linear: [f32; 3]) -> Value {
    json!(linear.map(|c| {
        let c = c.min(1.0);
        let srgb = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (srgb * 255.0).round() as u8
    }))
}

#[test]
fn overrides_use_the_shader_s_roughness_and_metal() {
    // n = v = l = +Z: G = 1, F = .04*(1-metal)+metal, D = 1/(pi*rough^4).
    // White diffuse = (1-F)*(1-metal); pi*shine = F/(4*rough^4).
    for (rough, metal, expected) in
        [(0.5, 1.0, 0.4), (1.0, 1.0, 0.025), (0.5, 0.0, 0.112), (2.0, 2.0, 0.025), (-1.0, -1.0, 0.097)]
    {
        let scene = format!(
            r#"
[box]
Transform = {{}}
Mesh = {{ file = "white.gltf", roughness = {rough}, metallic = {metal} }}
[sun]
Light = {{ kind = "sun", energy = 0.1 }}
"#
        );
        let result = centre(&mut white(&scene, paint()));
        assert_eq!(result["color"], pixel([expected; 3]), "rough={rough}, metal={metal}: {result}");
        assert_eq!(result["light"][0]["share"], 1.0);
        assert_eq!(result["unread"], json!([]));
    }
}

#[test]
fn emission_adds_the_model_then_the_thing_and_its_parents_in_linear_light() {
    let mut material = paint();
    material["emissiveFactor"] = json!([0.1, 0.2, 0.3]);
    let scene = r#"
[box]
Transform = {}
Mesh = { file = "white.gltf" }
Parent = { of = "group" }
Emission = { color = 0xff0000, strength = 0.25 }
[group]
Parent = { of = "root" }
Emission = { color = 0x00ff00, strength = 0.5 }
[root]
Emission = { color = 0x0000ff, strength = 0.75 }
[air]
Light = { kind = "ambient", energy = 0.1 }
"#;
    let result = centre(&mut white(scene, material));
    // Ambient .1 plus model (.1,.2,.3) plus inherited emission (.25,.5,.75).
    assert_eq!(result["color"], pixel([0.45, 0.8, 1.15]), "{result}");
    let glow = result["light"].as_array().unwrap().iter().find(|l| l["kind"] == "glow").unwrap();
    let brightness = 0.2126 * 0.35 + 0.7152 * 0.7 + 0.0722 * 1.05;
    let share: f64 = brightness / (brightness + 0.1);
    assert_eq!(glow["share"], (share * 1000.0).round() / 1000.0);
    assert_eq!(result["unread"], json!([]));
}

#[test]
fn opacity_premultiplies_srgb_after_lighting_with_the_shader_s_blend_precedence() {
    for (model_blend, own_blend, opacity, inherited, expected_cover) in [
        (false, "", 1.0, 1.0, 1.0),
        (true, "", 1.0, 1.0, 128.0 / 255.0),
        (true, "opaque", 1.0, 1.0, 1.0),
        (false, "blend", 0.8, 0.5, 128.0 / 255.0 * 0.4),
        (true, "opaque", 0.8, 0.5, 0.4),
    ] {
        let mut material = paint();
        material["pbrMetallicRoughness"]["baseColorFactor"] = json!([1, 1, 1, 0.5]);
        material["alphaMode"] = json!(if model_blend { "BLEND" } else { "OPAQUE" });
        let scene = format!(
            r#"
[box]
Transform = {{}}
Mesh = {{ file = "white.gltf", blend = "{own_blend}" }}
Opacity = {{ alpha = {opacity} }}
Parent = {{ of = "group" }}
[group]
Opacity = {{ alpha = {inherited} }}
[air]
Light = {{ kind = "ambient", energy = 0.1 }}
"#
        );
        let result = centre(&mut white(&scene, material));
        // Cover multiplies the encoded colour, before rounding to a byte, not .1 linear.
        let shown = 1.055 * 0.1f32.powf(1.0 / 2.4) - 0.055;
        let expected = (shown * expected_cover * 255.0).round() as u8;
        assert_eq!(result["color"], json!([expected, expected, expected]), "{result}");
        if expected_cover < 1.0 {
            assert!((result["cover"].as_f64().unwrap() - f64::from(expected_cover)).abs() < 1e-7);
            let unread = result["unread"].as_array().unwrap();
            assert_eq!(unread.len(), 1, "{result}");
            assert!(unread[0].as_str().unwrap().contains("behind"), "{result}");
        } else {
            assert_eq!(result["unread"], json!([]), "{result}");
        }
        assert_eq!(result["light"][0]["share"], 1.0, "shares describe the known surface's light");
    }
}

#[test]
fn tint_is_inherited_and_rounded_as_instance_bytes_before_linear_light() {
    let scene = r#"
[box]
Transform = {}
Mesh = { file = "white.gltf", tint = 0x806040 }
Tint = { color = 0x80c0ff }
Parent = { of = "group" }
[group]
Tint = { color = 0x4080aa }
Parent = { of = "root" }
[root]
Tint = { color = 0xcc9977 }
[air]
Light = { kind = "ambient", energy = 1 }
"#;
    let result = centre(&mut white(scene, paint()));
    // Renderer rounds Mesh.tint * own Tint / 255 * (parent/255 * root/255):
    // (12.900..., 21.770..., 19.911...) -> (13,22,20). The shader decodes once.
    // Unit ambient then encodes those same bytes. Multiplying linear tints is different.
    assert_eq!(result["color"], json!([13, 22, 20]), "{result}");
    assert_eq!(result["light"][0]["share"], 1.0);
    assert_eq!(result["unread"], json!([]));
}

#[test]
fn a_transparent_surface_s_contribution_matches_the_device_over_black() {
    let scene = r#"
[box]
Transform = {}
Mesh = { file = "white.gltf", blend = "blend" }
Opacity = { alpha = 0.8 }
Parent = { of = "group" }
[group]
Opacity = { alpha = 0.5 }
[air]
Light = { kind = "ambient", energy = 0.1 }
"#;
    let mut material = paint();
    material["pbrMetallicRoughness"]["baseColorFactor"] = json!([1, 1, 1, 0.5]);
    let mut server = model_game(scene, material, |model| {
        // Just the crate's front face (triangles 8 and 9): no second translucent face
        // contributes behind it. Its destination is the frame's known black clear.
        model["meshes"][0]["primitives"].as_array_mut().unwrap().truncate(1);
        model["accessors"][2]["byteOffset"] = json!(8 * 3 * 2);
        model["accessors"][2]["count"] = json!(6);
    });
    let drawn = centre(&mut server);
    assert_eq!(drawn["color"], json!([18, 18, 18]));
    let picture = ask(&mut server, "frame.capture", json!({}));
    if picture["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let (width, _, pixels) = decode(&unbase64(picture["result"]["png"].as_str().unwrap()));
    for (x, y) in [(160, 90), (155, 85), (165, 95)] {
        let answer = ask(&mut server, "frame.at", json!({"x": x, "y": y}));
        let color = answer["result"]["drawn"]["color"].as_array().unwrap();
        let at = (y * width as usize + x) * 4;
        for c in 0..3 {
            assert!((color[c].as_i64().unwrap() - i64::from(pixels[at + c])).abs() <= 1, "{answer}");
        }
    }
}

#[test]
fn unread_names_the_texture_samples_still_missing() {
    let mut material = paint();
    material["pbrMetallicRoughness"]["baseColorTexture"] = json!({"index": 0});
    material["pbrMetallicRoughness"]["metallicRoughnessTexture"] = json!({"index": 0});
    material["emissiveTexture"] = json!({"index": 0});
    material["emissiveFactor"] = json!([1, 1, 1]);
    material["occlusionTexture"] = json!({"index": 0});
    let mut server = model_game(
        "[box]\nTransform = {}\nMesh = { file = \"white.gltf\", roughness = 0.5, metallic = 1 }",
        material,
        |model| {
            model["images"] = json!([{"uri": "checker.png"}]);
            model["textures"] = json!([{"source": 0}]);
        },
    );
    let drawn = centre(&mut server);
    let unread = drawn["unread"].as_array().unwrap();
    for name in ["base", "surface", "glow", "occlusion"] {
        assert!(
            unread
                .iter()
                .any(|entry| entry.as_str().unwrap().starts_with(&format!("its {name} picture's sampled"))),
            "{drawn}"
        );
    }
    assert_eq!(unread.len(), 4, "numeric overrides are followed even with unread textures");
}

#[test]
fn reflected_sky_has_its_own_share_and_keeps_ambient_separate() {
    let mut server = white(
        r#"
[box]
Transform = {}
Mesh = { file = "white.gltf", metallic = 0.5, roughness = 1 }
[sky]
Sky = { time = 12 }
"#,
        paint(),
    );
    let result = centre(&mut server);
    // At noon the sun is behind +Z; both the reflection and n see the horizon.
    // Day's ambient is (.6*linear(zenith)+.4*linear(horizon))*.55; reflection
    // is linear(horizon)*base*metal*shade = linear(horizon)*.5.
    let horizon = [180, 212, 240].map(frost_core::linear_of);
    let zenith = [47, 111, 208].map(frost_core::linear_of);
    let ambient = [0, 1, 2].map(|c| (zenith[c] * 0.6 + horizon[c] * 0.4) * 0.55);
    let reflection = horizon.map(|c| c * 0.5);
    assert_eq!(result["color"], pixel([0, 1, 2].map(|c| ambient[c] + reflection[c])), "{result}");
    let brightness = |color: [f32; 3]| {
        0.2126 * f64::from(color[0]) + 0.7152 * f64::from(color[1]) + 0.0722 * f64::from(color[2])
    };
    let expected = brightness(reflection) / (brightness(ambient) + brightness(reflection));
    let reflected = result["light"].as_array().unwrap().iter().find(|l| l["kind"] == "reflection").unwrap();
    assert_eq!(reflected["name"], "sky");
    assert_eq!(reflected["share"], (expected * 1000.0).round() / 1000.0);
    assert_eq!(result["unread"], json!([]));
}

#[test]
fn emission_decodes_srgb_before_strength_and_is_not_multiplied_by_tint() {
    let scene = r#"
[box]
Transform = {}
Mesh = { file = "white.gltf", tint = 0x000000 }
Tint = { color = 0x000000 }
Emission = { color = 0x808080, strength = 0.5 }
Parent = { of = "group" }
[group]
Emission = { color = 0x404040, strength = -1 }
"#;
    let result = centre(&mut white(scene, paint()));
    // linear(128/255) = .2158605, then strength .5. Negative strength adds zero.
    assert_eq!(result["color"], pixel([0.2158605 * 0.5; 3]), "{result}");
    assert_eq!(result["light"][0]["kind"], "glow");
    assert_eq!(result["light"][0]["share"], 1.0);
    assert_eq!(result["unread"], json!([]));
}
