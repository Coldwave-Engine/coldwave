-- The Last Lamplighter. The whole game: the lamplighter, what comes for his light, the
-- Dusk, the pickups, the screens.
--
-- Positions are world units in the 320 by 180 yard, y up; the camera shows it at three times
-- its size. What must survive a step is in `state`; entities are only what is drawn.
-- Each scene says what it is with a `Place`; `on_scene` fills it.

-- Every sound but the music, at a level where the loudest moment of a game (a volley of
-- pops over the bolts) is still under what can be played. `frost test` warns of a recorded
-- game that goes over. A settings screen would write this from a slider.
sound.effects(0.6)

-- Change these while the game runs: a reload keeps the world and `state`.
local TUNING = {
    walk = 66, -- the lamplighter, units a second
    bolt_speed = 230,
    fire_every = 9, -- steps between bolts
    rapid_every = 5,
    power_steps = 480, -- how long a pickup's gift lasts
    hero_hp = 5,
    moth_speed = 26,
    wisp_speed = 42,
    ram_walk = 22,
    ram_dash = 170,
    boss_hp = 110,
    drop_chance = 0.14,
}

local LEFT, RIGHT, BOTTOM, TOP = 12, 308, 12, 160 -- where things may stand
local THINGS, GLOW, BOLT = "art/things.png", "art/glow.png", "art/bolt.png"
local GOLD, RED, PALE, COLD, VIOLET = 0xfbe6b8, 0xf2364b, 0xeceae6, 0x6f8da6, 0x7a5896

-- What comes in each wave of the yard: m a moth, w a wisp, r a ram, in order.
local WAVES = {
    "mmmmmmmmmmmm",
    "mmwmmwmmwmwmmwmw",
    "mmwrmwmmwrwmmwrmw",
    "mwmrwmwmrwmwrmwmwrmwmw",
}
local KINDS = {
    m = { name = "Moth", hp = 1, r = 6, score = 50, sx = 0, sy = 16, w = 16, h = 12, shade = COLD },
    w = { name = "Wisp", hp = 2, r = 5, score = 100, sx = 32, sy = 16, w = 12, h = 12, shade = RED },
    r = { name = "Ram", hp = 8, r = 8, score = 250, sx = 56, sy = 16, w = 16, h = 16, shade = VIOLET },
}

-- Small things -------------------------------------------------------------------------

local function place(e, x, y)
    set(e, "Transform", "x", x)
    set(e, "Transform", "y", y)
end

local function round(value)
    return math.floor(value + 0.5)
end

local function clamp(value, low, high)
    return math.max(low, math.min(high, value))
end

-- How far it is from one point to another, and the way there as a step of length 1.
local function toward(x, y, to_x, to_y)
    local dx, dy = to_x - x, to_y - y
    local far = math.sqrt(dx * dx + dy * dy)
    if far < 0.001 then
        return 0, 1, 0
    end
    return far, dx / far, dy / far
end

-- Writes a text of the scene, only when it changed; `y` nil leaves it where it is.
local function say(name, text, y)
    local key = text .. "@" .. tostring(y)
    if state.said[name] == key then
        return
    end
    state.said[name] = key
    local e = find(name)
    set(e, "Text", "text", text)
    if y then
        set(e, "Transform", "y", if text == "" then -2000 else y)
    end
end

local function shake(steps)
    state.shake = math.max(state.shake, steps)
end

-- Light and dust --------------------------------------------------------------------------

-- A burst of light that swells and fades: drawn with Blend, so it only brightens.
local function puff(x, y, size, color, life)
    if #state.puffs >= 40 then
        return
    end
    local e = spawn("Glow", {
        Transform = { x = x, y = y },
        Sprite = { image = GLOW, w = size, h = size, tint = color, layer = 8 },
        Blend = {},
        Opacity = { alpha = 1 },
    })
    table.insert(state.puffs, { e = e, life = life, of = life, size = size })
end

-- A spark that flies and fades.
local function bit(x, y, vx, vy, life, color)
    if #state.bits >= 70 then
        return
    end
    local e = spawn("Speck", {
        Transform = { x = x, y = y },
        Rect = { w = 2, h = 2, color = color, layer = 7 },
        Blend = {},
        Opacity = { alpha = 1 },
    })
    table.insert(state.bits, { e = e, x = x, y = y, vx = vx, vy = vy, life = life, of = life })
end

local function burst(x, y, count, speed, color)
    for _ = 1, count do
        local turn = math.random() * 6.2832
        local fast = speed * (0.35 + math.random() * 0.65)
        bit(x, y, math.cos(turn) * fast, math.sin(turn) * fast, 12 + math.random(14), color)
    end
end

local function clear(list)
    for _, item in list do
        despawn(item.e)
    end
end

-- The lamplighter ---------------------------------------------------------------------------

