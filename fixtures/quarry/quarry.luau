-- Rocks are dropped into the bowl, turned and scaled at random; each step a ball is cast
-- across the bowl, a capsule down into it and a box along it, and a ball, a capsule and a
-- box are placed and asked what touches them.

function on_scene()
    for i = 1, 40 do
        local x, z = -5 + (i % 6) * 2 + math.random() * 0.3, -5 + (i // 6 % 6) * 2 + math.random() * 0.3
        local qx, qy, qz, qw = quat.turn(math.random() * 360, math.random() * 90, math.random() * 90)
        local mirror = if i % 5 == 0 then -1 else 1
        spawn("Rock", "Body", {
            Transform = {
                x = x, y = 5 + (i // 36) * 1.5, z = z, qx = qx, qy = qy, qz = qz, qw = qw,
                sx = mirror * (0.8 + math.random() * 0.8), sy = 0.8 + math.random() * 0.8, sz = 0.8 + math.random() * 0.8,
            },
            Mesh = { file = "art/rock.gltf" },
            Collider = { shape = "hull" },
        })
    end
end

local function fraction(hit)
    return if hit then hit.fraction else 1
end

function step(dt)
    local tally = find("tally")
    local n = get(tally, "Tally", "touched")
    -- The ball across at knee height, the capsule down at a place that goes round, the box
    -- along z.
    local turn = (n % 360) * 0.0174533
    local across = physics.cast("sphere", -8, 1, -1, 0.8, 16, 0, 0)
    local down = physics.cast("capsule", 4 * math.cos(turn), 8, 4 * math.sin(turn), 0.6, 1.6, 0, -10, 0)
    local along = physics.cast(-2, 0.6, -8, 0.5, 0.5, 0.5, 0, 0, 16)
    set(tally, "Tally", "across", fraction(across))
    set(tally, "Tally", "down", fraction(down))
    set(tally, "Tally", "along", fraction(along))
    set(tally, "Tally", "facing", if down then down.ny else 0)
    set(tally, "Tally", "went", get(tally, "Tally", "went") + fraction(across) + fraction(down) + fraction(along))
    local ball = #physics.overlap("sphere", 0, 0.5, 0, 3)
    local capsule = #physics.overlap("capsule", 2, 1, 0, 1, 3)
    local box = #physics.overlap(-2, 0.5, 2, 3, 1, 3)
    set(tally, "Tally", "ball", ball)
    set(tally, "Tally", "capsule", capsule)
    set(tally, "Tally", "box", box)
    set(tally, "Tally", "touched", n + ball + capsule + box)
end
