-- The pile of `threads.toml`: nine layers of twelve by twelve small things of four shapes,
-- turned at random, over the pit's lift, so that more than a thousand are awake at once
-- and a step's jobs go to the worker threads.

local SHAPES = { "box", "box", "sphere", "capsule", "cylinder" }
local COLOURS = { 0xd9b98a, 0xab5236, 0xffa300, 0x7e2553, 0x00e436 }

function on_scene()
    for layer = 0, 8 do
        for cell = 0, 143 do
            local kind = (layer * 144 + cell) % 5 + 1
            local x, z = -5.5 + (cell % 12) + (layer % 2) * 0.2, -5.5 + (cell // 12)
            local qx, qy, qz, qw = math.random() - 0.5, math.random() - 0.5, math.random() - 0.5, math.random() - 0.5
            local long = math.sqrt(qx * qx + qy * qy + qz * qz + qw * qw)
            local w, h = 0.4 + (cell % 3) * 0.1, 0.4 + (layer % 3) * 0.1
            spawn("Thing", "Body", {
                Transform = {
                    x = x, y = 1 + layer * 0.8, z = z,
                    qx = qx / long, qy = qy / long, qz = qz / long, qw = qw / long,
                },
                Rect = { w = w, h = h, color = COLOURS[kind], layer = 1 },
                Collider = { shape = SHAPES[kind], w = w, h = h, d = 0.4 },
            })
        end
    end
end

-- The contacts begun so far, which the worker threads' contact lists gather each step.
function step(dt)
    local tally = find("tally")
    set(tally, "Tally", "contacts", get(tally, "Tally", "contacts") + #events("contact_enter"))
end
