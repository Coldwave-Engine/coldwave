-- The crate goes up and down, tips and turns; ann's hands are on it in the step it is placed,
-- whatever this script does to them.
function step()
    state.t = (state.t or 0) + 1
    local a = state.t / 60
    local y = 1.1 + 0.12 * math.sin(a * 1.9)
    place(find("crate"), -0.65, y, 0.38, quat.turn(14 * math.sin(a * 1.3), 0, 16 * math.sin(a * 2.3)))
    -- One hand lets go for a second and takes hold again, each in its `ease`.
    set(find("ann_left"), "Hand", "weight", if state.t % 180 >= 90 and state.t % 180 < 150 then 0 else 1)
    -- Ben leans off his rail and back.
    set(find("ben"), "Transform", "x", 0.75 - 0.06 * math.sin(a * 1.1))

    -- What the hands say of themselves: held, the palm is on the crate's side.
    local x, yy, z = bone(find("ann"), "palm_r")
    local cx, cy, cz, qx, qy, qz, qw = placed(find("crate"))
    local ox, oy, oz = quat.rotate(qx, qy, qz, qw, -0.6 * 0.4, -0.2 * 0.26, 0)
    assert((x - cx - ox) ^ 2 + (yy - cy - oy) ^ 2 + (z - cz - oz) ^ 2 < 1e-8, "the right palm is off the crate")
end
