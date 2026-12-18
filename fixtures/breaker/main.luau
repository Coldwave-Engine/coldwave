-- Breaker. The whole game: the paddle, the balls, the bricks, the capsules, the screens.
--
-- Positions are world units, one to a pixel of the art, y up; the camera shows them at
-- three times their size. What must survive a step is in `state`; the locals below are
-- constants. The bricks as kit.map reads them are in `state.land` while a step runs and
-- are taken out when it ends, so they are read from the world again every step. Only + - * / and
-- math.floor decide the game, never a sine or a root: a bounce picks its direction from
-- a table, so a recording plays back the same everywhere.

local kit = library("kit.luau")

-- Every sound but the music, at a level where the loudest moment of a game (a bomb, a
-- brick and a capsule at once) is still under what can be played. `frost test` warns of a
-- recorded game that goes over. A settings screen would write this from a slider.
sound.effects(0.65)

-- Change these while the game runs: a reload keeps the world and `state`.
local TUNING = {
    paddle_speed = 210, -- units a second at full axis
    speed_gain = 1.5, -- the ball gets this much faster with every paddle hit
    speed_room = 48, -- and never more than this above the level's speed
    slow = 0.62, -- the ball's speed under a slow capsule
    slow_steps = 480,
    wide_steps = 720,
    combo_steps = 150, -- how long a combo waits for the next brick
    combo_per = 4, -- bricks for each step of the multiplier
    capsule_fall = 44,
    drop_low = 5, -- a capsule falls from every 5th to 8th brick
    drop_high = 8,
    max_balls = 9,
}

local LEFT, RIGHT, TOP = 8, 216, 172 -- the walls' inner faces
local MID = (LEFT + RIGHT) / 2
local PADDLE_Y, PADDLE_TOP = 12, 15
local BALL = 3 -- half the ball's size
local REACH = BALL - 0.1 -- how far from its middle a ball feels for bricks
local THINGS = "art/things.png"
local FIELD_X = MID * 3 -- the field's middle on the 960 by 540 frame
local PANEL_X = 816

-- Where a ball goes off the paddle, by which eighth of the paddle it lands on: 62, 46,
-- 30 and 14 degrees either side of straight up, as numbers so that no sine is taken.
local AIM = {
    { -0.882948, 0.469472 },
    { -0.719340, 0.694658 },
    { -0.5, 0.866025 },
    { -0.241922, 0.970296 },
    { 0.241922, 0.970296 },
    { 0.5, 0.866025 },
    { 0.719340, 0.694658 },
    { 0.882948, 0.469472 },
}

local BREAKS = "rgwsce" -- the bricks a ball can break
local WORTH = { w = 10, g = 20, r = 30, e = 40, s = 50, c = 50 }
local SHADE = { r = 0xf2364b, g = 0xd9b98a, w = 0xeceae6, s = 0x8f939d, c = 0x8f939d, e = 0xfbe6b8, x = 0x4e5462 }
local CAPSULES = { "wide", "multi", "slow" }
local CAPSULE_SHADE = { 0xd9b98a, 0xf2364b, 0xeceae6 }

local WIDE, HIGH = 16, 8 -- a brick, which is one tile of the Tilemap

-- The bricks as kit.map reads them: read once in a step, by whoever asks first, and
-- kept in `state` until the step ends (see `step`), not in a local of this file, which
-- a snapshot of the game would not hold.

local function bricks()
    if not state.land then
        state.land = kit.map(find("bricks"), "")
    end
    return state.land
end

-- Spawning ---------------------------------------------------------------------------

local function place(e, x, y)
    set(e, "Transform", "x", x)
    set(e, "Transform", "y", y)
end

-- A sprite showing the part of things.png at (sx, sy) of size sw by sh, `scale` units to
-- a pixel. `on_screen` keeps it on the frame, where a unit is a frame pixel.
-- `kind` is the component that says what the thing is, or a table with its name.
local function sprite(kind, image, x, y, sx, sy, sw, sh, layer, scale, on_screen)
    local look = { image = image, src_x = sx, src_y = sy, src_w = sw, src_h = sh, w = sw * scale, h = sh * scale, layer = layer }
    return spawn(kind, if on_screen then "Screen" else "Transform", { Transform = { x = x, y = y }, Sprite = look })
end

