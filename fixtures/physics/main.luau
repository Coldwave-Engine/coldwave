-- The physics fixture: 200 crates in a bin, a character walked by the recorded input,
-- two sensors, a ray and an overlap. Everything it learns it writes into `Tally`.

local RUN, JUMP, GRAVITY, FASTEST = 110, 400, 1200, 600

function on_scene()
    -- Ten rows of twenty crates over the bin, every other row a little to the side so
    -- they do not land as one block. Layer 2 keeps them apart from the ground in masks.
    for row = 0, 9 do
        for column = 0, 19 do
            spawn("Crate", "Body", {
                Transform = { x = 412 + column * 10 + row % 2 * 3, y = 150 + row * 11 },
                Rect = { w = 8, h = 8, color = if (row + column) % 2 == 0 then 0xd9b98a else 0xab5236, layer = 1 },
                Collider = { w = 8, h = 8, layer = 2 },
            })
        end
    end
end

function step(dt)
    local hero, tally = find("hero"), find("tally")

    -- The mover takes a velocity and reports whether it stands. Gravity and the jump
    -- are the game's.
    local vy = get(hero, "Mover", "vy")
    if get(hero, "Mover", "grounded") then
        vy = if input.held("jump") then JUMP else 0
    else
        vy = math.max(vy - GRAVITY * dt, -FASTEST)
    end
    set(hero, "Mover", "vx", input.get("move") * RUN)
    set(hero, "Mover", "vy", vy)
    set(hero, "Mover", "drop", input.held("down"))

    -- The paddle turns round at the ends of the bin, and the cart at the ends of its run.
    local paddle = find("paddle")
    local x = get(paddle, "Transform", "x")
    if x > 590 then
        set(paddle, "Body", "vx", -40)
    elseif x < 434 then
        set(paddle, "Body", "vx", 40)
    end

    local cart = find("cart")
    x = get(cart, "Transform", "x")
    if x > 64 then
        set(cart, "Body", "vx", -30)
    elseif x < 36 then
        set(cart, "Body", "vx", 30)
    end

    -- Who went through the gate, and how many crates are in the pit now.
    local gate, pit = find("gate"), find("pit")
    for _, event in events("sensor_enter") do
        if event.entity == gate and event.other == hero then
            set(tally, "Tally", "gate", get(tally, "Tally", "gate") + 1)
        elseif event.entity == pit then
            set(tally, "Tally", "pit", get(tally, "Tally", "pit") + 1)
        end
    end
    for _, event in events("sensor_exit") do
        if event.entity == pit then
            set(tally, "Tally", "pit", get(tally, "Tally", "pit") - 1)
        end
    end
    set(tally, "Tally", "contacts", get(tally, "Tally", "contacts") + #events("contact_enter"))

    -- How far the hero sees to its right: over the ground only (layer 1), then over
    -- everything. And how many crates are within 24 units of it.
    local hx, hy = get(hero, "Transform", "x"), get(hero, "Transform", "y")
    local wall = physics.linecast(hx + 8, hy, hx + 608, hy, 1)
    local first = physics.linecast(hx + 8, hy, hx + 608, hy)
    set(tally, "Tally", "wall", if wall then wall.fraction * 600 else -1)
    set(tally, "Tally", "first", if first then first.fraction * 600 else -1)
    set(tally, "Tally", "near", #physics.overlap(hx, hy, 48, 48, 2))
end
