-- Cinder. The whole game: the hero, what the level is filled with, the screens, the HUD.
--
-- Positions are world units, one to a pixel of the art, y up. What must survive a step is
-- in `state`; the locals below are constants and one cache that is rebuilt from the world.
-- Only + - * / are used on what decides the game, never sin or a power, so that a
-- recording plays back the same on every machine and in a browser.

local kit = library("kit.luau")

local TILE = 16
local VIEW_W, VIEW_H, ZOOM = 320, 180, 3
local SOLID = "#%="

-- The hero: a box 8 by 14, and how it moves, in units and seconds.
local HW, HH = 4, 7
local RUN, ACCEL, AIR, FRICTION = 110, 1200, 800, 1500
local JUMP, RISE, FALL, MAX_FALL = 262, 900, 1500, 290
local JUMP_CUT = 0.45 -- what is left of the way up when the button is let go
local COYOTE, BUFFER = 6, 6 -- steps a jump is still good after a ledge, and before a landing
local CRAWL = 26

local THINGS, HERO, GLOW = "art/things.png", "art/hero.png", "art/glow.png"

-- The level as kit.map reads it: read once in a step, by whoever asks first, and kept
-- in `state` until the step ends (see `step`), not in a local of this file, which a
-- snapshot of the game would not hold.

local function level()
    if not state.land then
        state.land = kit.map(find("ground"), SOLID)
    end
    return state.land
end

-- Spawning ---------------------------------------------------------------------------

-- A sprite showing the part of `image` at (sx, sy) of size sw by sh, one unit to a pixel.
-- More may follow: the names of what else the entity has, the component that says what
-- kind of thing it is among them (Ember, Crawler, Speck ...), and a table with a name for
-- a thing there is one of.
local function sprite(image, x, y, sx, sy, sw, sh, layer, ...)
    return spawn({
        Transform = { x = x, y = y },
        Sprite = { image = image, src_x = sx, src_y = sy, src_w = sw, src_h = sh, w = sw, h = sh, layer = layer },
    }, ...)
end

-- Shows or hides an entity that has `Opacity`. Hidden, it is still where it was.
local function show(e, shown)
    set(e, "Opacity", "alpha", if shown then 1 else 0)
end

local function size(e, w, h)
    set(e, "Sprite", "w", w)
    set(e, "Sprite", "h", h)
end

local function place(e, x, y)
    set(e, "Transform", "x", x)
    set(e, "Transform", "y", y)
end

-- A speck that flies and fades: dust under a boot, sparks off an ember.
local function bit(x, y, vx, vy, life, color)
    if #state.bits >= 48 then
        return
    end
    local e = spawn("Speck", { Transform = { x = x, y = y }, Rect = { w = 1, h = 1, color = color, layer = 6 } })
    table.insert(state.bits, { e = e, x = x, y = y, vx = vx, vy = vy, life = life })
end

local function burst(x, y, count, speed, color)
    for _ = 1, count do
        bit(x, y, (math.random() - 0.5) * 2 * speed, math.random() * speed, 14 + math.random(10), color)
    end
end

-- The look ------------------------------------------------------------------------------
-- Light that answers what happens: a ring that opens where something was taken, a red
-- wash when the hero is hurt, ash rising out of the ruins. None of it decides anything,
-- and none of it draws a random number, so the recorded game plays the same with it.

-- A ring of light that opens and fades where something happened, `reach` units wide.
local function pop(x, y, color, reach)
    local e = spawn({
        Transform = { x = x, y = y },
        Shape = { kind = "ring", w = 4, h = 4, width = 2, color = color, layer = 7 },
        Blend = {},
        Opacity = {},
    })
    table.insert(state.pops, { e = e, t = 0, reach = reach })
end

