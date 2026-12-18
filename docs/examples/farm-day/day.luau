-- The day: the sky's time from dawn to night, the camera's slow walk up the lane,
-- the lamps' glass, the fireflies, and everyone's rounds.

local land = require("land.luau")
local walk = require("walk.luau")

local STEPS = 480
local WALKERS = { "farmer", "cow_a", "cow_b", "horse", "miller" }

-- Where each walker goes, in turn: x, z, and how long it stays there (left out: half a
-- second). walk.luau asks the navigation for the way to each and walks it.
local ROUNDS = {
    { { -4.5, 1.8 }, { 0.3, 6.0, 1 }, { 3.2, 14 }, { 2.4, 23, 2 }, { 3.2, 14 }, { 0.3, 6.0 }, { -9, 2.2, 2 } }, -- the farmer: barn, well, lane
    { { 12.5, 14.5, 2 }, { 11.5, 18, 3 }, { 17, 17.5, 2 }, { 14, 10, 3 } }, -- a cow, by the fence
    { { 16.5, 12.5, 3 }, { 12, 10.5, 2 }, { 20.5, 15, 3 } }, -- the other
    { { 23.5, 18 }, { 12, 18.2 }, { 10.8, 5 }, { 23.5, 5 } }, -- the horse, round inside the fence
    { { 9, -8 }, { 6.5, 3, 2 }, { 9, -8 }, { 14.6, -17.6, 2 } }, -- the miller: mill, yard
}

local function smooth(a, b, x)
    local t = math.clamp((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)
end

function on_scene()
    land.build()
    if tuning.proof == 1 or tuning.proof == 2 then walk.show() end
end

function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local t = math.min(1, n / STEPS)

    -- Six in the morning to half past nine at night: the morning and noon pass quickly, the
    -- golden hour slowly; the sun goes under in half a second, and the blue hour follows.
    local hour
    if t < 0.54 then
        hour = 6.0 + 10.6 * (t / 0.54)
    elseif t < 0.83 then
        hour = 16.6 + 1.3 * ((t - 0.54) / 0.29)
    elseif t < 0.89 then
        hour = 17.9 + 1.4 * ((t - 0.83) / 0.06)
    else
        hour = 19.3 + 2.2 * ((t - 0.89) / 0.11)
    end
    local sky = find("sky")
    set(sky, "Sky", "time", hour)

    -- Dawn is pink and its air cool and thick; the evening is gold, then violet once the
    -- sun is down; noon is clear. The sky's tint
    -- and how near its haze comes follow the hour.
    local dawn, dusk = 1 - smooth(6, 8.5, hour), smooth(17.6, 18.4, hour) * (1 - smooth(19.2, 20.5, hour))
    local function blend(white, at_dawn, at_dusk)
        return math.floor(white + (at_dawn - white) * dawn + (at_dusk - white) * dusk + 0.5)
    end
    set(sky, "Sky", "tint", blend(255, 244, 226) * 65536 + blend(255, 226, 200) * 256 + blend(255, 255, 255))
    -- The clouds thin as the sun goes down, so the last light reaches under them.
    set(sky, "Sky", "cloud_coverage", 0.42 - 0.2 * smooth(16.5, 18.5, hour))
    set(sky, "Sky", "haze_far", 900 - 560 * math.max(dawn, smooth(16.4, 17.6, hour)))
    set(find("fill"), "Light", "energy", 0.16 + 0.14 * dawn)

    -- The camera: up the lane, then off it to the right, to end by the paddock's fence
    -- with the barn behind and the mill on the skyline.
    local k = smooth(0, 1, t)
    local x, y, z = 3.8 - 2.2 * k, 1.75 + 0.2 * k, 37.5 - 13.5 * k
    local qx, qy, qz, qw = quat.look(x - (2.6 + 1.3 * k), y - (3.3 - 0.4 * k), z - 0)
    place(find("camera"), x, y, z, qx, qy, qz, qw)

    -- Night comes on from six in the evening: the lamps' glass and the windows glow, and
    -- the picture's exposure comes down, so the meadow falls dark and the lamps carry it.
    local night = math.max(smooth(17.35, 17.9, hour), 1 - smooth(5.6, 6.3, hour))
    for _, lamp in each("Lamp") do
        set(lamp, "Emission", "strength", get(lamp, "Lamp", "glow") * night)
    end
    set(find("exposure"), "Pass", "strength", 1 - 0.55 * smooth(18.2, 20.2, hour))
    if night > 0.3 and n % 3 == 0 then
        emit(find("flies_a"), 1)
        if n % 6 == 0 then emit(find("flies_b"), 1) end
    end

    -- Everyone's rounds: each says the speed it wants, then they are kept a body apart
    -- (two movers would pass through each other), and the physics moves them next step.
    state.paths = state.paths or {}
    local movers = {}
    for _, name in WALKERS do
        local mover = find(name)
        walk.round(mover, find(name .. "_body"), ROUNDS[get(mover, "Walker", "round")], dt, state.paths)
        table.insert(movers, mover)
    end
    walk.apart(movers)
    -- The proof of it: how many times a walker was inside something solid. It stays 0.
    local land_thing = find("land")
    for _, mover in movers do
        state.inside = (state.inside or 0) + walk.inside(mover, land_thing)
    end
    if tuning.proof >= 3 then
        -- 3 to 7: the camera low beside the farmer, a cow, the horse, the farmhand, the miller.
        local who = ({ { "farmer", 0.85, 2.6 }, { "cow_a", 0.8, 3.6 }, { "horse", 0.95, 3.8 }, { "hand", 0.9, -2.6 }, { "miller", 0.88, 2.6 } })[tuning.proof - 2]
        set(find("sky"), "Sky", "time", 11)
        set(find("exposure"), "Pass", "strength", 1)
        walk.feet(find("camera"), find(who[1]), who[2], who[3])
    elseif tuning.proof > 0 then
        walk.follow()
        if tuning.proof > 1 then
            set(find("sky"), "Sky", "time", 12)
            set(find("exposure"), "Pass", "strength", 1)
            local tx, ty, tz, tw = quat.look(0, 1, 0.001)
            place(find("camera"), 4, 62, 2, tx, ty, tz, tw)
        end
    end
end
