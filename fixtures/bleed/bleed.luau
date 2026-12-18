-- The backdrop is the whole frame, whatever its shape, under the island and the home bar.
function step(dt)
    local width, height = frame.size()
    local back = find("back")
    set(back, "Transform", "x", width / 2)
    set(back, "Transform", "y", height / 2)
    set(back, "Rect", "w", width)
    set(back, "Rect", "h", height)
    local left, right, top, bottom = frame.safe()
    state.safe = { left, right, top, bottom }
    -- A phone turned while it plays: the insets are others from this step on.
    for _ in events("reshaped") do
        print(string.format("reshaped %g %g %g %g", left, right, top, bottom))
    end
end
