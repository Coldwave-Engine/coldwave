-- Vigil: keep the lamp lit through five waves.
--
-- The whole game is this file. What must be remembered is in `state`, so a reload or a
-- rollback loses nothing; entities are only what is drawn. Each kind of thing has a
-- component of its own (Moth, Wasp, Spark, Ember, Speck, Puff) that says what it is, so
-- an editor or a test can tell them apart, and the two that are one of a kind have
-- names: the keeper and the lamp.

local kit = library("kit.luau")

local LEFT, RIGHT, BOTTOM, TOP = 24, 456, 24, 228
local THINGS, FOES, GLOW = "art/things.png", "art/foes.png", "art/glow.png"
local WAVES = 5
local WALK, SPARK_SPEED = 1.75, 4.5
local DIAGONAL = 0.7071

-- Small things -------------------------------------------------------------------------

-- A sprite showing the 16 by 16 cell of things.png at (sx, sy). More component names
-- may follow: what else the entity has.
local function sprite(x, y, sx, sy, layer, ...)
    return spawn({
        Transform = { x = x, y = y },
        Sprite = { image = THINGS, src_x = sx, src_y = sy, src_w = 16, src_h = 16, layer = layer },
    }, ...)
end

-- A foe, or the puff one leaves: the 24 by 24 cell of foes.png in column `cell`.
local function big(x, y, cell, layer, kind)
    return spawn(kind, {
        Transform = { x = x, y = y },
        Sprite = { image = FOES, src_x = cell * 24, src_y = 0, src_w = 24, src_h = 24, layer = layer },
    })
end

local function place(e, x, y)
    set(e, "Transform", "x", x)
    set(e, "Transform", "y", y)
end

local function words(name, text)
    set(find(name), "Text", "text", text)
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

-- A speck that flies and fades.
local function bit(x, y, vx, vy, life, color)
    if #state.bits >= 40 then
        return
    end
    local e = spawn("Speck", "Opacity", { Transform = { x = x, y = y }, Rect = { w = 3, h = 3, color = color, layer = 6 } })
    table.insert(state.bits, { e = e, x = x, y = y, vx = vx, vy = vy, life = life, whole = life })
end

local function burst(x, y, count, color)
    for _ = 1, count do
        bit(x, y, (math.random(41) - 21) / 14, (math.random(41) - 21) / 14, 14 + math.random(12), color)
    end
end

-- A new game ---------------------------------------------------------------------------

-- Fills `state` and spawns the keeper. The scene is as its file has it: at the start,
-- and again after `scene.load` put it back.
local function build()
    state.hero = {
        e = sprite(240, 120, 0, 0, 5, "Opacity", { name = "keeper" }),
        light = spawn({
            name = "lamp",
            Transform = { x = 240, y = 120 },
            Sprite = { image = GLOW, w = 128, h = 128, layer = 1 },
            Opacity = { alpha = 0.8 },
        }),
        x = 240,
        y = 120,
        face = 1,
        safe = 0,
        cool = 0,
        walked = 0,
    }
    state.foes, state.sparks, state.embers, state.bits, state.puffs = {}, {}, {}, {}, {}
    state.wave, state.moths, state.wasps, state.next, state.rest = 0, 0, 0, 0, 50
    state.lives, state.score, state.shake, state.banner, state.steps = 3, 0, 0, 0, 0
    state.shown = {}
end

local function screen(shade, banner, size, line, prompt, help)
    set(find("shade"), "Opacity", "alpha", if shade then 1 else 0)
    set(find("banner"), "Text", "size", size)
    set(find("banner"), "Opacity", "alpha", 1)
    words("banner", banner)
    words("line", line)
    words("help", help)
    state.prompt = prompt
end

local function enter(mode)
    state.mode, state.wait = mode, 0
    if mode == "title" then
        screen(true, "VIGIL", 10, "Moths come for the lamp.\nKeep it lit till dawn.", "PRESS SPACE", "WALK: ARROWS OR WASD     SHINE: HOLD SPACE")
    elseif mode == "play" then
        screen(false, "", 4, "", "", "")
    elseif mode == "over" then
        local line = string.format("SCORE %d     WAVE %d", state.score, state.wave)
        screen(true, "THE LAMP\nWENT OUT", 4, line, "SPACE to try again", "")
    elseif mode == "win" then
        state.score += state.lives * 200
        screen(true, "DAWN", 10, string.format("SCORE %d", state.score), "SPACE to play again", "")
    end
end

-- The waves ----------------------------------------------------------------------------

