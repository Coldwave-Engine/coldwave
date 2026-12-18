-- A library: `build` makes the land round the yard before its first picture: the lane and the field's soil
-- (meshes made here, laid on the ground), the wheat, the paddock's fence, the wood on the
-- hills and the grass and flowers of the meadow. Every place comes from the game's seed,
-- so the farm is the same farm on every machine. Things of one model are drawn together.

local function height(x, z)
    local under = ground.at(x, z)
    return under and under.height or 0
end

-- A thing of the land. `solid` says how it is solid: a number is a trunk that wide in
-- the model's own units (the collider is scaled with the thing), "hull" the hull of its
-- own model, nil nothing: grass and flowers are walked through.
local function put(file, x, z, yaw, size, lift, solid)
    local qx, qy, qz, qw = quat.turn(yaw, 0, 0)
    local collider = nil
    if solid == "hull" then
        collider = { shape = "hull" }
    elseif solid then
        collider = { shape = "cylinder", w = solid, h = 2.4 }
    end
    return spawn({
        Transform = { x = x, y = height(x, z) + (lift or 0), z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = size, sy = size, sz = size },
        Mesh = { file = file },
        Collider = collider,
    })
end

-- A strip laid along a line of places, `wide` across, a finger above the ground (whose
-- collider is what is stood on, so soles are on what is drawn within a few centimetres): the lane.
-- Five corners across: the two outer ones in the meadow's own green and level with it, so
-- the lane's edge is a soft verge, not a line; its width wanders a little as it goes.
local ACROSS = { -1, -0.62, 0, 0.62, 1 }
local function strip(name, line, wide, colors, verge)
    local points, triangles, tints = {}, {}, {}
    for at = 1, #line do
        local here, before, after = line[at], line[math.max(1, at - 1)], line[math.min(#line, at + 1)]
        local dx, dz = after[1] - before[1], after[2] - before[2]
        local long = math.sqrt(dx * dx + dz * dz)
        local nx, nz = -dz / long, dx / long
        for side, across in ACROSS do
            local half = wide * (0.5 + 0.07 * math.sin(at * 0.9 + side) + 0.05 * math.sin(at * 0.37 + side * 2))
            local x, z = here[1] + nx * half * across, here[2] + nz * half * across
            local edge = math.abs(across) == 1
            table.insert(points, x)
            table.insert(points, height(x, z) + (if edge then 0.01 else 0.025))
            table.insert(points, z)
            table.insert(tints, if edge then verge else colors[(at * 3 + side) % #colors + 1])
        end
        if at > 1 then
            local first = (at - 2) * 5
            for side = 1, 4 do
                local p = first + side
                table.insert(triangles, p); table.insert(triangles, p + 1); table.insert(triangles, p + 5)
                table.insert(triangles, p + 1); table.insert(triangles, p + 6); table.insert(triangles, p + 5)
            end
        end
    end
    mesh.make(name, { points = points, triangles = triangles, colors = tints })
    spawn({ Transform = {}, Mesh = { file = name, roughness = 1 } })
end

-- A line through a few places, rounded: a point every metre or so.
local function through(places)
    local line = {}
    for at = 1, #places - 1 do
        local p0, p1, p2, p3 = places[math.max(1, at - 1)], places[at], places[at + 1], places[math.min(#places, at + 2)]
        local far = math.sqrt((p2[1] - p1[1]) ^ 2 + (p2[2] - p1[2]) ^ 2)
        local parts = math.max(2, math.floor(far / 0.55))
        for part = 0, parts - 1 do
            local t = part / parts
            local function mix(a, b, c, d)
                return 0.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (-a + 3 * b - 3 * c + d) * t * t * t)
            end
            table.insert(line, { mix(p0[1], p1[1], p2[1], p3[1]), mix(p0[2], p1[2], p2[2], p3[2]) })
        end
    end
    table.insert(line, places[#places])
    return line
end

-- The yard is kept clear: an ellipse round its middle, and the lane out of it.
local function in_yard(x, z, margin)
    local a, b = x / (40 + margin), (z - 4) / (30 + margin)
    return a * a + b * b < 1
end

local TREES = {
    "art/CommonTree_1.glb", "art/CommonTree_2.glb", "art/CommonTree_3.glb", "art/CommonTree_4.glb",
    "art/CommonTree_5.glb", "art/BirchTree_1.glb", "art/BirchTree_2.glb", "art/BirchTree_3.glb",
}
local PINES = { "art/PineTree_1.glb", "art/PineTree_2.glb", "art/PineTree_3.glb", "art/PineTree_4.glb", "art/PineTree_5.glb" }
local AUTUMN = { "art/CommonTree_Autumn_2.glb", "art/BirchTree_Autumn_1.glb" }
local GRASS = { "art/Grass.glb", "art/Grass_2.glb", "art/Grass_Short.glb", "art/Grass_Short.glb" }

local function build()
    -- The lane: in from the south, past the well to the barn's door, and a branch to the mill.
    strip("lane", through({ { 4, 48 }, { 3.5, 34 }, { 2, 24 }, { 3.5, 14 }, { 0, 6 }, { -5, 1.5 }, { -9.5, 0.5 } }), 3.4,
        { 0xd9c08e, 0xd2b886, 0xdcc494 }, 0x93a85a)
    strip("mill lane", through({ { 3.5, 13 }, { 6, 4 }, { 8, -6 }, { 12, -14 }, { 15.5, -19.5 } }), 2.4,
        { 0xd9c08e, 0xd2b886, 0xdcc494 }, 0x93a85a)

    -- The field: tilled soil in rows, and wheat standing on it.
    for row = 0, 23 do
        local z = 9 + row * 0.75
        strip("soil " .. row, { { -34, z }, { -28, z + 0.1 }, { -22, z }, { -16.5, z + 0.1 } }, 0.62, { 0x8a6444, 0x7c583a }, 0x80703f)
        for at = 0, 34 do
            local x = -34 + at * 0.5 + math.random() * 0.2
            put("art/Wheat.glb", x, z + (math.random() - 0.5) * 0.25, math.random() * 360, 1.1 + math.random() * 0.5)
        end
    end

    -- The paddock: a fence of six-metre lengths round the cows, each length solid.
    local function fence(x0, z0, x1, z1)
        local dx, dz = x1 - x0, z1 - z0
        local long = math.sqrt(dx * dx + dz * dz)
        local n = math.floor(long / 5.89 + 0.5)
        local yaw = math.deg(math.atan2(-dz, dx))
        for at = 0, n - 1 do
            local t = (at + 0.5) / n
            put("art/Fence.glb", x0 + dx * t, z0 + dz * t, yaw, 1, -0.02, "hull")
        end
    end
    fence(8.2, 2.5, 25.9, 2.5)
    fence(25.9, 2.5, 25.9, 20.2)
    fence(25.9, 20.2, 8.2, 20.2)
    fence(8.2, 20.2, 8.2, 2.5)

    -- The wood: thick on the hills behind, thinner at the sides, none in the yard.
    local made = 0
    while made < 620 do
        local x, z = (math.random() - 0.5) * 300, -150 + math.random() * 215
        local behind = z < -34
        if not in_yard(x, z, behind and 2 or 12) and (behind or math.random() < 0.3) and not (math.abs(x - 3) < 14 and z > 20) then
            local high = height(x, z)
            local file
            if high > 8 and math.random() < 0.7 then
                file = PINES[math.random(#PINES)]
            elseif math.random() < 0.08 then
                file = AUTUMN[math.random(#AUTUMN)]
            else
                file = TREES[math.random(#TREES)]
            end
            put(file, x, z, math.random() * 360, 2.4 + math.random() * 1.8, -0.1, 0.22)
            made += 1
        end
    end
    for _ = 1, 90 do
        local x, z = (math.random() - 0.5) * 240, -120 + math.random() * 180
        if not in_yard(x, z, 4) then
            local bushes = { "art/Bush_1.glb", "art/Bush_2.glb", "art/BushBerries_1.glb" }
            put(bushes[math.random(3)], x, z, math.random() * 360, 1.2 + math.random() * 1.2, 0, "hull")
        end
    end

    -- The meadow: tufts of grass in the meadow's own greens (the model's one material is
    -- white: `Tints` colours each), thick where the camera walks and thin far off, none on
    -- the lane, the yard's worn middle or the field.
    local GREENS = { 0x86a850, 0x7c9f4a, 0x92b058, 0x9cb45e, 0x74984a, 0xa6b862 }
    local tufts = 0
    while tufts < 5200 do
        local near = math.random() < 0.8
        local x = near and (3 + (math.random() - 0.5) * 44) or (math.random() - 0.5) * 130
        local z = near and (14 + math.random() * 24) or (-40 + math.random() * 80)
        local on_lane = math.abs(x - 3) < 2.6 and z > 12
        local worn = x > -12 and x < 8 and z > -8 and z < 10
        local field = x > -35 and x < -15.5 and z > 8 and z < 27.5
        -- Where the animals and the farmhand walk the grass is grazed and trodden short.
        local paddock = x > 5.6 and x < 26.5 and z > 2 and z < 20.8
        local mill_lane = math.abs(x - (3.5 + (13 - z) * 0.44)) < 2 and z < 13 and z > -20
        if not on_lane and not worn and not field and not paddock and not mill_lane then
            local qx, qy, qz, qw = quat.turn(math.random() * 360, 0, 0)
            local size = 0.28 + math.random() * 0.3
            spawn({
                Transform = { x = x, y = height(x, z), z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = size * 1.3, sy = size, sz = size * 1.3 },
                Mesh = { file = GRASS[math.random(#GRASS)] },
                Tints = { list = string.format("Green = 0x%06x", GREENS[math.random(#GREENS)]) },
            })
            tufts += 1
        end
    end
    local drifts = { { -2, 27, 26 }, { 7.5, 29, 22 }, { -6, 20, 22 }, { 9, 24.5, 18 }, { -14, 29, 16 }, { 22, -2, 14 }, { -1.5, 31, 14 }, { 0, 18.5, 16 }, { 6.5, 17.5, 12 }, { -4, 13, 14 } }
    for _, drift in drifts do
        for _ = 1, drift[3] do
            local a, r = math.random() * 6.283, math.random() * 2.2
            local x, z = drift[1] + math.cos(a) * r, drift[2] + math.sin(a) * r
            if not (math.abs(x - 3) < 2.4 and z > 12) then
                local file = if math.random() < 0.7 then "art/Flowers.glb" else "art/Plant_5.glb"
                put(file, x, z, math.random() * 360, if file == "art/Flowers.glb" then 0.45 + math.random() * 0.3 else 0.28 + math.random() * 0.16)
            end
        end
    end
    local stones = { { 7.6, 28.6, "art/Rock_Moss_4.glb", 1.3 }, { 8.6, 27.9, "art/Rock_3.glb", 0.8 }, { -6, 22, "art/Rock_Moss_6.glb", 1.1 },
        { 22, -12, "art/Rock_6.glb", 2.2 }, { -30, -16, "art/Rock_Moss_4.glb", 2.6 }, { 31, 12, "art/Rock_Moss_6.glb", 1.8 } }
    for _, stone in stones do
        put(stone[3], stone[1], stone[2], stone[1] * 40, stone[4], -0.05, "hull")
    end
    for _, at in { { -1.5, 9.5 }, { 3.6, 5.2 }, { -8, 6 }, { 6.5, 14 }, { -12, 12 }, { 12, -3 } } do
        put("art/Plant_1.glb", at[1], at[2], at[1] * 70, 0.8)
    end
end

return { build = build }
