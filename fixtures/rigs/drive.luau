-- Walks each walker along +x by one plan of speeds: stand, walk, then run, each at the
-- speed its own legs make of the library's clips (LEGS, as art/make.py prints them: the
-- cook fits a clip to legs that much longer, and a round of it covers that much more
-- ground). Each row is a second and the library's speed reached by then.
local PLAN = { { 0, 0 }, { 0.3, 0 }, { 0.8, 1.0 }, { 2.2, 1.0 }, { 2.8, 2.8 }, { 99, 2.8 } }
local LEGS = { mover = 1.0, tall = 1.533333, stout = 1.066667, dog = 1.0, pony = 1.591837 }
local ANIMALS = { dog = true, pony = true }
local ORDER = { "mover", "tall", "stout", "dog", "pony" }

local function speed(t, animal)
    for at = 2, #PLAN do
        local a, b = PLAN[at - 1], PLAN[at]
        if t <= b[1] then
            local now = a[2] + (b[2] - a[2]) * (t - a[1]) / (b[1] - a[1])
            -- The animals' gaits are an amble at 1 and a trot at 2.4.
            return if animal and now > 1.0 then 1.0 + (now - 1.0) * 1.4 / 1.8 else now
        end
    end
    return 0
end

function step(dt)
    state.t = (state.t or 0) + dt
    for _, name in ORDER do
        local walker = find(name)
        local at = get(walker, "Transform", "x") + speed(state.t, ANIMALS[name]) * LEGS[name] * dt
        set(walker, "Transform", "x", at)
    end
    -- The three that strike begin again when the clip has ended and been held a while.
    if state.t % 1.4 < dt then
        for _, name in { "mover_strikes", "tall_strikes", "stout_strikes" } do
            set(find(name), "Pose", "time", 0)
        end
    end
end
