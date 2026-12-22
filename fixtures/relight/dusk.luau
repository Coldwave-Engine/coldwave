-- The sky's time moves from 18:00 to 19:00 over 600 steps.
function step(dt)
    local sky = find("sky")
    set(sky, "Sky", "time", get(sky, "Sky", "time") + 1 / 600)
end
