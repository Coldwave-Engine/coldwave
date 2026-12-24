-- To and fro, each in a time of its own, never at rest at once: a row of pickets thinner
-- than a finger, the imps, the ball and the gate. Slats on the wall stand behind them all.

function on_scene()
    for i = 1, 40 do
        spawn({
            Transform = { x = 1.5, y = 1.5, z = (i - 20.5) * 0.18, sx = 0.05, sy = 4, sz = 0.05 },
            Mesh = { file = "box", tint = 0x5d5648 },
        })
    end
    state.pickets = {}
    for i = 1, 16 do
        state.pickets[i] = spawn({
            Transform = { x = -0.6, y = 0.25, z = 0, sx = 0.012, sy = 0.5, sz = 0.012 },
            Mesh = { file = "box", tint = 0xf2efe6 },
        })
    end
end

function step(dt)
    state.t = (state.t or 0) + dt
    local t = state.t
    for i, picket in state.pickets do
        set(picket, "Transform", "z", (i - 8.5) * 0.11 + 0.35 * math.sin(t * 2.6))
    end
    set(find("imp"), "Transform", "z", -0.75 + 0.3 * math.sin(t * 5))
    set(find("imp"), "Transform", "y", 0.12 * math.abs(math.sin(t * 6)))
    local _, y, _, w = quat.turn(-90 + 70 * math.sin(t * 3), 0, 0)
    set(find("furred"), "Transform", "qy", y)
    set(find("furred"), "Transform", "qw", w)
    local x, _, _, w = quat.turn(0, 25 * math.sin(t * 7), 0)
    set(find("nod"), "Bone", "qx", x)
    set(find("nod"), "Bone", "qw", w)
    set(find("ball"), "Transform", "z", 1.1 * math.sin(t * 2.2))
    local _, y, _, w = quat.turn(t * 160, 0, 0)
    set(find("gate"), "Transform", "qy", y)
    set(find("gate"), "Transform", "qw", w)
end
