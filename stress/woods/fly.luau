-- The eye flies over the woods at 30 metres a second, 45 metres above where the land is
-- under it, looking ahead and a little down: what a frame draws changes all the way.
function step(dt)
    state.t = (state.t or 0) + dt
    local camera = find("camera")
    local x, z = -1500 + 26 * state.t, 900 - 15 * state.t
    local under = ground.at(x, z)
    local qx, qy, qz, qw = quat.look(-26, 9, 15)
    place(camera, x, (under and under.height or 0) + 45, z, qx, qy, qz, qw)
end
