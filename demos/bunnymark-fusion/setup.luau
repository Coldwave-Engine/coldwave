-- All motion is component data. The local palette is immutable, not simulation state.
local colors = { 0xffd580, 0x83e8c1, 0xa8c7ff, 0xff9eb5, 0xeee4d0 }

local function add(n)
    for i = 1, n do
        spawn({
            Transform = { x = 16 + math.random() * 928, y = 160 + math.random() * 280 },
            Sprite = { image = "art/bunny.png", w = 24, h = 32, tint = colors[math.random(#colors)] },
            Bunny = { vx = (math.random() - 0.5) * 500, vy = math.random() * 300 },
        })
    end
    state.count += n
    set(find("count"), "Text", "text", tostring(state.count) .. " SPRITES / 60 FPS: MEASURE WITH frost bench --draw")
end

function on_scene()
    state.count = 0
    add(math.floor(tuning.count))
end

function step(dt)
    set(find("control"), "BunnyControl", "skip", input.held("reset"))
    if input.held("reset") then scene.load("scene.toml") return end
    if input.held("add") then add(math.min(math.floor(tuning.add), 10000 - state.count)) end
    -- Fusion cannot draw from the world's random source. Prepare only the kick;
    -- the column loop uses the same double intermediates and rounds on each write.
    for _, e in each("Bunny", "Transform") do
        local vy = get(e, "Bunny", "vy") - 980 * dt
        local y = get(e, "Transform", "y") + vy * dt
        local kick = -1
        if y < 30 and math.random() > 0.5 then kick = math.random() * 360 end
        set(e, "Bunny", "kick", kick)
    end
end
