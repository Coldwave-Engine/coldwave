-- Every ten steps a mote is made at the spawner. Each step every mote falls and loses a
-- step of life; one with none left says so with an event and is removed. What the script
-- counts is kept in `state`, so the checksum covers it and a rewind brings it back.
state.steps = state.steps or 0
state.made = state.made or 0
state.gone = state.gone or 0

function step(dt)
    state.steps += 1
    if state.steps % 10 == 0 then
        local at = find("spawner")
        spawn("Mote", {
            Transform = { x = get(at, "Transform", "x") + math.random(-60, 60), y = get(at, "Transform", "y") },
            Rect = { w = 3, h = 3, color = 0x88c0d0 },
        })
        state.made += 1
    end

    for _, mote in ipairs(each("Mote", "Transform")) do
        set(mote, "Transform", "y", get(mote, "Transform", "y") - 40 * dt)
        local life = get(mote, "Mote", "life") - 1
        if life > 0 then
            set(mote, "Mote", "life", life)
        else
            send("faded", mote)
            despawn(mote)
        end
    end

    state.gone += #events("faded")
    set(find("count"), "Text", "text", #each("Mote") .. " MOTES")
end
