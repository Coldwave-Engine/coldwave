-- The robot walks, the bomb turns about and the shot flies from the light floor to the
-- dark; at step 60 the rings go off, as a setting would switch them.
function step(dt)
    state.steps = (state.steps or 0) + 1
    local t = state.steps
    set(find("robot"), "Transform", "x", 60 + t)
    set(find("shot"), "Transform", "x", 100 + t * 2)
    local on = if t < 60 then 1 else 0
    set(find("robot_contrast"), "Pass", "strength", on)
    set(find("shot_contrast"), "Pass", "strength", on)
end
