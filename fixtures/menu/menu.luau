-- The menus' side of the game: what each use does. The interface sends an event for a
-- use in the step it happens; nothing here reads a key.

local function show(menu, on)
    set(find(menu), "Node", "shown", on)
end

local function say(text)
    set(find("status"), "Text", "text", text)
end

music.play("tune.ogg")
music.volume(0.5)

function step(dt)
    for _ in events("play") do
        say("PLAY")
    end
    for _ in events("open") do
        show("main", false)
        show("settings", true)
        say("")
    end
    -- The slider's value is the music's volume, faded to over a tenth of a second.
    for _, event in events("music") do
        music.volume(event.value, 0.1)
        say("MUSIC " .. math.floor(event.value * 100 + 0.5))
    end
    for _, event in events("quality") do
        say("QUALITY " .. event.value)
    end
    for _, event in events("sound") do
        if event.value then
            music.resume()
        else
            music.pause()
        end
        say(event.value and "SOUND ON" or "SOUND OFF")
    end
    -- The BACK button, and the back action anywhere in the settings.
    for _ in events("done") do
        show("settings", false)
        show("main", true)
        say("BACK")
    end
    for _ in events("ui_moved") do
        state.moves = (state.moves or 0) + 1
    end
    -- What the game itself would do with a click: a press that began on a menu never
    -- gets here.
    if input.held("click") then
        state.clicks = (state.clicks or 0) + 1
    end
end
