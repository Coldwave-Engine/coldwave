-- The eye walks down the lane to the far board, then back: each board is read finer as the
-- eye nears it and coarser as it leaves, both ways.
function step(dt)
    state.t = (state.t or 0) + dt
    local walk = state.t < 2.5 and state.t or 5 - state.t
    set(find("camera"), "Transform", "z", 6 - math.max(walk, 0) * 22)
end
