-- The imp stands, hops forward twice, turns about, runs back and
-- stops: everything its hair, ears, cape and belly answer to, each once. The camera goes
-- along beside it.

local HOP, HIGH = 40, 0.5

state.step = 0

function step(dt)
    state.step += 1
    local at = state.step
    local imp = find("imp")
    local along = 0
    if at > 30 and at <= 30 + 2 * HOP then
        local t = ((at - 31) % HOP + 1) / HOP
        set(imp, "Transform", "y", 4 * HIGH * t * (1 - t))
        along = 0.022
    elseif at > 130 and at <= 150 then
        local _, y, _, w = quat.turn((at - 130) * 9, 0, 0)
        set(imp, "Transform", "qy", y)
        set(imp, "Transform", "qw", w)
    elseif at > 150 and at <= 200 then
        -- Up to a run in a third of a second, and a dead stop.
        along = -0.045 * math.min(1, (at - 150) / 20)
    end
    for _, thing in { imp, find("camera") } do
        set(thing, "Transform", "z", get(thing, "Transform", "z") + along)
    end
end
