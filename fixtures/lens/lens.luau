-- Rows of crates to both sides and ahead; each step the lens bends a little more, to a
-- distance of 0.6 at step 60.
function on_scene()
    for row = 0, 7 do
        for side = -6, 6 do
            spawn({
                Transform = { x = side * 1.5, z = -2 - row * 2.5 },
                Mesh = { file = "art/crate.gltf", tint = if (row + side) % 2 == 0 then 0xf2c08a else 0x8ac0f2 },
            })
        end
    end
end

function step(dt)
    state.steps = (state.steps or 0) + 1
    set(find("bend"), "Pass", "strength", math.min(state.steps / 60, 1) * 0.6)
end
