-- Drifts the cloud through the window and walks the second knight past the first.
state.steps = 0

function step(dt)
    state.steps += 1
    set(find("cloud"), "Transform", "x", -60 + state.steps)
    set(find("knight2"), "Transform", "x", 300 - state.steps / 2)
end