-- Words on the frame, hidden until they are given a text. `shadow` is the colour of the
-- copy drawn under them, for the banner.
local function words(size, color, layer, shadow)
    local look = { Transform = { x = 0, y = -2000 }, Text = { size = size, color = color, layer = layer } }
    if shadow then
        look.Shadow = { color = shadow }
    end
    return spawn("Word", "Screen", look)
end

-- Writes a text and puts it somewhere; an empty text is parked below the frame. Only
-- what changed is written.
local function say(name, text, x, y)
    local slot = state.words[name]
    if slot.text ~= text then
        slot.text = text
        set(slot.e, "Text", "text", text)
    end
    local to_y = if text == "" then -2000 else y
    if slot.x ~= x or slot.y ~= to_y then
        slot.x, slot.y = x, to_y
        place(slot.e, x, to_y)
    end
end

-- A speck that flies and fades: chips off a brick, sparks off iron.
local function bit(x, y, vx, vy, life, color, big)
    if #state.bits >= 90 then
        return
    end
    local side = if big then 2 else 1
    local e = spawn("Chip", { Transform = { x = x, y = y }, Rect = { w = side, h = side, color = color, layer = 6 }, Blend = {} })
    table.insert(state.bits, { e = e, x = x, y = y, vx = vx, vy = vy, life = life, half = side / 2 })
end

local function burst(x, y, count, speed, color)
    for at = 1, count do
        local vx = (math.random() - 0.5) * 2 * speed
        local vy = (math.random() - 0.3) * 1.6 * speed
        bit(x + (math.random() - 0.5) * 10, y + (math.random() - 0.5) * 4, vx, vy, 14 + math.random(14), color, at % 2 == 0)
    end
end

-- A sheet of light over something for a few steps: a brick struck, the paddle fed.
local function flash(x, y, w, h, color, life)
    local e = spawn("Flash", "Opacity", { Transform = { x = x, y = y }, Rect = { w = w, h = h, color = color, layer = 7 }, Blend = {} })
    table.insert(state.flashes, { e = e, life = life, of = life })
end

-- "+120" rising from a broken brick, on the frame.
local function points(x, y, amount, color)
    local slot = state.pops[state.pop_at]
    state.pop_at = state.pop_at % #state.pops + 1
    slot.life, slot.x, slot.y = 36, kit.round(x * 3), kit.round(y * 3)
    set(slot.e, "Text", "text", "+" .. amount)
    set(slot.e, "Text", "color", color)
end

local function new_ball(x, y, dx, dy, stuck)
    local e = sprite("Ball", THINGS, x, y, 36, 0, 6, 6, 5, 1)
    -- Three fading squares follow a ball along where it has been.
    local trail = {}
    for at = 1, 3 do
        local side = if at == 3 then 2 else 4
        trail[at] = spawn("Trail", {
            Transform = { x = x, y = -2000 },
            Rect = { w = side, h = side, color = 0xf2364b, layer = 4 },
            Opacity = { alpha = 0.9 - at * 0.2 },
            Blend = {},
        })
    end
    -- And a soft light round it, added to what is under it.
    local glow = spawn({ Transform = { x = x, y = y }, Shape = { kind = "disc", w = 12, h = 12, color = 0x2e1014, layer = 3 }, Blend = {} })
    table.insert(state.balls, { e = e, x = x, y = y, dx = dx, dy = dy, stuck = stuck, idle = 0, trail = trail, past = {}, glow = glow })
end

local function clear_table(list)
    for _, item in list do
        despawn(item.e)
        if item.glow then
            despawn(item.glow)
        end
        if item.trail then
            for _, ghost in item.trail do
                despawn(ghost)
            end
        end
    end
end

-- Puts one ball on the paddle, to be launched.
local function serve()
    state.mode = "serve"
    state.hits, state.slow = 0, 0
    new_ball(state.px, PADDLE_TOP + BALL, 0, 1, true)
end

