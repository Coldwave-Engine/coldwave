-- Everything with fur stands for half a second, then ambles.
function step(dt)
    state.t = (state.t or 0) + dt
    if state.t < 0.5 or state.walking then
        return
    end
    state.walking = true
    for _, cat in each("Fur") do
        set(cat, "Pose", "clip", "amble")
        set(cat, "Pose", "fade", 0.2)
    end
end
