-- The front box fades from whole to a quarter over sixty steps, then stays there.
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    set(find("front"), "Opacity", "alpha", math.max(0.25, 1 - 0.75 * steps / 60))
end
