-- Three furry balls: one as it is, one that stands in a clear bubble, and one that is a mirror
-- image and turns on the spot. The picture that combs them is named here alone, where no load
-- foresees it.
function on_scene()
    local function ball(x, sx)
        return spawn({
            Transform = { x = x, y = 0.1, sx = sx },
            Mesh = { file = "art/ball.gltf" },
            Fur = { comb = "art/ball.comb.png", length = 0.05 },
        })
    end
    ball(-0.29, 1)
    ball(0, 1)
    state.mirrored = ball(0.29, -1)
end

function step(dt)
    state.turn = (state.turn or 1.2) - 0.4 * dt
    set(state.mirrored, "Transform", "qy", math.sin(state.turn / 2))
    set(state.mirrored, "Transform", "qw", math.cos(state.turn / 2))
end