local function looks()
    for at = #state.pops, 1, -1 do
        local ring = state.pops[at]
        ring.t += 1
        local t = ring.t / 18
        if t >= 1 then
            despawn(ring.e)
            table.remove(state.pops, at)
        else
            local wide = 4 + ring.reach * kit.ease.out_cubic(t)
            set(ring.e, "Shape", "w", wide)
            set(ring.e, "Shape", "h", wide)
            set(ring.e, "Opacity", "alpha", 1 - t)
        end
    end
    state.flash = math.max(0, state.flash - 1)
    set(find("hurt_flash"), "Opacity", "alpha", state.flash / 40)
    -- One speck of ash every few steps, somewhere along the bottom of the view.
    if state.t % 5 == 0 then
        local ash = find("ash")
        place(ash, state.eye.x - VIEW_W / 2 + (state.t * 37) % VIEW_W, 8 + (state.t * 13) % 40)
        emit(ash, 1)
    end
    -- The title drops in from above and settles with a little overshoot.
    if state.mode == "title" and state.t <= 45 then
        set(find("banner"), "Transform", "y", 410 + 90 * (1 - kit.ease.out_back(state.t / 45)))
    end
end

-- The level's stone, as written, is all `#`. Give it a lit top where nothing is above
-- it and a cracked block here and there, so the text of the level stays simple.
local function dress(level_map)
    for row = 0, level_map.height - 1 do
        for column = 0, level_map.width - 1 do
            if kit.char(level_map, column * TILE + 1, row * TILE + 1) == "#" then
                if not kit.solid(level_map, column * TILE + 1, (row + 1) * TILE + 1) then
                    kit.put(level_map, column, row, "=")
                elseif (column * 7 + row * 13) % 11 == 0 then
                    kit.put(level_map, column, row, "%")
                end
            end
        end
    end
    kit.write(level_map)
end

-- Fills the level from its text. The scene is as its file has it: at the start of the
-- game, and again after `scene.load` put it back for a new one.
local function build()
    state.land = nil
    local map = level()
    dress(map)
    state.embers, state.crawlers, state.movers, state.lanterns, state.bits = {}, {}, {}, {}, {}
    for _, cell in kit.cells(map, "PoeLGhv") do
        local x, y, floor = cell.x, cell.y, cell.y - TILE / 2
        if cell.char == "P" then
            state.start = { x = x, y = floor + HH }
        elseif cell.char == "o" then
            table.insert(state.embers, { e = sprite(THINGS, x, y, 0, 0, 16, 16, 3, "Ember"), x = x, y = y, turn = cell.column % 4 })
        elseif cell.char == "e" then
            local e = sprite(THINGS, x, y, 64, 0, 16, 16, 4, "Crawler")
            table.insert(state.crawlers, { e = e, x = x, y = floor + 5, dir = -1, flat = 0 })
        elseif cell.char == "L" then
            table.insert(state.lanterns, { e = sprite(THINGS, x, y, 0, 16, 16, 16, 2, "Lantern"), x = x, y = floor + HH, lit = false })
        elseif cell.char == "G" then
            state.beacon = { e = sprite(THINGS, x, floor + 16, 0, 32, 16, 32, 2, { name = "beacon" }), x = x, y = floor + 16, glow = 0 }
        else
            -- A platform's top is the top of its tile. It swings about where it is written.
            local top = floor + TILE
            local e = sprite(THINGS, x, top - 5, 48, 16, 32, 10, 2, "Platform")
            local sideways = cell.char == "h"
            table.insert(state.movers, {
                e = e,
                home_x = x,
                home_top = top,
                reach_x = if sideways then 40 else 0,
                reach_y = if sideways then 0 else 32,
                period = if sideways then 200 else 170,
                -- Neighbours a few tiles apart swing against each other and meet in the middle.
                offset = (cell.column * 50) % 200,
                x = x,
                top = top,
                dx = 0,
                dy = 0,
            })
        end
    end
    local start = state.start
    state.hero = {
        e = sprite(HERO, start.x, start.y + 1, 0, 0, 16, 16, 5, "Hero", "Opacity", { name = "hero" }),
        light = sprite(GLOW, start.x, start.y, 0, 0, 64, 64, 1, { name = "hero_light" }),
        x = start.x,
        y = start.y,
        hw = HW,
        hh = HH,
        vx = 0,
        vy = 0,
        face = 1,
        look = 0,
        ground = true,
        coyote = 0,
        buffer = 0,
        rising = false,
        ride = 0,
        squash = 0,
        stretch = 0,
        safe = 0,
        walked = 0,
    }
    size(state.hero.light, 56, 56)
    state.hearts = {}
    for at = 1, 3 do
        local heart = sprite(THINGS, 480 + (at - 2) * 44, 504, 112, 0, 16, 16, 20, "Screen", "Opacity", "Heart")
        size(heart, 48, 48)
        state.hearts[at] = heart
    end
    state.checkpoint = { x = start.x, y = start.y }
    state.eye = { x = VIEW_W / 2, y = VIEW_H / 2 }
    state.taken, state.total, state.lives, state.deaths, state.stomps = 0, #state.embers, 3, 0, 0
    state.steps, state.combo, state.combo_left, state.shake, state.wait = 0, 0, 0, 0, 0
    state.score = 0
    state.pops, state.flash = {}, 0
