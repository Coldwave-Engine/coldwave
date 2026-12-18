-- Makes `Stress.count` boxes in piles fifty high, a little out of line so the piles
-- lean and fall into one another, and `Stress.joints` hinges as chains of fifty links
-- that hang from fixed posts above them.

function on_scene()
    local stress = find("stress")
    local count, joints = get(stress, "Stress", "count"), get(stress, "Stress", "joints")
    local piles = math.ceil(count / 50)
    for i = 0, count - 1 do
        local pile, level = i % piles, i // piles
        spawn({
            Transform = { x = pile * 12 + math.random() * 2, y = 5 + level * 8.5 },
            Body = {},
            Collider = { w = 8, h = 8, friction = 0.6 },
            Rect = { w = 8, h = 8, color = 0x8a8f98 },
        })
    end
    local chains = math.ceil(joints / 50)
    for chain = 0, chains - 1 do
        local x, top = -180 + chain * 30, 620
        local held = "post" .. chain
        spawn({ name = held, Transform = { x = x, y = top }, Body = { kind = "static" }, Collider = { w = 4, h = 4 } })
        for link = 1, math.min(50, joints - chain * 50) do
            local name = "link" .. chain .. "_" .. link
            spawn({
                name = name,
                Transform = { x = x + link * 6, y = top },
                Body = {},
                Collider = { w = 6, h = 2, density = 2 },
                Rect = { w = 6, h = 2, color = 0xf2a53b },
                Joint = { kind = "revolute", to = held, x = -3 },
            })
            held = name
        end
    end
end

function step(dt) end
