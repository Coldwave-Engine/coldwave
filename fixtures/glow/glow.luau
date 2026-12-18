-- Swings the arm about its shoulder and the beam about its foot, and moves one light
-- across the others.
state.n = state.n or 0

function step(dt)
    state.n += 1
    set(find("arm"), "Rotation", "angle", -60 + state.n * 2)
    set(find("beam"), "Rotation", "angle", 20 * math.cos(math.rad(state.n * 4)))
    set(find("light_blue"), "Transform", "x", 30 + state.n)
end
