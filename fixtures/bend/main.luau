-- Two rows of crates down the road, drawn with the road's material; each step the road
-- comes on by half a unit, and the script writes the numbers both materials are drawn by.
function on_scene()
    for i = 0, 39 do
        for _, side in { -2, 2 } do
            spawn({
                Transform = { x = side, z = -3 - i * 3 },
                Mesh = { file = "art/crate.gltf", material = "road", tint = if i % 2 == 0 then 0xf2a65a else 0x5ab2f2 },
            })
        end
    end
    state.come = 0
end

function step(dt)
    state.come += 0.5
    local road, sea = find("road_numbers"), find("sea_numbers")
    set(road, "Material", "p0", state.come)
    set(road, "Material", "p1", 0.005)
    set(road, "Material", "p2", 3)
    set(sea, "Material", "p0", -state.come)
end
