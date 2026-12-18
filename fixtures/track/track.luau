-- Builds a road and drives the car along it. The road is a mesh this script makes once,
-- in `on_scene`: a strip 64 metres long over a hump, with a kerb each side, whose
-- triangles are both what is drawn and the car's ground (its `Collider` is "mesh"). Three
-- wedges, each the convex hull of a mesh the script makes ("hull"), drop on the verge.
-- And every step it writes the tether again, a ribbon from the post to the car, with
-- `mesh.rewrite`: as many corners as before, in their new places.

local LENGTH, STATIONS = 64, 65
local TETHER = 12

-- The road's height at `x`: flat, but for a hump two metres high from x = -8 to 16.
local function height(x)
    if x < -8 or x > 16 then
        return 0
    end
    return 1 + math.cos((x - 4) / 12 * math.pi)
end

local function road()
    local points, colors, uvs, triangles = {}, {}, {}, {}
    -- Four corners a station across the road: the top of the left kerb, the road's two
    -- edges, the top of the right kerb.
    for i = 0, STATIONS - 1 do
        local x = -LENGTH / 2 + i * LENGTH / (STATIONS - 1)
        local y = height(x)
        local kerb = if i % 2 == 0 then 0xd03030 else 0xf0f0f0
        for _, side in { { -3.5, 0.3, kerb }, { -3, 0, 0x50535a }, { 3, 0, 0x50535a }, { 3.5, 0.3, kerb } } do
            table.insert(points, x)
            table.insert(points, y + side[2])
            table.insert(points, side[1])
            table.insert(colors, side[3])
            table.insert(uvs, x / 4)
            table.insert(uvs, (side[1] + 3.5) / 7)
        end
    end
    -- Each pair of stations is three strips, each two triangles facing up.
    for i = 0, STATIONS - 2 do
        for strip = 1, 3 do
            local a, b = i * 4 + strip, (i + 1) * 4 + strip
            for _, corner in { a, a + 1, b, b, a + 1, b + 1 } do
                table.insert(triangles, corner)
            end
        end
    end
    mesh.make("road", { points = points, triangles = triangles, colors = colors, uvs = uvs })
end

-- The tether's corners: a ribbon down a sagging curve from the post's top to the car,
-- two corners a point, one above the other.
local function tether(points)
    local car = find("car")
    local ax, ay, az = -28, 3, -6
    local bx, by, bz = get(car, "Transform", "x"), get(car, "Transform", "y"), get(car, "Transform", "z")
    for i = 0, TETHER do
        local t = i / TETHER
        local x, y, z = ax + (bx - ax) * t, ay + (by - ay) * t - 6 * t * (1 - t), az + (bz - az) * t
        for _, up in { 0.12, -0.12 } do
            table.insert(points, x)
            table.insert(points, y + up)
            table.insert(points, z)
        end
    end
    return points
end

function on_scene(scene)
    road()
    local triangles = {}
    for i = 0, TETHER - 1 do
        local a = i * 2 + 1
        for _, corner in { a, a + 2, a + 1, a + 1, a + 2, a + 3 } do
            table.insert(triangles, corner)
        end
    end
    mesh.make("tether", { points = tether({}), triangles = triangles })
    -- A wedge: a square foot and a ridge, its corners about its middle.
    mesh.make("wedge", {
        points = { -0.5, -0.4, -0.5, 0.5, -0.4, -0.5, 0.5, -0.4, 0.5, -0.5, -0.4, 0.5, 0, 0.4, -0.5, 0, 0.4, 0.5 },
        triangles = { 1, 2, 3, 1, 3, 4, 1, 5, 2, 4, 3, 6, 1, 4, 6, 1, 6, 5, 2, 5, 6, 2, 6, 3 },
        colors = { 0x29adff, 0x29adff, 0x29adff, 0x29adff, 0xffffff, 0xffffff },
    })
    for i = 1, 3 do
        spawn({
            Transform = { x = 10 + i * 4, y = 4 + i, z = -2.6 },
            Mesh = { file = "wedge" },
            Collider = { shape = "hull" },
            Body = {},
        })
    end
end

-- What a player's keys would write into `Vehicle`, by the step: pull away, climb the hump,
-- and brake once down the far side.
local PLAN = {
    { 30, 0.5, 0, 0 },
    { 320, 0, 0, 1 },
}

function step(dt)
    local car, tally = find("car"), find("tally")
    local at = get(tally, "Tally", "step")
    set(tally, "Tally", "step", at + 1)
    for _, leg in PLAN do
        if at == leg[1] then
            set(car, "Vehicle", "forward", leg[2])
            set(car, "Vehicle", "right", leg[3])
            set(car, "Vehicle", "brake", leg[4])
        end
    end
    mesh.rewrite("tether", tether({}))
    local touching = if at > 30 then get(car, "Vehicle", "touching") else 4
    set(tally, "Tally", "least", math.min(get(tally, "Tally", "least"), touching))
    local heights = 0
    for _, wheel in physics.wheels(car) do
        heights += wheel.y
    end
    set(tally, "Tally", "heights", get(tally, "Tally", "heights") + heights)
    set(tally, "Tally", "top", math.max(get(tally, "Tally", "top"), get(car, "Transform", "y")))
end
