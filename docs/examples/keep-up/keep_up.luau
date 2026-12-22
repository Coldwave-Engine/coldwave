-- Keep the ball up: press as it falls. Five strikes in a row are a win, a ball on the
-- floor ends the row.
state.row = state.row or 0
state.held = state.held or 0

-- What a hit feels like. `how` is its strength, 0 to 1; `kind` is what a phone buzzes.
-- region hit
local function hit(how, kind)
    set(find("camera"), "Shake", "trauma", how)

    physics.pause(true)
    state.held = math.ceil(how * 8)

    local look = find("ball.look")
    tween(look, "Scale", "x", 1, 0.3, { from = 1 + how, ease = "out_back" })
    tween(look, "Scale", "y", 1, 0.3, { from = 1 - how / 2, ease = "out_back" })

    emit(find("ball"), math.ceil(how * 40))
    sound.play("sounds/hit.wav", { volume = 0.8, pitch = 1 + math.min(state.row, 12) * 0.08 })
    haptic.play(kind)
end
-- endregion

-- region step
function step(dt)
    if state.held > 0 then
        state.held -= 1
        if state.held == 0 then physics.pause(false) end
    end

    local ball = find("ball")
    if input.just_pressed("strike") and get(ball, "Body", "vy") < 0 then
        state.row += 1
        set(ball, "Body", "vy", 320)
        hit(0.3, if state.row % 5 == 0 then "success" else "light")
    end
    if #events("contact_enter") > 0 and state.row > 0 then
        state.row = 0
        hit(0.8, "heavy")
    end
    set(find("count"), "Text", "text", tostring(state.row))
end
-- endregion
