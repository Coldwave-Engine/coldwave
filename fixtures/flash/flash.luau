-- The right warden flashes: its Emission at 2 for ten steps, then off for ten.
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local on = math.floor(steps / 10) % 2 == 1
    set(find("flashing"), "Emission", "strength", if on then 2 else 0)
end
