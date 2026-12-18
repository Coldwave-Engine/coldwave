-- Makes a game's worth of everything, then drives the units each step as a game's
-- script would: find them, read where each is, move it, and now and then start a tween.

local THINGS = "../../fixtures/platformer/art/things.png"

function on_scene()
    local stress = find("stress")
    local kinds = { "#=^~", "==##", "~.#.", "#..=" }
    local rows = {}
    for row = 1, 64 do
        rows[row] = string.rep(kinds[row % #kinds + 1], 64)
    end
    set(find("ground"), "Tilemap", "rows", table.concat(rows, "\n"))
    tween(find("eye"), "Transform", "x", 256 * 16 - 480, 6, { loop = "pingpong" })

    for i = 1, get(stress, "Stress", "sprites") do
        local x, y = math.random() * 4096, 60 + math.random() * 900
        local sprite = spawn({
            Transform = { x = x, y = y },
            Sprite = { image = THINGS, w = 16, h = 16, src_x = 16 * (i % 8), src_y = 16 * (i % 4), src_w = 16, src_h = 16, layer = 1 + i % 3 },
        })
        if i % 4 == 0 then
            tween(sprite, "Transform", "y", y + 24, 0.5 + math.random(), { loop = "pingpong", ease = "in_out_quad" })
        end
    end
    for i = 0, get(stress, "Stress", "bodies") - 1 do
        spawn({
            Transform = { x = 200 + (i % 30) * 14 + math.random() * 2, y = 40 + (i // 30) * 12 },
            Body = {},
            Collider = { w = 10, h = 10, friction = 0.6 },
            Rect = { w = 10, h = 10, color = 0x8a8f98, layer = 4 },
        })
    end
    for i = 1, get(stress, "Stress", "units") do
        spawn({
            Transform = { x = math.random() * 960, y = 100 + math.random() * 400 },
            Rect = { w = 6, h = 6, color = 0xf2a53b, layer = 5 },
            Opacity = {},
            Unit = { speed = 20 + math.random() * 60, heading = math.random() * 6.283 },
        })
    end
    for i = 0, get(stress, "Stress", "nodes") - 2 do
        spawn({
            name = "button" .. i,
            Transform = {},
            Screen = {},
            Node = { parent = "menu", w = 24, h = 10, order = i },
            Button = { event = "pressed" },
            Rect = { layer = 9 },
            Opacity = {},
        })
    end
    state.steps = 0
end

function step(dt)
    state.steps += 1
    for _, unit in each("Unit", "Transform") do
        local heading = get(unit, "Unit", "heading")
        local by = get(unit, "Unit", "speed") * dt
        set(unit, "Transform", "x", (get(unit, "Transform", "x") + math.cos(heading) * by) % 960)
        set(unit, "Transform", "y", 100 + (get(unit, "Transform", "y") - 100 + math.sin(heading) * by) % 400)
        if (state.steps + unit) % 30 == 0 then
            tween(unit, "Opacity", "alpha", 0.4 + math.random() * 0.6, 0.25)
        end
    end
    for _, pressed in events("pressed") do
        state.pressed = (state.pressed or 0) + 1
    end
end
