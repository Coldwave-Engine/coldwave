-- Moves the hero with the move_x action, spins every Spinner, and turns a touched coin
-- into points: an event sent in one place and read in another.
state.score = state.score or 0

local SPEED = 90

function step(dt)
    local hero = find("hero")
    set(hero, "Transform", "x", get(hero, "Transform", "x") + input.get("move_x") * SPEED * dt)

    for _, thing in ipairs(each("Spinner", "Rotation")) do
        local angle = get(thing, "Rotation", "angle") + get(thing, "Spinner", "speed") * dt
        set(thing, "Rotation", "angle", angle % 360)
    end

    local coin = find("coin")
    if coin and math.abs(get(coin, "Transform", "x") - get(hero, "Transform", "x")) < 10 then
        send("picked", coin, get(coin, "Coin", "value"))
        despawn(coin)
    end

    for _, picked in ipairs(events("picked")) do
        state.score += picked.value
        set(find("score"), "Text", "text", "SCORE " .. state.score)
    end
end
