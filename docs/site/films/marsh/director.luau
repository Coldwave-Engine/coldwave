-- Directs "The marsh before sunrise": hangs the lanterns make.py made places for, lets the
-- nearest swing a little, wavers their flames, moves the camera, and tells the mist
-- (air.wgsl) where the eye is. Everything is a function of the step, so a still of any
-- step is the film's own frame.
local PLACES = library("places.luau")

local WICK, FLAME = 0.262, 0.250 -- how far under its hook a lantern's wick is, and its flame's middle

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

-- ---- the camera ----

-- One shot: along the causeway at a slow walk, past the first lantern, until the second
-- stands where the first did. Step, the eye, what it looks at.
local END = 850
local WALK = {
    { 0, -0.42, 1.70, 0.12, 2.55, 1.42, -24 },
    { 210, -0.37, 1.69, -1.02, 2.60, 1.42, -24 },
    { 420, -0.24, 1.70, -2.22, 2.72, 1.40, -24 },
    { 630, -0.06, 1.71, -3.42, 2.95, 1.38, -24 },
    { 840, 0.14, 1.70, -4.60, 3.25, 1.36, -24 },
    { END, 0.150, 1.70, -4.656, 3.265, 1.36, -24 },
}

-- ---- the lanterns ----

local function hang(i, at)
    local own = { turn = (i * 137.5) % 90 - 45, sway = 1.1 + (i * 0.618) % 1 * 0.5 }
    if i == 1 then own.turn = 24 end
    local spot = { x = at.x, y = at.y, z = at.z }
    local low = { x = at.x, y = at.y - FLAME, z = at.z }
    own.body = spawn({ name = "lantern" .. i, Transform = spot, Mesh = { file = "art/lantern.glb", cast = false } })
    own.flame = spawn({ name = "flame" .. i, Transform = low, Mesh = { file = "art/flame.glb", cast = false }, Emission = { color = 0xffa040, strength = 9 } })
    own.glass = spawn({ name = "glass" .. i, Transform = spot, Mesh = { file = "art/glass.glb", cast = false }, Emission = { color = 0xff8a2c, strength = 0 } })
    own.light = spawn({ name = "light" .. i, Transform = low, Light = { kind = "point", color = 0xffb670, energy = 0.42, range = 6.0, shadows = i <= 2 } })
    own.halo = spawn({ name = "halo" .. i, Transform = low, Mesh = { file = "plane", blend = "add", material = "air", cast = false }, Emission = { color = 0xffa24c, strength = 1 } })
    return own
end

