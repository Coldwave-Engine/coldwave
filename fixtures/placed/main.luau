-- 1,000 things on rings round the middle, each placed and turned every step: what a
-- 3D game that moves many things a step does, by `place` and `quat`.

local COUNT = 1000

function on_scene()
    state.things = {}
    for i = 1, COUNT do
        local colour = if i % 3 == 0 then 0xffa300 elseif i % 3 == 1 then 0xff77a8 else 0x00e436
        table.insert(state.things, spawn("Thing", { Transform = {}, Rect = { w = 0.2, h = 0.2, color = colour } }))
    end
    state.time = 0
end

function step(dt)
    state.time += dt
    for i, thing in state.things do
        local around = state.time * (0.3 + (i % 7) * 0.05) + i * 0.37
        local reach = 2 + (i % 10) * 0.8
        local qx, qy, qz, qw = quat.turn(math.deg(around), (i % 9) * 10, 0)
        place(thing, math.cos(around) * reach, 0.5 + (i % 50) * 0.18, math.sin(around) * reach, qx, qy, qz, qw)
    end
end
