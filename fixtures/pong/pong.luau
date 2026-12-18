-- Two-player Pong. Player 0 is the left paddle, player 1 the right one; each moves with
-- the "move" axis (1 up, -1 down). First to WIN_SCORE points wins and the game stops.
-- The score is in the `Match` component of the entity named "match".

-- Change these while the game runs: a reload keeps the world and `state`.
local TUNING = {
    ball_speed = 420, -- units a second at the serve
    rally_gain = 0.04, -- the ball gets this much faster with every paddle hit
    max_gain = 1.8, -- and never faster than this times ball_speed
    paddle_speed = 330, -- units a second at full axis
    max_angle = math.rad(55), -- bounce angle at the very edge of a paddle
    serve_angle = math.rad(25), -- a serve leaves within this angle of level
    serve_delay = 45, -- steps between a point and the next serve
}
local W, H = 960, 540
local WIN_SCORE = 5

local function clamp(v, lo, hi)
    return math.max(lo, math.min(hi, v))
end

local function move_paddles(dt)
    for _, p in each("Paddle", "Transform", "Rect") do
        local half = get(p, "Rect", "h") / 2
        local axis = clamp(input.get("move", get(p, "Paddle", "player")), -1, 1)
        local y = get(p, "Transform", "y") + axis * TUNING.paddle_speed * dt
        set(p, "Transform", "y", clamp(y, half, H - half))
    end
end

local function show_score(m)
    for player = 0, 1 do
        set(find("score_" .. player), "Text", "text", tostring(get(m, "Match", "score" .. player)))
    end
end

-- Puts the ball in the middle, at rest, to be served toward `to` after the delay.
local function park(ball, m, to)
    set(ball, "Transform", "x", W / 2)
    set(ball, "Transform", "y", H / 2)
    set(ball, "Ball", "dx", 0)
    set(ball, "Ball", "dy", 0)
    set(ball, "Ball", "rally", 0)
    set(m, "Match", "serve_to", to)
    set(m, "Match", "serve_in", TUNING.serve_delay)
end

local function serve(ball, m)
    local to = get(m, "Match", "serve_to")
    if to < 0 then
        to = math.random(2) - 1 -- the first serve of a match goes either way
    end
    local angle = (math.random() * 2 - 1) * TUNING.serve_angle
    set(ball, "Ball", "dx", math.cos(angle) * (if to == 0 then -1 else 1))
    set(ball, "Ball", "dy", math.sin(angle))
    send("serve", ball, to)
end

local function point(ball, m, scorer)
    local field = "score" .. scorer
    local score = get(m, "Match", field) + 1
    set(m, "Match", field, score)
    show_score(m)
    send("point", ball, scorer)
    sound.play(if score >= WIN_SCORE then "sounds/win.wav" else "sounds/point.wav")
    if score >= WIN_SCORE then
        set(m, "Match", "winner", scorer)
        set(find("banner"), "Text", "text", if scorer == 0 then "LEFT WINS" else "RIGHT WINS")
        send("win", ball, scorer)
    end
    park(ball, m, 1 - scorer) -- served toward the player who lost the point
end

