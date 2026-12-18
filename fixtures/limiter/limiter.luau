-- The engine note starts muffled, under a low-pass at 380 Hz. As the kart speeds up the
-- script opens the filter and raises the pitch, a step at a time; the engine eases the
-- cut-off between steps, so the sweep is smooth.
function on_scene()
    state.engine = sound.loop("engine.wav", { volume = 0.7, cutoff = 380 })
    state.n = 0
end

function step(dt)
    state.n += 1
    local speed = math.min(state.n / 120, 1)
    state.engine:set { cutoff = 380 + 5620 * speed * speed, pitch = 1 + 0.5 * speed }
    -- Three hits in one step: with the engine they sum to well over full scale.
    if state.n == 60 or state.n == 130 then
        for _ = 1, 3 do
            sound.play("hit.wav", { volume = 0.8 })
        end
    end
    if state.n == 170 then state.engine:stop() end
end
