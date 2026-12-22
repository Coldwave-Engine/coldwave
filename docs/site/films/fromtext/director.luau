-- Directs "Made from text". A model is written on the left, a table of its file at a time;
-- at each save the engine's cook of the lines so far stands on the set. The lantern is lit
-- by its last line, the fox's bones are shown and walk it by a dog's clips, the carrier's
-- legs take the ground as it drives. The camera moves slowly. Everything is a function of
-- the step, so a still of any step is the film's frame.
local T = {
    lantern = library("text_lantern.luau"),
    fox = library("text_fox.luau"),
    rover = library("text_rover.luau"),
}
local FLOOR = library("floor.luau")

-- ---- small sums ----

local function clamp(x, a, b)
    return math.max(a, math.min(b, x))
end

local function ease(t)
    t = clamp(t, 0, 1)
    return t * t * (3 - 2 * t)
end

local function mix(a, b, t)
    return a + (b - a) * t
end

-- ---- the run, in steps (60 a second) ----

-- When each tick of a file's writing begins and when its save is cooked: `pace` says how
-- long a tick of each kind lasts. All on even steps: a frame of the film is two.
local function plan(name, start, pace)
    local model = T[name]
    local at, cook, n = {}, {}, start
    for t, tick in ipairs(model.ticks) do
        local long = 2 * math.ceil(pace(tick, #tick.add) / 2)
        if tick.kind == "last" then n += 26 end
        at[t] = n
        cook[t] = n + math.min(long - 2, 2 * math.ceil(#tick.add / 6) + 2)
        n += long
    end
    return { name = name, model = model, at = at, cook = cook, from = start - 14, done = n }
end

local LANTERN = plan("lantern", 20, function(tick, lines)
    if tick.kind == "" then return 30 end
    if tick.kind == "material" then return 8 end
    if tick.kind == "last" then return 12 end
    return 11 + lines
end)
local LIT = LANTERN.cook[#LANTERN.cook]
LANTERN.gone = LIT + 44
local CUT1 = LIT + 62

local FOX = plan("fox", CUT1 + 22, function(tick)
    if tick.kind == "" then return 24 end
    if tick.kind == "material" then return 6 end
    if tick.kind == "paint" then return 24 end
    if tick.kind == "bones" then return 30 end
    return 8
end)
local BONES = FOX.cook[#FOX.cook]
FOX.gone = BONES + 24
local WALK = BONES + 60
local CUT2 = WALK + 164

local ROVER = plan("rover", CUT2 + 20, function(tick)
    if tick.kind == "" then return 24 end
    if tick.kind == "material" then return 6 end
    if tick.kind == "bone" then return 20 end
    return if string.find(tick.name, "_rear") then 4 else 8
end)
local DRIVE = ROVER.done + 16
ROVER.gone = DRIVE - 10
local CARD = DRIVE + 204
local END = CARD + 120
local SHOWS = { LANTERN, FOX, ROVER }

-- Where each model stands (x, z, the way it faces in degrees about y).
local PLACE = {
    lantern = { 0.35, 0.0, 25 },
    fox = { 1.30, 0.35, -24 },
    rover = { 3.30, -1.30, -92 },
}
-- Where the fox is once the carrier is written: on the lantern's other side, looking on.
local FOX_WAITS = { -0.42, -0.42, 74 }

-- The set's height at a place, from make.py's table.
local function floor_at(x, z)
    local u, v = clamp((x + 14) * 4, 0, 83.999), clamp((z + 10) * 4, 0, 55.999)
    local i, j = math.floor(u), math.floor(v)
    local a, b = FLOOR.floor[j + 1], FLOOR.floor[j + 2]
    return mix(mix(a[i + 1], a[i + 2], u - i), mix(b[i + 1], b[i + 2], u - i), v - j) / 1000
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

local FOV = 38

-- A key: the step, the eye, what it looks at, how far right of the middle that sits (in
-- half-widths: the text has the left of the frame). `near` puts the eye by what it looks
-- at: so many metres off, so many degrees round from its +z toward +x, so high.
local function near(n, x, y, z, far, round, high, right)
    local turn = math.rad(round)
    return { n, x + far * math.sin(turn), high, z + far * math.cos(turn), x, y, z, right }
end

local TAKES = {
    -- The lantern: a slow push in and round.
    {
        near(0, 0.35, 0.64, 0.0, 1.95, 24, 0.84, 0.50),
        near(CUT1, 0.35, 0.64, 0.0, 1.62, 34, 0.78, 0.46),
    },
    -- The fox, the lit lantern beside it; then after it as it walks off past the light.
    {
        near(CUT1, 1.20, 0.72, 0.42, 2.55, 16, 0.84, 0.50),
        near(BONES + 40, 1.22, 0.72, 0.42, 2.20, 20, 0.80, 0.46),
        near(WALK + 60, 0.86, 0.69, 0.62, 2.55, 21, 0.79, 0.20),
        near(WALK + 130, 0.00, 0.67, 0.66, 2.95, 22, 0.79, 0.00),
        near(CUT2, -0.52, 0.66, 0.45, 3.14, 23.5, 0.80, -0.04),
    },
    -- The carrier; then along with it, and back until all three stand in the picture.
    {
        near(CUT2, 3.30, 0.98, -1.30, 4.15, -15, 0.92, 0.46),
        near(DRIVE, 3.30, 0.97, -1.30, 3.85, -13, 0.88, 0.44),
        { DRIVE + 100, 1.62, 0.88, 2.78, 2.02, 0.92, -1.30, 0.16 },
        { CARD, 0.72, 0.94, 3.66, 0.66, 1.00, -0.90, 0.02 },
        { END, 0.70, 0.93, 3.52, 0.66, 1.00, -0.90, 0.02 },
    },
}

local function camera(n)
    local take = TAKES[1]
    for _, keys in ipairs(TAKES) do
        if n >= keys[1][1] then take = keys end
    end
    local k = through(take, n)
    local dx, dy, dz = k[5] - k[2], k[6] - k[3], k[7] - k[4]
    -- Turned to the left, so what it looks at sits right of the middle.
    local half = math.atan(math.tan(math.rad(FOV) / 2) * 16 / 9)
    local aside = math.atan(k[8] * math.tan(half))
    local ca, sa = math.cos(aside), math.sin(aside)
    dx, dz = dx * ca + dz * sa, -dx * sa + dz * ca
    local qx, qy, qz, qw = quat.look(-dx, -dy, -dz)
    place(find("camera"), k[2], k[3], k[4], qx, qy, qz, qw)
end

-- ---- the text ----

-- Twelve rows; the line a tick is known by, `[part.NAME]`, always stands on the fourth, so
-- the eye can rest there while names and numbers change.
local ROWS, HEAD, PITCH, TOP, LEFT = 12, 4, 60, 812, 96
-- What a shape file's name ends in, in two pieces: a whole one here would be read as a model's name.
local SUFFIX = ".shape" .. ".toml"

local function rows()
    state.rows = {}
    for r = 1, ROWS do
        state.rows[r] = spawn({ Transform = { x = LEFT, y = TOP - (r - 1) * PITCH }, Screen = {}, Text = { text = "", align = 0, layer = 6 }, Font = { style = "code" }, Opacity = { alpha = 0 } })
    end
end

-- The words change at a film frame's border alone (a frame averages moments of two steps:
-- this step and the one before it), each row where it stands.
local function panel(now)
    now += now % 2
    local show = nil
    for _, s in ipairs(SHOWS) do
        if now >= s.from and now < s.gone + 20 then show = s end
    end
    local alpha = if show then ease((now - show.from) / 16) * ease((show.gone + 20 - now) / 20) else 0
    set(find("veil"), "Opacity", "alpha", 0.9 * alpha)
    set(find("file"), "Opacity", "alpha", alpha)
    set(find("said"), "Opacity", "alpha", alpha)
    for r = 1, ROWS do set(state.rows[r], "Opacity", "alpha", alpha) end
    if not show then return end
    local model = show.model
    local c = 1
    while c < #show.at and show.at[c + 1] <= now do c += 1 end
    local tick = model.ticks[c]
    -- The file as it stands: which of its lines are written, and which this tick adds.
    local have, fresh = {}, {}
    for t = 1, c do
        for _, line in ipairs(model.ticks[t].add) do
            have[line] = true
            fresh[line] = t == c
        end
    end
    local seen, head = {}, 1
    for i = 1, #model.lines do
        if have[i] then
            seen[#seen + 1] = i
            if i == tick.head then head = #seen end
        end
    end
    -- A file's opening words are read from their first line.
    local top = if tick.kind == "" then 0 else head - HEAD
    if now < show.at[1] then seen = {} end
    local typed = 0
    for r = 1, ROWS do
        local line = seen[top + r]
        local words, colour = "", 0x8e9aa7
        -- The lines this tick adds come from the top down, four a film frame.
        if line and fresh[line] then typed += 1 end
        if line and not (fresh[line] and now < show.at[c] + 2 * math.floor((typed - 1) / 4)) then
            words = model.lines[line]
            local first = string.sub(words, 1, 1)
            if first == "#" then
                colour = if fresh[line] then 0xffc27a else 0xa58a68
            elseif fresh[line] or line == tick.head then
                colour = if tick.kind == "paint" and first ~= "[" or tick.kind == "last" and fresh[line] then 0xffd9a8 else 0xffffff
            end
        end
        set(state.rows[r], "Text", "text", words)
        set(state.rows[r], "Text", "color", colour)
    end
    set(find("file"), "Text", "text", model.file .. SUFFIX)
    -- What the last save was cooked to.
    local parts, bones, saved = 0, false, 0
    for t = 1, c do
        if now >= show.cook[t] then
            saved = t
            parts += model.ticks[t].parts
            if model.ticks[t].kind == "bones" or model.ticks[t].kind == "bone" then bones = true end
        end
    end
    local words = if parts == 0 then "" else "cooked: " .. parts .. (if parts == 1 then " part" else " parts")
    if bones and parts > 0 then words ..= ", " .. #model.bones .. " bones" end
    if tick.kind == "last" and saved == c then words = "cooked: the glass is lit" end
    set(find("said"), "Text", "text", words)
end

-- ---- the models ----

-- The tick whose cook stands on the set at step n: 0 before the first.
local function stage(show, n)
    local s = 0
    for t, tick in ipairs(show.model.ticks) do
        if tick.model ~= "" and show.cook[t] <= n then s = t end
    end
    return s
end

-- A model's material beside its file's own (coat.wgsl, worn.wgsl), and that one's numbers:
-- the first is always the way the thing faces, which `face` keeps.
local DRESS = {
    lantern = { material = "worn", p1 = 0.05, p2 = 0.7, p3 = 0 },
    fox = { material = "coat" },
    rover = { material = "worn", p1 = 0.62, p2 = 1, p3 = 1 },
}

local function face(thing, x, y, z, qx, qy, qz, qw)
    place(thing, x, y, z, qx, qy, qz, qw)
    local fx, _, fz = quat.rotate(qx, qy, qz, qw, 0, 0, 1)
    set(thing, "Mesh", "p0", math.atan2(fx, fz))
end

local function stand(name, file, extra)
    if state[name] then despawn(state[name]) end
    local at = PLACE[name]
    local mesh = { file = file }
    for key, value in pairs(DRESS[name]) do mesh[key] = value end
    local made = { Transform = { x = at[1], y = 0, z = at[2] }, Mesh = mesh }
    for key, value in pairs(extra or {}) do made[key] = value end
    state[name] = spawn(made)
    face(state[name], at[1], floor_at(at[1], at[2]), at[2], quat.turn(at[3], 0, 0))
end

local function joint(of, name)
    return spawn({ Bone = { of = of, joint = name }, Parent = { of = of } })
end

-- A save's cook takes the last one's place at a film frame's border, as the words do.
local function models(n)
    n += n % 2
    for _, show in ipairs(SHOWS) do
        local s = stage(show, n)
        local key = show.name .. "_stage"
        if s ~= (state[key] or 0) then
            state[key] = s
            local last = s == #show.at
            local file = show.model.ticks[s].model
            if show.name == "lantern" then
                stand("lantern", file)
                set(state.lantern, "Mesh", "cast", false)
                -- It throws no shadow, or its cage would put its own light out: the ground
                -- (wet.wgsl) is told where its foot stands, and is dark close in under it.
                local wet, at = find("wet"), PLACE.lantern
                for i, v in ipairs({ at[1], at[2], 0.122, 1 }) do set(wet, "Material", "p" .. (i + 3), v) end
            elseif show.name == "fox" then
                stand("fox", file, if last then {
                    name = "fox",
                    Pose = { clip = "stand" },
                    Gait = { idle = "stand", walk = "amble", run = "trot", walk_at = 0.15, run_at = 1.35, walk_speed = 0.8, run_speed = 1.9 },
                } else nil)
                -- A thing that holds another at a joint is posed at each moment of a film's
                -- frame, not at the nearest sixtieth of a second: its legs smear, in one piece.
                if last then spawn({ Transform = {}, Parent = { of = "fox", joint = "Head" } }) end
            else
                stand("rover", file, { name = "rover" })
                if last then
                    state.joints = {}
                    for _, name in ipairs({ "lamp", "leg_front.l", "leg_front.r", "leg_rear.l", "leg_rear.r", "wheel_front.l", "wheel_front.r", "wheel_rear.l", "wheel_rear.r" }) do
                        state.joints[name] = joint("rover", name)
                    end
                end
            end
        end
    end
end

-- ---- light ----

-- The mist a lamp lights (air.wgsl): a plane that faces the eye, a little nearer than it.
local function mist(halo, lx, ly, lz, strength)
    local ex, ey, ez = placed(find("camera"))
    local dx, dy, dz = ex - lx, ey - ly, ez - lz
    local long = math.sqrt(dx * dx + dy * dy + dz * dz)
    dx, dy, dz = dx / long, dy / long, dz / long
    local nearer = get(halo, "Mesh", "p0")
    local ax, ay, az, aw = quat.look(dx, dy, dz)
    local bx, by, bz, bw = quat.turn(0, 90, 0)
    place(halo, lx + dx * nearer, ly + dy * nearer, lz + dz * nearer, quat.mul(ax, ay, az, aw, bx, by, bz, bw))
    set(halo, "Mesh", "p1", strength)
end

-- The set is dressed again at the last cut. The stones the carrier drives over lie there
-- from then on: before it, one would show between the fox's legs. And the trees behind the
-- closing words are gone, so that the sky there is open.
local CLEARED = { "tree1", "tree3", "tree6", "tree7", "tree11" }
local LANE = { "lane1", "lane2", "lane3", "lane4" }

local function dressing(n)
    local want = if n < CUT2 then "early" else "late"
    if state.dressed == want then return end
    state.dressed = want
    for _, name in ipairs(LANE) do
        local stone = find(name)
        set(stone, "Transform", "y", get(stone, "Transform", "y") + (if want == "early" then -4 else 4))
    end
    if want == "late" then
        for _, name in ipairs(CLEARED) do despawn(find(name)) end
    end
end

-- The carrier's lamp, from its last save on: a pale light and the mist round it.
local function headlamp(n)
    if not state.joints then return end
    local up = ease((n - ROVER.cook[#ROVER.cook]) / 24)
    local x, y, z, qx, qy, qz, qw = bone(state.rover, "lamp")
    local ox, oy, oz = quat.rotate(qx, qy, qz, qw, 0, 0.06, 0.13)
    local lamp = find("lamp")
    place(lamp, x + ox * 1.6, y + oy * 1.6, z + oz * 1.6, 0, 0, 0, 1)
    set(lamp, "Light", "energy", 0.9 * up)
    mist(find("beam"), x + ox, y + oy, z + oz, 0.010 * up)
end

local function light(n)
    -- The day goes a little as the lantern is written: by its last line it is the light.
    set(find("key"), "Light", "energy", mix(1.0, 0.62, ease((n - 40) / LIT)))
    -- What air.wgsl and coat.wgsl read: the eye's place, and the way it looks.
    local ex, ey, ez, qx, qy, qz, qw = placed(find("camera"))
    local fx, fy, fz = quat.rotate(qx, qy, qz, qw, 0, 0, -1)
    local seen, coat = find("eye"), find("coat")
    for i, v in ipairs({ ex, ey, ez }) do
        set(seen, "Material", "p" .. (i - 1), v)
        set(coat, "Material", "p" .. (i - 1), v)
    end
    for i, v in ipairs({ fx, fy, fz }) do set(seen, "Material", "p" .. (i + 3), v) end
    set(coat, "Material", "p3", if n >= BONES then 1 else 0)
    -- The lantern: up over half a second from its last line, never quite still.
    local up, t = ease((n - LIT) / 30), n / 60
    local live = 1 + 0.06 * math.sin(t * 11.3) + 0.04 * math.sin(t * 23.7 + 1.3)
    local at = PLACE.lantern
    local y = floor_at(at[1], at[2]) + 0.165
    set(find("flame"), "Light", "energy", 3.2 * up * live)
    set(find("flame"), "Transform", "y", y)
    mist(find("halo"), at[1], y, at[2], 0.0085 * up * live)
    mist(find("core"), at[1], y - 0.01, at[2], 0.045 * up * live)
end

-- ---- the fox ----

-- Its bones, drawn over it as rods between its joints: whole for a moment, still there for
-- its first steps, then gone.
local function skeleton(n)
    local gone = WALK + 74
    if n >= BONES and n < gone and not state.rods then
        state.rods = {}
        for i, bone in ipairs(T.fox.bones) do
            local function piece(file, w)
                return spawn({ Transform = { sx = w, sy = w, sz = w }, Parent = { of = "rig" }, Mesh = { file = file, tint = 0, roughness = 1, cast = false }, Emission = { color = 0xffe9cf, strength = 1.15 }, Opacity = { alpha = 0 } })
            end
            state.rods[i] = { ball = piece("sphere", 0.026), rod = if bone.parent ~= "" then piece("cylinder", 0.009) else nil }
        end
    elseif n >= gone and state.rods then
        for _, r in ipairs(state.rods) do
            despawn(r.ball)
            if r.rod then despawn(r.rod) end
        end
        state.rods = nil
    end
    if not state.rods then return end
    local alpha = ease((n - BONES) / 12) * ease((gone - n) / 24)
    local at = {}
    for i, bone in ipairs(T.fox.bones) do
        local x, y, z = bone_at(bone.name)
        at[bone.name] = { x, y, z }
        local r = state.rods[i]
        place(r.ball, x, y, z, 0, 0, 0, 1)
        set(r.ball, "Opacity", "alpha", alpha)
        local from = at[bone.parent]
        if r.rod and from then
            local dx, dy, dz = x - from[1], y - from[2], z - from[3]
            local long = math.sqrt(dx * dx + dy * dy + dz * dz)
            local ax, ay, az, aw = quat.look(dx / long, dy / long, dz / long)
            local bx, by, bz, bw = quat.turn(0, 90, 0)
            place(r.rod, (x + from[1]) / 2, (y + from[2]) / 2, (z + from[3]) / 2, quat.mul(ax, ay, az, aw, bx, by, bz, bw))
            set(r.rod, "Transform", "sy", long)
            set(r.rod, "Opacity", "alpha", alpha)
        end
    end
end

-- The fox's way once it walks: toward the eye, past the lantern's front, off into the mist.
local FOX_WAY = {
    { 0, 1.30, 0.35 },
    { 0.55, 1.02, 0.82 },
    { 1.15, 0.50, 1.10 },
    { 1.85, -0.20, 1.10 },
    { 2.65, -0.95, 0.84 },
    { 3.60, -1.74, 0.32 },
    { 4.80, -2.60, -0.52 },
    { 6.20, -3.52, -1.58 },
}

local function fox(n)
    if state.fox_stage ~= #FOX.at or n < WALK then return end
    if n >= CUT2 then
        local at = FOX_WAITS
        face(state.fox, at[1], floor_at(at[1], at[2]), at[2], quat.turn(at[3], 0, 0))
        return
    end
    -- Metres gone: an amble for a second and a half, then a trot.
    local t = (n - WALK) / 60
    local speed = if t < 1.5 then 0.8 * ease(t / 0.35) else mix(0.8, 1.95, ease((t - 1.5) / 0.5))
    state.fox_gone = (state.fox_gone or 0) + speed / 60
    local a = through(FOX_WAY, state.fox_gone)
    local b = through(FOX_WAY, state.fox_gone + 0.16)
    local qx, qy, qz, qw = quat.look(b[2] - a[2], 0, b[3] - a[3])
    -- From the way it stood to the way it goes, over its first steps.
    local sx, sy, sz, sw = quat.turn(PLACE.fox[3], 0, 0)
    face(state.fox, a[2], floor_at(a[2], a[3]), a[3], quat.slerp(sx, sy, sz, sw, qx, qy, qz, qw, ease(t / 0.6)))
end

-- ---- the carrier ----

local ROVER_WAY = {
    { 0, 3.30, -1.30 },
    { 0.9, 2.40, -1.33 },
    { 1.8, 1.50, -1.32 },
    { 2.7, 0.60, -1.27 },
}
local WHEEL, REACH, DROP, ALONG, ASIDE = 0.25, 0.5622, 0.35, 0.56, 0.42

-- Metres gone by step n: away over a second, 0.62 a second, and to a stand.
local function rover_gone(n)
    local t = clamp((n - DRIVE) / 60, 0, 3.7)
    local up, down = math.min(t, 1), clamp(t - 2.7, 0, 1)
    return 0.62 * (up * up / 2 + clamp(t - 1, 0, 1.7) + down - down * down / 2)
end

-- The height under the carrier's wheels: the ground's and its stones', from make.py's table.
local function lane_at(x, z)
    local u, v = x * 25, (z + 2.4) * 25
    if u < 0 or v < 0 or u >= 120 or v >= 53 then return floor_at(x, z) end
    local i, j = math.floor(u), math.floor(v)
    local a, b = FLOOR.lane[j + 1], FLOOR.lane[j + 2]
    return mix(mix(a[i + 1], a[i + 2], u - i), mix(b[i + 1], b[i + 2], u - i), v - j) / 1000
end

-- How high the ground lifts a wheel whose middle is over (x, z), rolling along (dx, dz).
local function lift(x, z, dx, dz)
    local most = -1
    for i = -5, 5 do
        local off = i * WHEEL / 5.5
        most = math.max(most, lane_at(x + dx * off, z + dz * off) + math.sqrt(WHEEL * WHEEL - off * off) - WHEEL)
    end
    return most
end

local function rover(n)
    if not state.rover then return end
    local gone = rover_gone(n)
    local a, b = through(ROVER_WAY, gone), through(ROVER_WAY, gone + 0.05)
    local dx, dz = b[2] - a[2], b[3] - a[3]
    local long = math.sqrt(dx * dx + dz * dz)
    dx, dz = dx / long, dz / long
    -- How high each wheel stands; the box rides at their middle, all but level.
    local high, sum = {}, 0
    for _, w in ipairs({ { "front.l", 1, 1 }, { "front.r", 1, -1 }, { "rear.l", -1, 1 }, { "rear.r", -1, -1 } }) do
        local along, side = w[2] * ALONG, w[3] * ASIDE
        high[w[1]] = lift(a[2] + dx * along + dz * side, a[3] + dz * along - dx * side, dx, dz)
        sum += high[w[1]] / 4
    end
    state.rides = if state.rides and n > DRIVE then mix(state.rides, sum, 0.12) else sum
    local pitch = math.deg(math.atan((high["rear.l"] + high["rear.r"] - high["front.l"] - high["front.r"]) / 2 / (2 * ALONG)))
    state.pitch = if state.pitch and n > DRIVE then mix(state.pitch, 0.35 * pitch, 0.10) else 0.35 * pitch
    face(state.rover, a[2], state.rides, a[3], quat.turn(math.deg(math.atan2(dx, dz)), state.pitch, 0))
    if not state.joints then return end
    -- Each leg swings about its pin until its wheel is on the ground; each wheel has turned
    -- by the ground it covered.
    local rest = math.asin(DROP / REACH)
    local roll = gone / WHEEL
    for name, h in pairs(high) do
        local front = string.sub(name, 1, 5) == "front"
        local tilt = math.rad(state.pitch) * (if front then -1 else 1) * ALONG
        local swing = rest - math.asin(clamp((DROP - (h - state.rides) + tilt) / REACH, -0.2, 0.98))
        local turn = if front then -swing else swing
        set(state.joints["leg_" .. name], "Bone", "qx", math.sin(turn / 2))
        set(state.joints["leg_" .. name], "Bone", "qw", math.cos(turn / 2))
        set(state.joints["wheel_" .. name], "Bone", "qx", math.sin((roll - turn) / 2))
        set(state.joints["wheel_" .. name], "Bone", "qw", math.cos((roll - turn) / 2))
    end
    -- Its lamp turns to the fox and the lantern as it comes by them, and bows a little.
    local to = ease((n - DRIVE - 96) / 70)
    local lx, ly, lz, lw = quat.turn(34 * to, 14 * to, 0)
    for key, value in pairs({ qx = lx, qy = ly, qz = lz, qw = lw }) do set(state.joints.lamp, "Bone", key, value) end
end

-- The closing words, a line after a line while the camera comes to rest.
local function card(n)
    for i, name in ipairs({ "card1", "card2", "card3", "card4" }) do  -- the last two are one sentence
        set(find(name), "Opacity", "alpha", ease((n - CARD + 46 - (math.min(i, 3) - 1) * 22) / 24))
    end
end

function on_scene(name)
    print("LIT", LIT, "CUT1", CUT1, "BONES", BONES, "WALK", WALK, "CUT2", CUT2, "DRIVE", DRIVE, "CARD", CARD, "END", END, "seconds", END / 60)
    state.n = 0
    rows()
end

function bone_at(name)
    local x, y, z = bone(state.fox, name)
    return x, y, z
end

function step(dt)
    local n = state.n + 1
    state.n = n
    camera(n)
    models(n)
    light(n)
    fox(n)
    skeleton(n)
    rover(n)
    headlamp(n)
    dressing(n)
    panel(n)
    card(n)
end
