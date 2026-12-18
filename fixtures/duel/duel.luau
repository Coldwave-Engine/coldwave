-- Duel: a two-player game made to be played over a network. Each player moves a
-- paddle up and down (input.get("move", player)); the ball and a crate in the middle
-- are bodies of the physics, so the game is the physics and the players' inputs, and
-- nothing else. A ball past a paddle is a point to the other player and is served
-- again from the middle, toward the player who lost it.

local SPEED, SERVE = 300, 260

local function show(m)
    for player = 0, 1 do
        local score = find("score_" .. player)
        if score then
            set(score, "Text", "text", tostring(get(m, "Match", "score" .. player)))
        end
    end
end

function on_scene()
    show(find("match"))
end

function step(dt)
    -- Before the court (lobby.toml's menu) there is nothing to play.
    if not find("match") then
        return
    end
    for _, paddle in each("Paddle", "Transform") do
        local player = get(paddle, "Paddle", "player")
        local y = get(paddle, "Transform", "y")
        local speed = input.get("move", player) * SPEED
        if get(paddle, "Paddle", "across") then
            -- Four players: the third and fourth move along the bottom and the top.
            local x = get(paddle, "Transform", "x")
            if (x > 556 and speed > 0) or (x < 84 and speed < 0) then
                speed = 0
            end
            set(paddle, "Body", "vx", speed)
        else
            -- The paddle stops at the walls.
            if (y > 316 and speed > 0) or (y < 44 and speed < 0) then
                speed = 0
            end
            set(paddle, "Body", "vy", speed)
        end
    end

    local ball, m = find("ball"), find("match")
    for _, event in events("contact_enter") do
        if event.entity == ball or event.other == ball then
            sound.play("sounds/hit.wav", { at = ball })
        end
    end

    -- Keep the ball moving across: a ball that bounced into a slow line is sped up.
    local vx = get(ball, "Body", "vx")
    -- How far the ball has gone across, in units: written every step, so a world that
    -- went another way says which line wrote what differs.
    set(m, "Match", "travel", get(m, "Match", "travel") + math.abs(vx) * dt)
    if math.abs(vx) < 120 then
        set(ball, "Body", "vx", if vx < 0 then -160 else 160)
    end

    local x, y = get(ball, "Transform", "x"), get(ball, "Transform", "y")
    local across = x < -10 or x > 650
    if across or y < -10 or y > 370 then
        local scorer = if x < 320 then 1 else 0
        if across then
            local field = "score" .. scorer
            set(m, "Match", field, get(m, "Match", field) + 1)
        end
        set(m, "Match", "serves", get(m, "Match", "serves") + 1)
        show(m)
        sound.play("sounds/point.wav")
        -- Served toward the player who lost the point, up and down by turns.
        local toward = if scorer == 0 then 1 else -1
        local up = if get(m, "Match", "serves") % 2 == 0 then 1 else -1
        set(ball, "Transform", "x", 320)
        set(ball, "Transform", "y", 290)
        set(ball, "Body", "vx", toward * SERVE)
        set(ball, "Body", "vy", up * 140)
    end
end
