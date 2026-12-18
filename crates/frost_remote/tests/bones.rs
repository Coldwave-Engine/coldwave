//! Scripted joints must work without drawing, and survive a world put back.
use frost_remote::Session;
use std::path::Path;

fn game(script: &str, extra: &str) -> Session {
    game_named(script, extra, "pose.luau")
}
fn game_named(script: &str, extra: &str, name: &str) -> Session {
    let arm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"pose.luau\"]\n";
    let project = project.replace("pose.luau", name);
    let scene = format!(
        r#"
[arm]
Transform = {{ x = 3 }}
Mesh = {{ file = "arm.gltf" }}
[elbow]
Bone = {{ of = "arm", joint = "elbow" }}
[tool]
Transform = {{ y = 0.5 }}
Parent = {{ of = "arm", joint = "elbow" }}
[camera]
Transform = {{ z = 8 }}
Camera = {{ fov = 60 }}
{extra}
"#
    );
    Session::from_files(
        Path::new("game.toml"),
        vec![
            ("game.toml".into(), project.as_bytes().to_vec()),
            ("scene.toml".into(), scene.into_bytes()),
            (name.into(), script.as_bytes().to_vec()),
            ("arm.gltf".into(), std::fs::read(arm).unwrap()),
        ],
    )
    .unwrap()
}

#[test]
fn a_script_poses_a_joint_and_reads_its_tool_without_a_picture() {
    let mut game = game(
        r#"
function step(dt)
    local arm, elbow = find("arm"), find("elbow")
    local qx,qy,qz,qw = quat.turn(0,0,90)
    set(elbow,"Bone","qz",qz)
    set(elbow,"Bone","qw",qw)
    set(elbow,"Bone","translation",true)
    set(elbow,"Bone","y",2)
    local x,y,z,rx,ry,rz,rw = bone(arm,"elbow")
    assert(math.abs(x-3)<0.00001 and math.abs(y-2)<0.00001)
    assert(math.abs(rz-qz)<0.00001 and math.abs(rw-qw)<0.00001)
    local tx,ty,tz = placed(find("tool"))
    assert(math.abs(tx-2.5)<0.00001 and math.abs(ty-2)<0.00001)
    state.ok = true
end
"#,
        "",
    );
    game.step().unwrap();
    assert_eq!(game.steps(), 1);
}

#[test]
fn joint_state_replays_after_restore_and_bad_names_fail_in_words() {
    let mut game = game(
        r#"
function step(dt)
    state.n = (state.n or 0) + 1
    local e = find("elbow")
    set(e,"Bone","qx",math.sin(state.n/10))
    local x,y,z = bone(find("arm"),"hand")
    state.tip = {x,y,z}
end
"#,
        "",
    );
    game.step().unwrap();
    let saved = game.snapshot().unwrap().0;
    game.step().unwrap();
    let expected = game.checksum();
    game.restore(saved).unwrap();
    game.step().unwrap();
    assert_eq!(game.checksum(), expected);
    let mut bad = self::game("function step(dt) bone(find('arm'),'missing') end", "");
    let error = bad.step().unwrap_err().to_string();
    assert!(error.contains("missing") && error.contains("joint"), "{error}");
}

#[test]
fn screen_projection_and_ray_use_the_live_parented_camera() {
    let mut game = game(
        r#"
function step(dt)
    local camera = find("camera")
    local x,y,depth = screen.project(camera,3,1,0)
    local ox,oy,oz,dx,dy,dz = screen.ray(camera,x,y)
    local t = (0-oz)/dz
    assert(math.abs(ox+dx*t-3)<0.00001)
    assert(math.abs(oy+dy*t-1)<0.00001)
    assert(depth>0)
end
"#,
        r#"[rig]
Transform = { x = 5, y = 1, turn = { y = 30 } }
[camera.Parent]
of = "rig"
"#,
    );
    game.step().unwrap();
}