local function move_ball(ball, m, dt)
    local x, y = get(ball, "Transform", "x"), get(ball, "Transform", "y")
    local bw, bh = get(ball, "Rect", "w"), get(ball, "Rect", "h")
    local dx, dy = get(ball, "Ball", "dx"), get(ball, "Ball", "dy")
    local rally = get(ball, "Ball", "rally")
    local speed = TUNING.ball_speed * math.min(1 + rally * TUNING.rally_gain, TUNING.max_gain)
    local nx, ny = x + dx * speed * dt, y + dy * speed * dt

    -- Top and bottom walls.
    if ny > H - bh / 2 then
        ny = 2 * (H - bh / 2) - ny
        dy = -math.abs(dy)
        sound.play("sounds/wall.wav", { volume = 0.6 })
    elseif ny < bh / 2 then
        ny = 2 * (bh / 2) - ny
        dy = math.abs(dy)
        sound.play("sounds/wall.wav", { volume = 0.6 })
    end

    -- Paddles: the ball's leading edge crossed the paddle's face during this step.
    for _, p in each("Paddle", "Transform", "Rect") do
        local px, py = get(p, "Transform", "x"), get(p, "Transform", "y")
        local pw, ph = get(p, "Rect", "w"), get(p, "Rect", "h")
        local side = if px < W / 2 then 1 else -1 -- the way the ball leaves this paddle
        local face = px + side * (pw + bw) / 2 -- ball centre x when touching the face
        local crossed = dx * side < 0 and (x - face) * side >= 0 and (nx - face) * side <= 0
        if crossed and math.abs(ny - py) <= (ph + bh) / 2 then
            local offset = clamp((ny - py) / ((ph + bh) / 2), -1, 1)
            local angle = offset * TUNING.max_angle
            dx, dy = side * math.cos(angle), math.sin(angle)
            nx = face + (face - nx)
            rally += 1
            send("hit", p, offset)
            -- A long rally sounds higher and higher.
            sound.play("sounds/hit.wav", { pitch = 1 + math.min(rally, 12) * 0.03 })
        end
    end

    set(ball, "Transform", "x", nx)
    set(ball, "Transform", "y", ny)
    set(ball, "Ball", "dx", dx)
    set(ball, "Ball", "dy", dy)
    set(ball, "Ball", "rally", rally)

    if nx < -bw then
        point(ball, m, 1)
    elseif nx > W + bw then
        point(ball, m, 0)
    end
end

-- The title moment: the name fades as the first serve leaves, the keys a little later.
-- Only what is drawn changes: nothing here touches the match.
local function intro(dt)
    if (state.intro or 0) > 4 then
        return -- over: nothing changes any more, so a finished match stands still
    end
    state.intro = (state.intro or 0) + dt
    local name = clamp(1 - (state.intro - 0.9) / 0.5, 0, 1)
    local keys = clamp(1 - (state.intro - 3) / 0.6, 0, 1)
    set(find("title"), "Opacity", "alpha", name)
    set(find("title_line"), "Opacity", "alpha", name)
    set(find("keys_0"), "Opacity", "alpha", keys)
    set(find("keys_1"), "Opacity", "alpha", keys)
end

-- The look: light and motion that follow the match and never change it. It reads the
-- match and the events the rules sent, and writes only the things at the end of
-- court.toml; its own numbers are in `state.look`. Delete it and the match is the same.
local COLOUR = { [0] = 0x4fe3ff, [1] = 0xff5fa8 } -- left cyan, right pink
local SHAKE = { 0, 3, -4, 2, -3, 4, -2, 1 } -- a fixed jolt pattern: no randomness to spend

local function fade(v, dt, per_second)
    return math.max(0, v - dt * per_second)
end

local function hit_flash(ball, paddle)
    local side = get(paddle, "Paddle", "player")
    local x, y = get(ball, "Transform", "x"), get(ball, "Transform", "y")
    local ring, sparks = find("ring"), find("sparks")
    state.look["flash" .. side] = 1
    state.look.last = side
    set(ring, "Transform", "x", x)
    set(ring, "Transform", "y", y)
    set(ring, "Shape", "color", COLOUR[side])
    set(ring, "Scale", "x", 0.4)
    set(ring, "Scale", "y", 0.4)
    tween(ring, "Scale", "x", 2.8, 0.35, { ease = "out_cubic" })
    tween(ring, "Scale", "y", 2.8, 0.35, { ease = "out_cubic" })
    tween(ring, "Opacity", "alpha", 0, 0.35, { from = 1, ease = "out_quad" })
    set(sparks, "Transform", "x", x)
    set(sparks, "Transform", "y", y)
    set(sparks, "Rotation", "angle", if side == 0 then -90 else 90) -- thrown back into play
    set(sparks, "Emitter", "color", COLOUR[side])
    emit(sparks, 20)
end

