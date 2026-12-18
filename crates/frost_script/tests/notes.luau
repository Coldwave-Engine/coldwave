-- A tiny game rule, end to end: run, jump under gravity, land on the ground at y = 0,
-- and collect the notes you touch.

local SPEED, JUMP, GRAVITY, REACH = 4, 6, -20, 0.5

state.score = state.score or 0

function step(dt)
    for _, player in each("Player", "Position", "Velocity") do
        local who = get(player, "Player", "index")
        local x, y = get(player, "Position", "x"), get(player, "Position", "y")
        local vx, vy = input.get("move_x", who) * SPEED, get(player, "Velocity", "y")

        if y <= 0 and input.held("jump", who) then
            vy = JUMP
        end
        vy += GRAVITY * dt
        x += vx * dt
        y += vy * dt
        if y <= 0 then
            y, vy = 0, 0
        end

        set(player, "Position", "x", x)
        set(player, "Position", "y", y)
        set(player, "Velocity", "x", vx)
        set(player, "Velocity", "y", vy)

        for _, note in each("Note", "Position") do
            local dx = get(note, "Position", "x") - x
            local dy = get(note, "Position", "y") - y
            if math.abs(dx) < REACH and math.abs(dy) < REACH then
                despawn(note)
                state.score += 1
                send("collected", player, state.score)
            end
        end
    end
end
