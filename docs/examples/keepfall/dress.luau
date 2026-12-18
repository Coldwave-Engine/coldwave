-- The setting: the sea, the camp on its hill, the town under the castle's rock, trees,
-- ships, and the folk. Nothing here is a body of the physics except what can be knocked
-- about (the town's houses are the castle's, in castle.luau).

local M = {}

local function ground_y(x, z)
    local g = ground.at(x, z)
    return if g then g.height else 0
end
M.ground_y = ground_y

local function thing(file, x, y, z, yaw, s, extra)
    local qx, qy, qz, qw = quat.turn(yaw or 0, 0, 0)
    local parts = {
        Transform = { x = x, y = y, z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = s or 1, sy = s or 1, sz = s or 1 },
        Mesh = { file = file },
    }
    if extra then
        for k, v in extra do parts[k] = v end
    end
    return spawn(parts)
end
M.thing = thing

-- The sea: a sheet of corners, close together near the channel and far apart at the
-- horizon, which sea-v.wgsl lifts into swell.
local function sea()
    local pts, tris = {}, {}
    local N = 110
    local function at(u)
        -- -1..1 to metres, dense in the middle
        local a = math.abs(u)
        return (if u < 0 then -1 else 1) * (a * 40 + a * a * a * a * 900)
    end
    for j = 0, N do
        for i = 0, N do
            local x = at(i / N * 2 - 1)
            local z = at(j / N * 2 - 1) * 0.8 - 40
            table.insert(pts, x)
            table.insert(pts, 0)
            table.insert(pts, z)
        end
    end
    for j = 0, N - 1 do
        for i = 0, N - 1 do
            local a = j * (N + 1) + i + 1
            local b = a + 1
            local c = a + N + 1
            local d = c + 1
            table.insert(tris, a); table.insert(tris, c); table.insert(tris, b)
            table.insert(tris, b); table.insert(tris, c); table.insert(tris, d)
        end
    end
    mesh.make("sea", { points = pts, triangles = tris })
    spawn({
        name = "sea",
        Transform = { x = 0, y = 0, z = 0 },
        Mesh = { file = "sea", tint = 0x2a6a80, roughness = 0.3, metallic = 0.55, material = "sea", cast = false },
        Material = { of = "sea", p0 = 0 },
    })
end

-- A flag that the wind takes: its pole at x, z.
function M.flag(file, x, y, z, yaw, s)
    return thing(file, x, y, z, yaw, s, { Mesh = { file = file, material = "cloth", p0 = x, p1 = z, p2 = 0 } })
end

