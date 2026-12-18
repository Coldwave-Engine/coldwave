-- Walks the figure a third of a unit a step and puts the camera on it, so both move by
-- fractions of a frame pixel; turns the coin 7 degrees a step from 25, and counts.
state.steps = 0

function step(dt)
    state.steps += 1
    local hero = find("hero")
    local x = 40 + state.steps / 3
    set(hero, "Transform", "x", x)
    set(find("camera"), "Transform", "x", x + 40.4)
    set(find("coin"), "Rotation", "angle", state.steps * 7 + 25)
    set(find("score"), "Text", "text", "coins " .. state.steps // 30)
end
