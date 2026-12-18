-- Drives the car by the step, as fixtures/wheels does: what a player's keys would write
-- into `Vehicle`. It pulls away, climbs, and brakes once it is down the far side.
local PLAN = {
    { 30, 0.5, 0, 0 },
    { 330, 0, 0, 1 },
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
        end
    end
    local touching = if at > 30 then get(car, "Vehicle", "touching") else 4
    set(tally, "Tally", "least", math.min(get(tally, "Tally", "least"), touching))
    local heights = 0
    for _, wheel in physics.wheels(car) do
        heights += wheel.y
    end
    set(tally, "Tally", "heights", get(tally, "Tally", "heights") + heights)
    set(tally, "Tally", "top", math.max(get(tally, "Tally", "top"), get(car, "Transform", "y")))
end
