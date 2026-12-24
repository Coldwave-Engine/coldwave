-- Directs "The drowned hall": one shot, low over the water, from the hall's dark end under
-- its last arch. Everything is a function of the step, so a still of any step is the
-- film's own frame.

-- ---- small sums ----

local function clamp(x, a, b)
    return math.max(a, math.min(b, x))
end

local function mix(a, b, t)
    return a + (b - a) * t
end

local function ease(a, b, x)
    local t = clamp((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)
end

-- A curve through keys `{ step, ... numbers }`: through every key, no stop at any.
local function through(keys, n)
    local last = #keys
    if n <= keys[1][1] then return keys[1] end
    if n >= keys[last][1] then return keys[last] end
    local i = 1
    while keys[i + 1][1] < n do i += 1 end
    local a, b = keys[i], keys[i + 1]
    local before, after = keys[math.max(1, i - 1)], keys[math.min(last, i + 2)]
    local span = b[1] - a[1]
    local t = (n - a[1]) / span
    local out = { n }
    for k = 2, #a do
        local ma = (b[k] - before[k]) / (b[1] - before[1]) * span
        local mb = (after[k] - a[k]) / (after[1] - a[1]) * span
        local t2, t3 = t * t, t * t * t
        out[k] = (2 * t3 - 3 * t2 + 1) * a[k] + (t3 - 2 * t2 + t) * ma + (-2 * t3 + 3 * t2) * b[k] + (t3 - t2) * mb
    end
    return out
end

-- ---- the stag ----

-- Where it is, which way it faces (degrees; 180 is to the left) and how fast it goes. When it
-- goes and stops, and its pace and its turns, are maker/stag.py's too, by which it plants its feet.
local GOES, STOPS, SPEED = 6.2, 6.2 + 0.55 + 6 * 1.52 / 1.30, 1.30

local function stag(n)
    local x, z, way, pace = -0.30, -19.8, 180, 0
    for k = 1, n do
        local t = k / 60
        pace = SPEED * (ease(GOES, GOES + 1.1, t) - ease(STOPS - 0.6, STOPS + 0.6, t))
        way = 180 - 86 * ease(6.2, 8.7, t) + 92 * ease(11.6, 13.9, t)
        x += math.cos(math.rad(way)) * pace / 60
        z -= math.sin(math.rad(way)) * pace / 60
    end
    return x, z, way, pace
end

-- ---- the camera ----

-- Step, the eye, how far it looks to the left and up (degrees), how much light the lens takes.
local WALK = {
    { 0, 1.25, 0.72, -0.6, 5.4, 6.1, 1.90 },
    { 240, 1.00, 0.72, -5.0, 4.6, 6.4, 1.90 },
    { 480, 0.55, 0.78, -10.3, 3.6, 6.0, 1.85 },
    { 640, 0.20, 0.92, -14.5, 4.8, 4.8, 1.75 },
    { 760, -0.05, 1.08, -17.6, 8.2, 3.6, 1.65 },
    { 860, -0.25, 1.22, -19.6, 11.6, 3.0, 1.60 },
    { 960, -0.42, 1.32, -20.9, 13.6, 2.8, 1.58 },
}

local function show(n)
    local k = through(WALK, n)
    local ex, ey, ez = k[2], k[3], k[4]
    local left, up = math.rad(k[5]), math.rad(k[6])
    local dx, dy, dz = -math.sin(left) * math.cos(up), math.sin(up), -math.cos(left) * math.cos(up)
    local qx, qy, qz, qw = quat.look(-dx, -dy, -dz)
    place(find("camera"), ex, ey, ez, qx, qy, qz, qw)
    place(find("beyond"), ex, ey, ez, 0, 0, 0, 1)

    -- The stag, a little less deep in the farther out it goes; and what it does to the water: at
    -- its lips while it drinks, at its legs as it goes.
    local sx, sz, way, pace = stag(n)
    local cos, sin = math.cos(math.rad(way)), math.sin(math.rad(way))
    local drinks = 1 - ease(1.9, 2.6, n / 60)
    place(find("stag"), sx, -0.24 - 0.0095 * (sz + 19.8), sz, quat.turn(way, 0, 0))
    set(find("stag"), "Pose", "time", n / 60)
    local sea = find("morning")
    set(sea, "Material", "p10", math.rad(way))
    set(sea, "Material", "p11", 0.085 * (ease(GOES, GOES + 1.1, n / 60) - ease(STOPS - 0.4, STOPS + 1.8, n / 60)) - 0.030 * drinks)
    set(sea, "Material", "p12", sx + cos * drinks)
    set(sea, "Material", "p13", sz - sin * drinks)
    set(sea, "Material", "p14", cos * pace)
    set(sea, "Material", "p15", -sin * pace)
    -- The sun itself: behind the mist until the eye comes out under the door.
    set(sea, "Material", "p0", mix(0.5, 7, ease(620, 800, n)))

    -- The air's square, a little before the eye and wider than the picture.
    local bx, by, bz, bw = quat.turn(0, 90, 0)
    local air = find("air")
    place(air, ex + dx * 0.12, ey + dy * 0.12, ez + dz * 0.12, quat.mul(qx, qy, qz, qw, bx, by, bz, bw))
    set(air, "Transform", "sx", 0.5)
    set(air, "Transform", "sz", 0.5)
    local haze = find("haze")
    set(haze, "Material", "p0", dx)
    set(haze, "Material", "p1", dy)
    set(haze, "Material", "p2", dz)
    set(find("look"), "Pass", "p0", k[7])
end

function on_scene()
    state.n = 0
    show(0)
end

function step()
    state.n += 1
    show(state.n)
end
