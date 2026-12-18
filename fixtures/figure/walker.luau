-- The walker stands a second, walks a second at a walk's pace, then runs, across the
-- front: its Gait picks idle, walk and run from how fast it goes, with no word from here.
function step(dt)
    local walker = find("walker")
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local speed = if steps <= 60 then 0 elseif steps <= 120 then 1.4 else 4.5
    local x = get(walker, "Transform", "x") + speed * dt
    set(walker, "Transform", "x", x)
    state.playing = get(walker, "Pose", "clip")
    -- The walker's footfalls, as its walk and run send them (the project's [poses]).
    for _, event in events("step") do
        if event.entity == walker then
            state.footfalls = (state.footfalls or 0) + 1
        end
    end
end
