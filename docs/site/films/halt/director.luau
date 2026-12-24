-- Directs "The snow halt": the camera, the train that comes in and stands, its wheels, its
-- great lamp, the lamp over the platform that swings in its wind, the firs, and the numbers
-- the materials read. Everything is a function of the step, so a still of any step is the
-- film's own frame.

local FIRS = library("places.luau")
local TRACK, RAIL = 2.75, -0.75

-- The train: its front stands at STOPS, STANDS seconds in, having braked all the way.
-- air.wgsl has the same sum, for where each puff of steam was let go.
local STOPS, BRAKES, STANDS = -8.6, 1.75, 12.3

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

-- A curve through keys `{ seconds, ... numbers }`: through every key, and a stop only at one
-- that the next repeats.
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
        local ma = if a[k] == b[k] then 0 else (b[k] - before[k]) / (b[1] - before[1]) * span
        local mb = if after[k] == b[k] then 0 else (after[k] - a[k]) / (after[1] - a[1]) * span
        local t2, t3 = t * t, t * t * t
        out[k] = (2 * t3 - 3 * t2 + 1) * a[k] + (t3 - 2 * t2 + t) * ma + (-2 * t3 + 3 * t2) * b[k] + (t3 - t2) * mb
    end
    return out
end

-- ---- the camera ----

-- Seconds; the eye; degrees to the left; degrees down. A slow step forward, and the head
-- turned to what comes.
local WALK = {
    { 0, -0.16, 1.63, 1.30, 9.6, 1.0 },
    { 4, -0.11, 1.61, 0.90, 9.1, 0.9 },
    { 8, -0.05, 1.59, 0.46, 7.4, 0.6 },
    { 11, -0.02, 1.58, 0.18, 4.7, 0.0 },
    { 14.8, 0.00, 1.57, 0.00, 3.3, -0.4 },
    { 60, 0.00, 1.57, 0.00, 3.3, -0.4 },
}

-- ---- the train ----

local function front(t)
    local left = math.max(STANDS - t, 0)
    return STOPS - 0.5 * BRAKES * left * left
end

local WHEELS = { { "pony", -0.62, 0.42 }, { "wheel", -2.30, 0.66 }, { "wheel", -3.72, 0.66 }, { "wheel", -5.14, 0.66 } }

local function thing(name, file, extra)
    local mesh = { file = "art/" .. file .. ".glb", material = "winter", p0 = 0.22, p1 = 1 }
    for k, v in pairs(extra or {}) do mesh[k] = v end
    return spawn({ name = name, Transform = { x = TRACK, y = RAIL, z = -300 }, Mesh = mesh })
end

-- The engine is hot and its wheels turn: no snow dusts them (p3), what lies on it is modelled.
local function make_train()
    local own = { parts = {}, wheels = {}, lights = {} }
    table.insert(own.parts, { thing("engine", "engine", { p0 = 0.20, p3 = 1 }), 0 })
    table.insert(own.parts, { thing("tender", "tender", { p0 = 0.08 }), 0 })
    for i = 0, 2 do
        table.insert(own.parts, { thing("coach" .. i, "coach"), -12.9 - 11.9 * i })
        table.insert(own.parts, { thing("coach_glass" .. i, "coach_glass", { material = "pane", p0 = 1, p1 = 2.6, blend = "blend", cast = false }), -12.9 - 11.9 * i })
    end
    for i, w in ipairs(WHEELS) do
        for _, side in ipairs({ -1, 1 }) do
            table.insert(own.wheels, { e = thing(w[1] .. i .. (if side < 0 then "l" else "r"), w[1], { p0 = 0.3, p3 = 1 }), at = w[2], r = w[3], side = side })
        end
    end
    own.rods = { { thing("rods_l", "rods", { p0 = 0.1, p3 = 1 }), -1 }, { thing("rods_r", "rods", { p0 = 0.1, p3 = 1 }), 1 } }
    own.lens = spawn({ name = "lens", Transform = {}, Mesh = { file = "art/lens.glb", material = "lens", cast = false } })
    table.insert(own.parts, { thing("cab_glass", "cab_glass", { material = "pane", p0 = 1, p1 = 0.55, blend = "blend", cast = false }), 0 })
    -- The coaches' windows shine on the platform.
    for i = 0, 1 do
        table.insert(own.lights, { spawn({ name = "coachlight" .. i, Transform = { x = 1.15, y = 1.9, z = -300 }, Light = { kind = "point", color = 0xffbe82, energy = 0.34, range = 6 } }), -17.5 - 7 * i })
    end
    return own
end

local function train(t)
    local own = state.train
    local z = front(t)
    for _, part in ipairs(own.parts) do place(part[1], TRACK, RAIL, z + part[2], 0, 0, 0, 1) end
    for _, w in ipairs(own.wheels) do
        local turn = math.deg((z + 400) / w.r) + (if w.side < 0 then 90 else 0)
        local ax, ay, az, aw = quat.turn(0, turn % 360, 0)
        local bx, by, bz, bw = quat.turn(if w.side < 0 then 180 else 0, 0, 0)
        place(w.e, TRACK + w.side * 0.76, RAIL + w.r, z + w.at, quat.mul(ax, ay, az, aw, bx, by, bz, bw))
    end
    for _, r in ipairs(own.rods) do
        local a = (z + 400) / 0.66 + (if r[2] < 0 then math.pi / 2 else 0)
        place(r[1], TRACK + r[2] * 0.93, RAIL + 0.66 + 0.30 * math.cos(a), z - 3.72 + 0.30 * math.sin(a), 0, 0, 0, 1)
    end
    for _, l in ipairs(own.lights) do place(l[1], 1.05, 1.75, z + l[2], 0, 0, 0, 1) end
    return z
