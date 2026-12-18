-- The ball rolls from left to right in front of the boxes and back, once in four seconds.
function step(dt)
    local ball = find("ball")
    local steps = (state.steps or 0) + 1
    state.steps = steps
    set(ball, "Transform", "x", -3.0 + 3.0 * (1 - math.cos(steps * math.pi / 120)))
end