local function new_hero(x, y, hp)
    local body = spawn("Hero", {
        name = "hero",
        Transform = { x = x, y = y },
        Sprite = { image = THINGS, src_w = 16, src_h = 16, layer = 5 },
        Opacity = { alpha = 1 },
    })
    -- The barrel is held by its back end and turned toward the pointer.
    local barrel = spawn("Barrel", {
        name = "barrel",
        Transform = { x = x, y = y },
        Sprite = { image = THINGS, src_x = 16, src_y = 0, src_w = 16, src_h = 6, layer = 6 },
        Pivot = { x = -6 },
        Rotation = { angle = 90 },
        Opacity = { alpha = 1 },
    })
    local halo = spawn("Glow", {
        name = "halo",
        Transform = { x = x, y = y },
        Sprite = { image = GLOW, w = 110, h = 110, tint = 0xd9b98a, layer = 1 },
        Blend = {},
        Opacity = { alpha = 0.45 },
    })
    state.hero = { e = body, barrel = barrel, halo = halo, x = x, y = y, hp = hp, safe = 60, cool = 0, rapid = 0, spread = 0, aim = 90, flash = 0 }
    state.hearts = {}
    for at = 1, TUNING.hero_hp do
        state.hearts[at] = spawn("Heart", "Screen", {
            Transform = { x = 46 + at * 28, y = 514 },
            Sprite = { image = THINGS, src_x = 48, src_y = 0, src_w = 8, src_h = 8, w = 24, h = 24, layer = 20 },
        })
    end
end

local function fire(hero)
    local function bolt(angle)
        local dx, dy = math.cos(math.rad(angle)), math.sin(math.rad(angle))
        local x, y = hero.x + dx * 12, hero.y + dy * 12
        local e = spawn("Bolt", {
            Transform = { x = x, y = y },
            Sprite = { image = BOLT, layer = 6 },
            Rotation = { angle = angle },
            Blend = {},
        })
        table.insert(state.bolts, { e = e, x = x, y = y, vx = dx * TUNING.bolt_speed / 60, vy = dy * TUNING.bolt_speed / 60, life = 80 })
    end
    bolt(hero.aim)
    if hero.spread > 0 then
        bolt(hero.aim + 13)
        bolt(hero.aim - 13)
    end
    hero.cool = if hero.rapid > 0 then TUNING.rapid_every else TUNING.fire_every
    hero.flash = 3
    sound.play("sounds/shot.wav", { volume = 0.45, pitch = if hero.rapid > 0 then 1.25 else 1 })
end

local function hurt()
    local hero = state.hero
    if hero.safe > 0 or state.mode ~= "play" then
        return
    end
    hero.hp -= 1
    hero.safe = 75
    shake(14)
    state.flash = 14
    burst(hero.x, hero.y, 12, 110, RED)
    puff(hero.x, hero.y, 70, RED, 12)
    if hero.hp <= 0 then
        state.mode, state.wait = "over", 0
        state.best = math.max(state.best, state.score)
        music.stop()
        sound.play("sounds/over.wav")
        puff(hero.x, hero.y, 160, GOLD, 30)
        burst(hero.x, hero.y, 30, 160, GOLD)
    else
        sound.play("sounds/hurt.wav")
    end
end

local function move_hero(dt)
    local hero = state.hero
    local mx, my = clamp(input.get("move_x"), -1, 1), clamp(input.get("move_y"), -1, 1)
    local long = math.sqrt(mx * mx + my * my)
    if long > 1 then
        mx, my = mx / long, my / long
    end
    hero.x = clamp(hero.x + mx * TUNING.walk * dt, LEFT + 6, RIGHT - 6)
    hero.y = clamp(hero.y + my * TUNING.walk * dt, BOTTOM + 6, TOP - 6)

    -- The pointer is two axes across the frame; the frame shows the yard whole.
    local ax = (input.get("aim_x") + 1) / 2 * 320
    local ay = (input.get("aim_y") + 1) / 2 * 180
    state.aim_x, state.aim_y = ax, ay
    if math.abs(ax - hero.x) + math.abs(ay - hero.y) > 2 then
        hero.aim = math.deg(math.atan2(ay - hero.y, ax - hero.x))
    end

    hero.cool = math.max(0, hero.cool - 1)
    hero.safe = math.max(0, hero.safe - 1)
    hero.rapid = math.max(0, hero.rapid - 1)
    hero.spread = math.max(0, hero.spread - 1)
    hero.flash = math.max(0, hero.flash - 1)
    if input.held("fire") and hero.cool == 0 then
        fire(hero)
    end
end

-- Foes ------------------------------------------------------------------------------------

local function new_foe(letter, x, y)
    local kind = KINDS[letter]
    local e = spawn(kind.name, {
        Transform = { x = x, y = y },
        Sprite = { image = THINGS, src_x = kind.sx, src_y = kind.sy, src_w = kind.w, src_h = kind.h, layer = 4 },
        Rotation = {},
    })
    table.insert(state.foes, {
        e = e, kind = letter, x = x, y = y, hp = kind.hp, r = kind.r,
        t = math.random(0, 60), hit = 0, act = "walk", left = 0, dx = 0, dy = 0, turn = 0,
    })
    puff(x, y, 40, kind.shade, 10)