local function scatter(files, n, x0, x1, z0, z1, smin, smax, keep_out)
    for i = 1, n do
        local x = x0 + math.random() * (x1 - x0)
        local z = z0 + math.random() * (z1 - z0)
        local ok = true
        if keep_out then ok = not keep_out(x, z) end
        local y = ground_y(x, z)
        if ok and y > 0.6 then
            thing(files[math.random(1, #files)], x, y - 0.05, z, math.random() * 360, smin + math.random() * (smax - smin))
        end
    end
end

-- A figure of Kenney's Mini Characters, posed.
function M.figure(file, x, y, z, yaw, clip, name)
    return thing("art/folk/" .. file .. ".glb", x, y, z, yaw, 2.2, { name = name, Pose = { clip = clip or "idle", time = math.random() * 2 } })
end

function M.setting(castle_x, castle_y, castle_z)
    sea()
    spawn({ name = "wind", Material = { of = "cloth", p0 = 0 } })
    -- The camp on the hill: the trebuchet, a ballista and a catapult beside it, stores.
    local tx, tz = -7, 49
    local ty = ground_y(tx, tz)
    thing("art/castle/trebuchet-frame.glb", tx, ty, tz, 90, 3.2, { name = "trebuchet" })
    thing("art/castle/trebuchet-arm.glb", tx, ty + 1.459 * 3.2, tz, 90, 3.2, { name = "treb_arm" })
    thing("art/castle/siege-catapult.glb", 12, ground_y(12, 48), 48, 80, 2.6)
    thing("art/castle/siege-ballista.glb", -18, ground_y(-18, 46), 46, 100, 2.6)
    thing("art/castle/siege-tower.glb", 26, ground_y(26, 52), 52, 70, 2.8)
    for i, p in { { -10, 52.0 }, { -11.2, 54.0 }, { -2, 53.0 }, { 3, 50.0 } } do
        thing("art/pirate/barrel.glb", p[1], ground_y(p[1], p[2]), p[2], i * 40, 0.75)
    end
    for i, p in { { -14, 50.0 }, { 5, 53.0 }, { 6.2, 51.8 } } do
        thing("art/pirate/crate.glb", p[1], ground_y(p[1], p[2]), p[2], i * 70, 0.8)
    end
    -- Banners of the camp.
    for _, p in { { -11.5, 47.0 }, { 7, 47.0 }, { 17, 49.0 } } do
        M.flag("art/castle/flag-wide.glb", p[1], ground_y(p[1], p[2]), p[2], 20, 4.0)
    end
    -- The crew.
    M.figure("character-soldier", tx + 2.5, ground_y(tx + 2.5, tz + 2), tz + 2, 200, "idle", "loader")
    M.figure("character-knight", tx - 3, ground_y(tx - 3, tz + 1), tz + 1, 170, "idle", "captain")
    M.figure("character-soldier", 10, ground_y(10, 49), 49, 190, "holding-both", nil)
    M.figure("character-soldier", -1, ground_y(-1, 54), 54, 140, "idle", nil)
    -- Pines close by at the frame's edges, dark against the evening: the foreground.
    for _, p in { { -19, 57, 5.5, 0 }, { -23, 52, 4.2, 40 }, { 23, 58, 5.8, 80 }, { 27, 53, 4.6, 10 } } do
        thing("art/town/tree-high.glb", p[1], ground_y(p[1], p[2]) - 0.2, p[2], p[4], p[3])
    end
    -- Trees on the hill and the headlands, rocks on the shores.
    local trees = { "art/town/tree.glb", "art/town/tree-high.glb", "art/town/tree-high-round.glb", "art/town/tree-crooked.glb" }
    scatter(trees, 60, -70, 70, 26, 90, 2.4, 3.6, function(x, z) return (math.abs(x - 2) < 26 and z < 70) end)
    scatter(trees, 90, -170, -60, -70, 60, 3, 5)
    scatter(trees, 90, 70, 190, -110, 40, 3, 5)
    scatter(trees, 40, -40, 40, -70, -50, 2.6, 3.8)
    scatter({ "art/pirate/rocks-a.glb", "art/pirate/rocks-b.glb", "art/pirate/rocks-c.glb" }, 50, -70, 70, -8, 26, 0.8, 1.8)
    -- The cliff's face: boulders stacked along it, where the land falls to the sea.
    local rocks = { "art/pirate/rocks-a.glb", "art/pirate/rocks-b.glb", "art/pirate/rocks-c.glb", "art/castle/rocks-large.glb" }
    local i = 0
    for x = -44, 44, 4.4 do
        for _, z0 in { -4 } do
            -- walk from the plateau towards the sea to where the land is half way down
            local z = z0 - 8
            while z < 8 and ground_y(x, z) > 3 do z += 0.5 end
            i += 1
            local y = ground_y(x, z)
            thing(rocks[i % 4 + 1], x + math.sin(i * 1.7), y - 2.6, z + 1.0, i * 47, 1.0 + (i % 3) * 0.3)
            if i % 2 == 0 then thing(rocks[(i + 1) % 4 + 1], x + 1.2, -1.6, z + 3.2, i * 31, 1.1 + (i % 4) * 0.25) end
        end
    end
    -- Ships at anchor and under sail far out.
    thing("art/pirate/ship-large.glb", 62, -0.4, -6, -70, 1.6, { name = "ship1", Wave = { phase = 0.3, amp = 1 } })
    thing("art/pirate/ship-medium.glb", -70, -0.4, 4, 40, 1.5, { name = "ship2", Wave = { phase = 1.7, amp = 1 } })
    thing("art/pirate/ship-small.glb", 140, -0.3, -160, -40, 1.8, { name = "ship3", Wave = { phase = 2.4, amp = 0.7 } })
    thing("art/pirate/boat-row-small.glb", 6, -0.1, 8, 30, 1.6, { name = "boat", Wave = { phase = 0.9, amp = 0.6 } })
end

-- The town on the plateau before the castle walls: houses no shot is aimed at stand
-- outside the play, lanterns, stalls and carts among them.
function M.town(cx, gy, cz)
    local s = 2.6
    local function house(x, z, yaw, floors, roof, wood)
        local y = ground_y(x, z) - 0.05
        for f = 0, floors - 1 do
            for side = 0, 3 do
                local file = if side == 0 then (if f == 0 then "wall-door" else "wall-window-shutters") elseif side == 2 then "wall-window-shutters" else "wall"
                if wood and f > 0 then file = (if side % 2 == 0 then "wall-wood-window-shutters" else "wall-wood") end
                local qx, qy, qz, qw = quat.turn(yaw + side * 90, 0, 0)
                spawn({ Transform = { x = x, y = y + f * s, z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = s, sy = s, sz = s }, Mesh = { file = "art/town/" .. file .. ".glb" } })
            end
        end
        thing("art/town/" .. (roof or "roof-gable") .. ".glb", x, y + floors * s, z, yaw, s)
        thing("art/town/chimney.glb", x, y + floors * s, z, yaw, s, { Chimney = {} })
    end
    -- A street along the cliff's edge, in front of the walls.
    local i = 0
    for x = -30, 30, 3.4 do
        i += 1
        if math.abs(x - cx) > 17 then
            local z = cz + 17.5 + (i % 3) * 0.8
            house(x, z, (i % 2) * 180, 1 + (i % 3 == 0 and 1 or 0), if i % 4 == 0 then "roof-high-gable" else "roof-gable", i % 2 == 0)
        end
    end
    for _, p in { { -10, 11 }, { 10, 11 }, { -20, 12 }, { 20, 12 } } do
        local lx, lz = cx + p[1], cz + p[2]
        local ly = ground_y(lx, lz)
        thing("art/town/lantern.glb", lx, ly, lz, 0, 2.4, { Emission = { color = 0xffa040, strength = 0 }, Lamp = {} })
        spawn({ Transform = { x = lx, y = ly + 3.4, z = lz }, Light = { kind = "point", color = 0xffa050, energy = 6, range = 12, night = true } })
    end
    thing("art/town/stall-red.glb", cx - 5, ground_y(cx - 5, cz + 14), cz + 14, 0, 2.6)
    thing("art/town/stall-green.glb", cx + 5, ground_y(cx + 5, cz + 14), cz + 14, 0, 2.6)
    thing("art/town/cart.glb", cx + 8, ground_y(cx + 8, cz + 13), cz + 13, 70, 2.6)
    thing("art/town/windmill.glb", cx - 26, ground_y(cx - 26, cz - 4) + 4, cz - 4, 90, 3.4, { name = "mill" })
end

return M
