-- A thousand rows in the view (`tuning.rows`), each a box with words: made in the first
-- step. Steps 2 to 119 change nothing; from step 120 the view scrolls down two units a
-- step, and the words of row 3 change every thirtieth step.

function step(dt)
    state.steps = (state.steps or 0) + 1
    if state.steps == 1 then
        for row = 1, tuning.rows do
            spawn("Transform", "Screen", {
                Node = { parent = "list", w = 192, h = 20, order = row },
                Rect = { color = 0x2b3140, layer = 3 },
                Text = { text = "ROW " .. row, layer = 4 },
            })
        end
    end
    if state.steps >= 120 then
        set(find("list"), "Scroll", "y", (state.steps - 119) * 2)
    end
    if state.steps % 30 == 0 then
        set(find("status"), "Text", "text", "PRICE " .. state.steps)
    end
end
