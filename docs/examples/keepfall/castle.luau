-- The castle of a level, as a list of pieces of Kenney's Castle Kit (and houses of the
-- Fantasy Town Kit), each { file, x, y, z, yaw, s, worth }: every piece is one body of the
-- physics, laid bottom up. A piece that tools/fracture.py cut into chunks is laid as its
-- chunks, each a body, so a wall breaks where it is struck. Kit cells are one unit; the
-- castle is drawn S times that.

local chunks = require("chunks.luau")

local M = {}

M.S = 3 -- metres a castle cell
M.TS = 2.6 -- metres a town storey

-- Heights of the kit's pieces, in cells, to stack them.
local H = {
    ["tower-base"] = 1.31, ["tower-square-base"] = 1.01, ["tower-square-base-color"] = 1.01,
    ["tower-square-mid"] = 1.01, ["tower-square-mid-windows"] = 1.01, ["tower-square-mid-door"] = 1.01,
    ["tower-square-mid-color"] = 0.2, ["tower-hexagon-base"] = 1.31, ["tower-hexagon-mid"] = 0.46,
    ["tower-top"] = 0.13, ["tower-square-top"] = 0.3,
}

local function add(l, file, x, y, z, yaw, s, worth)
    table.insert(l, { file = file, x = x, y = y, z = z, yaw = yaw or 0, s = s or M.S, worth = worth or 1 })
end

-- A castle piece by its name: its chunks when it was cut, else the piece whole.
-- A chunk lies at its middle (turned with its piece) and collides as its box; a round tower's
-- chunks as their hulls, which their boxes would overreach.
local function piece(l, name, x, y, z, yaw, s)
    local cut = chunks[name]
    if cut then
        local c, sn = math.cos(math.rad(yaw)), math.sin(math.rad(yaw))
        for _, k in cut do
            local ox, oy, oz = k[2] * s, k[3] * s, k[4] * s
            add(l, k[1], x + ox * c + oz * sn, y + oy, z - ox * sn + oz * c, yaw, s)
            if name ~= "tower-base" then l[#l].box = { k[5], k[6], k[7] } end
        end
    else
        add(l, "art/castle/" .. name .. ".glb", x, y, z, yaw, s)
    end
end

-- A stack of pieces at (x, z) from the ground `y`: returns the height it reached.
local function stack(l, x, y, z, s, parts, yaw)
    for _, p in parts do
        piece(l, p, x, y, z, yaw or 0, s)
        y += (H[p] or 1) * s + 0.004
    end
    return y
end

-- A straight run of wall along x (or along z), cells a0..a1 at offset b.
local function run(l, cx, gy, cz, a0, a1, b, along_z, gate_at)
    local S = M.S
    for a = a0, a1 do
        local name = if gate_at == a then "wall-doorway" else "wall"
        if along_z then
            piece(l, name, cx + b * S, gy, cz + a * S, 90, S)
        else
            piece(l, name, cx + a * S, gy, cz + b * S, 0, S)
        end
    end
end

-- A town house: four walls round a cell and a roof, `floors` storeys.
local function house(l, x, y, z, yaw, floors, wood, roof)
    local s = M.TS
    for f = 0, floors - 1 do
        for side = 0, 3 do
            local file = if side == 0 then (if f == 0 then "art/town/wall-door.glb" else "art/town/wall-window-shutters.glb") elseif side == 2 then "art/town/wall-window-shutters.glb" else "art/town/wall.glb"
            if wood and f > 0 then file = (if side % 2 == 0 then "art/town/wall-wood-window-shutters.glb" else "art/town/wall-wood.glb") end
            add(l, file, x, y + f * s, z, yaw + side * 90, s)
        end
    end
    add(l, if roof == "high" then "art/town/roof-high-gable.glb" else "art/town/roof-gable.glb", x, y + floors * s, z, yaw, s)
end

local function round_tower(l, x, gy, z, levels, s)
    local parts = {}
    for i = 1, levels do table.insert(parts, "tower-base") end
    table.insert(parts, "tower-top")
    local top = stack(l, x, gy, z, s, parts)
    add(l, "art/castle/tower-slant-roof.glb", x, top - 0.1, z, 0, s * 0.9)
    add(l, "art/castle/flag.glb", x, top - 0.1 + 1.9 * s * 0.9, z, 0, s * 1.8)
    l[#l].flag = true
end

local function square_tower(l, x, gy, z, mids, s, roof)
    local parts = { "tower-square-base" }
    for i = 1, mids do table.insert(parts, if i % 2 == 1 then "tower-square-mid-windows" else "tower-square-mid") end
    local top = stack(l, x, gy, z, s, parts)
    add(l, if roof then "art/castle/tower-square-top-roof-high-windows.glb" else "art/castle/tower-square-top-roof.glb", x, top, z, 0, s)
    if roof then
        add(l, "art/castle/flag-wide.glb", x, top + 1.0 * s, z, 0, s * 1.8)
        l[#l].flag = true
    end
end

-- The castle of level `n` standing on the plateau at height `gy`, its middle at (cx, cz).
function M.plan(n, cx, gy, cz)
    local l = {}
    local S = M.S
    local wx, wz = 5, 4 -- half the walls' run, in cells
    if n >= 2 then wx, wz = 6, 4 end
    -- Curtain walls.
    run(l, cx, gy, cz, -wx + 1, wx - 1, wz, false, 0) -- front, with the gate
    run(l, cx, gy, cz, -wx + 1, wx - 1, -wz, false)
    run(l, cx, gy, cz, -wz + 1, wz - 1, -wx, true)
    run(l, cx, gy, cz, -wz + 1, wz - 1, wx, true)
    -- Round towers at the corners.
    for _, c in { { -1, -1 }, { 1, -1 }, { -1, 1 }, { 1, 1 } } do
        round_tower(l, cx + c[1] * wx * S, gy, cz + c[2] * wz * S, if c[2] < 0 then 3 else 2, S)
    end
    -- A gatehouse: two square towers by the gate.
    square_tower(l, cx - 1 * S, gy, cz + wz * S + 0.9 * S, 2, S * 0.9, false)
    square_tower(l, cx + 1 * S, gy, cz + wz * S + 0.9 * S, 2, S * 0.9, false)
    -- The keep: tall and square, its roof high.
    square_tower(l, cx, gy, cz - 0.8 * S, 4 + math.min(n - 1, 2), S * 1.35, true)
    -- Two towers of the inner ward.
    round_tower(l, cx - 2.6 * S, gy, cz - 2.2 * S, 3, S * 0.85)
    round_tower(l, cx + 2.6 * S, gy, cz - 2.2 * S, 3, S * 0.85)
    -- Houses in the bailey.
    house(l, cx - 2.4 * S, gy, cz + 1.4 * S, 90, 2, true)
    house(l, cx - 3.4 * S, gy, cz + 0.2 * S, 0, 1, false)
    house(l, cx + 2.4 * S, gy, cz + 1.2 * S, 0, 2, false, "high")
    house(l, cx + 3.4 * S, gy, cz + 0.0 * S, 90, 1, true)
    table.sort(l, function(a, b)
        if a.y ~= b.y then return a.y < b.y end
        if a.x ~= b.x then return a.x < b.x end
        return a.z < b.z
    end)
    return l
end

-- What a piece felled in a chain of falls is worth: more the longer the chain.
function M.multiplier(chain)
    if chain >= 160 then return 5 end
    if chain >= 80 then return 4 end
    if chain >= 35 then return 3 end
    if chain >= 12 then return 2 end
    return 1
end

return M
