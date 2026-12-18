-- Makes the wood, the road, the column, the herd and the flock as the game loads, then
-- each step marches the column up the road, runs the herd round its meadow and flies the
-- camera down the valley.

local walk = require("walk.luau")

local TREES, SOLDIERS, HORSES, SHEEP = 9000, 300, 60, 120
-- How far up the road the head of the column is when the game starts.
local HEAD = 62

local function height(x, z)
    local under = ground.at(x, z)
    return under and under.height or 0
end

-- Where the valley's floor is, across, at z: as art/make.py has it.
local function middle(z)
    return 34 * math.sin(z / 95)
end

local LEAFY = { "art/CommonTree_1.glb", "art/CommonTree_2.glb", "art/CommonTree_3.glb", "art/CommonTree_4.glb",
    "art/CommonTree_5.glb", "art/BirchTree_1.glb", "art/BirchTree_2.glb" }
local PINES = { "art/PineTree_1.glb", "art/PineTree_2.glb", "art/PineTree_3.glb", "art/PineTree_4.glb", "art/PineTree_5.glb" }
local AUTUMN = { "art/CommonTree_Autumn_2.glb", "art/BirchTree_Autumn_1.glb" }
local COLOURS = { 0x3f6fb0, 0x3f6fb0, 0xb04a3a, 0xb04a3a, 0xd0b050, 0x4c8a5a }

-- The herd's meadow: an oval beside the road, kept clear of trees.
local MEADOW = { x = 62, z = 40, a = 36, b = 32 }

-- The flock's slope, above the road on the other side.
local FLOCK = { x = -58, z = -30, a = 34, b = 24 }

-- A thing of the wood; `solid` is how wide its trunk or bulk is in the model's own units
-- (the collider is scaled with the thing), nil for one nothing comes near.
local function put(file, x, z, yaw, size, solid)
    local qx, qy, qz, qw = quat.turn(yaw, 0, 0)
    return spawn({
        Transform = { x = x, y = height(x, z) - 0.1, z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = size, sy = size, sz = size },
        Mesh = { file = file },
        Collider = if solid then { shape = "cylinder", w = solid, h = 2.4 } else nil,
    })
end

-- A walker: a named capsule the physics walks (`Mover`), and its model under it.
local function walker(name, file, x, z, wide, tall, size, more, pose)
    local mover = {
        name = name,
        Transform = { x = x, y = height(x, z) + tall / 2 + 0.05, z = z },
        Collider = { shape = "capsule", w = wide, h = tall },
        Mover = { step = 0.3 },
    }
    for part, value in more do mover[part] = value end
    spawn(mover)
    return spawn({
        name = name .. "_body",
        Parent = { of = name },
        Transform = { y = -tall / 2, sx = size, sy = size, sz = size },
        Mesh = { file = file },
        Pose = pose,
        Tints = more.Tints,
    })
end

-- Where the head of the column is along the road at a time, a soldier's place from it,
-- and the place and the way of the road there.
local function on_road(along, across)
    local z = -along
    local dx = 34 / 95 * math.cos(z / 95)
    local long = math.sqrt(dx * dx + 1)
    return middle(z) + across / long, z - across * dx / long, -dx / long, -1 / long
end

-- A horse's place on its round of the meadow.
local function on_round(around, reach)
    return MEADOW.x + math.cos(around) * MEADOW.a * reach, MEADOW.z + math.sin(around) * MEADOW.b * reach
end