end

-- The screens --------------------------------------------------------------------------

local function words(name, text, x, y)
    local e = find(name)
    -- A text of no letters draws nothing: that is all the hiding words need.
    set(e, "Text", "text", text)
    place(e, x, y)
end

-- Puts up the words of a screen. An empty text is taken away.
local function screen(sheet, banner, banner_size, line, stats, prompt)
    local x = if sheet then sheet.x else 480
    show(find("shade"), sheet ~= nil)
    if sheet then
        place(find("shade"), x, sheet.y)
        size(find("shade"), sheet.w, sheet.h)
    end
    set(find("banner"), "Text", "size", banner_size)
    words("banner", banner, x, if sheet then sheet.y + sheet.h / 2 - 80 else 410)
    words("line", line, x, if sheet then sheet.y + 20 else 322)
    words("stats", stats, x, if sheet then sheet.y - 60 else 250)
    state.prompt = prompt
    state.prompt_at = { x = x, y = if sheet then sheet.y - sheet.h / 2 + 40 else 264 }
end

local function clock(steps)
    local tenths = math.floor(steps / 6)
    return string.format("%d:%02d.%d", tenths // 600, (tenths // 10) % 60, tenths % 10)
end

local function enter(mode)
    state.mode = mode
    if mode == "title" then
        -- A player who has lit the beacon before is shown the time to beat.
        local best = if state.best then "BEST " .. clock(state.best) else ""
        screen(nil, "CINDER", 14, "Carry the last ember. Light the beacon.", best, "PRESS SPACE")
        if state.best then
            state.prompt_at.y = 214
        end
    elseif mode == "play" then
        screen(nil, "", 1, "", "", "")
    elseif mode == "over" then
        screen({ x = 480, y = 290, w = 960, h = 260 }, "THE EMBER\nWENT OUT", 6, "", "", "SPACE to try again")
    elseif mode == "win" then
        state.score += math.max(0, 150 - state.steps // 60) * 20 + state.lives * 500
        -- The best time outlasts the game: a slot is one table, kept until it is set
        -- again. `frost dev` keeps it in saves/ beside the project, a shipped game with
        -- the player. A recorded run starts from no saves, so this is its best.
        local time = clock(state.steps)
        if not state.best or state.steps < state.best then
            state.best = state.steps
            save.set("best", { steps = state.steps })
            time ..= "  new best"
        else
            time ..= "  best " .. clock(state.best)
        end
        local stats = string.format("%d of %d embers\n%s\n%d falls", state.taken, state.total, time, state.deaths)
        local sheet = { x = 290, y = 290, w = 500, h = 400 }
        screen(sheet, "THE BEACON\nBURNS", 6, string.format("SCORE %d", state.score), stats, "SPACE to play again")
    end
end

-- The hero -----------------------------------------------------------------------------

local function hurt()
    local hero = state.hero
    if state.mode ~= "play" or hero.safe > 0 then
        return
    end
    state.mode, state.wait = "dead", 50
    state.lives -= 1
    state.deaths += 1
    state.shake = 12
    hero.vx, hero.vy, hero.ride = 0, 230, 0
    sound.play("sounds/hurt.wav")
    burst(hero.x, hero.y, 10, 70, 0xf2364b)
    state.flash = 14
    pop(hero.x, hero.y, 0xf2364b, 40)
end

local function dust(x, y, count)
    for _ = 1, count do
        bit(x, y, (math.random() - 0.5) * 60, math.random() * 22, 8 + math.random(8), 0x8f939d)
    end
end

local function play(dt, jump, pressed)
    local hero, land = state.hero, level()
    local move = input.get("move")
    state.steps += 1

    -- A platform carries who stands on it.
    if hero.ride > 0 then
        local mover = state.movers[hero.ride]
        kit.move(land, hero, mover.dx, 0)
        hero.y = mover.top + HH
    end

    -- Sideways: quick to speed on the ground, a little looser in the air.
    local rate = if not hero.ground then AIR elseif move ~= 0 then ACCEL else FRICTION
    hero.vx = kit.approach(hero.vx, move * RUN, rate * dt)
    if move ~= 0 then
        hero.face = if move > 0 then 1 else -1
    end

    -- A jump asked for a moment early still happens, and so does one a moment late.
    hero.buffer = if pressed then BUFFER else math.max(0, hero.buffer - 1)
    hero.coyote = if hero.ground then COYOTE else math.max(0, hero.coyote - 1)
    if hero.buffer > 0 and hero.coyote > 0 then
        hero.vy, hero.buffer, hero.coyote = JUMP, 0, 0
        hero.ground, hero.rising, hero.ride, hero.stretch = false, true, 0, 8
        sound.play("sounds/jump.wav", { volume = 0.6 })
        dust(hero.x, hero.y - HH, 4)
    end
    -- Letting go early cuts the jump short: the height is the player's.
    if hero.rising and (not jump or hero.vy <= 0) then
        if hero.vy > 0 then
            hero.vy *= JUMP_CUT
        end
        hero.rising = false
    end
    hero.vy = math.max(hero.vy - (if hero.vy > 0 then RISE else FALL) * dt, -MAX_FALL)

    local feet_before, was_grounded, speed_down = hero.y - HH, hero.ground, -hero.vy
    local hit_x, hit_y = kit.move(land, hero, hero.vx * dt, hero.vy * dt)
    if hit_x then
        hero.vx = 0
    end
    hero.ground = hit_y and hero.vy < 0
    if hit_y then
        hero.vy = 0
    end

    -- Platforms are solid from above only. One that comes up under the hero's feet
    -- lifts the hero off the ground.
    hero.ride = 0
    if hero.vy <= 0 then
        for at, mover in state.movers do
            local over = math.abs(hero.x - mover.x) < 16 + HW - 1
            if over and feet_before >= mover.top - mover.dy - 2 and hero.y - HH <= mover.top + 1 then
                hero.y, hero.vy, hero.ground, hero.ride = mover.top + HH, 0, true, at
            end
        end
    end
    if hero.ground and not was_grounded and speed_down > 120 then
        hero.squash = 8
        dust(hero.x, hero.y - HH, 5)
    end

    -- Embers.
    state.combo_left = math.max(0, state.combo_left - 1)
    if state.combo_left == 0 then
        state.combo = 0
    end
    for at = #state.embers, 1, -1 do
        local ember = state.embers[at]
        if kit.overlap(hero.x, hero.y, HW, HH, ember.x, ember.y, 5, 6) then
            despawn(ember.e)
            table.remove(state.embers, at)
            state.taken += 1
            state.score += 100
            sound.play("sounds/ember.wav", { volume = 0.7, pitch = math.min(2, 1 + state.combo * 0.07) })
            state.combo, state.combo_left = state.combo + 1, 50
            burst(ember.x, ember.y, 6, 50, 0xfbe6b8)
            pop(ember.x, ember.y, 0xfbe6b8, 22)
        end
    end

    -- Lanterns take the flame and become where the hero comes back to.
    for _, lantern in state.lanterns do
        if not lantern.lit and math.abs(hero.x - lantern.x) < 10 and math.abs(hero.y - lantern.y) < 24 then
            lantern.lit = true
            lantern.glow = sprite(GLOW, lantern.x, lantern.y + 4, 0, 0, 64, 64, 1, "Glow")
            state.checkpoint = { x = lantern.x, y = lantern.y }
            sound.play("sounds/lantern.wav", { volume = 0.8 })
            burst(lantern.x, lantern.y + 4, 8, 40, 0xf0934a)
            pop(lantern.x, lantern.y + 4, 0xf0934a, 48)
        end
    end

    -- Crawlers: land on one to flatten it, touch one any other way and it hurts.
    for _, crawler in state.crawlers do
        if crawler.flat == 0 and kit.overlap(hero.x, hero.y, HW, HH, crawler.x, crawler.y, 6, 5) then
            if hero.vy < 0 and feet_before >= crawler.y then
                crawler.flat = 24
                state.stomps += 1
                state.score += 250
                hero.vy, hero.rising, hero.stretch = if jump then JUMP else 190, jump, 8
                sound.play("sounds/stomp.wav")
                burst(crawler.x, crawler.y, 6, 45, 0x6f8da6)
                pop(crawler.x, crawler.y, 0x6f8da6, 30)
            else
                hurt()
            end
        end
    end

    -- Spikes and the long drop. A spike is the lower half of its tile.
    local low = hero.y - HH + 8
    if kit.char(land, hero.x - 2, low) == "^" or kit.char(land, hero.x + 2, low) == "^" or hero.y < -24 then
        hurt()
    end

    local beacon = state.beacon
    if state.mode == "play" and kit.overlap(hero.x, hero.y, HW, HH, beacon.x, beacon.y, 10, 16) then
        beacon.glow = 1
        beacon.light = sprite(GLOW, beacon.x, beacon.y + 12, 0, 0, 64, 64, 1, { name = "beacon_light" })
        music.stop()
        sound.play("sounds/win.wav")
        burst(beacon.x, beacon.y + 12, 16, 80, 0xfbe6b8)
        pop(beacon.x, beacon.y + 12, 0xfbe6b8, 120)
        hero.vx = 0
        enter("win")
    end
end

-- After a fall: the hero drops out of the level, then stands at the last lantern.
local function fallen(dt)
    local hero = state.hero
    hero.vy -= FALL * dt
    hero.y += hero.vy * dt
    state.wait -= 1
    if state.wait > 0 then
        return
    end
    if state.lives == 0 then
        music.stop()
        enter("over")
        return
    end
    hero.x, hero.y, hero.vx, hero.vy = state.checkpoint.x, state.checkpoint.y, 0, 0
    hero.ground, hero.safe, hero.ride = true, 70, 0
    state.mode = "play"
end

-- The world ----------------------------------------------------------------------------

local function world(dt)
    local land, time = level(), state.t / 60
    for _, mover in state.movers do
        -- There and back: a triangle wave, eased at both ends.
        local turn = ((state.t + mover.offset) % mover.period) / mover.period
        local along = kit.ease.in_out(if turn < 0.5 then turn * 2 else 2 - turn * 2) * 2 - 1
        local x, top = kit.round(mover.home_x + mover.reach_x * along), kit.round(mover.home_top + mover.reach_y * along)
        mover.dx, mover.dy, mover.x, mover.top = x - mover.x, top - mover.top, x, top
        place(mover.e, x, top - 5)
    end
    for at = #state.crawlers, 1, -1 do
        local crawler = state.crawlers[at]
        if crawler.flat > 0 then
            crawler.flat -= 1
            kit.frame(crawler.e, 6, 16)
            if crawler.flat == 0 then
                despawn(crawler.e)
                table.remove(state.crawlers, at)
            end
        else
            -- Turn at a wall, at a ledge and at spikes.
            local ahead = crawler.x + crawler.dir * 8
            local ground = kit.solid(land, ahead, crawler.y - 8)
            if kit.solid(land, ahead, crawler.y) or not ground or kit.char(land, ahead, crawler.y) == "^" then
                crawler.dir = -crawler.dir
            end
            crawler.x += crawler.dir * CRAWL * dt
            place(crawler.e, kit.round(crawler.x), crawler.y + 3)
            kit.frame(crawler.e, 4 + kit.loop(time, 5, 2), 16)
        end
    end
    -- Only the embers the camera can see are turned: the rest would cost calls for nothing.
    for _, ember in state.embers do
        if math.abs(ember.x - state.eye.x) < VIEW_W / 2 + TILE then
            kit.frame(ember.e, (kit.loop(time, 7, 4) + ember.turn) % 4, 16)
            set(ember.e, "Transform", "y", ember.y + kit.loop(time + ember.turn * 0.25, 2, 2))
        end
    end
    for _, lantern in state.lanterns do
        if lantern.lit then
            local flicker = kit.loop(time, 8, 2)
            kit.frame(lantern.e, 1 + flicker, 16, 1)
            size(lantern.glow, 60 + flicker * 4, 60 + flicker * 4)
        end
    end
    local beacon = state.beacon
    if beacon.glow > 0 then
        beacon.glow = math.min(beacon.glow + 1, 50)
        local flicker = kit.loop(time, 8, 2)
        kit.frame(beacon.e, 1 + flicker, 16, 1, 32)
        local wide = 2 * kit.round(kit.tween(10, 75, beacon.glow / 50, kit.ease.out_back)) + flicker * 6
        size(beacon.light, wide, wide)
    end
    for at = #state.bits, 1, -1 do
        local speck = state.bits[at]
        speck.life -= 1
        if speck.life <= 0 then
            despawn(speck.e)
            table.remove(state.bits, at)
        else
            speck.vy -= 260 * dt
            speck.x += speck.vx * dt
            speck.y += speck.vy * dt
            -- A speck is one unit wide: half a unit off the grid puts its edges on it.
            place(speck.e, kit.round(speck.x) + 0.5, kit.round(speck.y) + 0.5)
        end
    end
end

-- Drawing the hero, the camera and the HUD ---------------------------------------------------

local function draw(dt)
    local hero, time = state.hero, state.t / 60
    local frame
    if state.mode == "dead" then
        frame = 7
    elseif state.mode == "win" then
        frame = if hero.ground then kit.loop(time, 2, 2) else 7
    elseif not hero.ground then
        frame = if hero.vy > 0 then 6 else 7
    elseif math.abs(hero.vx) > 12 then
        hero.walked += math.abs(hero.vx) * dt
        frame = 2 + math.floor(hero.walked / 7) % 4
    else
        frame = kit.loop(time, 2, 2)
    end
    kit.frame(hero.e, frame, 16)
    set(hero.e, "Sprite", "flip_x", hero.face < 0)
    -- A stretch on the way up and a squash on landing, feet kept where they are.
    hero.squash, hero.stretch, hero.safe = math.max(0, hero.squash - 1), math.max(0, hero.stretch - 1), math.max(0, hero.safe - 1)
    local w, h = 16, 16
    -- Sizes stay even, so that every edge of the sprite is on a whole unit.
    if hero.stretch > 0 then
        w, h = 16 - 2 * kit.round(hero.stretch / 4), 16 + 2 * kit.round(hero.stretch / 4)
    elseif hero.squash > 0 then
        w, h = 16 + 2 * kit.round(hero.squash / 4), 16 - 2 * kit.round(hero.squash / 4)
    end
    size(hero.e, w, h)
    -- Just hurt, the hero flickers.
    show(hero.e, not ((hero.safe > 0 or state.mode == "dead") and state.t % 6 < 3))
    place(hero.e, kit.round(hero.x), kit.round(hero.y) - HH + h / 2)
    place(hero.light, kit.round(hero.x), kit.round(hero.y))
    set(hero.e, "Hero", "vx", hero.vx)
    set(hero.e, "Hero", "vy", hero.vy)
    set(hero.e, "Hero", "grounded", hero.ground)

    -- The camera looks a little ahead of the hero and stays inside the level.
    local land = level()
    hero.look = kit.approach(hero.look, hero.face * 28, 80 * dt)
    local bounds = { left = VIEW_W / 2, right = land.width * TILE - VIEW_W / 2, bottom = VIEW_H / 2, top = VIEW_H / 2 }
    local camera = find("camera")
    if state.mode ~= "dead" then
        kit.follow(camera, state.eye, hero.x + hero.look, VIEW_H / 2, 0.12, bounds, 1 / ZOOM)
    end
    state.shake = math.max(0, state.shake - 1)
    if state.shake > 0 then
        local by = (if state.t % 4 < 2 then 1 else -1) * math.ceil(state.shake / 6)
        set(camera, "Transform", "y", VIEW_H / 2 + by)
    else
        set(camera, "Transform", "y", VIEW_H / 2)
    end
    set(find("far"), "Transform", "x", kit.round((get(camera, "Transform", "x") - VIEW_W / 2) * 0.75))

    -- The HUD, while there is a game to count.
    local playing = state.mode == "play" or state.mode == "dead"
    show(find("hud_ember"), playing)
    kit.frame(find("hud_ember"), kit.loop(time, 7, 4), 16)
    local count = if playing then string.format("%d/%d", state.taken, state.total) else ""
    local time_text = if playing then clock(state.steps) else ""
    if state.count ~= count then
        state.count = count
        set(find("hud_count"), "Text", "text", count)
    end
    if state.time ~= time_text then
        state.time = time_text
        set(find("hud_time"), "Text", "text", time_text)
    end
    for at, heart in state.hearts do
        show(heart, playing)
        set(heart, "Sprite", "src_x", if at <= state.lives then 112 else 80)
        set(heart, "Sprite", "src_y", if at <= state.lives then 0 else 16)
    end
    local prompt = if state.prompt ~= "" and state.t % 60 < 40 then state.prompt else ""
    words("prompt", prompt, state.prompt_at.x, state.prompt_at.y)

    local game = find("game")
    if get(game, "Game", "mode") ~= state.mode then
        set(game, "Game", "mode", state.mode)
    end
    set(game, "Game", "embers", state.taken)
    set(game, "Game", "total", state.total)
    set(game, "Game", "lives", state.lives)
    set(game, "Game", "deaths", state.deaths)
    set(game, "Game", "steps", state.steps)
    set(game, "Game", "score", state.score)
end


-- What the game does in a step. The step itself is below, around it.
local function turn(dt)
    state.t += 1
    local jump = input.held("jump")
    local pressed = kit.pressed(state.keys, "jump", jump)
    if state.mode == "play" then
        play(dt, jump, pressed)
    elseif state.mode == "dead" then
        fallen(dt)
    elseif pressed and state.mode == "title" then
        enter("play")
    elseif pressed and (state.mode == "over" or state.wait_done) then
        -- A new game: the scene as its file has it, once this step is over. Everything
        -- this script spawned goes with the old one, and `on_scene` fills `state` again.
        scene.load("level.toml")
    end
    -- The end screen takes a press only after a moment, so the last jump is not it. The
    -- hero comes to rest by the beacon meanwhile.
    if state.mode == "win" then
        local hero = state.hero
        hero.vy = math.max(hero.vy - FALL * dt, -MAX_FALL)
        local _, landed = kit.move(level(), hero, 0, hero.vy * dt)
        if landed then
            hero.vy, hero.ground = 0, true
        end
        state.wait += 1
        state.wait_done = state.wait > 90
    else
        state.wait_done = false
    end
    world(dt)
    draw(dt)
    looks()
end

-- The engine calls this when a scene has just started, before anything is drawn: once
-- when the game is loaded, and then in the step that asked for a new game in the level
-- as its file has it.
local function start(name)
    -- The game has just been loaded: show the title. Every later call is a new game.
    if not state.mode then
        state.t, state.keys = 0, {}
        -- What an earlier run kept, or nil the first time. Read here and not at the top
        -- of the script, which runs again whenever the file is saved under `frost dev`.
        local kept = save.get("best")
        state.best = kept and kept.steps
        build()
        enter("title")
        music.play("sounds/theme.wav", { volume = 0.45 })
        return
    end
    state.count, state.time = nil, nil
    build()
    enter("play")
    music.play("sounds/theme.wav", { volume = 0.45 })
    draw(0)
end

-- The world is the truth about the level: what was read of it goes when the step ends,
-- so `state` holds nothing that a later step, or a game put back to an earlier one,
-- could find out of date.
function step(dt)
    turn(dt)
    state.land = nil
end

function on_scene(name)
    start(name)
    state.land = nil
end

-- The numbers of things this script keeps in `state`: a test of a change (a landing)
-- holds them to the same things when a thing added to a scene moves them to other numbers.
keeps_things({ "beacon.light", "bits.*.e", "lanterns.*.glow", "pops.*.e" })
