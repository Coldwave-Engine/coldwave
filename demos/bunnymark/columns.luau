-- Column variant; main.luau retains the scalar implementation.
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
    if input.held("reset") then scene.load("scene.toml") return end
    if input.held("add") then add(math.min(math.floor(tuning.add), 10000 - state.count)) end
    local ids, xs, ys, vxs, vys = each("Bunny", {"Transform.x", "Transform.y", "Bunny.vx", "Bunny.vy"})
    for i = 1, #ids do
        local p = (i - 1) * 8
        local vx, vy = buffer.readf64(vxs, p), buffer.readf64(vys, p) - 980 * dt
        local x = buffer.readf64(xs, p) + vx * dt
        local y = buffer.readf64(ys, p) + vy * dt
        if x < 16 then x = 16 vx = math.abs(vx) end
        if x > 944 then x = 944 vx = -math.abs(vx) end
        if y < 30 then
            y = 30
            vy = -vy * 0.85
            if math.random() > 0.5 then vy += math.random() * 360 end
        end
        if y > 448 then y = 448 vy = -math.abs(vy) end
        buffer.writef64(xs, p, x)
        buffer.writef64(ys, p, y)
        buffer.writef64(vxs, p, vx)
        buffer.writef64(vys, p, vy)
    end
    set(ids, "Transform", "x", xs)
    set(ids, "Transform", "y", ys)
    set(ids, "Bunny", "vx", vxs)
    set(ids, "Bunny", "vy", vys)
end
