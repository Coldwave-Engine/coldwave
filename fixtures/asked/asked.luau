-- Crates fall onto the floor, turned at random and rolling; each step a box of half a
-- metre is cast from the left along x at knee height, and a box over the middle is asked
-- what touches it.

function on_scene()
    for i = 1, 24 do
        local x, z = -6 + (i % 8) * 1.6 + math.random() * 0.3, -1.5 + (i // 8) * 1.4
        local qx, qy, qz, qw = quat.turn(math.random() * 360, math.random() * 60, math.random() * 60)
        spawn("Crate", "Body", {
            Transform = { x = x, y = 2 + (i // 8) * 1.5, z = z, qx = qx, qy = qy, qz = qz, qw = qw },
            Rect = { w = 0.6, h = 0.6, color = if i % 2 == 0 then 0xab5236 else 0xffa300, layer = 1 },
            Collider = { w = 0.6, h = 0.6, d = 0.6 },
        })
    end
end

function step(dt)
    local tally = find("tally")
    local hit = physics.cast(-8, 0.4, 0, 0.5, 0.5, 0.5, 16, 0, 0)
    local fraction = if hit then hit.fraction else 1
    set(tally, "Tally", "fraction", fraction)
    set(tally, "Tally", "facing", if hit then hit.nx else 0)
    set(tally, "Tally", "fractions", get(tally, "Tally", "fractions") + fraction)
    local touching = #physics.overlap(0, 0.5, 0, 2, 1, 2)
    set(tally, "Tally", "touching", touching)
    set(tally, "Tally", "touched", get(tally, "Tally", "touched") + touching)
end
