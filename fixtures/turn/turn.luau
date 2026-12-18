-- Spins a square three degrees a step, moves a mark around a circle, and keeps an arrow
-- pointed at the mark: the angle from one thing to another is math.atan2, in degrees.
state.n = state.n or 0

function step(dt)
    state.n += 1
    set(find("spinner"), "Rotation", "angle", state.n * 3)

    local mark, aimer = find("mark"), find("aimer")
    local around = math.rad(state.n * 4)
    set(mark, "Transform", "x", 100 + 60 * math.cos(around))
    set(mark, "Transform", "y", 30 + 20 * math.sin(around))
    local dx = get(mark, "Transform", "x") - get(aimer, "Transform", "x")
    local dy = get(mark, "Transform", "y") - get(aimer, "Transform", "y")
    set(aimer, "Rotation", "angle", math.deg(math.atan2(dy, dx)))
end
