-- Two hundred rows in the view, each a button: the list a shop or a level select is.
-- Made in the first step, before the first picture. The steps counted are kept in
-- `state`, which a snapshot holds.

function step(dt)
    state.steps = (state.steps or 0) + 1
    if state.steps == 1 then
        for row = 1, 200 do
            spawn("Transform", "Screen", {
                Node = { parent = "list", w = 192, h = 20, order = row },
                Rect = { color = 0x2b3140, layer = 3 },
                Text = { text = "ROW " .. row, layer = 4 },
                Button = { event = "row" },
            })
        end
    end
    for _, event in events("row") do
        set(find("status"), "Text", "text", get(event.entity, "Text", "text"))
    end
    -- Past the end: the view keeps it to the last row.
    if state.steps == 100 then
        set(find("list"), "Scroll", "y", 100000)
    end
end
