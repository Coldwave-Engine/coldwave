-- Moves the sky's time on two minutes a step, from five in the morning, and writes the
-- time on the clock.
function step(dt)
    local sky, clock = find("sky"), find("clock")
    local time = get(sky, "Sky", "time") + 1 / 30
    set(sky, "Sky", "time", time)
    local minutes = math.floor(time * 60 + 0.5)
    set(clock, "Text", "text", string.format("%02d:%02d", minutes // 60 % 24, minutes % 60))
end
