-- Makes `Stress.count` crates and pillars on a grid, every other one swayed, and eight
-- lamps over them; each step the camera circles the grid and the sway's numbers are
-- written from the step.
local CRATE, PILLAR = "../../fixtures/room/art/crate.gltf", "../../fixtures/room/art/pillar.gltf"

function on_scene()
    local count = get(find("stress"), "Stress", "count")
    local side = math.ceil(math.sqrt(count))
    for i = 0, count - 1 do
        local x, z = (i % side - side / 2) * 2.5, (i // side - side / 2) * 2.5
        local qx, qy, qz, qw = quat.turn((i * 37) % 360, 0, 0)
        spawn({
            Transform = { x = x, z = z, qx = qx, qy = qy, qz = qz, qw = qw },
            Mesh = {
                file = if i % 3 == 0 then PILLAR else CRATE,
                tint = if i % 5 == 0 then 0xf2a65a else 0xd8d4cc,
                material = if i % 2 == 0 then "sway" else "",
            },
        })
    end
    local colours = { 0xffa050, 0x7fb0ff, 0xff6070, 0x80ff90, 0xffe070, 0xc080ff, 0x60e0e0, 0xffffff }
    for i = 1, 8 do
        local turn = i * math.pi / 4
        spawn({
            Transform = { x = math.cos(turn) * side * 0.8, y = 6, z = math.sin(turn) * side * 0.8 },
            Light = { kind = "point", color = colours[i], energy = 1.5, range = side * 1.2 },
        })
    end
    state.steps = 0
end

function step(dt)
    state.steps += 1
    local around = state.steps * 0.01
    local reach = 70
    local qx, qy, qz, qw = quat.turn(math.deg(around), -25, 0)
    place(find("camera"), math.sin(around) * reach, 30, math.cos(around) * reach, qx, qy, qz, qw)
    local swing = math.sin(state.steps * 0.05)
    set(find("sway"), "Material", "p0", 0.02 * swing)
    set(find("sway"), "Material", "p1", -0.002 * swing)
end
