-- Keepfall: a castle on a sea cliff at sundown, and a trebuchet across the water. Loose
-- stones at it and bring it down: every wall, tower, roof and house is a body of the
-- physics. Bring what stands under the mark on the bar and the castle is taken.

local castle = require("castle.luau")
local dress = require("dress.luau")

local CX, CZ = 0, -24 -- the castle's middle
local STONES = 10
local function goal() return if (state.level or 1) <= 1 then 0.6 else 0.5 end -- the part of the castle left standing when it is taken
local G = 9.81
local BEADS = 22
local RELOAD = 1.1 -- seconds between stones
-- Collider layers: rubble at rest (stones pass through it to what stands) and stones.
local RUBBLE, STONE = 4, 2

local CAM = { x = 4, y = 26, z = 74, tx = 0, ty = 10, tz = -24, fov = 27 }
-- On the title the camera stands low by the trebuchet, the castle across the water.
local TITLE = { x = -13, y = 17, z = 66, tx = -13, ty = 12, tz = -24, fov = 30 }

local function reset(mode, keep_score)
    state.mode = mode -- "title", "play", "taken", "end"
    state.level = state.level or tuning.start_level
    state.stones = STONES
    state.reload = 0
    if not keep_score then state.score = 0; state.shown = 0 end
    state.chain = 0
    state.best_chain = 0
    state.felled = 0
    state.moving = 0
    state.peak = 0
    state.shake = 0
    state.slow = 0
    state.hold = 0
    state.cx, state.cy = 0, 0.15
    state.recent = {}
    state.mode_t = 0
    state.thrown = 0
    state.say_t = 0
    state.look = { x = CAM.tx, y = CAM.ty, z = CAM.tz }
    state.carded = false
    state.last_throw = nil
    state.glide = 0
end

if state.mode == nil then
    reset("title")
end

local function text(name, words) set(find(name), "Text", "text", words) end
local function shown(name, on) set(find(name), "Node", "shown", on) end
local function grouped(n)
    local s = tostring(math.floor(n))
    local out = s:reverse():gsub("(%d%d%d)", "%1,"):reverse()
    return (out:gsub("^,", ""))
end
local function say(words, seconds)
    text("say", words)
    state.say_t = seconds or 1.6
    state.say_len = state.say_t
end

local function sling()
    local t = find("trebuchet")
    return get(t, "Transform", "x") + 0.5, get(t, "Transform", "y") + 8.5, get(t, "Transform", "z") - 1.0
end

local FW, FH = frame.size()
-- A frame narrower than it is tall (a phone held upright) sees the castle from further back,
-- and its words are laid out narrow. The frame is input taken as the game starts.
local NARROW = FW < FH * 1.1

-- Points rising from where a fall was, in the frame's units round its middle.
local function pop(words, x, y, z)
    local sx, sy, ahead = screen.project(find("camera"), x, y, z)
    if ahead <= 0 or #each("Pop") >= 6 then return end
    local px, py = sx * FW / 2, -sy * FH / 2
    spawn({ Transform = {}, Screen = {}, Node = { pointer = false, focus = false }, Anchor = { x = 0.5, y = 0.5, dx = px, dy = py },
        Text = { text = words, color = 0xffe2a8, layer = 6 }, Font = { style = "num" },
        Shadow = { color = 0x1a0c00, x = 0, y = -2, blur = 8 }, Opacity = { alpha = 1 }, Pop = { t = 0, x = px, y = py } })
end

local function pops(dt)
    if (state.pending or 0) > 0 and state.t_step - (state.popped or -99) >= 22 then
        local p = state.pend_at
        if state.say_t <= 0 or p.y < 14 then pop("+" .. grouped(state.pending), p.x, p.y, p.z) end
        state.pending = 0
        state.popped = state.t_step
    end
    for _, e in each("Pop") do
        local t = get(e, "Pop", "t") + dt
        set(e, "Pop", "t", t)
        local k = 1 - (1 - math.min(1, t / 0.9)) ^ 3
        set(e, "Anchor", "dy", get(e, "Pop", "y") + 70 * k)
        set(e, "Opacity", "alpha", if t < 0.6 then 1 else math.max(0, 1 - (t - 0.6) / 0.5))
        if t > 1.1 then despawn(e) end
    end
end

