-- Walks one sprite to the right, two units a step, swapping its frame every eight
-- steps, and writes the step count into a text.
state.steps = 0

function step(dt)
    state.steps += 1
    local walker = find("walker")
    local x = 40 + (state.steps * 2) % 400
    set(walker, "Transform", "x", x)
    set(walker, "Sprite", "src_x", (state.steps // 8 % 2) * 8)
    set(find("counter"), "Text", "text", "step " .. state.steps)
end
