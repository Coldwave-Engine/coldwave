-- The lamp goes round the yard's middle and the torch's cone sweeps to and fro.
function step(dt)
    local lamp, torch = find("lamp"), find("torch")
    local t = (state.t or 0) + 1
    state.t = t
    local turn = t / 60
    set(lamp, "Transform", "x", 160 + 90 * math.cos(turn))
    set(lamp, "Transform", "y", 96 + 50 * math.sin(turn))
    set(torch, "Rotation", "angle", 225 + 25 * math.sin(t / 45))
end
