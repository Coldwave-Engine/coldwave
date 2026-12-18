-- A line each time the button is used (`tapped N`) and each time the stick moves
-- (`stick X Y`): what the phone tests read back after they touch the screen.
local WIDTH = 320

state.taps = state.taps or 0

function step(dt)
    local used = #events("tapped")
    if used > 0 then
        state.taps += used
        print(string.format("tapped %d", state.taps))
    end
    local stick = string.format("stick %.2f %.2f", input.get("move_x"), input.get("move_y"))
    if stick ~= state.stick then
        state.stick = stick
        print(stick)
    end
    local square = find("square")
    local x = get(square, "Transform", "x") + input.get("move_x") * 90 / 60
    set(square, "Transform", "x", math.clamp(x, 8, WIDTH - 8))
end