local function lanterns(n, ex, ey, ez)
    local t = n / 60
    for i, own in ipairs(state.lamps) do
        local at = PLACES.lanterns[i]
        -- A slow swing on its hook, dying and coming again with the air.
        local much = 1.6 + 0.8 * math.sin(t * 0.23 + i)
        local pitch, roll = much * math.sin(t * own.sway * 1.9 + i), 0.7 * much * math.sin(t * own.sway * 2.1 + i * 2.3)
        local ax, ay, az, aw = quat.turn(own.turn, pitch, roll)
        place(own.body, at.x, at.y, at.z, ax, ay, az, aw)
        place(own.glass, at.x, at.y, at.z, ax, ay, az, aw)
        -- The flame: it stands up from its wick whichever way the lantern hangs, stretches
        -- and leans, each on its own.
        local a, b, c = math.sin(t * 9.1 + i * 1.7), math.sin(t * 15.7 + i * 2.9), math.sin(t * 5.3 + i)
        local waver = 1 + 0.045 * a + 0.03 * b + 0.02 * c
        local wx, wy, wz = quat.rotate(ax, ay, az, aw, 0, -WICK, 0)
        place(own.flame, at.x + wx, at.y + wy, at.z + wz, quat.turn(own.turn, 3.5 * c + 1.5 * a, 3 * math.sin(t * 4.1 + i * 3.3)))
        set(own.flame, "Transform", "sy", 1 + 0.10 * a + 0.06 * b)
        set(own.flame, "Transform", "sx", 1 - 0.04 * a)
        set(own.flame, "Transform", "sz", 1 - 0.04 * a)
        local dx, dy, dz = quat.rotate(ax, ay, az, aw, 0, -FLAME, 0)
        local fx, fy, fz = at.x + dx, at.y + dy, at.z + dz
        place(own.light, fx, fy, fz, 0, 0, 0, 1)
        set(own.light, "Light", "energy", 0.42 * waver)
        -- The mist it lights (air.wgsl): a square that faces the eye, a little nearer than
        -- the flame. Through more mist its glow is wider, softer and more of what is seen of
        -- it. When the engine's fog takes a lamp's light itself, this square goes.
        local hx, hy, hz = ex - fx, ey - fy, ez - fz
        local far = math.sqrt(hx * hx + hy * hy + hz * hz)
        hx, hy, hz = hx / far, hy / far, hz / far
        local nearer, reach = math.min(0.35, far * 0.4), 1.5 + 0.06 * far
        local qx, qy, qz, qw = quat.look(hx, hy, hz)
        local bx, by, bz, bw = quat.turn(0, 90, 0)
        place(own.halo, fx + hx * nearer, fy + hy * nearer, fz + hz * nearer, quat.mul(qx, qy, qz, qw, bx, by, bz, bw))
        set(own.halo, "Transform", "sx", reach * 2.1)
        set(own.halo, "Transform", "sz", reach * 2.1)
        set(own.halo, "Mesh", "p0", nearer)
        set(own.halo, "Mesh", "p1", 0.0040 * (1 + 0.13 * far) * ease(0.3, 1.7, far) * waver)
        set(own.halo, "Mesh", "p2", reach)
        set(own.halo, "Mesh", "p3", 0.09 + 0.011 * far)
        -- Farther off a pane is all fire: what is seen of it is its mist, lit.
        set(own.glass, "Emission", "strength", 0.9 * clamp((far - 2.5) / 6, 0, 1) * (1 + 0.03 * far) * waver)
    end
end

-- ---- the heron ----

