-- Walks each walker along +x by a plan of speeds, on the ground: stand, a slow walk, a
-- walk, a run, a sprint faster than any clip was made for, then between a walk and a run.
-- Each row is a second and the speed (metres a second) reached by then, straight between.
local PLANS = {
    {
        name = "strider",
        { 0, 0 }, { 0.4, 0 }, { 1.0, 0.7 }, { 1.6, 0.7 }, { 2.2, 1.4 }, { 2.8, 1.4 },
        { 3.4, 4.0 }, { 4.0, 4.0 }, { 4.5, 5.5 }, { 5.0, 5.5 }, { 5.6, 2.2 }, { 99, 2.2 },
    },
    {
        name = "hound",
        { 0, 0 }, { 0.4, 0 }, { 1.0, 0.5 }, { 1.6, 0.5 }, { 2.2, 1.0 }, { 2.8, 1.0 },
        { 3.4, 2.4 }, { 4.2, 2.4 }, { 4.7, 3.2 }, { 5.2, 3.2 }, { 5.7, 1.6 }, { 99, 1.6 },
    },
}

local function speed(plan, t)
    for at = 2, #plan do
        local a, b = plan[at - 1], plan[at]
        if t <= b[1] then
            return a[2] + (b[2] - a[2]) * (t - a[1]) / (b[1] - a[1])
        end
    end
    return 0
end

-- The camera looks from the side at the middle of the two, a little above.
function step(dt)
    state.t = (state.t or 0) + dt
    local x, y = 0, 0
    for _, plan in PLANS do
        local walker = find(plan.name)
        local at = get(walker, "Transform", "x") + speed(plan, state.t) * dt
        local z = get(walker, "Transform", "z")
        set(walker, "Transform", "x", at)
        local under = ground.at(at, z)
        if under then
            set(walker, "Transform", "y", under.height)
        end
        x += at / #PLANS
        y += get(walker, "Transform", "y") / #PLANS
    end
    local camera = find("camera")
    set(camera, "Transform", "x", x)
    set(camera, "Transform", "y", y + 1.6)
end