-- Spawns what every level has, when its scene has just started: the paddle, the HUD, the
-- words of the screens. The scene brought the camera, the field and the bricks.
local function build()
    state.land = nil
    local land = bricks()
    local level = find("level")
    state.level = get(level, "Level", "number")
    state.level_name = get(level, "Level", "name")
    state.base_speed = get(level, "Level", "speed")
    state.left = #kit.cells(land, BREAKS)
    state.balls, state.pills, state.bits, state.flashes, state.rings = {}, {}, {}, {}, {}
    state.px, state.pw, state.wide, state.slow, state.hits = MID, 32, 0, 0, 0
    state.combo, state.combo_left, state.shake, state.wait = 0, 0, 0, 0
    state.curtain, state.leaving = 1, ""
    state.drop_in = math.random(TUNING.drop_low, TUNING.drop_high)
    state.paddle = sprite({ name = "paddle" }, THINGS, state.px, PADDLE_Y, 0, 0, 32, 6, 4, 1)
    spawn({ name = "paddle_glow", Transform = { x = state.px, y = PADDLE_Y }, Shape = { kind = "disc", w = 44, h = 6, color = 0x2a0c10, layer = 3 }, Blend = {} })

    state.words = {}
    local function add(name, size, color, layer, shadow)
        state.words[name] = { e = words(size, color, layer, shadow), text = "" }
    end
    add("logo", 4, 0xf2364b, 20)
    add("score_label", 2, 0xd9b98a, 20)
    add("score", 4, 0xeceae6, 20)
    add("combo_label", 2, 0xd9b98a, 20)
    add("combo", 4, 0xf2364b, 20)
    add("level_label", 2, 0xd9b98a, 20)
    add("level_name", 2, 0xeceae6, 20)
    add("lives_label", 2, 0xd9b98a, 20)
    add("power", 2, 0xfbe6b8, 20)
    add("banner", 8, 0xf2364b, 31, 0x6e1626)
    add("line", 3, 0xd9b98a, 31)
    add("stats", 3, 0xeceae6, 31)
    add("prompt", 3, 0xeceae6, 31)
    add("keys", 3, 0xa9b0bc, 31)

    state.pops, state.pop_at = {}, 1
    for at = 1, 6 do
        state.pops[at] = { e = words(2, 0xfbe6b8, 12), life = 0, x = 0, y = 0 }
    end
    state.marks = {}
    for at = 1, 5 do
        state.marks[at] = sprite("Mark", THINGS, PANEL_X + (at - 3) * 40, -2000, 44, 0, 10, 3, 20, 3, true)
    end
    -- The combo's fuse: a bar that runs down until the next brick.
    state.fuse = spawn("Screen", { name = "fuse", Transform = { x = PANEL_X, y = -2000 }, Rect = { h = 6, color = 0xf2364b, layer = 20 } })
    state.shade = sprite({ name = "shade" }, "art/shade.png", 480, -2000, 0, 0, 4, 4, 29, 1, true)
    -- The title and the last screen stand on a wall of their own, over everything.
    state.wall = spawn("Screen", { name = "wall", Transform = { x = 480, y = -2000 }, Rect = { w = 960, h = 540, color = 0x101216, layer = 28 } })
    -- A row of bricks under the title and the last screen.
    state.rule = {}
    for at, kind in { 0, 0, 1, 1, 2, 3, 6, 3, 2, 1, 1, 0, 0 } do
        state.rule[at] = sprite("Mark", "art/bricks.png", 0, -2000, kind * WIDE, 0, WIDE, HIGH, 31, 3, true)
    end
end

-- The screens --------------------------------------------------------------------------

-- Puts up a dark sheet and the words of a screen. `wide` covers the panel as well; `at`
-- is how high each line stands on the frame.
local function screen(wide, banner, banner_size, at, line, stats, prompt, keys)
    local x = if wide then 480 else FIELD_X
    place(state.wall, 480, if wide then 270 else -2000)
    if banner == "" then
        place(state.shade, x, -2000)
    else
        place(state.shade, x, 270)
        set(state.shade, "Sprite", "w", if wide then 960 else 648)
        set(state.shade, "Sprite", "h", 540)
    end
    -- The banner stands half a font pixel off its shadow, whatever its size.
    set(state.words.banner.e, "Text", "size", banner_size)
    set(state.words.banner.e, "Shadow", "x", banner_size / 2)
    set(state.words.banner.e, "Shadow", "y", -banner_size / 2)
    say("banner", banner, x, at.banner or 0)
    say("line", line, x, at.line or 0)
    say("stats", stats, x, at.stats or 0)
    say("keys", keys, x, 84)
    state.prompt, state.prompt_x, state.prompt_y = prompt, x, at.prompt or 118
    for column, brick in state.rule do
        place(brick, x + (column - 7) * 48, if at.rule then at.rule else -2000)
    end
