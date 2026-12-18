-- The eye walks down the road, then back: every post crosses its levels' bands both ways.
function step(dt)
    state.t = (state.t or 0) + dt
    local camera = find("camera")
    local walk = state.t < 3 and state.t or 6 - state.t
    set(camera, "Transform", "z", 6 - walk * 6)
end
