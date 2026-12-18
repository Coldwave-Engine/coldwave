-- The sun goes down: an hour of the game's day every two seconds. The Sky is a
-- component like any other, so a recording, a checksum and a seek all see the time.
local HOURS_A_SECOND = 0.5

function step(dt)
    local sky = find("sky")
    set(sky, "Sky", "time", get(sky, "Sky", "time") + HOURS_A_SECOND * dt)
end
