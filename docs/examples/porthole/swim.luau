-- Swims the fish across the window a third of a unit a step, back to the left when it
-- has passed it: it moves by fractions of a frame pixel, and is drawn stepped.
state.steps = 0

function step(dt)
    state.steps += 1
    local fish = find("fish")
    set(fish, "Transform", "x", -14 + (state.steps / 3) % 28)
end
