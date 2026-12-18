-- Builds `Built.tiles` by `Built.tiles` tiles of hills, each a grid of `Built.corners` a
-- side made once with `mesh.make`, and a pool in the middle, a grid of `Built.pool` a side
-- whose corners it writes again every step with `mesh.rewrite` (a ripple, its normals made
-- from its triangles). Each step the six fires let sparks and smoke go and the camera
-- circles the hills.
local SIZE = 12 -- metres a tile
local POOL = 10 -- metres across the pool

local function hill(x, z)
    return 1.6 * math.sin(x * 0.21) * math.cos(z * 0.17) + 0.8 * math.sin((x + z) * 0.11)
end

-- The triangles of a grid of n by n corners, counted from 1, each square two facing up.
local function grid(n)
    local triangles = {}
    for row = 0, n - 2 do
        for col = 0, n - 2 do
            local a, b = row * n + col + 1, (row + 1) * n + col + 1
            for _, corner in { a, b, a + 1, a + 1, b, b + 1 } do
                table.insert(triangles, corner)
            end
        end
    end
    return triangles
end

local function ripple(n, steps)
    local points = {}
    for row = 0, n - 1 do
        for col = 0, n - 1 do
            local x, z = (col / (n - 1) - 0.5) * POOL, (row / (n - 1) - 0.5) * POOL
            table.insert(points, x)
            table.insert(points, 0.6 + 0.15 * math.sin(math.sqrt(x * x + z * z) * 2 - steps * 0.12))
            table.insert(points, z)
        end
    end
    return points
end

function on_scene()
    local built = find("built")
    local tiles, n, pool = get(built, "Built", "tiles"), get(built, "Built", "corners"), get(built, "Built", "pool")
    local triangles = grid(n)
    for tile = 0, tiles * tiles - 1 do
        local ox, oz = (tile % tiles - tiles / 2) * SIZE, (tile // tiles - tiles / 2) * SIZE
        local points, colors = {}, {}
        for row = 0, n - 1 do
            for col = 0, n - 1 do
                local x, z = ox + col / (n - 1) * SIZE, oz + row / (n - 1) * SIZE
                local y = hill(x, z)
                table.insert(points, x)
                table.insert(points, y)
                table.insert(points, z)
                table.insert(colors, if y > 1 then 0x8a9a5b elseif y > -0.5 then 0x6b8f47 else 0x9c8a62)
            end
        end
        local name = "hills" .. tile
        mesh.make(name, { points = points, triangles = triangles, colors = colors })
        spawn({ Transform = {}, Mesh = { file = name } })
    end
    mesh.make("pool", { points = ripple(pool, 0), triangles = grid(pool) })
    spawn({ Transform = {}, Mesh = { file = "pool", tint = 0x3a78b0 } })
    state.pool = pool
end

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    mesh.rewrite("pool", ripple(state.pool, steps))
    for i = 0, 5 do
        if steps % 2 == 1 then emit(find("sparks_" .. i), 4) end
        if steps % 3 == 1 then emit(find("smoke_" .. i), 3) end
    end
    local around = steps * 0.004
    local qx, qy, qz, qw = quat.turn(math.deg(around), -22, 0)
    place(find("camera"), math.sin(around) * 34, 14, math.cos(around) * 34, qx, qy, qz, qw)
end
