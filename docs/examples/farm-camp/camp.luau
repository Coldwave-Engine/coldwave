-- The camp's life: the wood round the clearing (made once), the fire's flicker, its flames
-- and sparks, the guard's round and the camera's slow walk round the fire.

local walk = require("walk.luau")

-- A thing of the wood; `solid` is how wide its trunk or its bulk is in the model's own
-- units (the collider is scaled with the thing), nil for what can be walked through.
local function put(file, x, z, yaw, size, solid)
    local qx, qy, qz, qw = quat.turn(yaw, 0, 0)
    spawn({
        Transform = { x = x, y = -0.05, z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = size, sy = size, sz = size },
        Mesh = { file = file },
        Collider = if solid then { shape = "cylinder", w = solid, h = 2.4 } else nil,
    })
end

-- The guard's round: along the camp's near side, past the horse, behind the tents and back.
local ROUND = { { 1.5, 5.0, 0 }, { -3.6, 4.4, 0 }, { -7.4, 5.0 }, { -8.6, -3.6, 0 }, { -3.2, -6.6, 0 }, { 2.6, -7.0, 0 }, { 7.8, -5.4 }, { 7.6, 3.4, 0 } }

local TREES = { "art/PineTree_1.glb", "art/PineTree_2.glb", "art/PineTree_3.glb", "art/PineTree_4.glb", "art/PineTree_5.glb",
    "art/PineTree_2.glb", "art/CommonTree_1.glb", "art/CommonTree_3.glb" }

function on_scene()
    -- Trees from the clearing's edge outwards, none between the camera and the fire.
    local made = 0
    while made < 260 do
        local a, r = math.random() * 2 * math.pi, 13 + math.random() ^ 1.6 * 60
        local x, z = math.cos(a) * r * 1.15, math.sin(a) * r - 2
        if not (math.abs(x) < 10 and z > 5) then
            put(TREES[math.random(#TREES)], x, z, math.random() * 360, 2.2 + math.random() * 1.8, 0.22)
            made += 1
        end
    end
    for _ = 1, 40 do
        local a, r = math.random() * 2 * math.pi, 10 + math.random() * 14
        local x, z = math.cos(a) * r, math.sin(a) * r - 2
        if not (math.abs(x) < 10 and z > 4) then
            put(if math.random() < 0.7 then "art/Bush_1.glb" else "art/Rock_Moss_4.glb", x, z, math.random() * 360, 1 + math.random(), 0.9)
        end
    end
    -- Grass grows where nobody walks: outside the trodden clearing.
    for _ = 1, 500 do
        local a, r = math.random() * 2 * math.pi, 10.2 + math.random() * 9
        put("art/Grass_Short.glb", math.cos(a) * r, math.sin(a) * r, math.random() * 360, 0.5 + math.random() * 0.5)
    end
    put("art/Rock_3.glb", 0.9, 1.2, 40, 0.5, 0.7)

    -- The trodden earth of the clearing: a mesh made here, a finger above the floor (its
    -- collider's top is the floor's, so soles stand on what is drawn within a centimetre).
    local points, triangles, colors = { 0, 0.01, 0 }, {}, { 0x8a7448 }
    local rim = 40
    for i = 0, rim - 1 do
        local a = i / rim * 2 * math.pi
        local r = 9.6 + math.sin(a * 3) * 0.7 + math.sin(a * 7 + 1) * 0.4
        table.insert(points, math.cos(a) * r * 1.05)
        table.insert(points, 0.01)
        table.insert(points, math.sin(a) * r * 0.9 - 0.6)
        table.insert(colors, 0x5a7040)
        table.insert(triangles, 1); table.insert(triangles, (i + 1) % rim + 2); table.insert(triangles, i + 2)
    end
    mesh.make("clearing", { points = points, triangles = triangles, colors = colors })
    spawn({ Transform = {}, Mesh = { file = "clearing", roughness = 1 } })
    if tuning.proof == 1 or tuning.proof == 2 then walk.show() end
end

function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local t = n / 60

    -- Each flickering light: its steady energy, wavering by three sines out of step.
    for i, light in each("Flicker") do
        local pace = get(light, "Flicker", "pace")
        local w = math.sin(t * 13.1 * pace + i) * 0.5 + math.sin(t * 7.3 * pace + i * 2.1) * 0.3 + math.sin(t * 23.7 * pace + i * 0.7) * 0.2
        set(light, "Light", "energy", get(light, "Flicker", "energy") * (1 + get(light, "Flicker", "waver") * w))
    end
    emit(find("flames"), 3)
    if n % 3 == 0 then emit(find("sparks"), 1) end

    -- The guard walks his round: the physics moves him and keeps him out of what is solid.
    state.paths = state.paths or {}
    walk.round(find("guard"), find("guard_body"), ROUND, dt, state.paths)
    -- The proof of it: how many steps he was inside something solid. It stays 0.
    state.inside = (state.inside or 0) + walk.inside(find("guard"), find("ground"))

    -- The camera: a slow arc to the left, looking over the fire.
    local c = math.rad(8 - t * 3.2)
    local cx, cz = math.sin(c) * 12.5, math.cos(c) * 12.5
    local lx, ly, lz, lw = quat.look(cx - 0, 1.75 - 1.5, cz - (-1.5))
    place(find("camera"), cx, 1.75, cz, lx, ly, lz, lw)
    if tuning.proof >= 3 then
        -- 3: the guard's feet; 4: the feet of the one who stands by the fire.
        set(find("sky"), "Sky", "time", 12)
        if tuning.proof == 3 then walk.feet(find("camera"), find("guard"), 0.88, 2.4) else walk.feet(find("camera"), find("friend"), 0.85, 2.4) end
    elseif tuning.proof > 0 then
        walk.follow()
        if tuning.proof > 1 then
            set(find("sky"), "Sky", "time", 12)
            local qx, qy, qz, qw = quat.look(0, 1, 0.001)
            place(find("camera"), 0, 26, -0.5, qx, qy, qz, qw)
        end
    end
end