end

-- A place on the edge of the yard, away from the lamplighter.
local function edge()
    local x, y = 0, 0
    for _ = 1, 5 do
        local side = math.random(4)
        if side == 1 then
            x, y = LEFT + 4, math.random(BOTTOM + 10, TOP - 10)
        elseif side == 2 then
            x, y = RIGHT - 4, math.random(BOTTOM + 10, TOP - 10)
        elseif side == 3 then
            x, y = math.random(LEFT + 10, RIGHT - 10), BOTTOM + 4
        else
            x, y = math.random(LEFT + 10, RIGHT - 10), TOP - 4
        end
        if math.abs(x - state.hero.x) + math.abs(y - state.hero.y) > 110 then
            break
        end
    end
    return x, y
end

local function drop(x, y, kind)
    if #state.picks >= 3 then
        return
    end
    local e = spawn("Pickup", {
        Transform = { x = x, y = y },
        Sprite = { image = THINGS, src_x = 64 + (kind - 1) * 12, src_y = 0, src_w = 10, src_h = 10, layer = 3 },
        Opacity = { alpha = 1 },
    })
    table.insert(state.picks, { e = e, x = x, y = y, kind = kind, life = 600 })
end

local function kill(foe)
    local kind = KINDS[foe.kind]
    state.score += kind.score
    state.kills += 1
    sound.play("sounds/pop.wav", { volume = 0.7, pitch = if foe.kind == "r" then 0.7 elseif foe.kind == "w" then 1.3 else 1 })
    puff(foe.x, foe.y, foe.r * 9, kind.shade, 14)
    burst(foe.x, foe.y, 9, 90, kind.shade)
    if foe.kind == "r" then
        shake(6)
    end
    if math.random() < TUNING.drop_chance then
        -- A heart when one is missing, else one of the two gifts.
        local want = if state.hero.hp < TUNING.hero_hp and math.random() < 0.5 then 1 else math.random(2, 3)
        drop(foe.x, foe.y, want)
    end
    despawn(foe.e)
end