function on_scene()
    -- The road: a strip of five corners across along the valley's floor, its edges green.
    local points, triangles, colors = {}, {}, {}
    local at = 0
    for z = -340, 340, 2 do
        local dx = 34 / 95 * math.cos(z / 95)
        local long = math.sqrt(dx * dx + 1)
        local nx, nz = 1 / long, -dx / long
        for side, across in { -1, -0.62, 0, 0.62, 1 } do
            local half = 3.2 + 0.3 * math.sin(z * 0.21 + side)
            local x, pz = middle(z) + nx * half * across, z + nz * half * across
            table.insert(points, x)
            table.insert(points, height(x, pz) + (if math.abs(across) == 1 then 0.01 else 0.03))
            table.insert(points, pz)
            table.insert(colors, if math.abs(across) == 1 then 0x8fa456 else ({ 0xd9c08e, 0xd2b886, 0xdcc494 })[(at + side) % 3 + 1])
        end
        if at > 0 then
            local first = (at - 1) * 5
            for side = 1, 4 do
                local p = first + side
                table.insert(triangles, p); table.insert(triangles, p + 5); table.insert(triangles, p + 1)
                table.insert(triangles, p + 1); table.insert(triangles, p + 5); table.insert(triangles, p + 6)
            end
        end
        at += 1
    end
    mesh.make("road", { points = points, triangles = triangles, colors = colors })
    spawn({ Transform = {}, Mesh = { file = "road", roughness = 1 } })

    -- The wood: everywhere but the road and the meadow, pines on the heights. A tree that
    -- stands where anything walks (by the road, round the meadow, on the flock's slope) has
    -- a solid trunk; the thousands nothing comes near are only drawn.
    local made = 0
    local by_flock = {}
    while made < TREES do
        local x, z = (math.random() - 0.5) * 700, (math.random() - 0.5) * 700
        local away = math.abs(x - middle(z))
        local mx, mz = (x - MEADOW.x) / (MEADOW.a + 4), (z - MEADOW.z) / (MEADOW.b + 4)
        if away > 9 + math.random() * 10 and mx * mx + mz * mz > 1 then
            local high = height(x, z)
            local file
            if high > 20 + math.random() * 8 then
                file = PINES[math.random(#PINES)]
            elseif math.random() < 0.07 then
                file = AUTUMN[math.random(#AUTUMN)]
            else
                file = LEAFY[math.random(#LEAFY)]
            end
            local fx, fz = (x - FLOCK.x) / (FLOCK.a + 3), (z - FLOCK.z) / (FLOCK.b + 3)
            local flock = fx * fx + fz * fz < 1
            local near = away < 24 or mx * mx + mz * mz < 1.5 or flock
            put(file, x, z, math.random() * 360, 2.6 + math.random() * 2.2, if near then 0.22 else nil)
            if flock then table.insert(by_flock, { x, z }) end
            made += 1
        end
    end
    for _ = 1, 500 do
        local z = (math.random() - 0.5) * 660
        local x = middle(z) + (if math.random() < 0.5 then -1 else 1) * (6 + math.random() * 8)
        local mx, mz = (x - MEADOW.x) / (MEADOW.a + 5), (z - MEADOW.z) / (MEADOW.b + 5)
        if mx * mx + mz * mz > 1 then
            put(if math.random() < 0.8 then "art/Bush_1.glb" else "art/Rock_Moss_4.glb", x, z, math.random() * 360, 1 + math.random() * 1.2, 0.9)
        end
    end

    -- The column: three abreast, in companies of a colour, each a pace out of step with
    -- the next row (eight moments of the walk in all, so eight poses are worked out).
    for i = 0, SOLDIERS - 1 do
        local row, file = i // 3, i % 3
        local company = row // 17
        local along, across = -row * 1.5 - company * 3, (file - 1) * 1.25
        local x, z = on_road(HEAD + along, across)
        walker("soldier_" .. i, "art/KnightCharacter.glb", x, z, 0.6, 1.7, 0.3, {
            Soldier = { n = i, along = along, across = across },
            Tints = { list = string.format("Armor = 0x%06x", COLOURS[company % #COLOURS + 1]) },
        }, { clip = "walking", time = (row % 8) * 0.16 })
    end

    -- The herd: each horse on its own place of a round of the meadow.
    for i = 1, HORSES do
        -- Five rings of twelve, each ring a little round from the next: lengths apart.
        local ring = i % 5
        local reach, around = 0.35 + ring * 0.15, (i // 5) * (6.283 / 12) + ring * 0.21
        local x, z = on_round(around, reach)
        walker("horse_" .. i, "art/Horse.glb", x, z, 1.4, 1.9, 0.27, { Runner = { n = i, reach = reach, around = around } },
            { clip = "run", time = (i % 6) * 0.14 })
    end

    -- The flock on the slope above: each sheep solid, none in a tree or in another.
    local sheep = {}
    while #sheep < SHEEP do
        local a, r = math.random() * 6.283, math.sqrt(math.random())
        local x, z = FLOCK.x + math.cos(a) * r * FLOCK.a, FLOCK.z + math.sin(a) * r * FLOCK.b
        local free = true
        for _, tree in by_flock do
            if (tree[1] - x) ^ 2 + (tree[2] - z) ^ 2 < 2.2 * 2.2 then free = false; break end
        end
        for _, other in sheep do
            if (other[1] - x) ^ 2 + (other[2] - z) ^ 2 < 1.5 * 1.5 then free = false; break end
        end
        if free then
            table.insert(sheep, { x, z })
            local qx, qy, qz, qw = quat.turn(math.random() * 360, 0, 0)
            spawn({ Transform = { x = x, y = height(x, z) + 0.5, z = z }, Collider = { shape = "capsule", w = 0.95, h = 1.0 } })
            spawn({ Transform = { x = x, y = height(x, z), z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = 0.19, sy = 0.19, sz = 0.19 }, Mesh = { file = "art/Sheep.glb" } })
        end
    end
    if tuning.proof == 1 or tuning.proof == 2 then walk.show() end
end

function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local t = n / 60

    -- The column marches up the road, 1.25 metres a second: each soldier heads for his
    -- own place in it, and the physics walks him there over the ground.
    local head = HEAD + t * 1.25
    local land = find("land")
    local inside = 0
    for _, soldier in each("Soldier") do
        local x, z, wx, wz = on_road(head + get(soldier, "Soldier", "along"), get(soldier, "Soldier", "across"))
        local dx, dz = x - get(soldier, "Transform", "x"), z - get(soldier, "Transform", "z")
        walk.go(soldier, find("soldier_" .. get(soldier, "Soldier", "n") .. "_body"), wx * 1.25 + dx * 3, wz * 1.25 + dz * 3, dt)
        inside += walk.inside(soldier, land)
    end

    -- The herd runs round its meadow: each horse heads for its place on its round, and
    -- they are kept a body apart.
    local herd = {}
    for _, horse in each("Runner") do
        local around = get(horse, "Runner", "around") + dt * 0.16
        set(horse, "Runner", "around", around)
        local reach = get(horse, "Runner", "reach")
        local x, z = on_round(around, reach)
        local dx, dz = x - get(horse, "Transform", "x"), z - get(horse, "Transform", "z")
        walk.go(horse, find("horse_" .. get(horse, "Runner", "n") .. "_body"), -math.sin(around) * MEADOW.a * reach * 0.16 + dx * 3, math.cos(around) * MEADOW.b * reach * 0.16 + dz * 3, dt)
        table.insert(herd, horse)
    end
    walk.apart(herd)
    for _, horse in herd do
        inside += walk.inside(horse, land)
    end
    -- The proof of it: how many times a walker was inside something solid. It stays 0.
    state.inside = (state.inside or 0) + inside


    -- The camera: down the valley above the road, behind the column and sinking towards it.
    local k = math.min(1, n / 480)
    k = k * k * (3 - 2 * k)
    local z = 150 - 165 * k
    local x, y = middle(z) + 3 - 5 * k, 52 - 34 * k
    local lz = z - 80 - 10 * k
    local qx, qy, qz, qw = quat.look(x - (middle(lz) + 8 - 6 * k), y - (8 - 5 * k), z - lz)
    place(find("camera"), x, y, z, qx, qy, qz, qw)
    if tuning.proof >= 3 then
        -- 3: a soldier's feet in the column; 4: a horse's in the herd.
        if tuning.proof == 3 then walk.feet(find("camera"), find("soldier_2"), 0.85, 3.2) else walk.feet(find("camera"), find("horse_30"), 0.95, 5) end
    elseif tuning.proof > 0 then
        walk.follow()
        if tuning.proof > 1 then
            local tx, ty, tz, tw = quat.look(0, 1, 0.001)
            place(find("camera"), middle(-head) + 10, 70, -head + 30, tx, ty, tz, tw)
        end
    end
end