end

local function enter(mode)
    state.mode, state.wait = mode, 0
    if mode == "title" then
        screen(true, "BREAKER", 18, { banner = 372, rule = 268, line = 220, prompt = 136 }, "SETTLE EVERY SCORE", "", "PRESS SPACE", "A D  MOVE      SPACE  LAUNCH")
        -- No wall on the title: the first level's bricks stand dim behind its name.
        place(state.wall, 480, -2000)
    elseif mode == "clear" then
        local bonus = state.lives * 100
        state.score += bonus
        screen(false, "CLEAR", 14, { banner = 372, line = 268, stats = 216 }, state.level_name .. " IS SETTLED", string.format("LIVES BONUS %d", bonus), "SPACE FOR THE NEXT", "")
    elseif mode == "over" then
        screen(false, "GAME\nOVER", 14, { banner = 368, stats = 196 }, "", string.format("SCORE %d", state.score), "SPACE TO TRY AGAIN", "")
    elseif mode == "win" then
        local bonus = state.lives * 500
        state.score += bonus
        screen(true, "ALL SCORES\nSETTLED", 12, { banner = 388, rule = 250, line = 200, stats = 156, prompt = 100 }, string.format("FINAL SCORE %d", state.score), string.format("%d LIVES LEFT    BEST COMBO X%d", state.lives, state.best), "SPACE TO PLAY AGAIN", "")
    else
        screen(false, "", 1, {}, "", "", "", "")
    end
end

-- Bricks ------------------------------------------------------------------------------

