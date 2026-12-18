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
    if input.held("reset") then scene.load("scalar-scene.toml") return end
    if input.held("add") then add(math.min(math.floor(tuning.add), 10000 - state.count)) end
    for _, e in each("Bunny", "Transform") do
        local vx, vy = get(e, "Bunny", "vx"), get(e, "Bunny", "vy") - 980 * dt
        local x = get(e, "Transform", "x") + vx * dt
        local y = get(e, "Transform", "y") + vy * dt
        if x < 16 then x = 16 vx = math.abs(vx) end
        if x > 944 then x = 944 vx = -math.abs(vx) end
        if y < 30 then
            y = 30
            vy = -vy * 0.85
            if math.random() > 0.5 then vy += math.random() * 360 end
        end
        if y > 448 then y = 448 vy = -math.abs(vy) end
        set(e, "Transform", "x", x)
        set(e, "Transform", "y", y)
        set(e, "Bunny", "vx", vx)
        set(e, "Bunny", "vy", vy)
    end
end
