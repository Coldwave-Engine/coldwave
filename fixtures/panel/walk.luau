-- Walks one figure down past the post and the other figure, swings the sign, and makes
-- one figure breathe.
state.n = state.n or 0

function step(dt)
    state.n += 1
    local walker = find("walker")
    set(walker, "Transform", "y", 62 - state.n * 0.5)
    -- Squash and stretch about the feet: wider as it gets shorter.
    local breath = 0.25 * math.sin(math.rad(state.n * 4.5))
    set(find("breather"), "Scale", "x", 1 - breath)
    set(find("breather"), "Scale", "y", 1 + breath)
    set(find("sign"), "Rotation", "angle", -10 + state.n * 0.5)
end
