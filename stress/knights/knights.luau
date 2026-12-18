-- Makes `Stress.count` knights, each on a circle of its own at a speed of its own (from a
-- stand to a run, so every one is somewhere else in its blend), half of them with a layer;
-- each step moves them round, jumps one in thirty-one now and then, and has every other
-- one swing for a second in four.
local KNIGHT = "../../fixtures/act/art/KnightCharacter.glb"

function on_scene()
    local count = get(find("stress"), "Stress", "count")
    local side = math.ceil(math.sqrt(count))
    for i = 0, count - 1 do
        local name = "knight" .. i
        spawn({
            name = name,
            Transform = { x = (i % side - side / 2) * 3, z = (i // side - side / 2) * 3, sx = 0.3, sy = 0.3, sz = 0.3 },
            Mesh = { file = KNIGHT },
            Pose = {},
            Gait = {},
            Acts = { name = "knight" },
            Hero = {},
        })
        if i % 2 == 0 then
            spawn({ Pose = {}, Layer = { of = name, from = "Torso" }, Acts = { name = "arms" } })
        end
    end
    state.count = count
end

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local side = math.ceil(math.sqrt(state.count))
    for i = 0, state.count - 1 do
        local knight = find("knight" .. i)
        local speed = (i % 9) * 0.5
        local angle = steps * dt * speed / 1.2 + i
        local cx, cz = (i % side - side / 2) * 3, (i // side - side / 2) * 3
        local qx, qy, qz, qw = quat.turn(math.deg(angle) + 90, 0, 0)
        set(knight, "Transform", "x", cx + math.cos(angle) * 1.2)
        set(knight, "Transform", "z", cz - math.sin(angle) * 1.2)
        set(knight, "Transform", "qx", qx)
        set(knight, "Transform", "qy", qy)
        set(knight, "Transform", "qz", qz)
        set(knight, "Transform", "qw", qw)
        if (steps + i * 7) % 240 == 0 and i % 31 == 0 then
            send("jump", knight)
        end
        set(knight, "Hero", "swinging", ((steps + i * 13) // 60) % 4 == 0)
    end
end
