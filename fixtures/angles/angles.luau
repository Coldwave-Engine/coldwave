-- Turns each parent by a little more each step, round its awkward angle, and keeps the
-- angle `placed` answers for its child.
state.n = state.n or 0

local START = { half = 179.99998, under = -179.99998, none = 0.000001, flipped = 90 }

function step(dt)
    state.n += 1
    local tally = find("tally")
    local sum = get(tally, "Tally", "sum")
    for _, name in { "half", "under", "none", "flipped" } do
        -- From a millionth of a degree to about two hundredths, either way.
        local nudge = (if state.n % 2 == 0 then 1 else -1) * 1e-6 * state.n * state.n
        set(find(name), "Rotation", "angle", START[name] + nudge)
        local _, _, angle = placed(find(name .. "_child"))
        set(tally, "Tally", name, angle)
        sum += angle
    end
    set(tally, "Tally", "sum", sum)
end