end

-- ---- the run ----

local function direct(n)
    local t = n / 60
    local z = train(t)
    local fast = BRAKES * math.max(STANDS - t, 0)
    local near = math.exp(-math.max(math.abs(z + 5) - 6, 0) / 16)

    -- The camera, held by somebody who breathes, and a little shaken by what goes by.
    local k = through(WALK, t)
    local shake = near * math.min(fast / 6, 1)
    local yaw = k[5] + 0.10 * math.sin(t * 0.61) + 0.05 * math.sin(t * 1.13 + 1) + 0.045 * shake * math.sin(t * 31)
    local pitch = -k[6] + 0.07 * math.sin(t * 0.53 + 2) + 0.05 * shake * math.sin(t * 37 + 1)
    local ex, ey, ez = k[2] + 0.006 * math.sin(t * 0.7), k[3] + 0.005 * math.sin(t * 1.25), k[4]
    local qx, qy, qz, qw = quat.turn(yaw, pitch, 0)
    place(find("camera"), ex, ey, ez, qx, qy, qz, qw)
    local fx, fy, fz = quat.rotate(qx, qy, qz, qw, 0, 0, -1)

    -- The great lamp.
    local strong = ease(2.4, 5.6, t)
    local beam = find("beam")
    -- A spot shines along its -z. Far off it is a narrow cone, so that its shadows are sharp;
    -- near, its wide skirt lights the platform beside it too.
    place(beam, TRACK, RAIL + 3.60, z + 0.30, quat.look(0.035, 0.048, -1))
    local nears = clamp(1 - (-z - 9) / 72, 0, 1)
    set(beam, "Light", "energy", 2.3 * strong * (0.20 + 0.80 * nears ^ 1.5))
    set(beam, "Light", "outer", mix(19, 41, ease(-36, -13, z)))
    local glare = find("glare")
    place(glare, TRACK - 0.75, RAIL + 1.7, z + 3.4, 0, 0, 0, 1)
    set(glare, "Light", "energy", 0.62 * strong * nears)
    -- Its lens: blinding to an eye in its beam, and only bright to one beside it.
    local hx, hy, hz = ex - TRACK, ey - (RAIL + 3.60), ez - (z + 0.10)
    local far = math.sqrt(hx * hx + hy * hy + hz * hz)
    local facing = (hx * -0.035 + hy * -0.048 + hz) / far
    place(state.train.lens, TRACK, RAIL + 3.60, z + 0.10, 0, 0, 0, 1)
    set(state.train.lens, "Mesh", "p0", strong)
    set(state.train.lens, "Mesh", "p1", ease(0.955, 0.995, facing))

    -- The lamp over the platform: it hangs still, and swings in the train's wind.
    local wind = 1.1 + 6.5 * ease(STANDS - 5.2, STANDS - 2.6, t) * math.exp(-0.16 * math.max(t - STANDS + 2.6, 0))
    local roll, tip = wind * math.sin(t * 3.7), 0.7 * wind * math.sin(t * 3.3 + 1.1)
    local lx, ly, lz, lw = quat.turn(18, tip, roll)
    local lamp = find("lamp")
    place(lamp, -0.52, 2.93, -5.35, lx, ly, lz, lw)
    local dx, dy, dz = quat.rotate(lx, ly, lz, lw, 0, -0.36, 0)
    local down = find("lamplight")
    local tx, ty, tz, tw = quat.turn(0, -90, 0)
    place(down, -0.52 + dx, 2.93 + dy, -5.35 + dz, quat.mul(lx, ly, lz, lw, tx, ty, tz, tw))

    -- The snow and the air stand before the lens, where they are always seen; their
    -- materials put them where they belong.
    for name, far in pairs({ flakes_far = 30, air = 9, flakes_mid = 7, flakes_near = 2 }) do
        place(find(name), ex + fx * far, ey + fy * far, ez + fz * far, 0, 0, 0, 1)
    end

    place(find("spill"), -0.52 + dx, 2.93 + dy - 0.05, -5.35 + dz, 0, 0, 0, 1)

    -- What the materials read.
    local seen = find("eye")
    for i, v in ipairs({ ex, ey, ez }) do set(seen, "Material", "p" .. (i - 1), v) end
    for i, v in ipairs({ fx, fy, fz }) do set(seen, "Material", "p" .. (i + 3), v) end
    set(seen, "Material", "p7", 4.0 * strong * (0.35 + 0.65 * nears))
    for i, v in ipairs({ -0.52 + dx, 2.93 + dy, -5.35 + dz }) do set(seen, "Material", "p" .. (i + 7), v) end
    set(seen, "Material", "p12", STOPS)
    set(seen, "Material", "p13", BRAKES)
    set(seen, "Material", "p14", STANDS)
    local fall = find("fall")
    for i, v in ipairs({ ex, ey, ez }) do set(fall, "Material", "p" .. (i - 1), v) end
    for i, v in ipairs({ fx, fy, fz }) do set(fall, "Material", "p" .. (i + 3), v) end
    set(fall, "Material", "p7", z)
    set(fall, "Material", "p8", 4.0 * strong * (0.35 + 0.65 * nears))
end

function on_scene()
    state.n = 0
    state.train = make_train()
    for i, f in ipairs(FIRS) do
        local e = spawn({ name = "fir" .. i, Transform = { sx = f.size, sy = f.size, sz = f.size }, Mesh = { file = "art/" .. f.file .. ".glb", material = "winter", p0 = 0.25 } })
        place(e, f.x, f.y, f.z, quat.turn(f.turn, 0, 0))
    end
    direct(0)
end

function step()
    state.n += 1
    direct(state.n)
end