local function start_wave()
    state.wave += 1
    state.moths, state.wasps = 4 + state.wave * 4, (state.wave - 1) * 2
    state.next, state.banner = 40, 110
    set(find("banner"), "Text", "size", 4)
    words("banner", string.format("WAVE %d", state.wave))
    sound.play("sounds/wave.wav")
end

-- One more comes in over a wall, never right beside the keeper.
local function arrive()
    local hero = state.hero
    local side, x, y = math.random(4), math.random(LEFT, RIGHT), math.random(BOTTOM, TOP)
    if side == 1 then
        y = TOP
    elseif side == 2 then
        y = BOTTOM
    elseif side == 3 then
        x = LEFT
    else
        x = RIGHT
    end
    if math.abs(x - hero.x) < 110 and math.abs(y - hero.y) < 110 then
        x, y = LEFT + RIGHT - x, BOTTOM + TOP - y
    end
    local wasp = state.wasps > 0 and (state.moths == 0 or math.random(3) == 1)
    if wasp then
        state.wasps -= 1
        table.insert(state.foes, { e = big(x, y, 2, 4, "Wasp"), kind = "wasp", x = x, y = y, hp = 2, flash = 0, mode = "seek", t = 0, dx = 0, dy = 0 })
    else
        state.moths -= 1
        table.insert(state.foes, { e = big(x, y, 0, 4, "Moth"), kind = "moth", x = x, y = y, hp = 1, flash = 0, t = math.random(0, 20) })
    end
end

local function hurt()
    local hero = state.hero
    if hero.safe > 0 then
        return
    end
    state.lives -= 1
    hero.safe, state.shake = 100, 14
    sound.play("sounds/hurt.wav")
    burst(hero.x, hero.y, 10, 0xf2364b)
    if state.lives == 0 then
        music.stop()
        sound.play("sounds/over.wav")
        enter("over")
    end
end

local function remove(list, at)
    despawn(list[at].e)
    table.remove(list, at)
end

-- A step of play -----------------------------------------------------------------------

local function foes_move()
    local hero = state.hero
    local pace = 0.55 + state.wave * 0.07
    for at = #state.foes, 1, -1 do
        local foe = state.foes[at]
        foe.t += 1
        local far, dx, dy = toward(foe.x, foe.y, hero.x, hero.y)
        if foe.kind == "moth" then
            foe.x += dx * pace
            foe.y += dy * pace
        elseif foe.mode == "seek" then
            foe.x += dx * 0.9
            foe.y += dy * 0.9
            if far < 120 then
                foe.mode, foe.t = "aim", 0
                sound.play("sounds/buzz.wav")
            end
        elseif foe.mode == "aim" then
            -- It hangs there and reddens: the keeper has this long to step aside.
            if foe.t >= 42 then
                foe.mode, foe.t, foe.dx, foe.dy = "dash", 0, dx, dy
            end
        elseif foe.mode == "dash" then
            foe.x += foe.dx * 3.2
            foe.y += foe.dy * 3.2
            local out = foe.x < LEFT or foe.x > RIGHT or foe.y < BOTTOM or foe.y > TOP
            if out or foe.t >= 55 then
                foe.x, foe.y = kit.clamp(foe.x, LEFT, RIGHT), kit.clamp(foe.y, BOTTOM, TOP)
                foe.mode, foe.t = "rest", 0
            end
        elseif foe.t >= 35 then
            foe.mode, foe.t = "seek", 0
        end
        if state.mode == "play" and kit.overlap(foe.x, foe.y, 5, 5, hero.x, hero.y, 4, 5) then
            if hero.safe == 0 then
                burst(foe.x, foe.y, 6, 0xb39ae0)
                remove(state.foes, at)
            end
            hurt()
        end
    end
end

local function shine(held)
    local hero = state.hero
    hero.cool = math.max(0, hero.cool - 1)
    if not held or hero.cool > 0 or #state.foes == 0 then
        return
    end
    local best, best_dx, best_dy = 1e9, 0, 1
    for _, foe in state.foes do
        local far, dx, dy = toward(hero.x, hero.y, foe.x, foe.y)
        if far < best then
            best, best_dx, best_dy = far, dx, dy
        end
    end
    hero.cool = 9
    local e = spawn("Spark", {
        Transform = { x = hero.x, y = hero.y },
        Sprite = { image = THINGS, src_x = 4, src_y = 20, src_w = 8, src_h = 8, layer = 6 },
    })
    table.insert(state.sparks, { e = e, x = hero.x, y = hero.y, dx = best_dx * SPARK_SPEED, dy = best_dy * SPARK_SPEED, life = 60 })
    sound.play("sounds/spark.wav", { volume = 0.5 })
