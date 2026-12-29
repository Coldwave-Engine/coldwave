-- The eye walks up the path at a person's height, 3 metres a second, looking ahead and a
-- little down, so the meadow comes near, stands, and is passed all the way.
function step(dt)
    state.t = (state.t or 0) + dt
    local camera = find("camera")
    local z = 70 - 3 * state.t
    local x = 5 + 9 * math.sin(z / 23)
    local under = ground.at(x, z)
    local qx, qy, qz, qw = quat.look(math.sin(state.t / 7) * -6, 9, 40)
    place(camera, x, (under and under.height or 0) + 1.7, z, qx, qy, qz, qw)
end
