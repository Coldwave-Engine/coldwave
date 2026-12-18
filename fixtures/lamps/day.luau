-- Moves the sky's time on two minutes a step, from five in the evening.
function step(dt)
    local sky = find("sky")
    set(sky, "Sky", "time", get(sky, "Sky", "time") + 1 / 30)
end