local function hud()
    -- The score counts up to what was won; the stones' number glows when one goes.
    local dt = 1 / 60
    state.shown = (state.shown or 0) + (state.score - (state.shown or 0)) * math.min(1, dt * 7)
    if math.abs(state.score - state.shown) < 1 then state.shown = state.score end
    text("score", grouped(state.shown + 0.5))
    local glow = math.clamp(1 - (state.mode_t - (state.last_throw or -9)) / 0.6, 0, 1)
    local function mixc(a, b, k)
        local r = math.floor(((a // 65536) % 256) * (1 - k) + ((b // 65536) % 256) * k)
        local g = math.floor(((a // 256) % 256) * (1 - k) + ((b // 256) % 256) * k)
        local bl = math.floor((a % 256) * (1 - k) + (b % 256) * k)
        return r * 65536 + g * 256 + bl
    end
    set(find("stones_n"), "Text", "color", mixc(0xfff6e8, 0xffa040, glow))
    text("stones_n", tostring(state.stones))
    for i = 1, STONES do
        local e = find("pip" .. i)
        if e then
            local whole = i <= state.stones
            set(e, "Shape", "kind", if whole then "disc" else "ring")
            set(e, "Shape", "color", if whole then 0xffc46a else 0x8a7a66)
        end
    end
    local standing = if state.total > 0 then 1 - state.felled / state.total else 1
    text("keep_l", "THE CASTLE STANDS  " .. math.floor(standing * 100 + 0.5) .. "%")
    state.bar = (state.bar or 1) + (standing - (state.bar or 1)) * 0.12
    set(find("bar"), "Node", "w", math.max(1, (if NARROW then 220 else 360) * state.bar))
    if state.chain >= 6 then
        text("chain", grouped(state.chain) .. " felled  \u{00D7}" .. castle.multiplier(state.chain))
    else
        text("chain", "")
    end
end

local function show_hud(on)
    for _, n in { "score", "chain", "stones_n", "stones_l", "pips", "keep_l", "bar_back", "bar", "bar_goal", "say", "hint" } do
        shown(n, on)
    end
end

local function card(kicker, title, line, go, figures)
    set(find("card"), "Anchor", "x", if figures or NARROW then 0.5 else 0.29)
    set(find("card"), "Anchor", "y", if NARROW and not figures then 0.62 else 0.56)
    set(find("card_line"), "Wrap", "w", if NARROW then 300 elseif figures then 640 else 480)
    if NARROW then
        set(find("card_title"), "Font", "style", if figures then "big" else "big")
        set(find("figs"), "Stack", "dir", "down")
        set(find("figs"), "Stack", "gap", 8)
    end
    text("card_kicker", kicker)
    text("card_title", title)
    text("card_line", line)
    text("go", go)
    shown("figs", figures ~= nil)
    if figures then
        text("fig_a_n", grouped(figures.chain))
        text("fig_b_n", grouped(figures.made))
        text("fig_c_n", grouped(figures.peak))
    end
    shown("card", true)
    state.card_t = 0
    shown("dim", true)
    shown("credits", true)
end

local function hide_card()
    shown("card", false)
    shown("dim", false)
    shown("credits", false)
end

function on_scene()
    local gy = dress.ground_y(CX, CZ)
    dress.setting(CX, gy, CZ)
    dress.town(CX, gy, CZ)
    state.total = 0
    for _, b in castle.plan(state.level, CX, gy, CZ) do
        local qx, qy, qz, qw = quat.turn(b.yaw, 0, 0)
        spawn({
            Transform = { x = b.x, y = b.y, z = b.z, qx = qx, qy = qy, qz = qz, qw = qw, sx = b.s, sy = b.s, sz = b.s },
            Mesh = if b.flag then { file = b.file, material = "cloth", p0 = b.x, p1 = b.z } else { file = b.file },
            Tint = { color = if b.flag then 0xffffff elseif string.find(b.file, "castle/", 1, true) then 0xd4dae6 else 0xffffff },
            Flag = if b.flag then {} else nil,
            Body = { damping = 0.05 },
            Collider = if b.box then { shape = "box", w = b.box[1], h = b.box[2], d = b.box[3], friction = 0.6, density = 1 } else { shape = "hull", friction = 0.6, density = 1 },
            Piece = { x0 = b.x, y0 = b.y, z0 = b.z, reach = 1.1, worth = b.worth },
        })
        state.total += 1
    end
    state.made = state.total
    -- Defenders on the front wall and the gatehouse: knights and soldiers of the Mini Characters.
    local wall_top = gy + 1.31 * castle.S + 0.95
    local n = 0
    for _, x in { -11, -7.5, -4, 4, 7.5, 11, -14, 14 } do
        n += 1
        local z = CZ + 4 * castle.S + (if math.abs(x) > 12 then -4 else 0)
        local who = if n % 3 == 0 then "art/folk/character-knight.glb" else "art/folk/character-soldier.glb"
        spawn({ name = "def" .. n, Transform = { x = CX + x, y = wall_top, z = z },
            Body = { fixed = true, damping = 0.1 }, Collider = { shape = "capsule", w = 0.7, h = 1.8, density = 0.8, friction = 0.9 },
            Defender = { mode = 0, t = 0 } })
        spawn({ name = "defm" .. n, Parent = { of = "def" .. n }, Transform = { y = -0.9, sx = 2.2, sy = 2.2, sz = 2.2 },
            Mesh = { file = who }, Pose = { clip = if n % 2 == 0 then "idle" else "holding-both", time = n * 0.37, fade = 0.15 } })
        state.made += 1
    end
    for i = 1, BEADS do
        spawn({
            name = "bead" .. i,
            Transform = { y = -90, sx = 0.38, sy = 0.38, sz = 0.38 },
            Mesh = { file = "sphere", tint = 0xffe0b0, cast = false, blend = "add" },
            Emission = { color = 0xffb860, strength = 2.2 },
        })
    end
    set(find("bar_goal"), "Anchor", "x", goal())
    for i = 1, STONES do
        spawn({ name = "pip" .. i, Transform = {}, Screen = {}, Node = { parent = "pips", order = i, w = 11, h = 11, pointer = false, focus = false },
            Shape = { kind = "disc", w = 11, h = 11, width = 1.6, color = 0xffc46a, layer = 6 } })
    end
    if NARROW then
        set(find("pips"), "Anchor", "dy", -100)
        set(find("stones_l"), "Text", "text", "")
        set(find("keep_l"), "Anchor", "dy", -130)
        set(find("bar_back"), "Anchor", "dy", -160)
        set(find("bar_back"), "Node", "w", 220)
        set(find("chain"), "Anchor", "dy", -190)
        set(find("chain"), "Anchor", "x", 0.5)
        set(find("chain"), "Anchor", "dx", 0)
        set(find("say"), "Anchor", "dy", -230)
        set(find("hint"), "Wrap", "w", 300)
        set(find("credits"), "Wrap", "w", 320)
    end
    text("credits", "Art and sounds: Kenney  \u{00B7}  waves: jasinski  \u{00B7}  type: Fraunces  \u{00B7}  Made with Coldwave")
    -- Each castle taken brings the evening on: the sun lower, the lamps lit.
    local level = state.level or 1
    set(find("sky"), "Sky", "time", 17.0 + 0.5 * math.min(level - 1, 3))
    for _, e in each("Lamp") do set(e, "Emission", "strength", if level >= 2 then 3 else 0) end
    hud()
    show_hud(state.mode == "play")
    if state.mode == "title" then
        card("A SIEGE AT SUNDOWN", "Keepfall", "The castle on the cliff has " .. grouped(state.total) .. " stones, walls and roofs, and every one of them is a body of the physics. Bring it down before the light goes.", "Lay siege", nil)
    else
        hide_card()
    end
end

-- Where the pointer's ray meets what stands (or the land), and the stone's flight there.
local function aim()
    local ox, oy, oz, dx, dy, dz = screen.ray(find("camera"), state.cx, -state.cy)
    local hit = physics.raycast(ox, oy, oz, dx, dy, dz, 400, 65535 - STONE - RUBBLE)
    local tx, ty, tz
    if hit then
        tx, ty, tz = hit.x, hit.y, hit.z
    else
        tx, ty, tz = ox + dx * 120, oy + dy * 120, oz + dz * 120
    end
    local sx, sy, sz = sling()
    local ex, ey, ez = tx - sx, ty - sy, tz - sz
    local far = math.sqrt(ex * ex + ez * ez)
    local t = math.clamp(far / 34, 1.2, 3.2)
    return tx, ty, tz, sx, sy, sz, ex / t, ey / t + 0.5 * G * t, ez / t, t
end

local function draw_arc(on)
    if not on then
        for i = 1, BEADS do place(find("bead" .. i), 0, -90, 0, 0, 0, 0, 1) end
        place(find("mark"), 0, -90, 0, 0, 0, 0, 1)
        return
    end
    local tx, ty, tz, sx, sy, sz, vx, vy, vz, t = aim()
    local drift = (state.t_step % 20) / 20
    for i = 1, BEADS do
        local f = (i - 1 + drift) / BEADS
        local u = f * t
        place(find("bead" .. i), sx + vx * u, sy + vy * u - 0.5 * G * u * u, sz + vz * u, 0, 0, 0, 1)
    end
    place(find("mark"), tx, ty, tz, 0, 0, 0, 1)
    local pulse = 1.2 + 0.25 * math.sin(state.t * 7)
    set(find("mark"), "Transform", "sx", pulse)
    set(find("mark"), "Transform", "sy", pulse)
    set(find("mark"), "Transform", "sz", pulse)
end

local function throw()
    local tx, ty, tz, sx, sy, sz, vx, vy, vz = aim()
    spawn({
        Transform = { x = sx, y = sy, z = sz, sx = 1.5, sy = 1.5, sz = 1.5 },
        Mesh = { file = "sphere", tint = 0x3a2a20, roughness = 0.9, cast = false },
        Emission = { color = 0xff7a28, strength = 2.4 },
        -- Its light casts no shadow: a point light's six shadow faces over hundreds of falling
        -- bodies cost a browser up to 20 ms a frame in the biggest falls (measured, WebGPU).
        Light = { kind = "point", color = 0xff9840, energy = 14, range = 22 },
        Body = { vx = vx, vy = vy, vz = vz, bullet = true, spin_x = -400 },
        Collider = { shape = "sphere", w = 1, h = 1, d = 1, density = 40, friction = 0.5, layer = STONE, mask = 65535 - RUBBLE },
        Stone = { age = 0, speed = math.sqrt(vx * vx + vy * vy + vz * vz) },
    })
    state.stones -= 1
    state.made += 1
    state.reload = RELOAD
    state.chain = 0
    state.thrown += 1
    state.arm_t = 0
    state.last_throw = state.mode_t
    sound.play("sounds/creak1.ogg", { volume = 0.7, vary = 0.08 })
    sound.play("sounds/cloth2.ogg", { volume = 0.6, vary = 0.1 })
    text("hint", "")
end

local SPECKS, SPAN = 3600, 72
local function emit_some(emitter, n)
    local counts, steps = state.speck_n or {}, state.speck_at or {}
    state.speck_n, state.speck_at = counts, steps
    local now = state.t_step
    local slot = now % SPAN + 1
    if steps[slot] ~= now then steps[slot], counts[slot] = now, 0 end
    local sum = 0
    for i = 1, SPAN do
        if steps[i] and now - steps[i] < SPAN then sum += counts[i] end
    end
    n = math.min(n, SPECKS - sum)
    if n > 0 then
        emit(emitter, n)
        counts[slot] += n
    end
end

local function burst(name, x, y, z, n)
    local e = find(name)
    place(e, x, y, z, 0, 0, 0, 1)
    emit_some(e, n)
end

-- A stone's blow: what stands within BLAST of where it struck is thrown away from it and
-- onwards along the stone's flight, the nearer the harder.
local BLAST, PUNCH = 7.0, 14.0
function blast(x, y, z, vx, vy, vz)
    local sp = math.sqrt(vx * vx + vy * vy + vz * vz) + 0.001
    local hits = 0
    for _, e in physics.overlap(x, y, z, BLAST * 2, BLAST * 2, BLAST * 2) do
        if has(e, "Piece") and get(e, "Body", "kind") == "dynamic" then
            local ex, ey, ez = get(e, "Transform", "x"), get(e, "Transform", "y"), get(e, "Transform", "z")
            local dx, dy, dz = ex - x, ey - y, ez - z
            local d = math.sqrt(dx * dx + dy * dy + dz * dz)
            if d < BLAST then
                local m = physics.mass(e) or 0
                local k = (1 - d / BLAST) * PUNCH * m
                local inv = 1 / math.max(d, 0.3)
                physics.impulse(e, (dx * inv * 0.6 + vx / sp * 0.7) * k, (dy * inv * 0.4 + 0.35) * k, (dz * inv * 0.6 + vz / sp * 0.7) * k)
            end
        end
    end
end

-- Stones in flight: their smoke and fire, the blow when they strike, their end.
local function fly(dt)
    for _, s in each("Stone") do
        local age = get(s, "Stone", "age") + dt
        set(s, "Stone", "age", age)
        local vx, vy, vz = get(s, "Body", "vx"), get(s, "Body", "vy"), get(s, "Body", "vz")
        local speed = math.sqrt(vx * vx + vy * vy + vz * vz)
        local before = get(s, "Stone", "speed")
        set(s, "Stone", "speed", speed)
        local x, y, z = get(s, "Transform", "x"), get(s, "Transform", "y"), get(s, "Transform", "z")
        if speed > 8 then
            burst("trail", x, y, z, 2)
            burst("embers", x, y, z, 1)
        end
        local lost = before - speed
        if lost > 3.5 and (get(s, "Stone", "burst") == 0 or lost > 7) then
            local k = math.min(1, lost / 24 + (if get(s, "Stone", "burst") == 0 then 0.4 else 0))
            state.shake = math.max(state.shake, 0.25 + 0.5 * k)
            state.hold = math.max(state.hold, if lost > 16 then 4 else 2)
            burst("sparks", x, y, z, math.floor(20 + 40 * k))
            burst("chips", x, y, z, math.floor(16 + 30 * k))
            burst("dust", x, y, z, math.floor(6 + 10 * k))
            sound.play("sounds/impactPunch_heavy_000.ogg", { volume = 0.6 + 0.4 * k, vary = 0.1 })
            sound.play("sounds/impactMining_000.ogg", { volume = 0.5 + 0.5 * k, vary = 0.12 })
            spawn({ Transform = { x = x, y = y + 1, z = z }, Light = { kind = "point", color = 0xffb060, energy = 40 * k + 10, range = 18 }, Flash = { age = 0, energy = 40 * k + 10 } })
            if get(s, "Stone", "burst") == 0 then
                set(s, "Stone", "burst", 1)
                spawn({ Transform = { x = x, y = y, z = z, sx = 1, sy = 0.25, sz = 1 },
                    Mesh = { file = "sphere", tint = 0xffc080, blend = "add", cast = false },
                    Emission = { color = 0xff9040, strength = 2.5 }, Opacity = { alpha = 1 }, Ring = { age = 0 } })
                blast(x, y, z, vx, vy, vz)
                scare(x, z)
            end
        end
        if y < -0.5 and get(s, "Stone", "wet") == 0 then
            set(s, "Stone", "wet", 1)
            burst("splash", x, 0.2, z, 30)
            sound.play("sounds/impactSoft_heavy_001.ogg", { volume = 0.6, vary = 0.1 })
        end
        if age > 4 then
            local fade = math.max(0, 1 - (age - 4) / 1.5)
            set(s, "Light", "energy", 14 * fade)
            set(s, "Emission", "strength", 2.4 * fade)
            if age > 5.5 then despawn(s) end
        end
    end
    for _, r in each("Ring") do
        local a = get(r, "Ring", "age") + dt
        set(r, "Ring", "age", a)
        local k = 1 - (1 - math.min(1, a / 0.45)) ^ 2
        set(r, "Transform", "sx", 1 + 15 * k); set(r, "Transform", "sz", 1 + 15 * k); set(r, "Transform", "sy", 0.25 + 1.2 * k)
        set(r, "Opacity", "alpha", math.max(0, 1 - a / 0.45))
        if a > 0.45 then despawn(r) end
    end
    for _, f in each("Flash") do
        local a = get(f, "Flash", "age") + dt
        set(f, "Flash", "age", a)
        set(f, "Light", "energy", get(f, "Flash", "energy") * math.max(0, 1 - a / 0.35))
        if a > 0.35 then despawn(f) end
    end
end

-- A piece moved from where it was laid by more than its reach has fallen. Fallen pieces
-- that come to rest leave the moving bodies (static rubble on a layer stones pass).
local function falls(dt)
    local ids, xs, ys, zs, x0, y0, z0, reach, down, vx, vy, vz, still = each("Piece",
        { "Transform.x", "Transform.y", "Transform.z", "Piece.x0", "Piece.y0", "Piece.z0", "Piece.reach", "Piece.down",
          "Body.vx", "Body.vy", "Body.vz", "Piece.still" })
    local n, moving, frozen = 0, 0, 0
    local mx, my, mz = 0, 0, 0
    for i = 1, #ids do
        local p = (i - 1) * 8
        local d = buffer.readf64(down, p)
        local a, b, c = buffer.readf64(vx, p), buffer.readf64(vy, p), buffer.readf64(vz, p)
        local sp = a * a + b * b + c * c
        if sp > 0.25 then moving += 1 end
        if d == 1 then
            if sp < 1.0 then
                local t = buffer.readf64(still, p) + dt * 3
                if t > 0.8 and frozen < 80 then
                    set(ids[i], "Body", "kind", "static")
                    set(ids[i], "Collider", "layer", RUBBLE)
                    set(ids[i], "Collider", "mask", 65535 - STONE)
                    set(ids[i], "Piece", "down", 2)
                    frozen += 1
                else
                    set(ids[i], "Piece", "still", t)
                end
            end
        elseif d == 0 then
            local dx = buffer.readf64(xs, p) - buffer.readf64(x0, p)
            local dy = buffer.readf64(ys, p) - buffer.readf64(y0, p)
            local dz = buffer.readf64(zs, p) - buffer.readf64(z0, p)
            local r = buffer.readf64(reach, p)
            if dx * dx + dy * dy + dz * dz > r * r then
                set(ids[i], "Piece", "down", 1)
                n += 1
                mx += buffer.readf64(xs, p); my += buffer.readf64(ys, p); mz += buffer.readf64(zs, p)
            end
        end
    end
    state.moving = moving
    state.peak = math.max(state.peak, moving)
    if n > 0 and state.mode == "play" then
        state.felled += n
        state.chain += n
        state.best_chain = math.max(state.best_chain, state.chain)
        state.score += 10 * castle.multiplier(state.chain) * n
        table.insert(state.recent, { step = state.t_step, n = n, x = mx / n, y = my / n, z = mz / n })
        burst("dust", mx / n, my / n, mz / n, math.min(24, 3 + n * 2))
        -- Points gathered over a third of a second rise as one number from where they fell.
        state.pending = (state.pending or 0) + 10 * castle.multiplier(state.chain) * n
        state.pend_at = { x = mx / n, y = my / n + 3, z = mz / n }
        if n >= 2 and state.t_step - (state.crumbled or 0) >= 6 then
            state.crumbled = state.t_step
            sound.play(if state.t_step % 2 == 0 then "sounds/impactWood_heavy_001.ogg" else "sounds/impactMining_003.ogg", { volume = math.min(0.8, 0.25 + n / 20), vary = 0.15 })
        end
    end
end

-- The great fall: many pieces down within a second is the moment. Time slows, the camera
-- leans in to frame it, and the ground answers.
local function moment()
    local sum, cx, cy, cz = 0, 0, 0, 0
    local keep = {}
    for _, r in state.recent do
        if state.t_step - r.step < 40 then
            table.insert(keep, r)
            sum += r.n
            cx += r.x * r.n; cy += r.y * r.n; cz += r.z * r.n
        end
    end
    state.recent = keep
    if sum >= 24 and state.slow <= 0 and state.t_step - (state.last_moment or -999) > 400 then
        state.last_moment = state.t_step
        state.slow = 80
        state.focus = { x = cx / sum, y = cy / sum, z = cz / sum }
        state.shake = math.max(state.shake, 0.9)
        sound.play("sounds/explosionCrunch_000.ogg", { volume = 0.8 })
        sound.play("sounds/lowFrequency_explosion_000.ogg", { volume = 0.9 })
        say("WHAT A FALL", 2.0)
    end
end

local function camera(dt)
    local c = find("camera")
    local t = state.t
    -- From the title's pose to the siege's: a glide of two seconds once play starts.
    local k = if state.mode == "title" then 0 else math.min(1, (state.glide or 0) / 2.2)
    k = k * k * (3 - 2 * k)
    state.glide = (state.glide or 0) + dt
    local function mix(a, b) return a + (b - a) * k end
    -- The camera breathes: a slow drift, more on the title.
    local drift = mix(1, 0.35)
    local x = mix(TITLE.x, CAM.x) + math.sin(t * 0.13) * 2.0 * drift
    local y = mix(TITLE.y, CAM.y) + math.sin(t * 0.21) * 0.6 * drift
    local z = mix(TITLE.z, CAM.z) + math.cos(t * 0.11) * 1.2 * drift
    local want = { x = mix(TITLE.tx, CAM.tx), y = mix(TITLE.ty, CAM.ty), z = mix(TITLE.tz, CAM.tz) }
    local fov = mix(TITLE.fov, CAM.fov)
    if NARROW then
        fov = mix(62, 50)
        y += mix(2, 4)
        z += mix(6, 4)
    end
    if state.slow > 0 and state.focus then
        local f = math.min(1, (80 - state.slow) / 20) * math.min(1, state.slow / 20)
        want.x += (state.focus.x - want.x) * 0.6 * f
        want.y += (state.focus.y - want.y) * 0.6 * f
        want.z += (state.focus.z - want.z) * 0.6 * f
        fov -= 7 * f
    end
    local L = state.look
    local e = if k < 1 then 1 else math.min(1, dt * 3)
    L.x += (want.x - L.x) * e
    L.y += (want.y - L.y) * e
    L.z += (want.z - L.z) * e
    local sh = state.shake
    if sh > 0 then
        x += math.sin(t * 61) * sh * 0.35
        y += math.sin(t * 53 + 1) * sh * 0.35
        state.shake = math.max(0, sh - dt * 2.2)
    end
    local qx, qy, qz, qw = quat.look(x - L.x, y - L.y, z - L.z)
    place(c, x, y, z, qx, qy, qz, qw)
    set(c, "Camera", "fov", fov)
end

-- The trebuchet's arm: thrown over in a quarter second when a stone goes, settling back after.
local function arm(dt)
    local a = find("treb_arm")
    local t = (state.arm_t or 9) + dt
    state.arm_t = t
    local ang
    if t < 0.28 then
        local f = t / 0.28
        ang = -150 * f * f
    elseif t < 2.2 then
        local f = (t - 0.28) / 1.92
        ang = -150 * (1 - f) + math.sin(f * 9) * 12 * (1 - f)
    else
        ang = 0
    end
    local qx, qy, qz, qw = quat.turn(90, 0, ang)
    set(a, "Transform", "qx", qx); set(a, "Transform", "qy", qy); set(a, "Transform", "qz", qz); set(a, "Transform", "qw", qw)
end

-- Defenders: they stand their wall, run from a blow that lands near, fall with what falls.
local function defenders(dt)
    for i = 1, 8 do
        local e = find("def" .. i)
        if e then
            local m = find("defm" .. i)
            local mode, t = get(e, "Defender", "mode"), get(e, "Defender", "t") + dt
            set(e, "Defender", "t", t)
            local vy = get(e, "Body", "vy")
            if mode < 2 and vy < -4 then
                set(e, "Defender", "mode", 2); set(e, "Defender", "t", 0)
                set(e, "Body", "fixed", false)
                set(m, "Pose", "clip", "fall")
            elseif mode == 1 and t > 1.4 then
                set(e, "Defender", "mode", 0)
                set(m, "Pose", "clip", "idle")
            elseif mode == 2 and t > 0.6 and math.abs(vy) < 0.5 then
                set(e, "Defender", "mode", 3)
                set(m, "Pose", "clip", "die")
            end
        end
    end
end

-- A blow near a defender who stands sets him running from it.
function scare(x, z)
    for i = 1, 8 do
        local e = find("def" .. i)
        if e and get(e, "Defender", "mode") == 0 then
            local dx, dz = get(e, "Transform", "x") - x, get(e, "Transform", "z") - z
            local d = math.sqrt(dx * dx + dz * dz)
            if d < 12 then
                set(e, "Defender", "mode", 1); set(e, "Defender", "t", 0)
                local s = if dx >= 0 then 1 else -1
                set(e, "Body", "vx", s * 3.2)
                local qx, qy, qz, qw = quat.turn(s * 90, 0, 0)
                set(e, "Transform", "qx", qx); set(e, "Transform", "qy", qy); set(e, "Transform", "qz", qz); set(e, "Transform", "qw", qw)
                set(find("defm" .. i), "Pose", "clip", "sprint")
            end
        end
    end
end

local function living(dt)
    -- The sea on the rocks below: a wave every three seconds or so, now left, now right.
    local n = state.t_step % 197
    if n == 0 then
        local w = (state.t_step // 197) % 4 + 1
        sound.play("sounds/wave_" .. w .. ".ogg", { volume = 0.22, x = if w % 2 == 0 then -30 else 30 })
    end
    -- A flag's cloth swings about its pole wherever the pole now is.
    for _, f in each("Flag") do
        set(f, "Mesh", "p0", get(f, "Transform", "x"))
        set(f, "Mesh", "p1", get(f, "Transform", "z"))
    end
    -- The sea's swell, the wind in the flags, chimney smoke.
    set(find("sea"), "Material", "p0", state.t)
    set(find("wind"), "Material", "p0", state.t)
    if state.t_step % 9 == 0 then
        for _, e in each("Chimney") do
            burst("smoke", get(e, "Transform", "x"), get(e, "Transform", "y") + 2.4, get(e, "Transform", "z"), 1)
        end
    end
    for _, e in each("Wave") do
        local ph = get(e, "Wave", "phase")
        set(e, "Transform", "y", -0.4 + math.sin(state.t * 0.9 + ph) * 0.25 * get(e, "Wave", "amp"))
    end
end

function step(dt)
    state.t_step = (state.t_step or 0) + 1
    state.t = (state.t or 0) + dt
    state.mode_t += dt
    local px, py = input.get("aim_x"), input.get("aim_y")
    if px ~= 0 or py ~= 0 then state.cx, state.cy = px, py end

    -- Hit-stop and slow motion hold the physics for a step now and then.
    if state.hold > 0 then
        state.hold -= 1
        physics.pause(true)
    elseif state.slow > 0 then
        state.slow -= 1
        physics.pause(state.slow % 2 == 1)
    else
        physics.pause(false)
    end

    living(dt)
    arm(dt)
    defenders(dt)
    if state.mode == "title" then
        for _ in events("go") do
            reset("play")
            hide_card()
            show_hud(true)
            text("hint", "Point at the castle, and click to loose a stone")
            sound.play("sounds/maximize_006.ogg", { volume = 0.6 })
        end
    elseif state.mode == "play" then
        state.reload = math.max(0, state.reload - dt)
        draw_arc(state.stones > 0 and state.mode_t > 2.2)
        if input.just_pressed("throw") and state.stones > 0 and state.reload <= 0 and state.mode_t > 2.3 then
            throw()
        end
        local standing = 1 - state.felled / math.max(1, state.total)
        if standing <= goal() and state.mode == "play" then
            state.mode = "taken"
            state.mode_t = 0
            say("THE CASTLE IS TAKEN", 3)
            sound.play("sounds/confirmation_002.ogg", { volume = 0.7 })
        elseif state.stones == 0 and state.mode_t - (state.last_throw or 0) > 6 then
            state.mode = "end"
            state.mode_t = 0
        end
    elseif state.mode == "taken" or state.mode == "end" then
        draw_arc(false)
        if state.mode_t > 3 and not state.carded then
            state.carded = true
            show_hud(false)
            card(if state.mode == "taken" then "THE CASTLE IS TAKEN" else "THE LIGHT IS GONE", grouped(state.score), "", if state.mode == "taken" then "The next castle" else "Play again",
                { chain = state.best_chain, made = state.made, peak = state.peak })
        end
        for _ in events("go") do
            local taken = state.mode == "taken"
            state.level = if taken then state.level + 1 else 1
            reset("play", taken)
            scene.load("coast.toml")
        end
    end
    fly(dt)
    if state.t_step % 2 == 0 then falls(dt * 2) end
    moment()
    camera(dt)
    pops(dt)
    if state.say_t > 0 then
        state.say_t -= dt
        local age = (state.say_len or 1) - state.say_t
        set(find("say"), "Opacity", "alpha", math.min(1, age / 0.15, state.say_t / 0.4))
        set(find("say"), "Anchor", "dy", -96 - 14 * math.max(0, 1 - age / 0.25))
        if state.say_t <= 0 then text("say", "") end
    end
    -- A card comes in: it fades up and rises into place.
    if state.card_t then
        state.card_t += dt
        local k = math.min(1, state.card_t / 0.6)
        k = 1 - (1 - k) ^ 3
        set(find("card"), "Opacity", "alpha", k)
        set(find("card"), "Anchor", "dy", -24 * (1 - k))
        if state.card_t > 0.6 then state.card_t = nil end
    end
    hud()
end
