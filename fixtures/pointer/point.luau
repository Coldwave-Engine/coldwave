-- The pointer arrives as two axes, -1 to 1 across the frame; this is the frame's size.
local WIDTH, HEIGHT = 320, 180

function step(dt)
    local x = (input.get("aim_x") + 1) / 2 * WIDTH
    local y = (input.get("aim_y") + 1) / 2 * HEIGHT
    for _, name in { "cross_h", "cross_v" } do
        set(find(name), "Transform", "x", x)
        set(find(name), "Transform", "y", y)
    end
    -- One mark a press, not one a step.
    local held = input.held("fire")
    if held and not state.held then
        spawn("Mark", {
            Transform = { x = x, y = y },
            Rect = { w = 8, h = 8, color = 0xf2364b, layer = 1 },
        })
    end
    state.held = held
end
