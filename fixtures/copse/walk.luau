-- The eye goes over the copse, 30 metres above the land under it, looking ahead and a
-- little down: pines cross from one of the sun's maps into the next all the way.
function step(dt)
    state.t = (state.t or 0) + dt
    local camera = find("camera")
    local x, z = -100 + 13 * state.t, 60 - 7.5 * state.t
    local under = ground.at(x, z)
    local qx, qy, qz, qw = quat.look(-26, 22, 15)
    place(camera, x, (under and under.height or 0) + 30, z, qx, qy, qz, qw)
end
