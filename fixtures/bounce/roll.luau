-- The ball rolls from the red wall towards the window and back, once in four seconds.
function step(dt)
    local ball = find("ball")
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local x = -2.5 + 2.5 * (1 - math.cos(steps * math.pi / 120))
    set(ball, "Transform", "x", x)
end