-- It stands on its pile, one model, until a moment before `LEAVES`. From then on it is
-- its parts (make.py's make_flight), and every joint a sum of the time: it sinks on its
-- legs, opens its wings, pushes off, banks away over the causeway with its legs still
-- hanging, and is gone in the mist over the landing.
local LEAVES = 640
local CROUCH, OFF = -0.46, 0.07 -- seconds from `LEAVES`: it begins to sink; its feet let go
local HEAD, GOES = 152, 82 -- degrees about up: the way it stands, the way it leaves
local NECK = 0.0372 -- a link of its neck
-- How its neck lies, link by link from its breast, degrees over the level: as it stands,
-- thrown out as it leaves, drawn in once it is away.
local STANDS = { 30, 38, 58, 91, 125, 126, 116, 88, 57, 39 }
local THROWN = { 40, 41, 40, 38, 35, 31, 27, 23, 19, 15 }
local DRAWN = { -26, -20, 2, 62, 122, 142, 128, 84, 34, 12 }
local THICK = { 0.0446, 0.0354, 0.0303, 0.0250, 0.0231, 0.0213, 0.0194, 0.0186, 0.0189, 0.0198 }

local function part(name, file)
    return find(name) or spawn({ name = name, Transform = {}, Mesh = { file = "art/" .. file .. ".glb" } })
end

local function sized(e, sx, sy, sz)
    set(e, "Transform", "sx", sx)
    set(e, "Transform", "sy", sy)
    set(e, "Transform", "sz", sz)
end

-- Its shoulders `t` seconds after `LEAVES`, the way it heads, how far it banks.
local function flight(t)
    local x, y, z = 1.532, 1.058 - 0.125 * ease(CROUCH, -0.10, t), -16.01
    local d = 1 / 240
    local at = -0.10
    while at < t do
        local goes = math.rad(mix(45, GOES, ease(0, 1.2, at)))
        local fast = 0.95 * ease(-0.08, 0.16, at) + 5.6 * ease(0.15, 2.7, at)
        local climb = 2.15 * ease(-0.10, 0.10, at) - 1.0 * ease(0.7, 2.3, at)
        x += math.cos(goes) * fast * d
        z -= math.sin(goes) * fast * d
        y += climb * d
        at += d
    end
    return x, y, z, mix(HEAD, GOES, ease(-0.16, 1.15, t)), 20 * ease(0, 0.5, t) * (1 - ease(0.8, 1.9, t))
end

-- A leg's two angles (degrees over the level, ahead being 0) from a hip `u` ahead of its
-- foot and `v` over it: its joint bends behind it.
local function leg(u, v)
    local a, b = 0.205, 0.235
    local d = math.min(math.sqrt(u * u + v * v), a + b - 0.0015)
    local down = math.atan2(-v, -u)
    local at_hip = math.acos(clamp((a * a + d * d - b * b) / (2 * a * d), -1, 1))
    local upper = down - at_hip
    return math.deg(upper), math.deg(math.atan2(d * math.sin(down) - a * math.sin(upper), d * math.cos(down) - a * math.cos(upper)))
end

function heron(n)
    local t = (n - LEAVES) / 60
    if t < CROUCH then return end
    local stands = find("heron")
    if stands then despawn(stands) end

    local x, y, z, head, bank = flight(t)
    -- The beat: from wings held high it is quick and deep, then slower.
    local since = math.max(t - 0.02, 0)
    local beat = math.pi / 2 + 2 * math.pi * (2.7 * since - 0.13 * math.min(since, 3) ^ 2)
    local up, rising = math.sin(beat), math.cos(beat)
    if since == 0 then rising = 0 end
    local open = ease(-0.30, 0.0, t)
    y -= 0.030 * up * ease(0, 0.2, t)
    local pitch = 30.3 - 13 * ease(CROUCH, -0.12, t) + 27 * ease(-0.12, 0.16, t) - 39 * ease(0.25, 1.7, t)
    local hx, hy, hz, hw = quat.turn(head, 0, 0)
    local px, py, pz, pw = quat.turn(0, bank, pitch)
    local bx, by, bz, bw = quat.mul(hx, hy, hz, hw, px, py, pz, pw)
    place(part("heron_body", "heron_body"), x, y, z, bx, by, bz, bw)

    -- The pile it pushed off shakes, and a ring goes out over the water from its foot.
    local shaken = t + 0.04
    if shaken > 0 then
        local swell = find("swell")
        for k, v in ipairs({ 1.55, -16.0, 0.10 + 0.62 * shaken, 0.055 * math.exp(-0.75 * shaken) }) do set(swell, "Material", "p" .. (k + 2), v) end
    end

    -- A link of it: from a place, `long` ahead at an angle over the level.
    local ahead_x, ahead_z = math.cos(math.rad(head)), -math.sin(math.rad(head))
    local function link(e, lx, ly, lz, angle, long)
        local rx, ry, rz, rw = quat.turn(0, 0, angle)
        place(e, lx, ly, lz, quat.mul(hx, hy, hz, hw, rx, ry, rz, rw))
        local c, s = math.cos(math.rad(angle)) * long, math.sin(math.rad(angle)) * long
        return lx + ahead_x * c, ly + s, lz + ahead_z * c
    end

    -- The neck, from the breast up, and the head, which it keeps level.
    local nx, ny, nz = quat.rotate(bx, by, bz, bw, 0.094, -0.007, 0)
    nx, ny, nz = x + nx, y + ny, z + nz
    local thrown, drawn = ease(-0.38, 0.05, t), ease(1.3, 2.5, t)
    for i = 1, #STANDS do
        local lies = mix(mix(STANDS[i], THROWN[i], thrown), DRAWN[i], drawn)
        local e = part("heron_neck_" .. i, "heron_link")
        sized(e, NECK, THICK[i], THICK[i])
        nx, ny, nz = link(e, nx, ny, nz, lies, NECK)
    end
    link(part("heron_head", "heron_head"), nx, ny, nz, 7 * thrown * (1 - drawn), 0)

    -- The legs: bent, then straight against the pile, then let hang, one a little behind the
    -- other, until they trail.
    for k, side in ipairs({ -1, 1 }) do
        local hu, hv = if side < 0 then -0.0843 else -0.0594, -0.095
        local function stance(at)
            local fx, fy, _, fh, fb = flight(at)
            local tilt = math.rad(30.3 - 13 * ease(CROUCH, -0.12, at) + 27 * ease(-0.12, 0.16, at) - 39 * ease(0.25, 1.7, at))
            local u = hu * math.cos(tilt) - hv * math.sin(tilt)
            local v = hu * math.sin(tilt) + hv * math.cos(tilt) + fy - 0.500
            return leg(u + 0.0205 - (if side < 0 then 0.006 else 0.040), v)
        end
        local upper, lower = stance(math.min(t, OFF))
        if t > OFF then
            local late = if side < 0 then 0.0 else 0.16
            local swing = 9 * math.sin(2 * math.pi * 1.5 * (t - OFF)) * math.exp(-2.2 * (t - OFF))
            upper = mix(upper, -168, ease(OFF + late, 1.15 + late, t)) + swing
            lower = mix(if lower > 0 then lower - 360 else lower, -174, ease(OFF + late, 1.45 + late, t)) - swing
        end
        local ox, oy, oz = quat.rotate(bx, by, bz, bw, hu, hv, side * 0.028)
        ox, oy, oz = link(part("heron_shank_" .. k, "heron_shank"), x + ox, y + oy, z + oz, upper, 0.205)
        link(part("heron_foot_" .. k, "heron_foot"), ox, oy, oz, lower, 0.235)
    end

    -- The wings: folded along the body, arm back and hand forward again on it, their
    -- feathers shut; they open like fans as they rise.
    local deep = mix(54, 33, ease(0.7, 2.6, t))
    for _, side in ipairs({ -1, 1 }) do
        local name = if side < 0 then "left" else "right"
        local lift = mix(-5, 10 + deep * up, open)
        local ax, ay, az, aw = quat.turn(-side * (89 * (1 - open) + 9 * rising), 0, 0)
        local rx, ry, rz, rw = quat.turn(0, -side * lift, 0)
        ax, ay, az, aw = quat.mul(ax, ay, az, aw, rx, ry, rz, rw)
        local tx, ty, tz, tw = quat.turn(0, 0, if rising < 0 then 12 * rising else 16 * rising)
        ax, ay, az, aw = quat.mul(ax, ay, az, aw, tx, ty, tz, tw)
        local ix, iy, iz, iw = quat.mul(bx, by, bz, bw, ax, ay, az, aw)
        local sx, sy, sz = quat.rotate(bx, by, bz, bw, 0.045, 0.040, side * 0.045)
        local chord, span = mix(0.17, 1, open), mix(0.70, 1, open)
        local arm, hand = part("wing_arm_" .. name, "wing_arm_" .. name), part("wing_hand_" .. name, "wing_hand_" .. name)
        place(arm, x + sx, y + sy, z + sz, ix, iy, iz, iw)
        sized(arm, chord, 1, span)
        local wx, wy, wz = quat.rotate(ix, iy, iz, iw, 0.045 * chord, 0.010, side * 0.485 * span)
        -- On the way up the hand folds down and back; on the way down it is spread.
        local droop = -8 - 36 * math.max(rising, 0) + 8 * math.max(-rising, 0)
        local cx, cy, cz, cw = quat.turn(side * (178 * (1 - open) - 26 * math.max(rising, 0)), -side * droop * open, 0)
        place(hand, x + sx + wx, y + sy + wy, z + sz + wz, quat.mul(ix, iy, iz, iw, cx, cy, cz, cw))
        sized(hand, mix(0.20, 1, open), 1, mix(0.62, 1, open))
    end
end

-- ---- the run ----

local function direct(n)
    local k = through(WALK, n)
    local dx, dy, dz = k[5] - k[2], k[6] - k[3], k[7] - k[4]
    local qx, qy, qz, qw = quat.look(-dx, -dy, -dz)
    place(find("camera"), k[2], k[3], k[4], qx, qy, qz, qw)
    local fx, fy, fz = quat.rotate(qx, qy, qz, qw, 0, 0, -1)
    local seen = find("eye")
    for i, v in ipairs({ k[2], k[3], k[4] }) do set(seen, "Material", "p" .. (i - 1), v) end
    for i, v in ipairs({ fx, fy, fz }) do set(seen, "Material", "p" .. (i + 3), v) end
    lanterns(n, k[2], k[3], k[4])
    heron(n)
end

function on_scene()
    state.n = 0
    state.lamps = {}
    for i, at in ipairs(PLACES.lanterns) do state.lamps[i] = hang(i, at) end
    direct(0)
end

function step()
    state.n += 1
    direct(state.n)
end
