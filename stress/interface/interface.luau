-- Makes `Stress.panels` panels in the root's row. Each is a stack: a heading, then a grid
-- of `Stress.buttons` buttons. The input that moves the focus is the recording's.

function on_scene()
    local stress = find("stress")
    local panels, buttons = get(stress, "Stress", "panels"), get(stress, "Stress", "buttons")
    for panel = 0, panels - 1 do
        local name = "panel" .. panel
        spawn({ name = name, Transform = {}, Screen = {}, Node = { parent = "root", w = 228, h = 520, order = panel }, Stack = { gap = 4, pad = 4 }, Rect = { color = 0x1d2027 }, Opacity = {} })
        spawn({ name = "heading" .. panel, Transform = {}, Screen = {}, Node = { parent = name, w = 220, h = 12, order = 1 }, Text = { text = "PANEL " .. panel, color = 0xe8e6e3 }, Opacity = {} })
        local grid = "grid" .. panel
        spawn({ name = grid, Transform = {}, Screen = {}, Node = { parent = name, w = 220, h = 492, order = 2 }, Grid = { columns = 6, row = 22, gap = 2 } })
        for button = 0, buttons - 1 do
            spawn({
                name = "button" .. panel .. "_" .. button,
                Transform = {},
                Screen = {},
                Node = { parent = grid, w = 34, h = 20, order = button },
                Button = { event = "pressed" },
                Rect = {},
                Opacity = {},
            })
        end
    end
end

function step(dt)
    for _, pressed in events("pressed") do
        state.pressed = (state.pressed or 0) + 1
    end
end
