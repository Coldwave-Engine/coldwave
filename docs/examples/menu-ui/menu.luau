-- The interface sends events as it is used; the script reads them in the same step.
state.said = state.said or "PICK ONE"
state.volume = state.volume or 0.5

local function say(text)
    state.said = text
    set(find("said"), "Text", "text", text)
end

function on_scene(name)
    say(state.said)
    -- ui.measure: how wide a text is drawn, in design units at size 1.
    local width = ui.measure("PLAY")
    print("PLAY is " .. width .. " units wide")
end

function step(dt)
    for _, e in ipairs(events("play")) do say("PLAY") end
    for _, e in ipairs(events("volume")) do
        state.volume = e.value
        say("VOLUME " .. math.floor(e.value * 10 + 0.5))
    end
    for _, e in ipairs(events("quality")) do say("QUALITY " .. e.value) end
    for _, e in ipairs(events("sound")) do say(if e.value ~= 0 then "SOUND ON" else "SOUND OFF") end
    -- The bar drains with time, to show it follows its value.
    local health = find("health")
    set(health, "Bar", "value", math.max(0, get(health, "Bar", "value") - 0.2 * dt))
end
