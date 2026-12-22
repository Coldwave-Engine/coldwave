-- How far each walker's feet slide on the ground, as drawn: each step, every foot whose
-- sole touches the ground under it (its joint within a centimetre of the height it stands
-- at, or under the ground) and did last step too adds how far it went across; the walker
-- adds how far it went. A foot over the ground slides on nothing, whatever it does.
-- Runs before drive.luau, so it reads each foot where the last step drew it.
local FEET = {
    { name = "strider", joints = { "foot_l", "foot_r" } },
    { name = "hound", joints = { "foot_bl", "foot_br", "foot_fl", "foot_fr" } },
}
local CONTACT = 0.03

local function across(a, b)
    return math.sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z))
end

function step(dt)
    state.last = state.last or {}
    for _, feet in FEET do
        local name = feet.name
        local walker = find(name)
        local at = { x = get(walker, "Transform", "x"), z = get(walker, "Transform", "z") }
        local floor = get(walker, "Transform", "y")
        local was = state.last[name]
        if was then
            set(walker, "Slide", "metres", get(walker, "Slide", "metres") + across(at, was))
        end
        state.last[name] = at
        for _, joint in feet.joints do
            local x, y, z = bone(walker, joint)
            local under = ground.at(x, z)
            local low = y - (if under then under.height else floor)
            local key = name .. "." .. joint
            local foot = { x = x, z = z, down = low < CONTACT }
            local before = state.last[key]
            if before and before.down and foot.down then
                set(walker, "Slide", "slide", get(walker, "Slide", "slide") + across(foot, before))
            end
            state.last[key] = foot
        end
    end
end
