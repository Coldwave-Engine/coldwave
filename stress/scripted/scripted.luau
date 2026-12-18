-- Makes `Stress.count` units, and every step finds them all again (`each`), reads where
-- each is (`get`), moves it (`set`) and starts a tween on its colour that lasts a tenth
-- of a second: what a busy game's script does, two thousand times over.

function on_scene()
    for i = 1, get(find("stress"), "Stress", "count") do
        spawn({
            Transform = { x = math.random() * 960, y = math.random() * 540 },
            Rect = { w = 6, h = 6, color = 0x8a8f98 },
            Opacity = {},
            Unit = { speed = 20 + math.random() * 60, heading = math.random() * 6.283 },
        })
    end
end

function step(dt)
    for _, unit in each("Unit", "Transform") do
        local heading = get(unit, "Unit", "heading")
        local by = get(unit, "Unit", "speed") * dt
        local x = (get(unit, "Transform", "x") + math.cos(heading) * by) % 960
        local y = (get(unit, "Transform", "y") + math.sin(heading) * by) % 540
        set(unit, "Transform", "x", x)
        set(unit, "Transform", "y", y)
        tween(unit, "Opacity", "alpha", 0.4 + math.random() * 0.6, 0.1)
    end
end
