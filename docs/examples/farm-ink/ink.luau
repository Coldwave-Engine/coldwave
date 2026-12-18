-- The ranger's practice: she stands on guard, strikes, and comes back to guard, every two
-- and a half seconds; each change of clip fades over `Pose.fade`. The camera walks a slow
-- arc round her. The flowers and tufts round the yard are made once, each with its line.

local walk = require("walk.luau")

local EVERY, STRIKE = 150, 92
-- The woodsman's round, behind the ranger: to the stone and back to the fence.
local ROUND = { { -3.6, -3.1, 1.5 }, { 4.0, -2.6, 1.5 } }

function on_scene()
    for _ = 1, 220 do
        local a, r = math.random() * 2 * math.pi, 3.6 + math.random() * 11
        local x, z = math.cos(a) * r, math.sin(a) * r - 2
        if z > -3.6 and z < -0.6 then z -= 4 end
        local roll = math.random()
        local file = if roll < 0.7 then "art/Grass_Short.glb" else "art/Flowers.glb"
        local size = if file == "art/Flowers.glb" then 0.4 + math.random() * 0.25 else 0.6 + math.random() * 0.5
        local qx, qy, qz, qw = quat.turn(math.random() * 360, 0, 0)
        local tints = if file == "art/Grass_Short.glb" then "Green = 0x5fb08a" else ""
        spawn({
            Transform = { x = x, z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = size, sy = size, sz = size },
            Mesh = { file = file, roughness = 1 },
            Tints = { list = tints },
            Outline = { color = 0x2a1620, width = 1.5 },
        })
    end
    if tuning.proof == 1 or tuning.proof == 2 then walk.show() end
end

function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local ranger = find("ranger_body")
    local beat = n % EVERY
    if beat == EVERY - STRIKE then
        set(ranger, "Pose", "clip", "strike")
        set(ranger, "Pose", "time", 0)
    elseif beat == 0 then
        set(ranger, "Pose", "clip", "guard")
    end

    local a = math.rad(-24 + n / 60 * 5.5)
    local x, z = math.sin(a) * 4.5 + 0.2, math.cos(a) * 4.5
    local qx, qy, qz, qw = quat.look(x - 0.2, 1.2 - 1.05, z - 0)
    place(find("camera"), x, 1.2, z, qx, qy, qz, qw)

    state.paths = state.paths or {}
    local woodsman = find("woodsman")
    walk.round(woodsman, find("woodsman_body"), ROUND, dt, state.paths)
    -- The proof of it: how many steps he was inside something solid. It stays 0.
    state.inside = (state.inside or 0) + walk.inside(woodsman, find("ground"))
    if tuning.proof >= 3 then
        -- 3: the woodsman's feet as he walks; 4: the ranger's as she stands.
        if tuning.proof == 3 then walk.feet(find("camera"), woodsman, 0.9, 2.6) else walk.feet(find("camera"), find("ranger"), 0.9, 2.6) end
    elseif tuning.proof > 0 then
        walk.follow()
        if tuning.proof > 1 then
            local tx, ty, tz, tw = quat.look(0, 1, 0.001)
            place(find("camera"), 0, 22, -3, tx, ty, tz, tw)
        end
    end
end