end

local function sparks_fly()
    for at = #state.sparks, 1, -1 do
        local spark = state.sparks[at]
        spark.x += spark.dx
        spark.y += spark.dy
        spark.life -= 1
        local gone = spark.life <= 0 or spark.x < LEFT - 8 or spark.x > RIGHT + 8 or spark.y < BOTTOM - 8 or spark.y > TOP + 8
        for foe_at = #state.foes, 1, -1 do
            local foe = state.foes[foe_at]
            if not gone and kit.overlap(spark.x, spark.y, 3, 3, foe.x, foe.y, 7, 7) then
                gone = true
                foe.hp -= 1
                foe.flash = 5
                burst(spark.x, spark.y, 3, 0xfff2c2)
                if foe.hp <= 0 then
                    state.score += if foe.kind == "wasp" then 30 else 10
                    sound.play("sounds/pop.wav", { volume = 0.7 })
                    burst(foe.x, foe.y, 8, if foe.kind == "wasp" then 0xf2364b else 0xb39ae0)
                    if math.random(4) == 1 then
                        table.insert(state.embers, { e = sprite(foe.x, foe.y, 16, 16, 3, "Opacity", "Ember"), x = foe.x, y = foe.y, life = 420 })
                    end
                    -- Where it was, a ring of dust opens and is gone.
                    table.insert(state.puffs, { e = big(kit.round(foe.x), kit.round(foe.y), 4, 5, "Puff"), life = 10 })
                    remove(state.foes, foe_at)
                end
            end
        end
        if gone then
            remove(state.sparks, at)
        end
    end
end

local function embers_wait()
    local hero = state.hero
    for at = #state.embers, 1, -1 do
        local ember = state.embers[at]
        ember.life -= 1
        if kit.overlap(ember.x, ember.y, 6, 6, hero.x, hero.y, 6, 7) then
            state.score += 50
            sound.play("sounds/ember.wav")
            burst(ember.x, ember.y, 6, 0xffd86b)
            remove(state.embers, at)
        elseif ember.life <= 0 then
            remove(state.embers, at)
        end
    end
end

local function play()
    local hero = state.hero
    state.steps += 1
    local mx, my = input.get("move_x"), input.get("move_y")
    if mx ~= 0 and my ~= 0 then
        mx, my = mx * DIAGONAL, my * DIAGONAL
    end
    hero.x = kit.clamp(hero.x + mx * WALK, LEFT, RIGHT)
    hero.y = kit.clamp(hero.y + my * WALK, BOTTOM, TOP)
    if mx ~= 0 or my ~= 0 then
        hero.walked += 1
        hero.face = if mx < 0 then -1 elseif mx > 0 then 1 else hero.face
    end
    hero.safe = math.max(0, hero.safe - 1)

    -- The wave: one arrives every so often; when all are gone the next is called.
    if state.rest > 0 then
        state.rest -= 1
        if state.rest == 0 then
            start_wave()
        end
    elseif state.moths + state.wasps > 0 then
        state.next -= 1
        if state.next <= 0 then
            arrive()
            state.next = math.max(16, 46 - state.wave * 6)
        end
    elseif #state.foes == 0 then
        state.score += state.wave * 100
        if state.wave == WAVES then
            music.stop()
            sound.play("sounds/dawn.wav")
            enter("win")
            return
        end
        state.rest = 100
    end

    shine(input.held("shine"))
    sparks_fly()
    foes_move()
    if state.mode == "play" then
        embers_wait()
    end
end

-- What is seen -------------------------------------------------------------------------

