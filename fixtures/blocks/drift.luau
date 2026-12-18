-- Drifts the hill to the right and back and turns the big stone a little: what is drawn
-- moves over pictures in blocks, which the shot is taken of.
state.steps = 0

function step(dt)
    state.steps += 1
    local hill = find("hill")
    set(hill, "Transform", "x", 96 + 24 * math.sin(state.steps / 30))
    local stone = find("big_stone")
    set(stone, "Sprite", "src_x", 0)
end
