-- Finger slots arrive as actions: a slot's place (-1 to 1 across and up) and its press.
-- The left thumb's place, held, is where the square goes; the right thumb's is where it
-- aims, measured from the right half's middle.
local WIDTH, HEIGHT = 320, 180
local SPEED = 90

state.t = state.t or 0

function step(dt)
    -- The two slots as they stand, a line each time they change: what the web test reads
    -- back from the page's console after it touches the page.
    local slots = string.format(
        "slots %.5f %.5f %d %.5f %.5f %d",
        input.get("move_x"), input.get("move_y"), input.get("move"),
        input.get("aim_x"), input.get("aim_y"), input.get("aim")
    )
    if slots ~= state.slots then
        state.slots = slots
        print(slots)
    end
    local square = find("square")
    local x, y = get(square, "Transform", "x"), get(square, "Transform", "y")
    if input.held("move") then
        -- the left half's middle is at -0.5, 0: the thumb's offset from there drives it
        local dx, dy = input.get("move_x") + 0.5, input.get("move_y")
        x = math.clamp(x + dx * SPEED * 2 / 60, 8, WIDTH - 8)
        y = math.clamp(y + dy * SPEED / 60, 8, HEIGHT - 8)
        set(square, "Transform", "x", x)
        set(square, "Transform", "y", y)
    end
    local aim = find("aim")
    if input.held("aim") then
        local ax, ay = input.get("aim_x") - 0.5, input.get("aim_y")
        local len = math.sqrt(ax * ax + ay * ay)
        if len > 0.01 then
            ax, ay = ax / len, ay / len
            set(aim, "Transform", "x", x + ax * 14)
            set(aim, "Transform", "y", y + ay * 14)
            set(aim, "Opacity", "alpha", 1)
            state.t += 1
            if state.t % 6 == 0 then
                spawn("Dot", {
                    Transform = { x = x, y = y },
                    Rect = { w = 4, h = 4, color = 0xffc63d, layer = 2 },
                    Dot = { vx = ax * 160, vy = ay * 160 },
                })
            end
        end
    else
        set(aim, "Opacity", "alpha", 0.25)
    end
    for _, e in each("Dot") do
        local nx = get(e, "Transform", "x") + get(e, "Dot", "vx") / 60
        local ny = get(e, "Transform", "y") + get(e, "Dot", "vy") / 60
        if nx < 0 or nx > WIDTH or ny < 0 or ny > HEIGHT then
            despawn(e)
        else
            set(e, "Transform", "x", nx)
            set(e, "Transform", "y", ny)
        end
    end
end