local function move_foes(dt)
    local hero = state.hero
    for at = #state.foes, 1, -1 do
        local foe = state.foes[at]
        foe.t += 1
        foe.hit = math.max(0, foe.hit - 1)
        local far, dx, dy = toward(foe.x, foe.y, hero.x, hero.y)
        local frame = 0
        if foe.kind == "m" then
            -- A moth comes straight on, swaying a little.
            local sway = math.sin(foe.t * 0.12) * 0.5
            foe.x += (dx - dy * sway) * TUNING.moth_speed * dt
            foe.y += (dy + dx * sway) * TUNING.moth_speed * dt
            foe.turn = math.deg(math.atan2(dy, dx)) - 90
            frame = (foe.t // 6) % 2
        elseif foe.kind == "w" then
            -- A wisp weaves: it turns far off the straight line and back.
            local off = math.rad(62) * math.sin(foe.t * 0.07)
            local cx, cy = math.cos(off), math.sin(off)
            foe.x += (dx * cx - dy * cy) * TUNING.wisp_speed * dt
            foe.y += (dx * cy + dy * cx) * TUNING.wisp_speed * dt
            foe.turn = (foe.t * 9) % 360
            frame = (foe.t // 8) % 2
        else
            -- A ram walks up, stands and shakes, then runs a straight line and rests.
            if foe.act == "walk" then
                foe.x += dx * TUNING.ram_walk * dt
                foe.y += dy * TUNING.ram_walk * dt
                foe.turn = math.deg(math.atan2(dy, dx))
                frame = (foe.t // 8) % 2
                if far < 125 and foe.t > 24 then
                    foe.act, foe.left, foe.dx, foe.dy = "wind", 38, dx, dy
                    sound.play("sounds/charge.wav", { volume = 0.6 })
                end
            elseif foe.act == "wind" then
                foe.left -= 1
                if foe.left > 12 then
                    -- It may still turn while it winds up; the last moments it is set.
                    foe.dx, foe.dy = dx, dy
                    foe.turn = math.deg(math.atan2(dy, dx))
                end
                if foe.left <= 0 then
                    foe.act, foe.left = "dash", 30
                end
            elseif foe.act == "dash" then
                foe.left -= 1
                foe.x += foe.dx * TUNING.ram_dash * dt
                foe.y += foe.dy * TUNING.ram_dash * dt
                frame = (foe.t // 3) % 2
                if foe.t % 3 == 0 then
                    bit(foe.x, foe.y, -foe.dx * 20, -foe.dy * 20, 10, VIOLET)
                end
                local out = foe.x < LEFT + 8 or foe.x > RIGHT - 8 or foe.y < BOTTOM + 8 or foe.y > TOP - 8
                if foe.left <= 0 or out then
                    foe.act, foe.left, foe.t = "rest", 50, 0
                    if out then
                        shake(5)
                        burst(foe.x, foe.y, 5, 60, PALE)
                    end
                end
            else
                foe.left -= 1
                if foe.left <= 0 then
                    foe.act, foe.t = "walk", 0
                end
            end
        end
        foe.x, foe.y = clamp(foe.x, LEFT + 2, RIGHT - 2), clamp(foe.y, BOTTOM + 2, TOP - 2)

        local kind = KINDS[foe.kind]
        place(foe.e, round(foe.x), round(foe.y))
        set(foe.e, "Sprite", "src_x", kind.sx + frame * kind.w)
        set(foe.e, "Rotation", "angle", foe.turn)
        local tint = 0xffffff
        if foe.hit > 0 then
            tint = 0xff7885
        elseif foe.act == "wind" and foe.left % 8 < 4 then
            tint = 0xff5060
        end
        set(foe.e, "Sprite", "tint", tint)

        if far < foe.r + 5 and hero.safe == 0 and state.mode == "play" then
            hurt()
            if foe.kind ~= "r" then
                -- A moth or a wisp burns up on the lamp.
                puff(foe.x, foe.y, 40, kind.shade, 10)
                despawn(foe.e)
                table.remove(state.foes, at)
            end
        end
    end
end

-- The Dusk ----------------------------------------------------------------------------------

local function orb(x, y, angle, speed)
    if #state.orbs >= 140 then
        return
    end
    local dx, dy = math.cos(angle), math.sin(angle)
    local e = spawn("Orb", {
        Transform = { x = x, y = y },
        Sprite = { image = GLOW, w = 12, h = 12, tint = 0xff5a6a, layer = 6 },
        Blend = {},
    })
    table.insert(state.orbs, { e = e, x = x, y = y, vx = dx * speed / 60, vy = dy * speed / 60, life = 520 })
end

local function new_boss()
    local e = spawn("Dusk", {
        name = "dusk",
        Transform = { x = 160, y = 230 },
        Sprite = { image = THINGS, src_x = 0, src_y = 32, src_w = 48, src_h = 48, layer = 4 },
        Rotation = {},
    })
    local aura = spawn("Glow", {
        Transform = { x = 160, y = 230 },
        Sprite = { image = GLOW, w = 130, h = 130, tint = 0xb02040, layer = 2 },
        Blend = {},
        Opacity = { alpha = 0.6 },
    })
    state.boss = { e = e, aura = aura, x = 160, y = 230, hp = TUNING.boss_hp, phase = 1, t = 0, intro = 100, stun = 0, hit = 0, spin = 0, dying = 0, path = 0 }
end

local function boss_phase(boss, phase)
    boss.phase, boss.stun, boss.t = phase, 70, 0
    for _, o in state.orbs do
        burst(o.x, o.y, 1, 30, RED)
        despawn(o.e)
    end
    state.orbs = {}
    shake(18)
    sound.play("sounds/phase.wav")
    puff(boss.x, boss.y, 220, RED, 22)
    burst(boss.x, boss.y, 24, 170, RED)
    drop(clamp(boss.x, 40, 280), 70, 1)
    state.call, state.call_left = if phase == 2 then "IT WAKES" else "IT RAGES", 80
end

local function move_boss(dt)
    local boss, hero = state.boss, state.hero
    if boss.dying > 0 then
        -- It breaks up for a second and a half, then it is morning.
        boss.dying -= 1
        if boss.dying % 6 == 0 then
            local ox, oy = (math.random() - 0.5) * 50, (math.random() - 0.5) * 50
            puff(boss.x + ox, boss.y + oy, 60 + math.random(60), if boss.dying % 12 == 0 then GOLD else RED, 14)
            burst(boss.x + ox, boss.y + oy, 6, 130, GOLD)
            sound.play("sounds/pop.wav", { volume = 0.6, pitch = 0.6 + math.random() * 0.5 })
            shake(6)
        end
        set(boss.e, "Rotation", "angle", (90 - boss.dying) * 4)
        if boss.dying == 0 then
            puff(boss.x, boss.y, 360, GOLD, 40)
            burst(boss.x, boss.y, 40, 220, GOLD)
            sound.play("sounds/boom.wav")
            despawn(boss.e)
            despawn(boss.aura)
            state.boss = nil
            state.score += 5000 + hero.hp * 200
            state.best = math.max(state.best, state.score)
            state.mode, state.wait = "win", 0
            music.stop()
            sound.play("sounds/dawn.wav")
        end
        return
    end

    boss.hit = math.max(0, boss.hit - 1)
    if boss.intro > 0 then
        -- It comes down into the yard; nothing touches it yet.
        boss.intro -= 1
        boss.y = 124 + boss.intro * boss.intro * 0.011
    else
        local quick = 0.7 + boss.phase * 0.3
        boss.path += quick
        boss.x = 160 + 95 * math.sin(boss.path * 0.011)
        boss.y = 124 + 14 * math.sin(boss.path * 0.023)
        if boss.stun > 0 then
            boss.stun -= 1
        else
            boss.t += 1
            if boss.phase == 1 then
                -- Rings, each turned a little from the last.
                if boss.t % 80 == 0 then
                    boss.spin += 0.26
                    for at = 0, 11 do
                        orb(boss.x, boss.y, boss.spin + at * 6.2832 / 12, 38)
                    end
                    sound.play("sounds/orb.wav", { volume = 0.6 })
                end
            elseif boss.phase == 2 then
                -- Fans thrown at the lamplighter, and things called in from the dark.
                if boss.t % 55 == 0 then
                    local at_hero = math.atan2(hero.y - boss.y, hero.x - boss.x)
                    for at = -2, 2 do
                        orb(boss.x, boss.y, at_hero + at * 0.21, 55)
                    end
                    sound.play("sounds/orb.wav", { volume = 0.6, pitch = 1.2 })
                end
                if boss.t % 300 == 150 and #state.foes < 5 then
                    new_foe("m", boss.x - 34, boss.y)
                    new_foe("m", boss.x + 34, boss.y)
                    new_foe("w", boss.x, boss.y - 28)
                end
            else
                -- A turning stream, with a wide ring now and then.
                if boss.t % 5 == 0 then
                    boss.spin += 0.41
                    orb(boss.x, boss.y, boss.spin, 48)
                    if boss.t % 20 == 0 then
                        sound.play("sounds/orb.wav", { volume = 0.4, pitch = 1.5 })
                    end
                end
                if boss.t % 150 == 75 then
                    for at = 0, 15 do
                        orb(boss.x, boss.y, at * 6.2832 / 16 + boss.spin, 34)
                    end
                end
                if boss.t % 360 == 180 and #state.foes < 4 then
                    new_foe("w", boss.x - 34, boss.y)
                    new_foe("w", boss.x + 34, boss.y)
                end
            end
        end
        if toward(boss.x, boss.y, hero.x, hero.y) < 24 then
            hurt()
        end
    end
    place(boss.e, round(boss.x), round(boss.y))
    place(boss.aura, round(boss.x), round(boss.y))
    -- The eye looks at the lamplighter: the picture's slit faces right.
    set(boss.e, "Rotation", "angle", math.deg(math.atan2(hero.y - boss.y, hero.x - boss.x)))
    set(boss.e, "Sprite", "tint", if boss.hit > 0 then 0xff9aa2 elseif boss.stun > 0 and boss.stun % 8 < 4 then 0xffd0a0 else 0xffffff)
    local pulse = 2 * round(55 + boss.phase * 8 + 4 * math.sin(state.t * 0.15))
    set(boss.aura, "Sprite", "w", pulse)
    set(boss.aura, "Sprite", "h", pulse)
end

local function move_orbs()
    local hero = state.hero
    for at = #state.orbs, 1, -1 do
        local o = state.orbs[at]
        o.x += o.vx
        o.y += o.vy
        o.life -= 1
        local gone = o.life <= 0 or o.x < LEFT - 6 or o.x > RIGHT + 6 or o.y < BOTTOM - 6 or o.y > TOP + 6
        if not gone and math.abs(o.x - hero.x) < 8 and math.abs(o.y - hero.y) < 8 and toward(o.x, o.y, hero.x, hero.y) < 7.5 then
            if hero.safe == 0 then
                hurt()
            end
            gone = true
        end
        if gone then
            despawn(o.e)
            table.remove(state.orbs, at)
        else
            place(o.e, round(o.x), round(o.y))
        end
    end
end

-- Bolts and pickups ----------------------------------------------------------------------------

local function move_bolts()
    local boss = state.boss
    for at = #state.bolts, 1, -1 do
        local b = state.bolts[at]
        b.x += b.vx
        b.y += b.vy
        b.life -= 1
        local gone = b.life <= 0 or b.x < LEFT - 8 or b.x > RIGHT + 8 or b.y < BOTTOM - 8 or b.y > TOP + 8
        if not gone then
            for fat = #state.foes, 1, -1 do
                local foe = state.foes[fat]
                if math.abs(foe.x - b.x) < foe.r + 4 and math.abs(foe.y - b.y) < foe.r + 4 then
                    foe.hp -= 1
                    foe.hit = 5
                    gone = true
                    if foe.hp <= 0 then
                        kill(foe)
                        table.remove(state.foes, fat)
                    else
                        sound.play("sounds/hit.wav", { volume = 0.5 })
                    end
                    break
                end
            end
        end
        if not gone and boss and boss.dying == 0 and toward(b.x, b.y, boss.x, boss.y) < 22 then
            gone = true
            if boss.intro == 0 and boss.stun == 0 then
                boss.hp -= 1
                boss.hit = 4
                state.score += 10
                if state.t % 3 == 0 then
                    sound.play("sounds/hit.wav", { volume = 0.4, pitch = 0.8 })
                end
                if boss.hp <= 0 then
                    boss.dying = 90
                    clear(state.orbs)
                    state.orbs = {}
                    for _, foe in state.foes do
                        puff(foe.x, foe.y, 50, GOLD, 12)
                        despawn(foe.e)
                    end
                    state.foes = {}
                elseif boss.phase == 1 and boss.hp <= TUNING.boss_hp * 2 / 3 then
                    boss_phase(boss, 2)
                elseif boss.phase == 2 and boss.hp <= TUNING.boss_hp / 3 then
                    boss_phase(boss, 3)
                end
            end
        end
        if gone then
            burst(b.x, b.y, 2, 50, GOLD)
            despawn(b.e)
            table.remove(state.bolts, at)
        else
            place(b.e, b.x, b.y)
        end
    end
end

local function move_picks()
    local hero = state.hero
    for at = #state.picks, 1, -1 do
        local p = state.picks[at]
        p.life -= 1
        local taken = math.abs(p.x - hero.x) < 12 and math.abs(p.y - hero.y) < 12
        if taken then
            sound.play("sounds/pick.wav", { volume = 0.8 })
            puff(p.x, p.y, 60, GOLD, 12)
            state.score += 25
            if p.kind == 1 then
                hero.hp = math.min(TUNING.hero_hp, hero.hp + 1)
            elseif p.kind == 2 then
                hero.rapid = TUNING.power_steps
            else
                hero.spread = TUNING.power_steps
            end
        end
        if taken or p.life <= 0 then
            despawn(p.e)
            table.remove(state.picks, at)
        else
            place(p.e, p.x, p.y + (if (state.t // 15) % 2 == 0 then 0 else 1))
            set(p.e, "Opacity", "alpha", if p.life < 120 and p.life % 10 < 5 then 0.3 else 1)
        end
    end
end

-- Waves ---------------------------------------------------------------------------------------

local function waves()
    if state.place ~= "yard" then
        return
    end
    if state.rest > 0 then
        state.rest -= 1
        if state.rest == 0 then
            if state.wave >= #WAVES then
                state.leaving = "dusk.toml"
                return
            end
            state.wave += 1
            state.queue, state.spawn_in = WAVES[state.wave], 20
            state.call, state.call_left = "WAVE " .. state.wave, 80
            sound.play("sounds/wave.wav", { volume = 0.8 })
        end
        return
    end
    if #state.queue > 0 then
        state.spawn_in -= 1
        if state.spawn_in <= 0 and #state.foes < 11 then
            local x, y = edge()
            new_foe(string.sub(state.queue, 1, 1), x, y)
            state.queue = string.sub(state.queue, 2)
            state.spawn_in = math.max(10, 34 - state.wave * 5) + math.random(0, 10)
        end
    elseif #state.foes == 0 then
        -- The wave is out. A breath, then the next, or the Dusk.
        state.rest = 100
        state.score += state.wave * 100
        if state.wave >= #WAVES then
            state.call, state.call_left = "THE DUSK COMES", 100
        end
    end
end

-- Drawing ---------------------------------------------------------------------------------------

local function draw()
    local hero = state.hero
    if hero then
        local x, y = round(hero.x), round(hero.y)
        local seen = if state.mode == "over" then 0 elseif hero.safe > 0 and (state.t // 4) % 2 == 0 then 0.35 else 1
        place(hero.e, x, y)
        place(hero.barrel, x, y)
        place(hero.halo, x, y)
        set(hero.e, "Opacity", "alpha", seen)
        set(hero.barrel, "Opacity", "alpha", seen)
        set(hero.barrel, "Rotation", "angle", hero.aim)
        -- The lamp flickers, and flares when it fires.
        local wide = 2 * round(55 + 2 * math.sin(state.t * 0.21) + hero.flash * 5)
        set(hero.halo, "Sprite", "w", wide)
        set(hero.halo, "Sprite", "h", wide)
        set(hero.halo, "Opacity", "alpha", if state.mode == "over" then 0 else 0.42 + hero.flash * 0.06)
        for at, heart in state.hearts do
            set(heart, "Sprite", "src_x", if at <= hero.hp then 48 else 56)
        end
        place(find("cross"), round(state.aim_x), if state.mode == "play" then round(state.aim_y) else -500)
    end

    for at = #state.puffs, 1, -1 do
        local p = state.puffs[at]
        p.life -= 1
        if p.life <= 0 then
            despawn(p.e)
            table.remove(state.puffs, at)
        else
            local grown = 1 - p.life / p.of
            local size = 2 * round(p.size * (0.4 + 0.6 * grown) / 2)
            set(p.e, "Sprite", "w", size)
            set(p.e, "Sprite", "h", size)
            set(p.e, "Opacity", "alpha", p.life / p.of)
        end
    end
    for at = #state.bits, 1, -1 do
        local b = state.bits[at]
        b.life -= 1
        if b.life <= 0 then
            despawn(b.e)
            table.remove(state.bits, at)
        else
            b.x += b.vx / 60
            b.y += b.vy / 60
            b.vx *= 0.93
            b.vy *= 0.93
            place(b.e, round(b.x), round(b.y))
            set(b.e, "Opacity", "alpha", b.life / b.of)
        end
    end

    local camera = find("camera")
    state.shake = math.max(0, state.shake - 1)
    if state.shake > 0 then
        local by = math.ceil(state.shake / 5) / 3
        local turn = (state.t // 2) % 4
        place(camera, 160 + (if turn == 0 then by elseif turn == 2 then -by else 0), 90 + (if turn == 1 then by elseif turn == 3 then -by else 0))
    elseif get(camera, "Transform", "x") ~= 160 or get(camera, "Transform", "y") ~= 90 then
        place(camera, 160, 90)
    end
    -- The look: a red wash that fades after a hurt, and motes of lamplight rising off the
    -- stones (placed by step, not by math.random, which the game's rules draw from).
    state.flash = math.max(0, state.flash - 1)
    set(find("hurt_flash"), "Opacity", "alpha", state.flash / 40)
    if state.t % 6 == 0 then
        place(find("motes"), 20 + (state.t * 37) % 280, 14 + (state.t * 53) % 150)
        emit(find("motes"), 1)
    end

    -- The HUD.
    local playing = state.place ~= "title"
    say("hud_score", if playing then string.format("%06d", state.score) else "")
    say("hud_best", string.format("BEST %06d", math.max(state.best, state.score)))
    local wave = ""
    if state.place == "yard" and state.wave > 0 then
        wave = string.format("WAVE %d OF %d", state.wave, #WAVES)
    end
    say("hud_wave", wave)
    local power = ""
    if hero and hero.rapid > 0 then
        power = "RAPID " .. (hero.rapid // 60 + 1)
    end
    if hero and hero.spread > 0 then
        power = (if power == "" then "" else power .. "   ") .. "SPREAD " .. (hero.spread // 60 + 1)
    end
    say("hud_power", power)
    local boss = state.boss
    if state.place == "dusk" then
        local wide = if boss then math.max(0, boss.hp) / TUNING.boss_hp * 400 else 0
        local bar = find("boss_bar")
        set(bar, "Rect", "w", math.max(wide, 0.01))
        set(bar, "Pivot", "x", -wide / 2)
        set(bar, "Rect", "color", if boss and boss.stun > 0 then 0xfbe6b8 else RED)
    end

    -- The words over the yard.
    local shade_y, banner, size, banner_y, line, stats, prompt = -2000, "", 8, 330, "", "", ""
    if state.mode == "title" then
        -- The name drops in and settles; the lamp under it breathes.
        local fall = 1 - math.min(1, state.wait / 50)
        banner, size, banner_y = "THE LAST\nLAMPLIGHTER", 10, 400 + 160 * fall * fall * fall
        set(find("title_light"), "Opacity", "alpha", 0.55 + 0.1 * math.sin(state.t * 0.07))
        line = "HOLD THE YARD TILL MORNING"
        stats = "WASD WALK    POINTER AIM    BUTTON FIRE    P PAUSE"
        prompt = "PRESS SPACE"
    elseif state.mode == "over" then
        shade_y, banner, size, banner_y = 270, "THE LIGHT\nWENT OUT", 10, 360
        line = string.format("SCORE %d", state.score)
        stats = string.format("%d PUT OUT    BEST %d", state.kills, state.best)
        prompt = if state.wait > 60 then "SPACE FOR THE TITLE" else ""
    elseif state.mode == "win" then
        -- Morning comes up from the bottom of the yard: light added to the stones.
        if not state.dawn then
            state.dawn = spawn("Glow", {
                Transform = { x = 160, y = -20 },
                Sprite = { image = GLOW, w = 40, h = 40, tint = 0xf0b070, layer = 9 },
                Blend = {},
                Opacity = { alpha = 0 },
            })
            set(find("floor"), "Sprite", "tint", 0xffffff)
            -- The Dusk is gone, and its bar with it.
            for _, name in { "boss_name", "boss_bar", "boss_bar_back" } do
                if find(name) then
                    set(find(name), "Transform", "y", -2000)
                end
            end
        end
        local risen = math.min(1, state.wait / 150)
        local wide = 2 * round(60 + 250 * risen * (2 - risen))
        set(state.dawn, "Sprite", "w", wide)
        set(state.dawn, "Sprite", "h", wide)
        set(state.dawn, "Opacity", "alpha", 0.9 * risen)
        banner, size, banner_y = "MORNING", 14, 360
        line = string.format("SCORE %d", state.score)
        stats = string.format("%d PUT OUT    %d HEARTS LEFT    BEST %d", state.kills, hero.hp, state.best)
        prompt = if state.wait > 60 then "SPACE FOR THE TITLE" else ""
    elseif state.paused then
        shade_y, banner, size, banner_y = 270, "PAUSED", 10, 320
        line = "P TO GO ON"
    elseif state.call_left > 0 then
        state.call_left -= 1
        banner, size, banner_y = state.call, 8, 330
    end
    place(find("shade"), 480, shade_y)
    local e = find("banner")
    if get(e, "Text", "size") ~= size then
        set(e, "Text", "size", size)
    end
    say("banner", banner, banner_y)
    say("line", line, if state.mode == "title" then 262 else 236)
    say("stats", stats, if state.mode == "title" then 28 else 196)
    say("prompt", if prompt ~= "" and state.t % 60 < 40 then prompt else "", if state.mode == "title" then 70 else 130)

    local game = find("game")
    if get(game, "Game", "mode") ~= state.mode then
        set(game, "Game", "mode", state.mode)
    end
    set(game, "Game", "wave", state.wave)
    set(game, "Game", "score", state.score)
    set(game, "Game", "best", state.best)
    set(game, "Game", "hp", if hero then hero.hp else 0)
    set(game, "Game", "foes", #state.foes)
    set(game, "Game", "boss_hp", if boss then boss.hp else 0)
    set(game, "Game", "phase", if boss then boss.phase else 0)
    set(game, "Game", "paused", state.paused)
end

-- Scenes ----------------------------------------------------------------------------------------

-- Fills the scene that has just been loaded, from what it says it is.
local function setup()
    local kind = get(find("place"), "Place", "kind")
    local from = state.place
    state.place = kind
    -- Everything that was drawn is gone with the old scene.
    state.foes, state.bolts, state.orbs, state.picks, state.puffs, state.bits = {}, {}, {}, {}, {}, {}
    state.said, state.hero, state.boss, state.hearts, state.dawn = {}, nil, nil, {}, nil
    state.shake, state.flash, state.paused, state.leaving, state.call, state.call_left = 0, 0, false, "", "", 0
    state.queue, state.spawn_in, state.rest, state.wait = "", 0, 0, 0
    if kind == "title" then
        state.mode, state.wave = "title", 0
        state.aim_x, state.aim_y = 160, -500
    elseif kind == "yard" then
        -- A new game.
        state.mode, state.score, state.kills, state.wave = "play", 0, 0, 0
        state.rest = 70
        new_hero(160, 90, TUNING.hero_hp)
        music.play("sounds/theme.wav", { volume = 0.4 })
    else
        -- The Dusk. Come to from the yard, the lamplighter is as he left it; started any
        -- other way (the protocol's scene.load, for a test), he is new.
        local hp = TUNING.hero_hp
        if from == "yard" and state.mode == "play" then
            hp = state.carry_hp
        else
            state.mode, state.score, state.kills = "play", 0, 0
            music.play("sounds/theme.wav", { volume = 0.4 })
        end
        state.wave = #WAVES
        new_hero(160, 44, hp)
        new_boss()
        set(find("floor"), "Sprite", "tint", 0xc8b4d8)
    end
end

function on_scene(name)
    if not state.place then
        -- The scene the game starts in: what lasts the whole game begins here.
        state.t, state.best, state.score, state.kills, state.wave, state.keys = 0, 0, 0, 0, 0, {}
        state.mode = ""
    end
    setup()
    draw()
end

function step(dt)
    state.t += 1
    state.wait += 1
    local start = input.held("start")
    local started = start and not state.keys.start
    state.keys.start = start
    local pause = input.held("pause")
    local paused = pause and not state.keys.pause
    state.keys.pause = pause

    if state.mode == "title" then
        if started and state.wait > 20 then
            scene.load("yard.toml")
        end
    elseif state.mode == "play" then
        if paused then
            state.paused = not state.paused
            sound.volume(if state.paused then 0.3 else 1)
        end
        if not state.paused then
            if state.leaving ~= "" then
                state.carry_hp = state.hero.hp
                scene.load(state.leaving)
                state.leaving = ""
            else
                move_hero(dt)
                move_foes(dt)
                if state.boss then
                    move_boss(dt)
                end
                move_orbs()
                move_bolts()
                move_picks()
                waves()
            end
        end
    elseif started and state.wait > 60 then
        scene.load("title.toml")
    end
    if not state.paused or state.mode ~= "play" then
        draw()
    else
        -- Paused: only the words change.
        say("banner", "PAUSED", 320)
        say("line", "P TO GO ON", 236)
        place(find("shade"), 480, 270)
    end
end

-- The numbers of things this script keeps in `state`: a test of a change (a landing)
-- holds them to the same things when a thing added to a scene moves them to other numbers.
keeps_things({ "bits.*.e", "bolts.*.e", "boss.aura", "boss.e", "dawn", "foes.*.e", "hearts.*", "hero.barrel", "hero.e", "hero.halo", "orbs.*.e", "picks.*.e", "puffs.*.e" })