#[test]
fn a_clip_advances_before_the_script_and_the_override_survives_it() {
    let mut game = game(
        r#"
function step(dt)
    local arm = find("arm")
    assert(get(arm,"Pose","time") > 0)
    set(find("elbow"),"Bone","qz",0)
    set(find("elbow"),"Bone","qw",1)
    local x,y,z = bone(arm,"hand")
    state.hand = {x,y,z}
end
"#,
        "[arm.Pose]\nclip = \"lift\"\n",
    );
    game.step().unwrap();
    // Reading after the step must see exactly what the script saw before drawing.
    let mut server =
        frost_remote::Server::new(game, frost_remote::Dialect::Protocol, frost_remote::Trust::Write);
    let call = |server: &mut frost_remote::Server, method: &str, params: serde_json::Value| {
        let request = serde_json::json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        common::send(server, &request.to_string())
    };
    let state = call(&mut server, "script.state", serde_json::json!({"name":"pose.luau"}));
    let joint = call(&mut server, "world.bone", serde_json::json!({"entity":"arm","joint":"hand"}));
    assert!(joint.get("error").is_none(), "{joint}");
    for i in 0..3 {
        assert_eq!(
            state["result"]["states"]["pose.luau"]["hand"][i].as_f64(),
            joint["result"]["at"][i].as_f64()
        );
    }
}

mod common;

#[test]
fn moving_a_tool_to_a_group_on_a_joint_can_keep_its_world_place() {
    use serde_json::json;
    let game = game("function step() end", "[group]\nParent = { of = \"arm\", joint = \"hand\" }\n");
    let mut server =
        frost_remote::Server::new(game, frost_remote::Dialect::Protocol, frost_remote::Trust::Write);
    let ask = |server: &mut frost_remote::Server, method: &str, params: serde_json::Value| {
        let reply = common::send(
            server,
            &json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}).to_string(),
        );
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    };
    ask(&mut server, "world.move", json!({"entity":"tool","under":"group","keep":"world"}));
    let got = ask(&mut server, "world.get", json!({"entity":"tool","component":"Transform"}));
    assert_eq!(got["components"]["Transform"]["y"].as_f64(), Some(-0.5));
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_reads_queued_bone_and_camera_writes_in_the_same_step() {
    let mut game = game_named(
        r#"
using Coldwave;
public static class Posing {
    public static void Step(float dt) {
        var elbow = World.Find("elbow");
        var q = Quat.Turn(0,0,90);
        World.Set(elbow,"Bone","qz",q.Z);
        World.Set(elbow,"Bone","qw",q.W);
        World.Set(elbow,"Bone","translation",true);
        World.Set(elbow,"Bone","y",2.0);
        var p = World.Bone(World.Find("arm"),"elbow");
        var tool = World.Placed(World.Find("tool"));
        if (System.Math.Abs(p.Y-2)>0.00001 || System.Math.Abs(tool.X-2.5)>0.00001)
            throw new System.Exception("joint did not see queued writes");
        var camera = World.Find("camera");
        World.Set(camera,"Transform","x",2.0);
        var screen = Screen.Project(camera,p.X,p.Y,p.Z);
        var ray = Screen.Ray(camera,screen.X,screen.Y);
        var t = (p.Z-ray.Z)/ray.Dz;
        if (System.Math.Abs(ray.X+ray.Dx*t-p.X)>0.00001 || System.Math.Abs(ray.Y+ray.Dy*t-p.Y)>0.00001)
            throw new System.Exception("projection did not see queued writes");
    }
}
"#,
        "",
        "pose.cs",
    );
    game.step().unwrap();
}

#[test]
fn a_held_frame_changes_when_an_override_changes_without_a_step() {
    use serde_json::json;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pose/game.toml");
    let game = Session::load(&path).unwrap();
    let mut server =
        frost_remote::Server::new(game, frost_remote::Dialect::Protocol, frost_remote::Trust::Write);
    let ask = |server: &mut frost_remote::Server, method: &str, params: serde_json::Value| {
        common::send(server, &json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}).to_string())
    };
    let a = ask(&mut server, "frame.capture", json!({}));
    if a["error"]["message"].as_str().is_some_and(|s| s.starts_with("E0201")) {
        println!("SKIPPED: sandbox has no graphics adapter");
        return;
    }
    assert!(a.get("error").is_none(), "{a}");
    let changed =
        ask(&mut server, "world.set", json!({"entity":"elbow","component":"Bone","field":"qz","value":0.7}));
    assert!(changed.get("error").is_none(), "{changed}");
    let sum = ask(&mut server, "world.checksum", json!({}));
    let b = ask(&mut server, "frame.capture", json!({}));
    assert_ne!(a["result"]["png"], b["result"]["png"]);
    assert_eq!(sum, ask(&mut server, "world.checksum", json!({})), "drawing changes no state");
}