local function multiplier()
    return math.min(9, 1 + state.combo // TUNING.combo_per)
end

local function drop(x, y)
    state.drop_in -= 1
    if state.drop_in > 0 or #state.pills >= 4 then
        return
    end
    state.drop_in = math.random(TUNING.drop_low, TUNING.drop_high)
    local kind = math.random(3)
    local e = sprite("Capsule", THINGS, x, y, (kind - 1) * 16, 16, 14, 6, 3, 1)
    table.insert(state.pills, { e = e, x = x, y = y, kind = kind })
end

-- Breaks the brick at `column`, `row`, and whatever powder takes with it.
local function shatter(column, row)
    local land = bricks()
    local queue, at = { { column, row } }, 1
    local total, first_x, first_y = 0, 0, 0
    while at <= #queue do
        local c, r = queue[at][1], queue[at][2]
        at += 1
        local kind = kit.char(land, land.x + c * WIDE + 1, land.y + r * HIGH + 1)
        if kind ~= "" and string.find(BREAKS, kind, 1, true) then
            kit.put(land, c, r, ".")
            state.dirty = true
            local x, y = land.x + (c + 0.5) * WIDE, land.y + (r + 0.5) * HIGH
            state.left -= 1
            state.combo += 1
            state.combo_left = TUNING.combo_steps
            state.best = math.max(state.best, multiplier())
            local amount = WORTH[kind] * multiplier()
            state.score += amount
            if total == 0 then
                first_x, first_y = x, y
            end
            total += amount
            burst(x, y, 7, 46, SHADE[kind])
            flash(x - 0.5, y + 0.5, 15, 7, 0xffffff, 7)
            drop(x, y)
            if kind == "e" then
                state.shake = 14
                state.boom = true
                burst(x, y, 14, 90, 0xf2364b)
                local look = { image = THINGS, src_y = 24, src_w = 10, src_h = 8, layer = 7 }
                local ring = spawn("Ring", "Opacity", { Transform = { x = x, y = y }, Sprite = look })
                table.insert(state.rings, { e = ring, life = 12, of = 12 })
                for dr = -1, 1 do
                    for dc = -1, 1 do
                        if dr ~= 0 or dc ~= 0 then
                            table.insert(queue, { c + dc, r + dr })
                        end
                    end
                end
            end
        end
    end
    if total > 0 then
        points(first_x, first_y + 8, total, if multiplier() > 1 then 0xf2364b else 0xfbe6b8)
    end
end

-- A ball struck the brick at this world position.
local function strike(ball, x, y)
    local land = bricks()
    local column, row = math.floor((x - land.x) / WIDE), math.floor((y - land.y) / HIGH)
    local kind = kit.char(land, x, y)
    local bx, by = land.x + (column + 0.5) * WIDE, land.y + (row + 0.5) * HIGH
    if kind == "x" then
        state.sounds.iron = true
        burst(ball.x, ball.y, 3, 30, SHADE.x)
        flash(bx - 0.5, by + 0.5, 15, 7, 0xd9b98a, 4)
    elseif kind == "s" then
        kit.put(land, column, row, "c")
        state.dirty = true
        state.sounds.steel = true
        state.shake = math.max(state.shake, 3)
        burst(ball.x, ball.y, 4, 34, SHADE.s)
        flash(bx - 0.5, by + 0.5, 15, 7, 0xffffff, 5)
    else
        ball.idle = 0
        state.sounds.brick = true
        state.shake = math.max(state.shake, 2)
        shatter(column, row)
    end
end

local function solid(x, y)
    return kit.char(bricks(), x, y) ~= "." and kit.char(bricks(), x, y) ~= ""
end

-- The balls ------------------------------------------------------------------------------

-- Moves one ball `far` units along its way, bouncing off walls, bricks and the paddle.
local function fly(ball, far)
    -- Sideways first.
    local nx = ball.x + ball.dx * far
    if nx < LEFT + BALL then
        nx, ball.dx = 2 * (LEFT + BALL) - nx, -ball.dx
        state.sounds.wall = true
    elseif nx > RIGHT - BALL then
        nx, ball.dx = 2 * (RIGHT - BALL) - nx, -ball.dx
        state.sounds.wall = true
    else
        local edge = nx + (if ball.dx > 0 then BALL else -BALL)
        local low, high = solid(edge, ball.y - REACH), solid(edge, ball.y + REACH)
        if low or high then
            if low then
                strike(ball, edge, ball.y - REACH)
            end
            if high and (not low or math.floor((ball.y - REACH - 68) / HIGH) ~= math.floor((ball.y + REACH - 68) / HIGH)) then
                strike(ball, edge, ball.y + REACH)
            end
            nx, ball.dx = ball.x, -ball.dx
        end
    end
    ball.x = nx

    -- Then up or down.
    local ny = ball.y + ball.dy * far
    if ny > TOP - BALL then
        ny, ball.dy = 2 * (TOP - BALL) - ny, -ball.dy
        state.sounds.wall = true
    else
        local edge = ny + (if ball.dy > 0 then BALL else -BALL)
        local left, right = solid(ball.x - REACH, edge), solid(ball.x + REACH, edge)
        if left or right then
            if left then
                strike(ball, ball.x - REACH, edge)
            end
            if right and (not left or math.floor((ball.x - REACH - 8) / WIDE) ~= math.floor((ball.x + REACH - 8) / WIDE)) then
                strike(ball, ball.x + REACH, edge)
            end
            ny, ball.dy = ball.y, -ball.dy
        end
    end

    -- The paddle: the ball's underside came down onto its top.
    if ball.dy < 0 and ny - BALL <= PADDLE_TOP and ny - BALL >= PADDLE_TOP - 4 then
        local reach = state.pw / 2 + BALL
        local off = (ball.x - state.px) / reach
        if off >= -1 and off <= 1 then
            local zone = kit.clamp(math.floor((off + 1) * 4) + 1, 1, 8)
            ball.dx, ball.dy = AIM[zone][1], AIM[zone][2]
            ny = PADDLE_TOP + BALL
            ball.idle = 0
            state.hits += 1
            state.sounds.paddle = true
            flash(state.px, PADDLE_Y, state.pw - 2, 6, 0xffffff, 5)
        end
    end
    ball.y = ny
end

local function balls(dt)
    local speed = math.min(state.base_speed + state.hits * TUNING.speed_gain, state.base_speed + TUNING.speed_room)
    if state.slow > 0 then
        speed *= TUNING.slow
    end
    state.speed = speed
    for at = #state.balls, 1, -1 do
        local ball = state.balls[at]
        fly(ball, speed * dt / 2)
        fly(ball, speed * dt / 2)
        -- A ball that has broken nothing and met no paddle for a long while is caught in
        -- a loop between iron and wall: turn it a little.
        ball.idle += 1
        if ball.idle > 900 then
            ball.idle = 0
            local zone = if ball.dx > 0 then 6 else 3
            ball.dx, ball.dy = AIM[zone][1], if ball.dy > 0 then AIM[zone][2] else -AIM[zone][2]
        end
        if ball.y < -6 then
            clear_table({ ball })
            table.remove(state.balls, at)
        end
    end
end

-- Capsules ------------------------------------------------------------------------------

local function take(pill)
    state.score += 50 * multiplier()
    state.sounds.power = true
    flash(state.px, PADDLE_Y, state.pw, 6, 0xffffff, 8)
    burst(pill.x, PADDLE_TOP, 8, 50, CAPSULE_SHADE[pill.kind])
    local kind = CAPSULES[pill.kind]
    if kind == "wide" then
        state.wide = TUNING.wide_steps
    elseif kind == "slow" then
        state.slow = TUNING.slow_steps
    else
        -- Every ball becomes three: itself, its mirror image and one on another line.
        for at = 1, #state.balls do
            local ball = state.balls[at]
            if #state.balls + 2 > TUNING.max_balls then
                break
            end
            local up = if ball.dy > 0 then 1 else -1
            local zone = if math.abs(ball.dx) < 0.6 then 8 else 5
            new_ball(ball.x, ball.y, -ball.dx, ball.dy, false)
            new_ball(ball.x, ball.y, AIM[zone][1], AIM[zone][2] * up, false)
        end
    end
end

local function capsules(dt)
    for at = #state.pills, 1, -1 do
        local pill = state.pills[at]
        pill.y -= TUNING.capsule_fall * dt
        if kit.overlap(pill.x, pill.y, 7, 3, state.px, PADDLE_Y, state.pw / 2, 3) then
            take(pill)
            despawn(pill.e)
            table.remove(state.pills, at)
        elseif pill.y < -6 then
            despawn(pill.e)
            table.remove(state.pills, at)
        else
            place(pill.e, pill.x, kit.round(pill.y * 3) / 3)
        end
    end
end

-- One step of play --------------------------------------------------------------------------

local function paddle(dt)
    state.wide = math.max(0, state.wide - 1)
    state.slow = math.max(0, state.slow - 1)
    local want = if state.wide > 0 then 48 else 32
    if state.pw ~= want then
        state.pw = want
        set(state.paddle, "Sprite", "src_y", if want == 48 then 8 else 0)
        set(state.paddle, "Sprite", "src_w", want)
        set(state.paddle, "Sprite", "w", want)
    end
    local axis = kit.clamp(input.get("move"), -1, 1)
    state.px = kit.clamp(state.px + axis * TUNING.paddle_speed * dt, LEFT + state.pw / 2, RIGHT - state.pw / 2)
end

local function play(dt, pressed)
    paddle(dt)
    if state.mode == "serve" then
        local ball = state.balls[1]
        ball.x, ball.y = state.px, PADDLE_TOP + BALL
        if pressed then
            local zone = if math.random(2) == 1 then 3 else 6
            ball.dx, ball.dy, ball.stuck = AIM[zone][1], AIM[zone][2], false
            state.mode = "play"
            sound.play("sounds/launch.wav", { volume = 0.7 })
        end
    else
        balls(dt)
    end
    capsules(dt)

    state.combo_left = math.max(0, state.combo_left - 1)
    if state.combo_left == 0 then
        state.combo = 0
    end

    if state.left <= 0 then
        state.combo, state.combo_left = 0, 0
        clear_table(state.balls)
        clear_table(state.pills)
        state.balls, state.pills = {}, {}
        sound.play("sounds/clear.wav")
        if state.level >= 3 then
            music.stop()
            enter("win")
        else
            enter("clear")
        end
    elseif state.mode == "play" and #state.balls == 0 then
        state.lives -= 1
        state.shake = 16
        state.combo, state.combo_left = 0, 0
        clear_table(state.pills)
        state.pills = {}
        state.wide = 0
        burst(state.px, PADDLE_Y, 12, 70, 0xf2364b)
        if state.lives <= 0 then
            music.stop()
            sound.play("sounds/over.wav")
            enter("over")
        else
            sound.play("sounds/lose.wav")
            serve()
        end
    end
end

-- Asked for by many balls in one step, heard once.
local function sounds()
    local asked = state.sounds
    if asked.brick then
        sound.play("sounds/brick.wav", { volume = 0.8, pitch = 1 + math.min(state.combo, 24) * 0.035 })
    end
    if state.boom then
        sound.play("sounds/boom.wav")
    end
    if asked.steel then
        sound.play("sounds/steel.wav", { volume = 0.7 })
    end
    if asked.iron then
        sound.play("sounds/iron.wav", { volume = 0.7 })
    end
    if asked.paddle then
        sound.play("sounds/paddle.wav")
    end
    if asked.wall then
        sound.play("sounds/wall.wav", { volume = 0.5 })
    end
    if asked.power then
        sound.play("sounds/power.wav", { volume = 0.8 })
    end
    state.sounds, state.boom = {}, false
end

-- Drawing ---------------------------------------------------------------------------------

local function third(value)
    return kit.round(value * 3) / 3
end

local function draw(dt)
    if state.dirty then
        kit.write(bricks())
        state.dirty = false
    end
    place(state.paddle, third(state.px), PADDLE_Y)
    local glow = find("paddle_glow")
    place(glow, third(state.px), PADDLE_Y)
    set(glow, "Shape", "w", state.pw + 12)
    for _, ball in state.balls do
        local x, y = third(ball.x), third(ball.y)
        place(ball.e, x, y)
        place(ball.glow, x, y)
        table.insert(ball.past, 1, { x, y })
        ball.past[8] = nil
        for at, ghost in ball.trail do
            local was = ball.past[at * 2 + 1]
            if was and not ball.stuck then
                place(ghost, was[1], was[2])
            else
                place(ghost, x, -2000)
            end
        end
    end

    for at = #state.bits, 1, -1 do
        local speck = state.bits[at]
        speck.life -= 1
        if speck.life <= 0 then
            despawn(speck.e)
            table.remove(state.bits, at)
        else
            speck.vy -= 300 * dt
            speck.x += speck.vx * dt
            speck.y += speck.vy * dt
            place(speck.e, kit.round(speck.x) + speck.half, kit.round(speck.y) + speck.half)
        end
    end
    for at = #state.flashes, 1, -1 do
        local sheet = state.flashes[at]
        sheet.life -= 1
        if sheet.life <= 0 then
            despawn(sheet.e)
            table.remove(state.flashes, at)
        else
            set(sheet.e, "Opacity", "alpha", 0.85 * sheet.life / sheet.of)
        end
    end
    for at = #state.rings, 1, -1 do
        local ring = state.rings[at]
        ring.life -= 1
        if ring.life <= 0 then
            despawn(ring.e)
            table.remove(state.rings, at)
        else
            local grown = ring.of - ring.life
            set(ring.e, "Sprite", "w", 20 + grown * 6)
            set(ring.e, "Sprite", "h", 16 + grown * 4)
            set(ring.e, "Opacity", "alpha", ring.life / ring.of)
        end
    end
    for _, pop in state.pops do
        if pop.life > 0 then
            pop.life -= 1
            pop.y += 1
            place(pop.e, pop.x, if pop.life == 0 then -2000 else pop.y)
        end
    end

    -- The shake: the camera a frame pixel or two off its place, a new way every other step.
    local camera = find("camera")
    state.shake = math.max(0, state.shake - 1)
    if state.shake > 0 then
        local by = math.ceil(state.shake / 5) / 3
        local turn = (state.t // 2) % 4
        set(camera, "Transform", "x", 160 + (if turn == 0 then by elseif turn == 2 then -by else 0))
        set(camera, "Transform", "y", 90 + (if turn == 1 then by elseif turn == 3 then -by else 0))
    elseif get(camera, "Transform", "x") ~= 160 or get(camera, "Transform", "y") ~= 90 then
        place(camera, 160, 90)
    end

    -- The panel.
    local hud = state.mode ~= "title" and state.mode ~= "win"
    say("logo", "BREAKER", PANEL_X, 484)
    say("score_label", "SCORE", PANEL_X, 400)
    say("score", string.format("%06d", state.score), PANEL_X, 364)
    say("combo_label", "COMBO", PANEL_X, 280)
    local times = multiplier()
    say("combo", "x" .. times, PANEL_X, 246)
    local fuse = kit.round(200 * state.combo_left / TUNING.combo_steps / 2) * 2
    set(state.fuse, "Rect", "w", math.max(fuse, 2))
    place(state.fuse, PANEL_X, if fuse > 0 and hud then 219 else -2000)
    say("level_label", string.format("LEVEL %d OF 3", state.level), PANEL_X, 172)
    say("level_name", state.level_name, PANEL_X, 140)
    say("lives_label", "LIVES", PANEL_X, 72)
    for at, mark in state.marks do
        local shown = at <= math.max(state.lives, 3)
        set(mark, "Sprite", "src_x", if at <= state.lives then 44 else 12)
        set(mark, "Sprite", "src_y", if at <= state.lives then 0 else 26)
        place(mark, PANEL_X + (at - 2) * 40, if shown and hud then 44 else -2000)
    end
    local power = ""
    if state.wide > 0 then
        power = "WIDE " .. (state.wide // 60 + 1)
    end
    if state.slow > 0 then
        power = (if power == "" then "" else power .. "   ") .. "SLOW " .. (state.slow // 60 + 1)
    end
    say("power", if state.mode == "play" or state.mode == "serve" then power else "", FIELD_X, 12)

    local prompt = if state.prompt ~= "" and state.t % 60 < 40 and state.wait > 40 then state.prompt else ""
    say("prompt", prompt, state.prompt_x, state.prompt_y)

    -- The curtain: drawn across before the next level is loaded, and back when it is here.
    local curtain = find("curtain")
    if get(curtain, "Opacity", "alpha") ~= state.curtain then
        set(curtain, "Opacity", "alpha", state.curtain)
        place(curtain, 480, if state.curtain > 0 then 270 else -2000)
    end

    local game = find("game")
    if get(game, "Game", "mode") ~= state.mode then
        set(game, "Game", "mode", state.mode)
    end
    set(game, "Game", "level", state.level)
    set(game, "Game", "score", state.score)
    set(game, "Game", "lives", state.lives)
    set(game, "Game", "combo", state.combo)
    set(game, "Game", "left", state.left)
    set(game, "Game", "balls", #state.balls)
end

local function new_game()
    state.score, state.lives, state.best = 0, 3, 1
end

-- A new level, or the first again: fill it and put a ball on the paddle.
local function begin()
    build()
    enter("play")
    serve()
end


-- What the game does in a step. The step itself is below, around it.
local function turn(dt)
    state.t += 1
    state.wait += 1
    local pressed = kit.pressed(state.keys, "launch", input.held("launch"))

    -- Leaving for another level: the curtain closes first, and the scene is loaded behind it.
    if state.leaving ~= "" then
        state.curtain = math.min(1, state.curtain + 0.125)
        if state.curtain >= 1 then
            draw(dt)
            scene.load(state.leaving)
            return
        end
    else
        state.curtain = math.max(0, state.curtain - 0.125)
        if state.mode == "serve" or state.mode == "play" then
            play(dt, pressed)
        elseif state.mode == "title" then
            if pressed then
                enter("play")
                serve()
            end
        elseif state.mode == "clear" then
            -- Space moves on after a moment; so does waiting.
            if (pressed and state.wait > 40) or state.wait > 240 then
                state.leaving = string.format("level%d.toml", state.level + 1)
            end
        elseif pressed and state.wait > 40 then
            -- Over or won: a new game from the first level.
            new_game()
            music.play("sounds/theme.wav", { volume = 0.4 })
            state.leaving = "level1.toml"
        end
    end
    sounds()
    draw(dt)
end

-- The engine calls this when a scene has just started, before anything is drawn: once
-- when the game is loaded, and then in the step that asked for a level. `state` is
-- kept, the entities are new.
local function start(name)
    -- The game has just been loaded: show the title. Every later call is a level.
    if not state.mode then
        state.t, state.keys, state.sounds, state.boom, state.dirty = 0, {}, {}, false, false
        new_game()
        build()
        enter("title")
        music.play("sounds/theme.wav", { volume = 0.4 })
        return
    end
    begin()
    draw(0)
end

-- The world is the truth about the bricks: what was read of it goes when the step ends,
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
keeps_things({ "balls.*.e", "balls.*.glow", "balls.*.trail.*", "bits.*.e", "flashes.*.e", "fuse", "marks.*", "paddle", "pills.*.e", "pops.*.e", "rings.*.e", "rule.*", "shade", "wall", "words.banner.e", "words.combo.e", "words.combo_label.e", "words.keys.e", "words.level_label.e", "words.level_name.e", "words.line.e", "words.lives_label.e", "words.logo.e", "words.power.e", "words.prompt.e", "words.score.e", "words.score_label.e", "words.stats.e" })
