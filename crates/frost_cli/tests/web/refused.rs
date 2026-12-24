//! What a browser's own compiler refuses of a game's shader. The table our check is held to
//! (`frost_gfx`'s `strict/cases.tsv`), each case compiled by Chrome; and what it refuses that no
//! check of ours finds, said on the page's console at the game's own file and line; and what a
//! game does then that is playing: it plays on, the thing drawn with the plain material.

use super::browser::*;
use super::page::Driven;

const CASES: &str = include_str!("../../../frost_gfx/src/strict/cases.tsv");

/// Compiles each case, and names those Chrome answers otherwise than the table.
const HELD: &str = r##"
    const cases = CASES.split("\n").filter((line) => line && line[0] !== "#").map((line) => line.split("\t"));
    const device = await (await navigator.gpu.requestAdapter()).requestDevice();
    const said = [];
    for (const [says, expression] of cases) {
        const code = "fn f(a: u32, b: u32, c: u32, x: f32, y: f32, p: bool, q: bool) {\nlet it = "
            + expression.replaceAll("\\n", "\n") + ";\n}\n";
        device.pushErrorScope("validation");
        const info = await device.createShaderModule({ code }).getCompilationInfo();
        await device.popErrorScope();
        const error = info.messages.find((message) => message.type === "error");
        const right = says === "refused" ? error && error.message.includes("requires parenthesis") : !error;
        if (!right) said.push(says + " " + expression + ": " + (error ? error.message : "Chrome takes it"));
    }
    return { cases: cases.length, said };
"##;

#[test]
fn a_browser_s_refusals_are_the_check_s_or_name_the_game_s_file_and_line() {
    let test = "a_browser_s_refusals_are_the_check_s_or_name_the_game_s_file_and_line";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_refused");
    let game = folder.join("game.toml");
    let project = "scene = \"scene.toml\"\n[render]\neffects = { film = { file = \"film.wgsl\" } }\ntargets = { t = {} }\npasses = [{ name = \"world\", draw = \"layers\", into = \"t\" }, { name = \"show\", effect = \"film\", read = [\"t\"] }]\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("scene.toml"), "[box]\nTransform = {}\nRect = { w = 40, h = 40 }\n").unwrap();
    // A game with nothing wrong, whose page holds Chrome to the table; then one whose film
    // takes the slope of a number after a branch on the pixel, which naga lets through.
    let branch = "    if at.x > 9.0 {\n        return dpdx(at.x);\n    }\n    return 0.5;";
    for (name, shade) in [("well", "    return 0.5;"), ("branch", branch)] {
        let film = format!("fn shade(at: vec2<f32>) -> f32 {{\n{shade}\n}}\nfn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {{\n    return one(under_one(at)) * shade(at);\n}}\n");
        fs::write(folder.join("film.wgsl"), film).unwrap();
        let out = folder.join(name);
        let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        let (port, _reports) = serve(out);
        let mut page = Driven::open(port, "gpu", "320x180", folder.join(format!("chrome-{name}")));
        let told = page.run(&HELD.replace("CASES", &serde_json::to_string(CASES).unwrap()));
        assert_eq!((&told["cases"], &told["said"]), (&40.into(), &serde_json::json!([])), "{told}");
        let lines = page.said();
        let said: Vec<&String> =
            lines.iter().filter(|line| line.contains("the browser refused film")).collect();
        if name == "well" {
            assert!(!lines.iter().any(|line| line.contains("the browser refused")), "{}", lines.join("\n"));
        } else {
            let want =
                "the browser refused film.wgsl line 3: 'dpdx' must only be called from uniform control flow";
            assert!(said.len() == 1 && said[0].contains(want), "{}", lines.join("\n"));
        }
    }
}

/// What a browser refuses of a game's shaders, each asked for in three ways: by what WebGL2 is
/// known not to have, by what only the browser's own compiler finds it has not, and by a rule
/// Chrome's WebGPU alone holds.
const REFUSED: [(&str, &str); 3] = [
    ("known", "    let it = f32(countOneBits(u32(abs(AT) * 9.0)));"),
    ("found", "    let it = f32(unpack4xU8(u32(abs(AT) * 9.0)).y);"),
    ("branch", "    if AT > 90000.0 {\n        return vec4<f32>(dpdx(AT));\n    }\n    let it = AT;"),
];

/// A material of each paints what comes after a second blue, on meshes and on sprites, and an
/// effect of each lays a band of its own colour over the picture of the 3D game. A page was
/// ended by the first two.
#[test]
fn a_material_a_browser_refuses_is_drawn_plain_and_the_game_plays_on() {
    if !web_allowed("a_material_a_browser_refuses_is_drawn_plain_and_the_game_plays_on") {
        return;
    }
    let shot = |name: &str| format!("{{ name = \"{name}\", effect = \"{name}\", ");
    let graph = format!(
        "[render.effects]\n{}[render.targets]\na = {{}}\nb = {{}}\nc = {{}}\n[render]\npasses = [{{ name = \"world\", draw = \"meshes\", into = \"a\" }}, {}read = [\"a\"], into = \"b\" }}, {}read = [\"b\"], into = \"c\" }}, {}read = [\"c\"] }}]\n",
        REFUSED.map(|(name, _)| format!("{name} = {{ file = \"{name}.film.wgsl\" }}\n")).concat(),
        shot("known"),
        shot("found"),
        shot("branch"),
    );
    // The tints as a shape's own grey shows them, and as a rectangle does.
    let meshes = ("Mesh = { file = \"box.shape.toml\", material = material, tint = tint }", 1.0);
    let quads = ("Rect = { w = 40, h = 40, color = tint }, Material = { of = material }", 60.0);
    plays_on("meshes", "3d", meshes, &[0xb0_0000, 0x00_b000, 0xb0_b000], &graph);
    plays_on("sprites", "2d", quads, &[0xff_0000, 0x00_ff00, 0xff_ff00], "");
}

