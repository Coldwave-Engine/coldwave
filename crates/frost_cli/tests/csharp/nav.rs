//! Navigation from C#: `Nav.Request`, `Nav.Path` and `Nav.Cancel` against Luau's.

use super::*;

const WALLED: &str = "[wall]\nTransform = { x = 200, y = 80 }\nCollider = { w = 16, h = 160 }\n\n[roof]\nTransform = { x = 200, y = 248 }\nCollider = { w = 400, h = 16 }\n\n[floor]\nTransform = { x = 200, y = -8 }\nCollider = { w = 400, h = 16 }\n\n[left]\nTransform = { x = -8, y = 120 }\nCollider = { w = 16, h = 272 }\n\n[right]\nTransform = { x = 408, y = 120 }\nCollider = { w = 16, h = 272 }\n\n[pillar]\nTransform = { x = 300, y = 120 }\nCollider = { shape = \"circle\", w = 60 }\n\n[hero]\nTransform = { x = 20, y = 20 }\n\n[tally]\nTally = {}\n";

const LUAU_NAV: &str = r#"
function step(dt)
    local tally, hero = find("tally"), find("hero")
    local n = get(tally, "Tally", "n") + 1
    set(tally, "Tally", "n", n)
    local asked = get(tally, "Tally", "asked")
    if asked ~= 0 then
        local points, partial = nav.path(asked)
        if points then
            asked = 0
            set(tally, "Tally", "points", get(tally, "Tally", "points") + #points)
            set(tally, "Tally", "partial", get(tally, "Tally", "partial") + (if partial then 1 else 0))
            local sum = 0
            for _, point in points do
                sum += point.x * 3 + point.y
            end
            set(tally, "Tally", "sum", sum)
            set(hero, "Transform", "x", points[#points].x)
            set(hero, "Transform", "y", points[#points].y)
        end
    end
    if n % 20 == 1 then
        local x, y = get(hero, "Transform", "x"), get(hero, "Transform", "y")
        -- To the far side and back, and every third time into the pillar.
        local to = if n % 60 == 41 then 300 elseif n % 40 == 1 then 380 else 20
        asked = nav.request(x, y, to, 20 + n % 7 * 30)
        -- One more, forgotten before it is answered.
        local dropped = nav.request(0, 0, 10, 10)
        set(tally, "Tally", "dropped", if nav.cancel(dropped) and not nav.cancel(dropped) then dropped else -1)
    end
    set(tally, "Tally", "asked", asked)
end
"#;

const CSHARP_NAV: &str = r#"
using Coldwave;

public static class Asker
{
    public static void Step(float dt)
    {
        Thing tally = World.Find("tally"), hero = World.Find("hero");
        double n = World.Get(tally, "Tally", "n") + 1;
        World.Set(tally, "Tally", "n", n);
        int asked = (int)World.Get(tally, "Tally", "asked");
        float x = (float)World.Get(hero, "Transform", "x"), y = (float)World.Get(hero, "Transform", "y");
        if (asked != 0)
        {
            NavPath? found = Nav.Path(asked);
            if (found is NavPath path)
            {
                asked = 0;
                World.Set(tally, "Tally", "points", World.Get(tally, "Tally", "points") + path.Points.Length);
                World.Set(tally, "Tally", "partial", World.Get(tally, "Tally", "partial") + (path.Partial ? 1 : 0));
                double sum = 0;
                foreach (var point in path.Points) sum += (double)point.X * 3 + point.Y;
                World.Set(tally, "Tally", "sum", sum);
                (x, y) = (path.Points[^1].X, path.Points[^1].Y);
                World.Set(hero, "Transform", "x", x);
                World.Set(hero, "Transform", "y", y);
            }
        }
        if (n % 20 == 1)
        {
            float to = n % 60 == 41 ? 300 : n % 40 == 1 ? 380 : 20;
            asked = Nav.Request(x, y, to, (float)(20 + n % 7 * 30));
            int dropped = Nav.Request(0, 0, 10, 10);
            World.Set(tally, "Tally", "dropped", Nav.Cancel(dropped) && !Nav.Cancel(dropped) ? dropped : -1);
        }
        World.Set(tally, "Tally", "asked", asked);
    }
}
"#;

/// The same asks from each language are the same paths at the same steps: every world of
/// 240 steps, the asks and answers waiting in it among the rest.
#[test]
fn paths_asked_from_csharp_are_luaus_to_the_bit_at_every_step() {
    let tally = "[components]\nTally = { n = 0, asked = 0, points = 0, partial = 0, dropped = 0, sum = 0.0 }\n\n[physics]\ngravity = [0, 0]\n\n[navigation]\nradius = 6\nbudget = 600\n";
    let project = format!("scene = \"scene.toml\"\nscripts = [\"SCRIPT\"]\nreplay = {{ steps = 240, checksum = \"0000000000000000\" }}\n{tally}");
    let (luau, csharp) = twins("frost_test_nav_csharp", &project, WALLED, LUAU_NAV, CSHARP_NAV);
    assert!(held(&luau, &csharp, 240) > 200, "the game moves");
}

const STOREYS: &str = "[floor]\nTransform = { x = 0, y = -0.5, z = 0 }\nCollider = { w = 24, h = 1, d = 24 }\n\n[wall]\nTransform = { x = 0, y = 1, z = -2 }\nCollider = { w = 1, h = 2, d = 20 }\n\n[ramp]\nTransform = { x = 6, y = 0.9, z = 6, turn = { z = 20 } }\nCollider = { w = 6, h = 0.2, d = 3 }\n\n[top]\nTransform = { x = 10.3, y = 1.5, z = 6 }\nCollider = { w = 3, h = 1, d = 6 }\n\n[pillar]\nTransform = { x = -6, y = 1, z = 3 }\nCollider = { shape = \"cylinder\", w = 2, h = 2 }\n\n[hero]\nTransform = { x = -9, y = 0.9, z = -9 }\n\n[tally]\nTally = {}\n";

const LUAU_NAV3D: &str = r#"
function step(dt)
    local tally, hero = find("tally"), find("hero")
    local n = get(tally, "Tally", "n") + 1
    set(tally, "Tally", "n", n)
    local asked = get(tally, "Tally", "asked")
    if asked ~= 0 then
        local points, partial = nav.path(asked)
        if points then
            asked = 0
            set(tally, "Tally", "points", get(tally, "Tally", "points") + #points)
            set(tally, "Tally", "partial", get(tally, "Tally", "partial") + (if partial then 1 else 0))
            local sum = 0
            for _, point in points do
                sum += point.x * 3 + point.y * 5 + point.z
            end
            set(tally, "Tally", "sum", sum)
            if #points > 0 then
                set(hero, "Transform", "x", points[#points].x)
                set(hero, "Transform", "y", points[#points].y + 0.9)
                set(hero, "Transform", "z", points[#points].z)
            end
        end
    end
    if n % 20 == 1 then
        local x, y, z = get(hero, "Transform", "x"), get(hero, "Transform", "y"), get(hero, "Transform", "z")
        -- Across the wall and back, up the ramp, and every third time into the pillar.
        local to = if n % 60 == 41 then -6 elseif n % 40 == 1 then 10 else -9
        local high = if to == 10 then 2.9 else 0.9
        asked = nav.request(x, y, z, to, high, if to == 10 then 6 else -9 + n % 7 * 2)
        local dropped = nav.request(0, 0.9, 0, 5, 0.9, 5)
        set(tally, "Tally", "dropped", if nav.cancel(dropped) and not nav.cancel(dropped) then dropped else -1)
    end
    set(tally, "Tally", "asked", asked)
end
"#;

const CSHARP_NAV3D: &str = r#"
using Coldwave;

public static class Asker
{
    public static void Step(float dt)
    {
        Thing tally = World.Find("tally"), hero = World.Find("hero");
        double n = World.Get(tally, "Tally", "n") + 1;
        World.Set(tally, "Tally", "n", n);
        int asked = (int)World.Get(tally, "Tally", "asked");
        float x = (float)World.Get(hero, "Transform", "x"), y = (float)World.Get(hero, "Transform", "y"), z = (float)World.Get(hero, "Transform", "z");
        if (asked != 0)
        {
            NavPath? found = Nav.Path(asked);
            if (found is NavPath path)
            {
                asked = 0;
                World.Set(tally, "Tally", "points", World.Get(tally, "Tally", "points") + path.Points.Length);
                World.Set(tally, "Tally", "partial", World.Get(tally, "Tally", "partial") + (path.Partial ? 1 : 0));
                double sum = 0;
                for (int at = 0; at < path.Points.Length; at++)
                    sum += (double)path.Points[at].X * 3 + (double)path.Points[at].Y * 5 + path.Z[at];
                World.Set(tally, "Tally", "sum", sum);
                if (path.Points.Length > 0)
                {
                    (x, y, z) = (path.Points[^1].X, (float)((double)path.Points[^1].Y + 0.9), path.Z[^1]);
                    World.Set(hero, "Transform", "x", x);
                    World.Set(hero, "Transform", "y", y);
                    World.Set(hero, "Transform", "z", z);
                }
            }
        }
        if (n % 20 == 1)
        {
            float to = n % 60 == 41 ? -6 : n % 40 == 1 ? 10 : -9;
            float high = to == 10 ? 2.9f : 0.9f;
            asked = Nav.Request(x, y, z, to, high, to == 10 ? 6 : (float)(-9 + n % 7 * 2));
            int dropped = Nav.Request(0, 0.9f, 0, 5, 0.9f, 5);
            World.Set(tally, "Tally", "dropped", Nav.Cancel(dropped) && !Nav.Cancel(dropped) ? dropped : -1);
        }
        World.Set(tally, "Tally", "asked", asked);
    }
}
"#;

/// The same in a 3D game, where a point has a z and the paths are found on a mesh: every
/// world of 240 steps is Luau's, paths of more points than one call carries among them.
#[test]
fn paths_asked_from_csharp_in_3d_are_luaus_to_the_bit_at_every_step() {
    let tally = "[components]\nTally = { n = 0, asked = 0, points = 0, partial = 0, dropped = 0, sum = 0.0 }\n\n[navigation]\nbudget = 600\n";
    let project = format!("space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"SCRIPT\"]\nreplay = {{ steps = 240, checksum = \"0000000000000000\" }}\n{tally}");
    let (luau, csharp) = twins("frost_test_nav3d_csharp", &project, STOREYS, LUAU_NAV3D, CSHARP_NAV3D);
    assert!(held(&luau, &csharp, 240) > 200, "the game moves");
}
