//! An outline set from C# as from Luau: `Outline` is a part like any other, so its width
//! and colour are `World.Set` in C# and `set` in Luau, and the two games are one world and
//! one picture.

use super::*;

const OUTLINED: &str = "[camera]\nTransform = { y = 1.5, z = 4, turn = { x = -15 } }\n\n[air]\nLight = { kind = \"ambient\", energy = 0.8 }\n\n[crate]\nTransform = { y = 0.5, turn = { y = 30 } }\nMesh = { file = \"box\", tint = 0xf0a040 }\nOutline = {}\n\n[ball]\nTransform = { x = 1.4, y = 0.5 }\nMesh = { file = \"sphere\", tint = 0x40b8c8 }\nOutline = { width = 0 }\n";

const OUTLINE_LUAU: &str = r#"
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    if steps == 10 then
        set(find("ball"), "Outline", "width", 3)
        set(find("crate"), "Outline", "color", 0xc02020)
    end
end
"#;

const OUTLINE_CSHARP: &str = r#"
using Coldwave;

[State]
public struct Counted
{
    public double Steps;
}

public static class Outlines
{
    public static void Step(float dt, ref Counted counted)
    {
        counted.Steps += 1;
        if (counted.Steps == 10)
        {
            World.Set(World.Find("ball"), "Outline", "width", 3);
            World.Set(World.Find("crate"), "Outline", "color", 0xc02020);
        }
    }
}
"#;

#[test]
fn an_outline_set_from_csharp_is_the_luau_one_in_the_world_and_in_the_picture() {
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"SCRIPT\"]\nreplay = { steps = 20, checksum = \"0000000000000000\" }\n\n[window]\nsize = [320, 180]\n";
    let (luau, csharp) = twins("frost_test_outline_csharp", project, OUTLINED, OUTLINE_LUAU, OUTLINE_CSHARP);
    assert!(held(&luau, &csharp, 20) > 1, "the outlines change");
    let mut pictures = Vec::new();
    for game in [&luau, &csharp] {
        let shot = game.with_file_name("shot.png");
        let output = frost(&[
            "run",
            "--headless",
            "--steps",
            "20",
            "--shot",
            shot.to_str().unwrap(),
            game.to_str().unwrap(),
        ]);
        assert!(output.status.success(), "{}", text(&output.stderr));
        pictures.push(fs::read(&shot).unwrap());
    }
    assert!(pictures[0] == pictures[1], "the two games draw one picture");
}
