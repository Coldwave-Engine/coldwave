-- What the fixture asks to be heard, and when. The text says what was asked last.

local asked = {
    [5] = { "PLAY", function() music.play("theme.ogg", { volume = 0.8 }) end },
    -- Halfway to the left of a frame 320 wide, and past its right edge, which is the edge.
    [9] = { "LEFT", function() sound.play("blip.wav", { volume = 0.5, x = 80 }) end },
    [12] = { "RIGHT", function() sound.play("blip.wav", { volume = 0.5, pitch = 2, x = 400 }) end },
    [15] = { "FADE DOWN", function() music.volume(0.25, 0.5) end },
    [20] = { "TUNE", function() sound.play("tune.ogg", { volume = 0.5 }) end },
    -- A fifth of one sound takes the place of the quietest, the first.
    [22] = { "PILE", function() for i = 1, 5 do sound.play("blip.wav", { volume = i == 1 and 0.1 or 0.2 }) end end },
    [25] = { "SOUNDS DOWN", function() sound.effects(0.5) end },
    [30] = { "HOLD", function() music.pause() sound.play("blip.wav") end },
    [45] = { "GO ON", function() music.resume() end },
    [50] = { "FULL", function() music.volume(1) end },
    [55] = { "FADE OUT", function() music.stop(0.05) end },
}

function on_scene(name)
    state.t = 0
end

function step(dt)
    state.t += 1
    local now = asked[state.t]
    if now then
        now[2]()
        set(find("label"), "Text", "text", now[1])
    end
end
