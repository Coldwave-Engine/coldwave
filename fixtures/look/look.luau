-- A first-person game's look on a flat frame. It asks for the pointer whenever it plays and
-- turns by the mouse's motion; the marks move past the cross.
--
-- With `tuning.own` (own.toml) it has a pause of its own: Esc, or the pointer let go while it
-- held it, opens its menu and lets the pointer go; a press of the button or Esc again closes
-- the menu, and it asks for the pointer once more. What it says on a line (print) when that
-- changes is what the page's tests read.

local MARKS = { mark_a = { 60, 50 }, mark_b = { 150, 130 }, mark_c = { 250, 70 } }

function on_scene(name)
    state.x = state.x or 0
    state.y = state.y or 0
    state.fired = state.fired or 0
    state.walked = state.walked or 0
end

function step(dt)
    -- The steps played: a page's test reads them in the world's checksum, which stands still
    -- only while no step runs (the page's pause).
    state.steps = (state.steps or 0) + 1
    local own = tuning.own == 1
    local held = input.captured(0)
    if own then
        if state.menu then
            if input.just_pressed("fire") or input.just_pressed("pause") then
                state.menu = false
            end
        elseif (state.had and not held) or input.just_pressed("pause") then
            state.menu = true
            state.had = false
        end
    end
    input.capture(0, not state.menu)
    -- It looks by the mouse's motion whenever it plays: held, or dragged on a touch screen,
    -- which never holds the pointer (its look surface is the mouse moving). It fires only
    -- while it holds the pointer.
    if not state.menu then
        state.x = state.x + input.get("look_x")
        state.y = state.y + input.get("look_y")
    end
    if held and not state.menu then
        state.had = true
        if input.just_pressed("fire") then
            state.fired = state.fired + 1
        end
    end
    if input.held("walk") and not state.menu then
        state.walked = state.walked + 1
    end
    for name, at in MARKS do
        set(find(name), "Transform", "x", (at[1] - state.x) % 320)
        set(find(name), "Transform", "y", (at[2] - state.y) % 180)
    end
    local shown = state.menu and 1 or 0
    set(find("menu"), "Opacity", "alpha", shown * 0.9)
    set(find("menu_text"), "Opacity", "alpha", shown)
    local line = string.format(
        "look %d %d held %s fired %d walked %d menu %s",
        state.x,
        state.y,
        tostring(held),
        state.fired,
        state.walked // 10,
        tostring(state.menu == true)
    )
    if line ~= state.said then
        print(line)
        state.said = line
    end
end
