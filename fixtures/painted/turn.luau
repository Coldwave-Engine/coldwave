-- The middle box turns a degree a step about its upright.
function step(dt)
    state.steps = (state.steps or 0) + 1
    local qx, qy, qz, qw = quat.turn(-10 + state.steps, 0, 0)
    place(find("middle"), 0, 0, 0, qx, qy, qz, qw)
end
