-- Makes the houses as the street does (`stress/street/street.luau`: a block of two by two
-- cells and two storeys each, walled with the kit's pieces, a gabled roof) on both sides of
-- the road out to the far plane, a tree between each two, and the posts of the two lanterns
-- whose lamps the scene has. Each step the cart rolls past the west lantern, there and back;
-- from step 150 the camera walks down the road.
local SCALE = 2

local function piece(file, x, y, z, yaw)
    local qx, qy, qz, qw = quat.turn(yaw, 0, 0)
    spawn({
        Transform = { x = x, y = y, z = z, qx = qx, qy = qy, qz = qz, qw = qw, sx = SCALE, sy = SCALE, sz = SCALE },
        Mesh = { file = file },
    })
end

-- The house at (hx, hz) turned by `yaw`; a piece at (lx, ly, lz) of it turned by `turn`.
local function house(hx, hz, yaw, n)
    local c, s = math.cos(math.rad(yaw)), math.sin(math.rad(yaw))
    local function at(file, lx, ly, lz, turn)
        piece(file, hx + lx * c + lz * s, ly, hz - lx * s + lz * c, yaw + turn)
    end
    for floor = 0, 1 do
        local y = floor * SCALE
        for _, cell in { -1, 1 } do
            -- The front (+x of the house), its back, and its two sides.
            local front = if floor == 1 then "../../docs/examples/keepfall/art/town/wall-wood-window-shutters.glb"
                elseif cell == 1 then "../../docs/examples/keepfall/art/town/wall-door.glb" else "../../docs/examples/keepfall/art/town/wall-window-shutters.glb"
            at(front, 1, y, cell, 0)
            at(if floor == 1 then "../../docs/examples/keepfall/art/town/wall-wood.glb" else "../../docs/examples/keepfall/art/town/wall.glb", -1, y, cell, 180)
            at(if (n + cell) % 3 == 0 then "../../docs/examples/keepfall/art/town/wall-window-shutters.glb" else "../../docs/examples/keepfall/art/town/wall.glb", cell, y, -1, 90)
            at(if floor == 1 then "../../docs/examples/keepfall/art/town/wall-wood.glb" else "../../docs/examples/keepfall/art/town/wall.glb", cell, y, 1, 270)
        end
    end
    for _, lx in { -1, 1 } do
        for _, lz in { -1, 1 } do
            at("../../docs/examples/keepfall/art/town/roof-gable.glb", lx, 2 * SCALE, lz, 90)
        end
    end
end

function on_scene()
    for i = 0, 44 do
        local z = -i * 6
        house(-7, z, 0, i)
        house(7, z - 3, 180, i + 1)
        piece(if i % 2 == 0 then "../../docs/examples/keepfall/art/town/tree.glb" else "../../docs/examples/keepfall/art/town/tree-high.glb", -7.5, 0, z - 3, i * 41)
        piece(if i % 2 == 0 then "../../docs/examples/keepfall/art/town/tree-high.glb" else "../../docs/examples/keepfall/art/town/tree.glb", 7.5, 0, z, i * 29)
    end
    piece("../../docs/examples/keepfall/art/town/lantern.glb", -3.2, 0, -2, 0)
    piece("../../docs/examples/keepfall/art/town/lantern.glb", 3.2, 0, -14, 0)
end

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    -- There and back over 120 steps, from z 4 to z -8: past the west lantern at z -2.
    local along = math.abs((steps % 120) - 60) / 60
    set(find("cart"), "Transform", "z", 4 - along * 12)
    if steps > 150 then
        local walked = steps - 150
        local qx, qy, qz, qw = quat.turn(math.sin(walked * 0.01) * 12, -6, 0)
        place(find("camera"), 0, 3.2, 8 - walked * 0.08, qx, qy, qz, qw)
    end
end
