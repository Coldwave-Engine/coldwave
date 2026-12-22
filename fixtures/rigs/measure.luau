-- How far each walker's feet slide on the floor, as drawn: each step, every foot that
-- stands (its joint within a centimetre and a half of the height it rests at) and did
-- last step too adds how far it went across; the walker adds how far it went. A foot in
-- the air slides on nothing. Runs before drive.luau, so it reads each foot where the last
-- step drew it.
local FEET = {
    { name = "mover", rest = 0.06, joints = { "foot.l", "foot.r" } },
    { name = "tall", rest = 0.08, joints = { "mixamorig:LeftFoot", "mixamorig:RightFoot" } },
    { name = "stout", rest = 0.106194, joints = { "foot_l", "foot_r" } },
    { name = "dog", rest = 0.02, joints = { "foot_bl", "foot_br", "foot_fl", "foot_fr" } },
    {
        name = "pony",
        rest = 0.12,
        joints = { "HindLeg.03.L", "HindLeg.03.R", "FrontLeg.03.L", "FrontLeg.03.R" },
    },
}
local CONTACT = 0.015

local function across(a, b)
    return math.sqrt((a.x - b.x) * (a.x - b.x) + (a.z - b.z) * (a.z - b.z))
end

function step(dt)
    state.last = state.last or {}
    for _, feet in FEET do
        local name = feet.name
        local walker = find(name)
        local at = { x = get(walker, "Transform", "x"), z = get(walker, "Transform", "z") }
        local was = state.last[name]
        if was then
            set(walker, "Slide", "metres", get(walker, "Slide", "metres") + across(at, was))
        end
        state.last[name] = at
        for _, joint in feet.joints do
            local x, y, z = bone(walker, joint)
            local key = name .. "." .. joint
            local foot = { x = x, z = z, down = y - feet.rest < CONTACT }
            local before = state.last[key]
            if before and before.down and foot.down then
                set(walker, "Slide", "slide", get(walker, "Slide", "slide") + across(foot, before))
            end
            state.last[key] = foot
        end
    end
end
