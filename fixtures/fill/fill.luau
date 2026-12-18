-- The square runs right at 90 units a second and comes back in from the left at the
-- frame's edge, however wide the frame is: frame.size() says the frame the game runs in.

function step(dt)
    local width, height = frame.size()
    state.width, state.height = width, height
    local square = find("square")
    local x = get(square, "Transform", "x") + 90 * dt
    if x > width - 6 then
        x = 6
    end
    set(square, "Transform", "x", x)
    state.label = get(find("label"), "Transform", "x")
end
