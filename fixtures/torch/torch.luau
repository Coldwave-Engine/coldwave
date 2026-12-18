state.time = 0

function step(dt)
    state.time += dt
    local swing = math.sin(state.time * 0.8)
    local qx, qy, qz, qw = quat.turn(-20 + swing * 30, -18, 0)
    place(find("torch"), -3 + swing * 5, 3, 4, qx, qy, qz, qw)
end
