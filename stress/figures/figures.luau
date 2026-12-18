-- Makes `Stress.count` figures on a grid a metre and a half apart, each playing one of the
-- figure's moving clips from a moment of its own.
local FIGURE = "../../fixtures/figure/art/figure.gltf"
local CLIPS = { "idle", "walk", "run", "type", "carry", "wave" }

function on_scene()
    local count = get(find("stress"), "Stress", "count")
    local side = math.ceil(math.sqrt(count))
    for i = 0, count - 1 do
        local x, z = (i % side - side / 2) * 1.5, (i // side - side / 2) * 1.5
        local qx, qy, qz, qw = quat.turn((i * 53) % 360, 0, 0)
        spawn({
            Transform = { x = x, z = z, qx = qx, qy = qy, qz = qz, qw = qw },
            Mesh = { file = FIGURE },
            Pose = { clip = CLIPS[i % #CLIPS + 1], time = (i * 0.137) % 2 },
        })
    end
end
