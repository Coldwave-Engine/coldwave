-- The 3D physics fixture: things of four shapes dropped into a pit, turned at random,
-- a lift that goes up and down through them, and a sensor. What it learns it writes
-- into `Tally`, with how high the pile is over the middle of the pit, by a ray.

local SHAPES = { "box", "box", "sphere", "capsule", "cylinder" }
local COLOURS = { 0xd9b98a, 0xab5236, 0xffa300, 0x7e2553, 0x00e436 }

function on_scene()
    -- Ten layers of sixteen, four by four in x and z, each a little to the side of the
    -- one below, and turned by a quaternion of four random numbers made one long.
    for layer = 0, 9 do
        for cell = 0, 15 do
            local kind = (layer * 16 + cell) % 5 + 1
            local x, z = -3.6 + (cell % 4) * 2.4 + (layer % 2) * 0.3, -3.6 + (cell // 4) * 2.4
            local qx, qy, qz, qw = math.random() - 0.5, math.random() - 0.5, math.random() - 0.5, math.random() - 0.5
            local long = math.sqrt(qx * qx + qy * qy + qz * qz + qw * qw)
            local w, h = 0.6 + (cell % 3) * 0.2, 0.6 + (layer % 3) * 0.3
            spawn("Thing", "Body", {
                Transform = {
                    x = x, y = 2 + layer * 1.2, z = z,
                    qx = qx / long, qy = qy / long, qz = qz / long, qw = qw / long,
                },
                Rect = { w = w, h = h, color = COLOURS[kind], layer = 1 },
                Collider = { shape = SHAPES[kind], w = w, h = h, d = 0.6 },
            })
        end
    end
end

function step(dt)
    local tally, lift = find("tally"), find("lift")
    local y = get(lift, "Transform", "y")
    if y > 3 and get(lift, "Body", "vy") > 0 then
        set(lift, "Body", "vy", -0.5)
        set(tally, "Tally", "turns", get(tally, "Tally", "turns") + 1)
    elseif y < 0.2 and get(lift, "Body", "vy") < 0 then
        set(lift, "Body", "vy", 0.5)
        set(tally, "Tally", "turns", get(tally, "Tally", "turns") + 1)
    end
    set(tally, "Tally", "contacts", get(tally, "Tally", "contacts") + #events("contact_enter"))
    for _, event in events("sensor_enter") do
        set(tally, "Tally", "past", get(tally, "Tally", "past") + 1)
    end
    -- Straight down the middle of the pit, from above everything to under the floor:
    -- what it meets first is the top of the pile there, and which way that faces.
    local top = physics.linecast(0.3, 20, 0.3, 0.3, -2, 0.3)
    if top then
        set(tally, "Tally", "top", top.y)
        set(tally, "Tally", "facing", top.ny)
    end
end
