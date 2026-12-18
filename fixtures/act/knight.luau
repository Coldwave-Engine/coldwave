-- The knight's run: it stands a second, speeds up to a walk and on to a run, jumps while
-- running, slows to a walk swinging its sword, and stands again. Nothing here plays a
-- clip: this moves it and says what it does (`jump`, `Hero.swinging`); its acts choose.

local function speed_at(step: number): number
    if step < 60 then
        return 0
    elseif step < 150 then
        return (step - 60) / 90 * 1.25
    elseif step < 240 then
        return 1.25 + (step - 150) / 90 * 2.75
    elseif step < 300 then
        return 4.0
    elseif step < 330 then
        return 4.0 - (step - 300) / 30 * 2.75
    elseif step < 400 then
        return 1.25
    elseif step < 440 then
        return 1.25 - (step - 400) / 40 * 1.25
    end
    return 0
end

function step(dt)
    local knight = find("knight")
    local steps = (state.steps or 0) + 1
    state.steps = steps
    set(knight, "Transform", "z", get(knight, "Transform", "z") + speed_at(steps) * dt)
    if steps == 250 then
        send("jump", knight)
    end
    set(knight, "Hero", "swinging", steps >= 320 and steps < 400)
    state.acting = get(knight, "Acts", "state")
    for _, event in events("step") do
        if event.entity == knight then
            state.footfalls = (state.footfalls or 0) + 1
        end
    end
    for _, event in events("jumped") do
        if event.entity == knight then
            state.jumped = steps
        end
    end
end
