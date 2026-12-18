-- Makes `Street.houses` houses, half on each side of a road down -z: each a block of two by
-- two cells and two storeys, walled with the kit's pieces (a door and windows facing the
-- road), a gabled roof and a chimney; a tree between each two, a cart or a stall now and
-- then, and sixteen lanterns along the road, each with a lamp. Every piece is twice the
-- kit's size, so a storey is two metres. Each step the camera walks down the road.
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
    at("../../docs/examples/keepfall/art/town/chimney.glb", -1, 2 * SCALE, 1, 0)
end

function on_scene()
    local houses = get(find("street"), "Street", "houses")
    local each_side = houses // 2
    for i = 0, each_side - 1 do
        local z = -i * 6
        house(-7, z, 0, i)
        house(7, z - 3, 180, i + 1)
        piece(if i % 2 == 0 then "../../docs/examples/keepfall/art/town/tree.glb" else "../../docs/examples/keepfall/art/town/tree-high.glb", -7.5, 0, z - 3, i * 41)
        piece(if i % 2 == 0 then "../../docs/examples/keepfall/art/town/tree-high.glb" else "../../docs/examples/keepfall/art/town/tree.glb", 7.5, 0, z, i * 29)
        if i % 4 == 1 then
            piece(if i % 8 == 1 then "../../docs/examples/keepfall/art/town/stall-red.glb" else "../../docs/examples/keepfall/art/town/stall-green.glb", -3.6, 0, z - 1.5, 90)
        elseif i % 4 == 3 then
            piece("../../docs/examples/keepfall/art/town/cart.glb", 3.4, 0, z - 4.5, 20)
        end
    end
    for i = 0, 15 do
        local side = if i % 2 == 0 then -1 else 1
        local x, z = side * 3.2, -i * 7.5 - 2
        piece("../../docs/examples/keepfall/art/town/lantern.glb", x, 0, z, 0)
        spawn({
            Transform = { x = x, y = 2.9, z = z },
            Light = { kind = "point", color = 0xffc070, energy = 2.0, range = 9 },
        })
    end
end

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local qx, qy, qz, qw = quat.turn(math.sin(steps * 0.01) * 12, -6, 0)
    place(find("camera"), 0, 3.2, 8 - steps * 0.08, qx, qy, qz, qw)
end