fn plays_on(name: &str, space: &str, (thing, apart): (&str, f32), tints: &[u32; 3], graph: &str) {
    let folder = scratch(&format!("web_refused_{name}"));
    let file = |name: &str, text: &str| fs::write(folder.join(name), text).unwrap();
    let three = space == "3d";
    let materials = REFUSED.map(|(name, _)| format!("{name} = {{ fragment = \"{name}.wgsl\" }}\n")).concat();
    let models = if three { "models = [\"box.shape.toml\"]\n" } else { "" };
    file("box.shape.toml", "[part.box]\nbox = [0.8, 0.8, 0.8]\n");
    file("game.toml", &format!("space = \"{space}\"\nscene = \"scene.toml\"\nscripts = [\"late.luau\"]\n{models}[window]\nsize = [320, 180]\nbackground = 0x000000\nsplash = false\n[render.materials]\n{materials}{graph}"));
    let camera = "[camera]\nTransform = { z = 4 }\nCamera = { fov = 40 }\n[air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n";
    file("scene.toml", if three { camera } else { "[camera]\nTransform = {}\nCamera = {}\n" });
    file("late.luau", &format!("state.at = 0\nlocal function thing(x, material, tint)\n    spawn({{ Transform = {{ x = x * {apart} }}, {thing} }})\nend\nfunction step()\n    state.at += 1\n    if state.at == 60 then\n        thing(-1, \"known\", 0xff0000)\n        thing(0, \"found\", 0x00ff00)\n        thing(1, \"branch\", 0xffff00)\n    elseif state.at == 240 then\n        print(\"plays on\")\n    end\nend\n"));
    let takes = if three {
        "world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>"
    } else {
        "uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>"
    };
    // Each effect's band, eight pixels high, and its colour.
    let bands = [(0, 0xff_00ff_u32), (1, 0x00_ffff), (2, 0xff_ffff)];
    for ((own, first), (band, color)) in REFUSED.into_iter().zip(bands) {
        let blue = first.replace("AT", if three { "world.x" } else { "uv.x" });
        file(&format!("{own}.wgsl"), &format!("fn fragment({takes}) -> vec4<f32> {{\n{blue}\n    return vec4<f32>(0.0, 0.0, 1.0, 1.0 + it * 0.0);\n}}\n"));
        let film = first.replace("AT", "at.x");
        let [_, r, g, b] = color.to_be_bytes().map(|level| f32::from(level) / 255.0);
        file(&format!("{own}.film.wgsl"), &format!("fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {{\n{film}\n    if floor(at.y / 8.0) == {band}.0 {{\n        return vec4<f32>({r:?}, {g:?}, {b:?}, 1.0 + it * 0.0);\n    }}\n    return one(under_one(at));\n}}\n"));
    }
    let game = folder.join("game.toml");
    let out = folder.join("site");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    let said = String::from_utf8_lossy(&export.stderr);
    assert!(export.status.success(), "{said}");
    let warned: Vec<&str> = said.lines().filter(|line| line.contains("W0470")).collect();
    let kinds: &[&str] = if three {
        &["known.wgsl line 2: material `known` asks", "known.film.wgsl line 2: effect `known` asks"]
    } else {
        &["known.wgsl line 2: material `known` asks"]
    };
    assert_eq!(warned.len(), kinds.len(), "{said}");
    for kind in kinds {
        assert!(warned.iter().any(|line| line.contains(kind)), "{said}");
    }
    let ends = |file: &str| match file.contains("film") {
        true => "The picture is shown without it",
        false => "What it is on is drawn with the plain material",
    };
    // Which of the three each browser's graphics refuses, and its words after the file's name.
    let gl: &[(usize, &str)] = &[(0, " line 2: WebGL2 has no `countOneBits`"), (1, ": ")];
    let gpu: &[(usize, &str)] = &[(2, " line 3: 'dpdx' must only be called")];
    for (backend, refused) in [("gl", gl), ("gpu", gpu)] {
        let (port, _reports) = serve(out.clone());
        let mut page = Driven::open(port, backend, "320x180", folder.join(format!("chrome-{backend}")));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !page.said().iter().any(|line| line.contains("plays on")) {
            let lines = page.said().join("\n");
            assert!(
                std::time::Instant::now() < until,
                "{name} {backend}: the game stopped; the page said:\n{lines}"
            );
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let lines = page.said();
        let told: Vec<&String> = lines.iter().filter(|line| line.contains("the browser refused")).collect();
        assert_eq!(
            told.len(),
            refused.len() * kinds.len(),
            "{name} {backend}: each once\n{}",
            lines.join("\n")
        );
        for (at, words) in refused {
            for file in [".wgsl", ".film.wgsl"].into_iter().take(kinds.len()) {
                let start = format!("the browser refused {}{file}{words}", REFUSED[*at].0);
                let said = told.iter().any(|line| line.contains(&start) && line.contains(ends(file)));
                assert!(said, "{name} {backend}: {start}\n{}", lines.join("\n"));
            }
        }
        for at in 0..3 {
            let plain = refused.iter().any(|(refused, _)| *refused == at);
            assert_eq!(page.middle_of(tints[at]).is_some(), plain, "{name} {backend}: the tint of {at}");
            let band = three && !plain;
            assert_eq!(page.middle_of(bands[at].1).is_some(), band, "{name} {backend}: the band of {at}");
        }
        assert!(
            page.middle_of(0x00_00ff).is_some(),
            "{name} {backend}: what it takes is drawn with its material"
        );
    }
}