local function draw()
    local hero, t = state.hero, state.t
    -- The keeper: two frames of walking, turned the way it goes, flickering when stung.
    place(hero.e, kit.round(hero.x), kit.round(hero.y))
    set(hero.e, "Sprite", "src_x", if hero.walked // 8 % 2 == 1 then 16 else 0)
    set(hero.e, "Sprite", "flip_x", hero.face < 0)
    set(hero.e, "Opacity", "alpha", if hero.safe > 0 and t % 6 < 3 then 0.25 else 1)
    place(hero.light, kit.round(hero.x), kit.round(hero.y))
    set(hero.light, "Opacity", "alpha", if state.mode == "over" then 0 elseif t % 40 < 20 then 0.8 else 0.7)

    for _, foe in state.foes do
        place(foe.e, kit.round(foe.x), kit.round(foe.y))
        local flap = if foe.kind == "moth" then (foe.t // 8 % 2) * 24 else 48 + (foe.t // 3 % 2) * 24
        set(foe.e, "Sprite", "src_x", flap)
        -- For a moment after a spark lands the foe is its own shape in white.
        foe.flash = math.max(0, foe.flash - 1)
        set(foe.e, "Sprite", "src_y", if foe.flash > 0 then 24 else 0)
        if foe.kind == "wasp" then
            set(foe.e, "Sprite", "tint", if foe.mode == "aim" and foe.t % 8 < 4 then 0xff8080 else 0xffffff)
        end
    end
    for _, spark in state.sparks do
        place(spark.e, kit.round(spark.x), kit.round(spark.y))
    end
    for at = #state.puffs, 1, -1 do
        local puff = state.puffs[at]
        puff.life -= 1
        if puff.life <= 0 then
            remove(state.puffs, at)
        elseif puff.life == 5 then
            set(puff.e, "Sprite", "src_x", 120)
        end
    end
    for _, ember in state.embers do
        set(ember.e, "Sprite", "src_x", if t // 10 % 2 == 0 then 16 else 32)
        -- In its last two seconds an ember blinks: take it now or lose it.
        set(ember.e, "Opacity", "alpha", if ember.life < 120 and t % 10 < 5 then 0.3 else 1)
    end
    for at = #state.bits, 1, -1 do
        local speck = state.bits[at]
        speck.x += speck.vx
        speck.y += speck.vy
        speck.life -= 1
        if speck.life <= 0 then
            remove(state.bits, at)
        else
            place(speck.e, kit.round(speck.x), kit.round(speck.y))
            -- Fading in quarters keeps the picture the same on every machine.
            set(speck.e, "Opacity", "alpha", math.ceil(speck.life / speck.whole * 4) / 4)
        end
    end

    -- A sting shakes the yard.
    state.shake = math.max(0, state.shake - 1)
    local by = if state.shake > 0 then (if t % 4 < 2 then 2 else -2) else 0
    set(find("camera"), "Transform", "x", 240 + by)

    -- The top line, written only when it changes.
    local playing = state.mode ~= "title"
    local shown = state.shown
    local score = if playing then string.format("%05d", state.score) else ""
    local wave = if playing and state.wave > 0 then string.format("WAVE %d OF %d", state.wave, WAVES) else ""
    if shown.score ~= score then
        shown.score = score
        words("hud_score", score)
    end
    if shown.wave ~= wave then
        shown.wave = wave
        words("hud_wave", wave)
    end
    for at = 1, 3 do
        local heart = find("heart" .. at)
        set(heart, "Opacity", "alpha", if playing then 1 else 0)
        set(heart, "Sprite", "src_x", if at <= state.lives then 48 else 64)
    end
    -- "WAVE 2" comes up over the yard and fades away.
    if state.mode == "play" then
        state.banner = math.max(0, state.banner - 1)
        set(find("banner"), "Opacity", "alpha", math.min(4, math.ceil(state.banner / 8)) / 4)
    end
    words("prompt", if state.prompt ~= "" and t % 60 < 40 then state.prompt else "")

    local game = find("game")
    if get(game, "Game", "mode") ~= state.mode then
        set(game, "Game", "mode", state.mode)
    end
    set(game, "Game", "wave", state.wave)
    set(game, "Game", "score", state.score)
    set(game, "Game", "lives", state.lives)
    set(game, "Game", "foes", #state.foes)
    set(game, "Game", "steps", state.steps)
end

function step(dt)
    state.t += 1
    state.wait += 1
    local pressed = kit.pressed(state.keys, "shine", input.held("shine"))
    if state.mode == "play" then
        play()
    elseif state.mode == "title" then
        if pressed then
            enter("play")
        end
    else
        -- An end screen: what is left drifts on, and a press, after a moment, starts over.
        foes_move()
        if pressed and state.wait > 60 then
            scene.load("arena.toml")
        end
    end
    draw()
end

-- The engine calls this when a scene has just started, before anything is drawn: once
-- when the game is loaded, and then in the step that asked for a new game in the yard
-- as its file has it.
function on_scene(name)
    -- The game has just been loaded: show the title. Every later call is a new game.
    if not state.mode then
        state.t, state.keys = 0, {}
        build()
        enter("title")
        music.play("sounds/theme.wav", { volume = 0.4 })
        return
    end
    build()
    enter("play")
    music.play("sounds/theme.wav", { volume = 0.4 })
    draw()
end

-- The numbers of things this script keeps in `state`: a test of a change (a landing)
-- holds them to the same things when a thing added to a scene moves them to other numbers.
keeps_things({ "bits.*.e", "embers.*.e", "foes.*.e", "puffs.*.e", "sparks.*.e" })