local function look(dt)
    state.look = state.look or { t = 0, last = -1, flash0 = 0, flash1 = 0, pop0 = 0, pop1 = 0, shake = 0, wash = 0 }
    local l, ball = state.look, find("ball")
    local winner = get(find("match"), "Match", "winner")
    if winner >= 0 then
        -- Won: the court settles at once into the winner's colour and then stands still,
        -- as the match does.
        if not l.over then
            l.over = true
            set(find("camera"), "Transform", "x", 480)
            set(find("camera"), "Transform", "y", 270)
            set(find("wash"), "Rect", "color", COLOUR[winner])
            set(find("wash"), "Opacity", "alpha", 0.08)
            set(find("banner"), "Text", "color", COLOUR[winner])
            for side = 0, 1 do
                set(find("score_" .. side), "Text", "size", 6)
                set(find("glow_" .. side), "Opacity", "alpha", 0.04)
                set(find("paddle_" .. side), "Rect", "color", COLOUR[side])
            end
            for k = 1, 6 do
                set(find("trail_" .. k), "Opacity", "alpha", 0)
            end
        end
        return
    end
    l.t += 1
    for _, hit in events("hit") do
        hit_flash(ball, hit.entity)
    end
    for _, point in events("point") do
        l["pop" .. point.value], l.shake, l.wash = 1, 1, 1
        set(find("wash"), "Rect", "color", COLOUR[point.value])
    end

    -- Each paddle's light follows it and flares after a hit; its score pops after a point.
    for side = 0, 1 do
        local paddle, glow = find("paddle_" .. side), find("glow_" .. side)
        local flash = l["flash" .. side]
        set(glow, "Transform", "y", get(paddle, "Transform", "y"))
        set(glow, "Opacity", "alpha", 0.04 + 0.3 * flash)
        set(paddle, "Rect", "color", if flash > 0.6 then 0xffffff else COLOUR[side])
        local pop = l["pop" .. side]
        set(find("score_" .. side), "Text", "size", 6 + math.round(4 * pop * pop))
        l["flash" .. side] = fade(flash, dt, 3)
        l["pop" .. side] = fade(pop, dt, 2.5)
    end

    -- The ball's light, and a trail of dots in the colour of the last paddle to hit it.
    local bx, by = get(ball, "Transform", "x"), get(ball, "Transform", "y")
    local moving = get(ball, "Ball", "dx") ~= 0
    set(find("ball_glow"), "Transform", "x", bx)
    set(find("ball_glow"), "Transform", "y", by)
    l.trail = l.trail or {}
    table.insert(l.trail, 1, { bx, by }) -- where the ball has been, newest first
    l.trail[13] = nil
    for k = 1, 6 do
        local dot, at = find("trail_" .. k), l.trail[2 * k] or l.trail[#l.trail]
        set(dot, "Transform", "x", at[1])
        set(dot, "Transform", "y", at[2])
        set(dot, "Opacity", "alpha", if moving then 0.8 * (7 - k) / 6 else 0)
        set(dot, "Shape", "color", COLOUR[l.last] or 0xfff4dc)
    end

    -- A point shakes the court on whole units and washes it in the scorer's colour.
    local jolt = math.round(SHAKE[l.t % #SHAKE + 1] * l.shake * l.shake * 2)
    set(find("camera"), "Transform", "x", 480 + jolt)
    set(find("camera"), "Transform", "y", 270 - jolt / 2)
    set(find("wash"), "Opacity", "alpha", 0.1 * l.wash * l.wash)
    l.shake, l.wash = fade(l.shake, dt, 2.5), fade(l.wash, dt, 2)
end

-- The rules of one step.
local function play(dt)
    local m, ball = find("match"), find("ball")
    if get(m, "Match", "winner") >= 0 then
        return -- the match is over: nothing moves
    end
    move_paddles(dt)
    local wait = get(m, "Match", "serve_in")
    if wait > 0 then
        set(m, "Match", "serve_in", wait - 1)
        if wait == 1 then
            serve(ball, m)
        end
    else
        move_ball(ball, m, dt)
    end
end

function step(dt)
    intro(dt)
    play(dt)
    look(dt) -- after the rules, so it sees the events they sent this step
end
