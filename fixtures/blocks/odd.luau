-- Scrolls the belt a pixel a step: its picture repeats along its 64 pixels.
function step(dt)
    local belt = find("belt")
    set(belt, "Sprite", "src_x", get(belt, "Sprite", "src_x") + 1)
end
