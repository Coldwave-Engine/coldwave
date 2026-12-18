-- Drives the car by the step: what a player's keys would write into `Vehicle`.

-- From which step on the driver does what: forward, right, brake, handbrake. It pulls
-- away, weaves four times, goes straight at the ramp, and brakes once it has landed.
local PLAN = {
    { 30, 0.6, 0, 0, 0 },
    { 150, 0.3, 0.5, 0, 0 },
    { 180, 0.3, -0.5, 0, 0 },
    { 240, 0.3, 0.5, 0, 0 },
    { 300, 0.3, -0.5, 0, 0 },
    { 330, 0.8, 0, 0, 0 },
    { 470, 0, 0, 1, 0 },
}

function step(dt)
    local car, tally = find("car"), find("tally")
    local at = get(tally, "Tally", "step")
    set(tally, "Tally", "step", at + 1)
    for _, leg in PLAN do
        if at == leg[1] then
            set(car, "Vehicle", "forward", leg[2])
            set(car, "Vehicle", "right", leg[3])
            set(car, "Vehicle", "brake", leg[4])
            set(car, "Vehicle", "handbrake", leg[5])
        end
    end
    -- Counted once it stands on its springs: it is put down a little above the floor.
    local touching = if at > 30 then get(car, "Vehicle", "touching") else 4
    set(tally, "Tally", "least", math.min(get(tally, "Tally", "least"), touching))
    if touching == 0 then
        set(tally, "Tally", "flown", get(tally, "Tally", "flown") + 1)
    end
    local heights = 0
    for _, wheel in physics.wheels(car) do
        heights += wheel.y
    end
    set(tally, "Tally", "heights", get(tally, "Tally", "heights") + heights)
end
