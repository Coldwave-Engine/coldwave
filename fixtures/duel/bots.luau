-- A bot for each paddle no person plays: it follows the ball, a little slower than a
-- person can. It runs after duel.luau, which rests a paddle nobody plays, and stops the
-- step a person takes the seat (`input.person`). Every machine plays the same bots.

local SPEED = 240

-- Whoever opens the game is in it: the room of the link, else any with a seat, else a new
-- one, where the bots play until others come. Asked once, by a machine that is alone.
function on_scene()
    local room = net.state()
    if room.phase == "alone" then
        net.join(room.invited)
    end
end

function step()
    local ball = find("ball")
    local x, y = get(ball, "Transform", "x"), get(ball, "Transform", "y")
    for _, paddle in each("Paddle", "Transform") do
        if not input.person(get(paddle, "Paddle", "player")) then
            local across = get(paddle, "Paddle", "across")
            local at = get(paddle, "Transform", if across then "x" else "y")
            local least, most = if across then 84 else 44, if across then 556 else 316
            local way = math.clamp(if across then x else y, least, most) - at
            local speed = if math.abs(way) < 8 then 0 else SPEED * math.sign(way)
            set(paddle, "Body", if across then "vx" else "vy", speed)
        end
    end
end
