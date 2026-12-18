function on_scene(name)
    if name == "scene.toml" then
        state.loops = {
            sound.loop("low.wav", {volume = 0.3, pan = -0.5}),
            sound.loop("mid.wav", {volume = 0, pitch = 1.1}),
            sound.loop("high.wav", {volume = 0.2, pan = 0.5}),
        }
    end
end
function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 1 then music.play("low.wav", {volume = 0.2}) end
    if state.n < 180 then
        for i, loop in state.loops do
            loop:set{volume = 0.1 + (state.n % (13 * i)) / 200, pitch = 0.5 + (state.n % (23 * i)) / 70}
        end
    end
    if state.n == 80 then music.play("mid.wav", {volume = 0.2, crossfade = 1}) end
    if state.n == 150 then state.loops[2]:stop() end
    if state.n == 180 then scene.load("next.toml") end
    if state.n == 200 then music.stop(0.25) end
end
