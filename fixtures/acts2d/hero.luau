-- Moves the hero by input: left and right, a jump, and gravity down to the ground. It
-- chooses no clip: the acts in game.toml do, from Hero's fields and the `jump` event.
function step(dt)
    local hero = find("hero")
    local vx = 0
    if input.held("left") then vx -= 60 end
    if input.held("right") then vx += 60 end
    local vy, grounded = get(hero, "Hero", "vy"), get(hero, "Hero", "grounded")
    if grounded and input.held("jump") then
        vy, grounded = 150, false
        send("jump", hero)
    end
    local x, y = get(hero, "Transform", "x") + vx * dt, get(hero, "Transform", "y")
    if not grounded then
        vy -= 400 * dt
        y += vy * dt
        if y <= 24 then
            y, vy, grounded = 24, 0, true
        end
    end
    set(hero, "Transform", "x", x)
    set(hero, "Transform", "y", y)
    set(hero, "Hero", "vx", vx)
    set(hero, "Hero", "vy", vy)
    set(hero, "Hero", "grounded", grounded)
end
