-- Makes `Stress.count` sprites across the frame, each sliding to and fro on a tween that
-- never ends. Nothing here runs after the scene is made: a step is the engine's alone.

local IMAGE = "../../fixtures/platformer/art/things.png"

function on_scene()
    local count = get(find("stress"), "Stress", "count")
    for i = 1, count do
        local x, y = math.random() * 960, math.random() * 540
        local sprite = spawn({
            Transform = { x = x, y = y },
            Sprite = { image = IMAGE, w = 16, h = 16, src_x = 16 * (i % 8), src_y = 16 * (i % 4), src_w = 16, src_h = 16, layer = i % 4 },
        })
        tween(sprite, "Transform", "x", x + 40 + math.random() * 80, 0.5 + math.random(), { loop = "pingpong", ease = "in_out_quad" })
    end
end

function step(dt) end
