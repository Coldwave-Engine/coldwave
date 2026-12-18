-- Makes `Stress.count` entities that are a `Transform` and nothing more, each with a
-- tween of its own that never ends.

function on_scene()
    for i = 1, get(find("stress"), "Stress", "count") do
        local x = math.random() * 960
        local point = spawn({ Transform = { x = x, y = math.random() * 540 } })
        tween(point, "Transform", "x", x + 40 + math.random() * 80, 0.5 + math.random(), { loop = "pingpong", ease = "in_out_quad" })
    end
end

function step(dt) end
