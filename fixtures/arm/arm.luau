-- The arm waves, lifts and waves again: a clip played by name, faded into over a quarter of
-- a second, and the clip playing read back each step (what `state.playing` keeps).
function step(dt)
    local arm = find("arm")
    local steps = (state.steps or 0) + 1
    state.steps = steps
    if steps == 90 then
        set(arm, "Pose", "clip", "lift")
        set(arm, "Pose", "time", 0)
        set(arm, "Pose", "fade", 0.25)
    elseif steps == 160 then
        set(arm, "Pose", "clip", "wave")
        set(arm, "Pose", "time", 0)
    end
    state.playing = get(arm, "Pose", "clip")
end
