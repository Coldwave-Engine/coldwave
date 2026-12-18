-- A thousand crates behind the crowd, which nothing poses: what posing must not grow with.
function on_scene()
    for i = 0, 999 do
        spawn({
            Transform = { x = (i % 50 - 25) * 0.5, y = 0.1, z = -8 - (i // 50) * 0.5, sx = 0.2, sy = 0.2, sz = 0.2 },
            Mesh = { file = "art/floor.gltf" },
        })
    end
end

function step(dt) end
