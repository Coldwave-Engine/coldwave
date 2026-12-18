-- The camera turns from looking straight in through the doorway towards the left wall, a
-- quarter of a degree a step, and back, always looking a little down.
function step(dt)
    local camera = find("camera")
    local turn = (state.steps or 0) + 1
    state.steps = turn
    local yaw = turn * 0.25
    if yaw > 30 then
        yaw = 60 - yaw
    end
    local qx, qy, qz, qw = quat.turn(yaw, -6, 0)
    place(camera, 0, 1.7, 2.5, qx, qy, qz, qw)
end
