-- Makes `Stress.count` figures in an office: rows of desks where half type and a quarter
-- sit, a few standing idle or waving, and the rest walking round circles of their own,
-- moved here each step and posed by their Gait.
local FIGURE = "../../fixtures/figure/art/figure.gltf"

function on_scene()
    local count = get(find("stress"), "Stress", "count")
    local side = math.ceil(math.sqrt(count))
    for i = 0, count - 1 do
        local x, z = (i % side - side / 2) * 1.5, (i // side - side / 2) * 1.5
        local kind = i % 20
        local time = (i * 0.137) % 2
        if kind < 10 then
            spawn({ Transform = { x = x, z = z }, Mesh = { file = FIGURE }, Pose = { clip = "type", time = time } })
        elseif kind < 15 then
            spawn({ Transform = { x = x, z = z }, Mesh = { file = FIGURE }, Pose = { clip = "sit", time = 5 } })
        elseif kind < 17 then
            local clip = if kind == 15 then "idle" else "wave"
            spawn({ Transform = { x = x, z = z }, Mesh = { file = FIGURE }, Pose = { clip = clip, time = time } })
        else
            spawn({
                Transform = { x = x, z = z },
                Mesh = { file = FIGURE },
                Pose = { clip = "idle", time = time },
                Gait = {},
                Walk = { around = time * 3, reach = 0.6 + (i % 3) * 0.3, x = x, z = z },
            })
        end
    end
end

function step(dt)
    for _, walker in each("Walk") do
        local around = get(walker, "Walk", "around") + dt * 1.2
        set(walker, "Walk", "around", around)
        local reach = get(walker, "Walk", "reach")
        local x = get(walker, "Walk", "x") + math.cos(around) * reach
        local z = get(walker, "Walk", "z") + math.sin(around) * reach
        local qx, qy, qz, qw = quat.turn(math.deg(-around), 0, 0)
        place(walker, x, 0, z, qx, qy, qz, qw)
    end
end
