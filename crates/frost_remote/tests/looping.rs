//! A clip that ends where it began goes round for the joints a script reads (`bone`) and
//! a held thing hangs from, as it does in the picture: a clip whose two channels end at
//! different moments (a foot's slide done at 0.5 s, the hips' turn at 1 s) is at the same
//! pose one length later, and not held at its end.
use frost_remote::Session;
use std::path::Path;

/// The clip `stride`, 1 s: the foot slides out and back by 0.5 s and then holds, the hips
/// turn a quarter about y and back over the whole second. Both end where they began.
const STRIDE: &str = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":"hips","mesh":0,"children":[1]},{"name":"foot","translation":[0,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"animations":[{"name":"stride","samplers":[{"input":2,"output":3},{"input":4,"output":5}],"channels":[{"sampler":0,"target":{"node":1,"path":"translation"}},{"sampler":1,"target":{"node":0,"path":"rotation"}}]}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0.1,0.1,0]},{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"},{"bufferView":2,"componentType":5126,"count":3,"type":"SCALAR","min":[0],"max":[0.5]},{"bufferView":3,"componentType":5126,"count":3,"type":"VEC3"},{"bufferView":4,"componentType":5126,"count":3,"type":"SCALAR","min":[0],"max":[1.0]},{"bufferView":5,"componentType":5126,"count":3,"type":"VEC4"}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6},{"buffer":0,"byteOffset":44,"byteLength":12},{"buffer":0,"byteOffset":56,"byteLength":36},{"buffer":0,"byteOffset":92,"byteLength":12},{"buffer":0,"byteOffset":104,"byteLength":48}],"buffers":[{"byteLength":152,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAzczMPQAAAAAAAAAAAAAAAM3MzD0AAAAAAAABAAIAAAAAAAAAAACAPgAAAD8AAAAAAACAPwAAAAAAAIA/AACAPwAAAAAAAAAAAACAPwAAAAAAAAAAAAAAPwAAgD8AAAAAAAAAAAAAAAAAAIA/AAAAAPMENT8AAAAA8wQ1PwAAAAAAAAAAAAAAAAAAgD8="}]}"#;

/// \`STRIDE\` with the hips' last key a 3-degree turn: nearly round, past the 2 degrees a
/// clip may miss by (\`frost_assets::rig::LOOP_SLACK\`), so it is cooked as one that holds its end.
const NEARLY: &str = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":"hips","mesh":0,"children":[1]},{"name":"foot","translation":[0,1,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"animations":[{"name":"stride","samplers":[{"input":2,"output":3},{"input":4,"output":5}],"channels":[{"sampler":0,"target":{"node":1,"path":"translation"}},{"sampler":1,"target":{"node":0,"path":"rotation"}}]}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0.1,0.1,0]},{"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"},{"bufferView":2,"componentType":5126,"count":3,"type":"SCALAR","min":[0],"max":[0.5]},{"bufferView":3,"componentType":5126,"count":3,"type":"VEC3"},{"bufferView":4,"componentType":5126,"count":3,"type":"SCALAR","min":[0],"max":[1.0]},{"bufferView":5,"componentType":5126,"count":3,"type":"VEC4"}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6},{"buffer":0,"byteOffset":44,"byteLength":12},{"buffer":0,"byteOffset":56,"byteLength":36},{"buffer":0,"byteOffset":92,"byteLength":12},{"buffer":0,"byteOffset":104,"byteLength":48}],"buffers":[{"byteLength":152,"uri":"data:application/octet-stream;base64,AAAAAAAAAAAAAAAAzczMPQAAAAAAAAAAAAAAAM3MzD0AAAAAAAABAAIAAAAAAAAAAACAPgAAAD8AAAAAAACAPwAAAAAAAIA/AACAPwAAAAAAAAAAAACAPwAAAAAAAAAAAAAAPwAAgD8AAAAAAAAAAAAAAAAAAIA/AAAAAPMENT8AAAAA8wQ1PwAAAAAKcdY8AAAAAIvpfz8="}]}"#;

/// The game: a walker on \`model\` playing \`stride\` at the time a script sets, the script
/// \`script\`, and \`poses\` at the end of the project file.
fn game(model: &str, script: &str, poses: &str) -> Session {
    let project = format!("space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"feet.luau\"]\n{poses}");
    let scene = "[walker]\nTransform = {}\nMesh = { file = \"stride.gltf\" }\nPose = { clip = \"stride\", speed = 0 }\n";
    Session::from_files(
        Path::new("game.toml"),
        vec![
            ("game.toml".into(), project.into_bytes()),
            ("scene.toml".into(), scene.as_bytes().to_vec()),
            ("feet.luau".into(), script.as_bytes().to_vec()),
            ("stride.gltf".into(), model.as_bytes().to_vec()),
        ],
    )
    .unwrap()
}

/// Reads the foot at \`t\` and \`t + 1\` (one length on) for each \`t\`, and asserts it the same
/// at both (\`round\`) or, past the end, the end's (\`held\`).
fn feet(round: bool) -> String {
    format!(
        r#"
local function foot(t)
    local e = find("walker")
    set(e, "Pose", "time", t)
    local x, y, z = bone(e, "foot")
    return {{x, y, z}}
end
function step(dt)
    for _, t in ipairs({{0.25, 0.4}}) do
        local now, later, last = foot(t), foot(t + 1), foot(1)
        local want = {round} and now or last
        for k = 1, 3 do
            assert(math.abs(later[k] - want[k]) < 0.0001, string.format("at %.2f s and a length on: %.4f, %.4f", t, now[k], later[k]))
        end
    end
end
"#
    )
}

#[test]
fn the_project_s_poses_say_whether_a_clip_goes_round_over_what_the_cook_found() {
    game(STRIDE, &feet(true), "").step().unwrap();
    game(STRIDE, &feet(false), "[poses]\nstride = { seconds = 1.0, loop = false }\n").step().unwrap();
    game(NEARLY, &feet(false), "").step().unwrap();
    game(NEARLY, &feet(true), "[poses]\nstride = { seconds = 1.0 }\n").step().unwrap();
}

#[test]
fn a_clip_a_thing_plays_that_nearly_goes_round_is_named_by_frost_check_with_its_joint() {
    let warned = |model: &str, poses: &str| -> Vec<String> {
        let problems = game(model, "function step(dt) end", poses).problems();
        problems
            .into_iter()
            .filter(|problem| problem.code == "W0461")
            .map(|problem| problem.message)
            .collect()
    };
    let said = warned(NEARLY, "");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("clip stride holds its end: joint hips's turn ends ")
            && said[0].contains(" degrees from where it began"),
        "{}",
        said[0]
    );
    assert!(said[0].contains("`[poses] stride = { seconds = 1, loop = true }`"), "{}", said[0]);
    assert_eq!(warned(NEARLY, "[poses]\nstride = { seconds = 1.0, loop = false }\n"), Vec::<String>::new());
    assert_eq!(warned(STRIDE, ""), Vec::<String>::new(), "a clip that goes round");
    // Nor a face, which goes from the rest to all of it and holds that.
    let face = NEARLY.replace("\"stride\"", "\"face.shut\"");
    let project = "space = \"3d\"\nscene = \"scene.toml\"\n";
    let scene = "[walker]\nMesh = { file = \"face.gltf\" }\nPose = { clip = \"face.shut\" }\n";
    let files = [("game.toml", project), ("scene.toml", scene), ("face.gltf", face.as_str())];
    let files = files.map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec()));
    let problems = Session::from_files(Path::new("game.toml"), files).unwrap().problems();
    assert!(problems.iter().all(|problem| problem.code != "W0461"), "{problems:?}");
}

#[test]
fn a_clip_whose_channels_end_at_different_moments_goes_round_for_the_joints_a_script_reads() {
    let script = r#"
local function foot(t)
    local e = find("walker")
    set(e, "Pose", "time", t)
    local x, y, z = bone(e, "foot")
    return {x, y, z}
end
function step(dt)
    for _, t in ipairs({0.25, 0.4, 0.75, 0.9}) do
        local now, later, again = foot(t), foot(t + 1), foot(t + 3)
        for k = 1, 3 do
            assert(math.abs(now[k] - later[k]) < 0.0001 and math.abs(now[k] - again[k]) < 0.0001,
                string.format("at %.2f s the foot is at %.4f, a length later at %.4f", t, now[k], later[k]))
        end
    end
    local out, back = foot(0.25), foot(0)
    assert(math.abs(out[1] - back[1]) > 0.5 or math.abs(out[3] - back[3]) > 0.5, "the clip moves the foot")
end
"#;
    game(STRIDE, script, "").step().unwrap();
}
