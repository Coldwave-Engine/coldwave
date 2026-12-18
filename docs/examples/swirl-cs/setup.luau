-- Places the motes once, from the game's seed: three arms of a small galaxy, frost blue
-- at its heart and lilac and sea green further out. swirl.cs moves them every step.
local inner = { 0xe5f2f7, 0xa6d1dd, 0xbcdbe6 }
local outer = { 0xcbb1c6, 0xa9cfce, 0xa3bbd4, 0xd8c3d4 }

function on_scene()
    for i = 1, math.floor(tuning.count) do
        local arm = i % 3
        local r = 14 + 250 * math.random() ^ 0.8
        local a = arm * 2.0944 + r * 0.021 + (math.random() - 0.5) * 0.55
        local colors = if r < 90 then inner else outer
        local size = if math.random() < 0.1 then 9 else 5
        spawn({
            Transform = { x = 480 + r * math.cos(a), y = 270 + r * math.sin(a) * 0.62 },
            Sprite = { image = "art/dot.png", w = size, h = size, tint = colors[math.random(#colors)] },
            Mote = { spin = 0.85 + 0.3 * math.random() },
        })
    end
end

-- Everything that moves is in swirl.cs.
function step(dt) end
