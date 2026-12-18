-- Starts the music, and every thirty steps asks for `Stress.count` sounds in one step,
-- each at a pitch of its own so no two are the same work for the mixer.

function on_scene()
    state.steps = 0
    music.play("../../fixtures/music/theme.ogg", { volume = 0.2 })
end

function step(dt)
    if state.steps % 30 == 0 then
        local count = get(find("stress"), "Stress", "count")
        for voice = 1, count do
            sound.play("../../fixtures/music/blip.wav", { volume = 0.05, pitch = 0.5 + voice / count })
        end
    end
    state.steps += 1
end
