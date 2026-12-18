function step(dt)
    local width, height = ui.measure("One style, every screen", "body")
    assert(width > 0 and height > 0)
    local keys = input.keys("accept")
    set(find("hint"), "Text", "text", table.concat(keys, " / ") .. " to continue")
end
